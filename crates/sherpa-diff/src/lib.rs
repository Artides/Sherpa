//! The differential harness (S7-H, decision 0192). It runs the TypeScript oracle at `ts-oracle` and the Rust candidate on
//! identical sandbox copies, and compares their behaviour (OD-30): exit codes, output, the files written, the prompts built and
//! the programs run, as data, after the normalisation catalogue `diff/normalise.toml`.

pub mod case;
pub mod cel;
pub mod compare;
pub mod drive;
pub mod edit;
pub mod engine;
pub mod generate;
pub mod ircheck;
pub mod normalise;
pub mod observe;
pub mod schema;

use anyhow::Result;
use case::Case;
use compare::Difference;
use engine::Engine;
use normalise::Rules;
use serde_json::Value;
use std::path::Path;

/// One case on two engines: what each did, normalised, and how they differ.
pub struct Outcome {
    pub case: String,
    pub left: Value,
    pub right: Value,
    pub differences: Vec<Difference>,
}

/// Runs a case on `left` and `right` (the oracle twice for its self-check) and compares them.
pub fn run_case(
    repo: &Path,
    catalogue: &str,
    left: &dyn Engine,
    right: &dyn Engine,
    case: &Case,
) -> Result<Outcome> {
    let normalised = |engine: &dyn Engine| -> Result<Value> {
        let (observed, sb) = observe::observe(repo, engine, case)?;
        let mut paths: Vec<(String, String)> = vec![
            (sb.root.display().to_string(), "<ROOT>".into()),
            (sb.home.display().to_string(), "<HOME>".into()),
            (sb.tmp.display().to_string(), "<TMP>".into()),
            (sb.logs.display().to_string(), "<LOGS>".into()),
            (repo.display().to_string(), "<REPO>".into()),
        ];
        paths.extend(
            engine
                .own_paths()
                .into_iter()
                .map(|(p, n)| (p, n.to_string())),
        );
        Ok(Rules::load(catalogue, paths)?.apply(&observed))
    };
    let l = normalised(left)?;
    let r = normalised(right)?;
    let differences = compare::differences(&l, &r);
    Ok(Outcome {
        case: case.id.clone(),
        left: l,
        right: r,
        differences,
    })
}
