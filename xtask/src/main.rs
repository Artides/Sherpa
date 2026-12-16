//! `cargo xtask <task>`: the engine's development tasks.
//!
//! - `oracle`: builds the TypeScript engine at `ts-oracle` in `target/oracle`.
//! - `diff [--self] [--corpus C1,C2] [--case <id>] [--release] [--quiet]`: runs the cases of `diff/cases`, on the oracle and the
//!   Rust candidate, or with `--self` on the oracle twice (its self-check), and reports the differences.

mod parity;
mod second;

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
        Some("parity") => parity::run(&repo, &args[1..]),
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
    if verb == "settings.resolve" {
        return settings_suite(repo, tag, n, seed);
    }
    if verb == "ir.check" || verb == "interp" {
        return ir_suite(repo, tag, n, seed, verb == "interp");
    }
    // The second oracle of CEL (0201): the oracle's answers to the evaluation suite, compared with `cel` 0.16.
    if verb == "cel.second" {
        let requests = sherpa_diff::cel::requests("cel.eval", n, seed);
        let oracle = build_oracle(repo, tag)?;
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
        let (program, prefix) = oracle.command();
        let mut child = Command::new(program)
            .args(prefix)
            .arg("__probe")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().context("no stdin")?;
        let writer =
            std::thread::spawn(move || std::io::Write::write_all(&mut stdin, input.as_bytes()));
        let out = child.wait_with_output()?;
        writer
            .join()
            .map_err(|_| anyhow::anyhow!("the writer failed"))??;
        let answers = String::from_utf8(out.stdout)?
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .map(|v| (v["id"].to_string(), v))
            .collect();
        second::compare(&requests, &answers);
        return Ok(ExitCode::SUCCESS);
    }
    let requests = if args.iter().any(|a| a == "--corpus") {
        sherpa_diff::generate::corpus_value_requests(repo, verb)
    } else if verb == "schema.validate" {
        sherpa_diff::schema::requests(repo, n, seed)
    } else if verb == "yaml.document" {
        // `--n` per IR file.
        sherpa_diff::edit::requests(repo, n, seed)
    } else if verb == "yaml.parse" {
        sherpa_diff::generate::yaml_requests(&sherpa_diff::generate::yaml_corpus(repo), n, seed)
    } else {
        sherpa_diff::generate::requests(verb, n, seed)
            .with_context(|| format!("no generator for {verb}"))?
    };
    // The count asked, or, for the corpus, the count of its requests.
    let n = requests.len();
    let oracle = build_oracle(repo, tag)?;
    // SHERPA_PROBE_CANDIDATE names a binary built elsewhere, so that a long run on the release binary is left alone.
    let candidate = match std::env::var_os("SHERPA_PROBE_CANDIDATE") {
        Some(path) => Candidate {
            binary: std::path::PathBuf::from(path),
        },
        None => {
            let mut build = Command::new(env!("CARGO"));
            build.current_dir(repo).args([
                "build",
                "--quiet",
                "--release",
                "--package",
                "sherpa-cli",
            ]);
            if !build.status()?.success() {
                bail!("the candidate does not build");
            }
            Candidate {
                binary: repo.join("target/release/sherpa"),
            }
        }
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
    if verb == "yaml.stringify" {
        return yaml_round_trip(&oracle, &requests, &right, n, seed);
    }
    if verb == "yaml.document" {
        let mut by_reason: std::collections::BTreeMap<String, usize> = Default::default();
        let mut different = 0usize;
        for request in &requests {
            let id = request.get("id").map(|i| i.to_string()).unwrap_or_default();
            let l = left.get(&id).cloned().unwrap_or_default();
            let r = right.get(&id).cloned().unwrap_or_default();
            if let Err(why) = sherpa_diff::edit::same(&l, &r) {
                different += 1;
                *by_reason.entry(why.clone()).or_default() += 1;
                if different <= 5 {
                    let mut short = request.clone();
                    short["text"] = serde_json::json!("…");
                    println!(
                        "DIFF  {why}: {short}\n    oracle:    {}\n    candidate: {}",
                        l.to_string().chars().take(1500).collect::<String>(),
                        r.to_string().chars().take(1500).collect::<String>()
                    );
                }
            }
        }
        println!(
            "yaml.document: {n} requests (seed {seed}), {} the same, {different} different {by_reason:?}; oracle {:.1} s, candidate {:.1} s",
            n - different,
            oracle_time.as_secs_f64(),
            candidate_time.as_secs_f64()
        );
        return Ok(if different == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }
    for request in &requests {
        let id = request.get("id").map(|i| i.to_string()).unwrap_or_default();
        let l = left.get(&id).cloned().unwrap_or_default();
        let r = right.get(&id).cloned().unwrap_or_default();
        // A candidate that refuses a request as a known gap of the YAML port (decision 0198) is counted apart.
        if l != r
            && r.get("error").and_then(|e| e.as_str()).is_some_and(|e| {
                e.starts_with("gap(0198)")
                    || e.starts_with("gap(0201)")
                    || e.starts_with("gap(0202)")
                    || e.starts_with("gap(0203)")
            })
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
        "{verb}: {n} requests (seed {seed}), {} the same, {different} different, {runtime} the oracle's runtime (ENV-01), {gaps} known gaps (0198, 0201, 0202, 0203); oracle {:.1} s, candidate {:.1} s",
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

/// The writer's suite (S7-R1, 0198): the candidate writes each value as YAML, the oracle's parser reads the text back, and the
/// data must be the value. The oracle's own text is not compared (OD-30).
fn yaml_round_trip(
    oracle: &dyn Engine,
    requests: &[serde_json::Value],
    written: &std::collections::HashMap<String, serde_json::Value>,
    n: usize,
    seed: u64,
) -> Result<ExitCode> {
    // Numbers as doubles, `-0` as `0`: JSON keeps no other difference between them.
    fn normal(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::Number(x) => {
                let f = x.as_f64().unwrap_or(0.0);
                serde_json::Number::from_f64(if f == 0.0 { 0.0 } else { f })
                    .map(serde_json::Value::Number)
                    .unwrap_or(serde_json::Value::Null)
            }
            serde_json::Value::Array(a) => serde_json::Value::Array(a.iter().map(normal).collect()),
            serde_json::Value::Object(m) => {
                serde_json::Value::Object(m.iter().map(|(k, v)| (k.clone(), normal(v))).collect())
            }
            other => other.clone(),
        }
    }
    let mut input = String::new();
    for request in requests {
        let id = request.get("id").map(|i| i.to_string()).unwrap_or_default();
        let text = written
            .get(&id)
            .and_then(|a| a.get("result"))
            .and_then(|r| r.as_str())
            .unwrap_or_default();
        let line = serde_json::json!({"id": request["id"], "verb": "yaml.parse", "text": text})
            .to_string();
        input.push_str(
            &line
                .replace('\u{2028}', "\\u2028")
                .replace('\u{2029}', "\\u2029"),
        );
        input.push('\n');
    }
    let (program, prefix) = oracle.command();
    let mut child = Command::new(program)
        .args(prefix)
        .arg("__probe")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    let writer =
        std::thread::spawn(move || std::io::Write::write_all(&mut stdin, input.as_bytes()));
    let out = child.wait_with_output()?;
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("the writer failed"))??;
    let read: std::collections::HashMap<String, serde_json::Value> = String::from_utf8(out.stdout)?
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .map(|v| (v.get("id").map(|i| i.to_string()).unwrap_or_default(), v))
        .collect();
    let mut different = 0usize;
    for request in requests {
        let id = request.get("id").map(|i| i.to_string()).unwrap_or_default();
        let back = read.get(&id);
        let ok = back.and_then(|b| b.get("result")).is_some_and(|r| {
            r["diagnostics"].as_array().is_some_and(|d| d.is_empty())
                && normal(&r["data"]) == normal(&request["value"])
        });
        if !ok {
            different += 1;
            if different <= 5 {
                println!(
                    "DIFF  {request}\n    written:   {}\n    read back: {}",
                    written.get(&id).map(|w| w.to_string()).unwrap_or_default(),
                    back.map(|b| b.to_string()).unwrap_or_default()
                );
            }
        }
    }
    println!(
        "yaml.stringify: {n} values (seed {seed}), {} read back the same by the oracle's parser, {different} not",
        n - different
    );
    Ok(if different == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// The settings suite (S7-R1): `n` worlds, each with its own variables, settings folder and projects; both engines answer
/// every field of every pack of every project in it, and the answers are compared.
/// C2 (S7-R2): `n` mutated copies of the sample, each asked `ir.check`, `link` and `interpreter.run`, in batches of 100
/// worlds so that the disk holds one batch at a time.
/// The oracle's functions its probe does not expose, read from its compiled modules (`diff/oracle-direct.mjs`, 0205).
struct Direct {
    node: std::path::PathBuf,
    script: std::path::PathBuf,
}

impl Engine for Direct {
    fn name(&self) -> &str {
        "oracle"
    }
    fn command(&self) -> (std::path::PathBuf, Vec<String>) {
        (self.node.clone(), vec![self.script.display().to_string()])
    }
    fn own_paths(&self) -> Vec<(String, &'static str)> {
        vec![]
    }
}

/// The mutated worlds of C2 (0203). `ir.check`: the check, the linker and the scenarios. `interp` (R3): the stored
/// oracles, the mutation reports, the mutants and the view trees of every IR of each world.
fn ir_suite(repo: &std::path::Path, tag: &str, n: usize, seed: u64, interp: bool) -> Result<ExitCode> {
    let built = build_oracle(repo, tag)?;
    let direct = Direct {
        node: built.node.clone(),
        script: repo.join("diff/oracle-direct.mjs"),
    };
    let oracle: &dyn Engine = if interp { &direct } else { &built };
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
    let bases = sherpa_diff::ircheck::bases(repo);
    let pools = sherpa_diff::ircheck::pools(&bases);
    let mut rng = sherpa_diff::generate::Rng::new(seed);
    let base = repo.join(format!("target/probe/{}-{seed}", if interp { "interp" } else { "ir" }));
    let (mut total, mut different, mut gaps, mut worlds_ok) = (0usize, 0usize, 0usize, 0usize);
    let mut rules: std::collections::BTreeMap<String, usize> = Default::default();
    let (mut oracle_time, mut candidate_time) =
        (std::time::Duration::ZERO, std::time::Duration::ZERO);
    let mut w = 0usize;
    while w < n {
        let _ = std::fs::remove_dir_all(&base);
        let mut requests = Vec::new();
        let batch = (n - w).min(100);
        for b in 0..batch {
            let dir = base.join(format!("w{}", w + b));
            let ids = sherpa_diff::ircheck::world(&mut rng, repo, &dir, &bases, &pools)?;
            let first = requests.len();
            if interp {
                requests.extend(sherpa_diff::ircheck::interp_requests(&dir, &ids, first));
            } else {
                requests.extend(sherpa_diff::ircheck::requests(&dir, &ids, first));
            }
        }
        let input: String = requests.iter().map(|r| format!("{r}\n")).collect();
        let run = |engine: &dyn Engine| -> Result<Vec<String>> {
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
        let left = run(oracle)?;
        oracle_time += started.elapsed();
        let started = std::time::Instant::now();
        let right = run(&candidate)?;
        candidate_time += started.elapsed();
        for (i, request) in requests.iter().enumerate() {
            total += 1;
            let parse = |l: Option<&String>| {
                l.and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                    .unwrap_or_default()
            };
            let (l, r) = (parse(left.get(i)), parse(right.get(i)));
            if request["verb"] == "ir.check" {
                if l["result"]["ok"] == true {
                    worlds_ok += 1;
                }
                for d in l["result"]["diagnostics"].as_array().into_iter().flatten() {
                    *rules
                        .entry(d["ruleId"].as_str().unwrap_or_default().to_string())
                        .or_default() += 1;
                }
            }
            if l != r && r["error"].as_str().is_some_and(|e| e.starts_with("gap(")) {
                gaps += 1;
                continue;
            }
            if l != r {
                different += 1;
                if different <= 5 {
                    let keep = base.with_file_name(format!("{}-{seed}-diff{different}", if interp { "interp" } else { "ir" }));
                    let _ = std::fs::remove_dir_all(&keep);
                    let world = request["root"].as_str().unwrap_or_default();
                    let _ = std::process::Command::new("cp")
                        .args(["-R", world])
                        .arg(&keep)
                        .status();
                    println!(
                        "DIFF  {request}\n    kept:      {}\n    oracle:    {l}\n    candidate: {r}",
                        keep.display()
                    );
                }
            }
        }
        w += batch;
    }
    let _ = std::fs::remove_dir_all(&base);
    println!("rules the oracle reported: {rules:?}");
    println!(
        "{}: {n} worlds ({worlds_ok} pass ir check), {total} requests (seed {seed}), {} the same, {different} different, {gaps} known gaps; oracle {:.1} s, candidate {:.1} s",
        if interp { "interp" } else { "ir.check" },
        total - different - gaps,
        oracle_time.as_secs_f64(),
        candidate_time.as_secs_f64()
    );
    Ok(if different == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn settings_suite(repo: &std::path::Path, tag: &str, n: usize, seed: u64) -> Result<ExitCode> {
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
    let mut fields: Vec<(String, String)> = Vec::new();
    for target in ["ios", "android"] {
        let text = std::fs::read_to_string(
            repo.join(format!("examples/notes/.sherpa/packs/{target}/pack.yaml")),
        )?;
        let manifest = sherpa_yaml::document::SourceDocument::parse(&text)
            .map_err(anyhow::Error::msg)?
            .data
            .to_json();
        for def in sherpa_settings::settings_of(&manifest) {
            fields.push((target.into(), def.field));
        }
    }
    let mut rng = sherpa_diff::generate::Rng::new(seed);
    let (mut total, mut different) = (0usize, 0usize);
    let base = repo.join(format!("target/probe/settings-{seed}"));
    for w in 0..n {
        let dir = base.join(format!("w{w}"));
        let world = sherpa_diff::generate::settings_world(&mut rng, repo, &dir, &fields)?;
        let input: String = world
            .requests
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mut r = r.clone();
                r["id"] = serde_json::json!(i);
                format!("{r}\n")
            })
            .collect();
        let run = |engine: &dyn Engine| -> Result<Vec<String>> {
            let (program, prefix) = engine.command();
            let mut command = Command::new(program);
            command
                .args(prefix)
                .arg("__probe")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped());
            for (k, _) in std::env::vars() {
                if k.starts_with("SHERPA_") || k.starts_with("ANDROID_") {
                    command.env_remove(k);
                }
            }
            command.envs(world.env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
            let mut child = command.spawn()?;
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
        let (left, right) = (run(&oracle)?, run(&candidate)?);
        for (i, request) in world.requests.iter().enumerate() {
            total += 1;
            let parse = |l: Option<&String>| {
                l.and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                    .unwrap_or_default()
            };
            let (l, r) = (parse(left.get(i)), parse(right.get(i)));
            if l != r {
                different += 1;
                if different <= 5 {
                    println!(
                        "DIFF  world {w} {request}\n    env:       {:?}\n    oracle:    {l}\n    candidate: {r}",
                        world.env
                    );
                }
            }
        }
    }
    println!(
        "settings.resolve: {n} worlds, {total} requests (seed {seed}), {} the same, {different} different",
        total - different
    );
    Ok(if different == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
