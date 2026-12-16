//! `cargo xtask <task>`: the engine's development tasks.
//!
//! - `oracle`: builds the TypeScript engine at `ts-oracle` in `target/oracle`.
//! - `diff [--self] [--corpus C1,C2] [--case <id>] [--release] [--quiet]`: runs the cases of `diff/cases`, on the oracle and the
//!   Rust candidate, or with `--self` on the oracle twice (its self-check), and reports the differences.

use anyhow::{Context, Result, bail};
use sherpa_diff::engine::{Candidate, Engine, build_oracle};
use sherpa_diff::{case, compare, run_case};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("xtask: {e:#}");
            ExitCode::from(1)
        }
    }
}

fn repo() -> Result<PathBuf> {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Ok(here
        .parent()
        .context("xtask has no parent folder")?
        .to_path_buf())
}

fn run() -> Result<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let repo = repo()?;
    // The oracle's tag (0193, 0194): ts-oracle, or a later ts-oracle-<n> a decision made.
    let tag = std::fs::read_to_string(repo.join("diff/oracle-tag"))
        .map(|t| t.trim().to_string())
        .unwrap_or_else(|_| "ts-oracle".into());
    match args.first().map(String::as_str) {
        Some("oracle") => {
            let oracle = build_oracle(&repo, &tag)?;
            println!("the oracle is built in {}", oracle.dir.display());
            Ok(ExitCode::SUCCESS)
        }
        Some("diff") => {
            let oracle = build_oracle(&repo, &tag)?;
            let profile = if flag("--release") {
                "release"
            } else {
                "debug"
            };
            let candidate = Candidate {
                binary: repo.join("target").join(profile).join("sherpa"),
            };
            if !flag("--self") {
                let mut build = Command::new(env!("CARGO"));
                build
                    .current_dir(&repo)
                    .args(["build", "--quiet", "--package", "sherpa-cli"]);
                if profile == "release" {
                    build.arg("--release");
                }
                if !build.status()?.success() {
                    bail!("the candidate does not build");
                }
            }
            let corpora: Vec<String> = value("--corpus")
                .map(|c| c.split(',').map(|s| s.to_lowercase()).collect())
                .unwrap_or_default();
            let mut cases = case::load_cases(&repo.join("diff/cases"), &corpora)?;
            if let Some(id) = value("--case") {
                cases.retain(|c| c.id == id || c.id.starts_with(&format!("{id}/")));
            }
            let catalogue = std::fs::read_to_string(repo.join("diff/normalise.toml"))?;
            let right: &dyn Engine = if flag("--self") { &oracle } else { &candidate };
            let mut failed = 0usize;
            for c in &cases {
                let outcome = run_case(&repo, &catalogue, &oracle, right, c)?;
                // What each engine did, normalised, for a person reading a difference.
                let kept = repo.join("target/diff").join(&outcome.case);
                std::fs::create_dir_all(&kept)?;
                std::fs::write(
                    kept.join("left.json"),
                    serde_json::to_string_pretty(&outcome.left)?,
                )?;
                std::fs::write(
                    kept.join("right.json"),
                    serde_json::to_string_pretty(&outcome.right)?,
                )?;
                if outcome.differences.is_empty() {
                    if !flag("--quiet") {
                        println!("same  {}", outcome.case);
                    }
                } else {
                    failed += 1;
                    println!(
                        "DIFF  {} ({} differences)",
                        outcome.case,
                        outcome.differences.len()
                    );
                    for d in
                        outcome
                            .differences
                            .iter()
                            .take(if flag("--all") { usize::MAX } else { 8 })
                    {
                        println!("  {}", compare::show(d));
                    }
                }
            }
            println!(
                "{} cases, {} the same, {} different ({} against {})",
                cases.len(),
                cases.len() - failed,
                failed,
                oracle.name(),
                right.name()
            );
            Ok(if failed == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Some("probe") => probe_suite(&repo, &tag, &args, &value),
        _ => {
            eprintln!(
                "cargo xtask oracle | probe <verb> [--n] [--seed] | diff [--self] [--corpus C1,…] [--case <id>] [--release] [--quiet] [--all]"
            );
            Ok(ExitCode::from(2))
        }
    }
}

/// A property suite (C7): the same seeded requests to both engines' probes, the answers compared line by line.
fn probe_suite(
    repo: &std::path::Path,
    tag: &str,
    args: &[String],
    value: &dyn Fn(&str) -> Option<String>,
) -> Result<ExitCode> {
    let verb = args
        .get(1)
        .context("cargo xtask probe <verb> [--n <count>] [--seed <seed>]")?;
    let n: usize = value("--n")
        .map(|v| v.replace('_', "").parse())
        .transpose()?
        .unwrap_or(10_000);
    let seed: u64 = value("--seed").map(|v| v.parse()).transpose()?.unwrap_or(1);
    let requests = if verb == "yaml.parse" {
        sherpa_diff::generate::yaml_requests(&sherpa_diff::generate::yaml_corpus(repo), n, seed)
    } else {
        sherpa_diff::generate::requests(verb, n, seed)
            .with_context(|| format!("no generator for {verb}"))?
    };
    let oracle = build_oracle(repo, tag)?;
    let mut build = Command::new(env!("CARGO"));
    build
        .current_dir(repo)
        .args(["build", "--quiet", "--release", "--package", "sherpa-cli"]);
    if !build.status()?.success() {
        bail!("the candidate does not build");
    }
    let candidate = Candidate {
        binary: repo.join("target/release/sherpa"),
    };
    // U+2028 and U+2029 are written escaped: Node's readline ends a line at them too, and the request would arrive cut in two.
    let input: String = requests
        .iter()
        .map(|r| {
            format!(
                "{}\n",
                r.to_string()
                    .replace('\u{2028}', "\\u2028")
                    .replace('\u{2029}', "\\u2029")
            )
        })
        .collect();
    // The requests are kept, to replay one line alone.
    std::fs::create_dir_all(repo.join("target/probe"))?;
    std::fs::write(
        repo.join(format!("target/probe/{verb}-{seed}.jsonl")),
        &input,
    )?;
    let answers = |engine: &dyn Engine| -> Result<Vec<String>> {
        let (program, prefix) = engine.command();
        let mut child = Command::new(program)
            .args(prefix)
            .arg("__probe")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().context("no stdin")?;
        let text = input.clone();
        let writer =
            std::thread::spawn(move || std::io::Write::write_all(&mut stdin, text.as_bytes()));
        let out = child.wait_with_output()?;
        writer
            .join()
            .map_err(|_| anyhow::anyhow!("the writer failed"))??;
        Ok(String::from_utf8(out.stdout)?
            .lines()
            .map(String::from)
            .collect())
    };
    let started = std::time::Instant::now();
    let left = answers(&oracle)?;
    let oracle_time = started.elapsed();
    let started = std::time::Instant::now();
    let right = answers(&candidate)?;
    let candidate_time = started.elapsed();
    let mut different = 0usize;
    let mut runtime = 0usize;
    let mut gaps = 0usize;
    // Answers by their request's id: a line lost on one side shows as one difference, not as every line after it.
    let by_id = |lines: &[String]| -> std::collections::HashMap<String, serde_json::Value> {
        lines
            .iter()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .map(|v| (v.get("id").map(|i| i.to_string()).unwrap_or_default(), v))
            .collect()
    };
    let (left, right) = (by_id(&left), by_id(&right));
    for request in &requests {
        let id = request.get("id").map(|i| i.to_string()).unwrap_or_default();
        let l = left.get(&id).cloned().unwrap_or_default();
        let r = right.get(&id).cloned().unwrap_or_default();
        // A candidate that refuses a request as a known gap of the YAML port (decision 0198) is counted apart.
        if l != r
            && r.get("error")
                .and_then(|e| e.as_str())
                .is_some_and(|e| e.starts_with("gap(0198)"))
        {
            gaps += 1;
            continue;
        }
        if l != r {
            // ENV-01 (diff/bugs.md): V8's JSON.parse in Node 26.0.0 can return a wrong key after certain earlier parses. A
            // request the oracle answers as the candidate when asked alone is that defect of the runtime, counted apart.
            let line = format!(
                "{}\n",
                request
                    .to_string()
                    .replace('\u{2028}', "\\u2028")
                    .replace('\u{2029}', "\\u2029")
            );
            let (program, prefix) = oracle.command();
            let mut child = Command::new(program)
                .args(prefix)
                .arg("__probe")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()?;
            std::io::Write::write_all(
                &mut child.stdin.take().context("no stdin")?,
                line.as_bytes(),
            )?;
            let alone: serde_json::Value =
                serde_json::from_slice(&child.wait_with_output()?.stdout).unwrap_or_default();
            if alone == r {
                runtime += 1;
                continue;
            }
            different += 1;
            if different <= 5 {
                println!("DIFF  {request}\n    oracle:    {l}\n    candidate: {r}");
            }
        }
    }
    println!(
        "{verb}: {n} requests (seed {seed}), {} the same, {different} different, {runtime} the oracle's runtime (ENV-01), {gaps} known gaps (0198); oracle {:.1} s, candidate {:.1} s",
        n - different - runtime - gaps,
        oracle_time.as_secs_f64(),
        candidate_time.as_secs_f64()
    );
    Ok(if different == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
