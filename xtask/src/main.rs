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
    let tag = std::fs::read_to_string(repo.join("diff/oracle-tag")).map(|t| t.trim().to_string()).unwrap_or_else(|_| "ts-oracle".into());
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
        _ => {
            eprintln!(
                "cargo xtask oracle | diff [--self] [--corpus C1,…] [--case <id>] [--release] [--quiet] [--all]"
            );
            Ok(ExitCode::from(2))
        }
    }
}
