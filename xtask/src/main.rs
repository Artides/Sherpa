//! Repository tasks. `cargo xtask ci` runs everything CI runs.

use std::collections::BTreeMap;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// The layer of each crate (plan §3.1). A crate may depend only on crates of a lower layer.
/// `sherpa-testkit` and `xtask` are development crates and may depend on anything.
const LAYERS: &[(&str, u8)] = &[
    ("sherpa-base", 0),
    ("sherpa-text", 1),
    ("sherpa-expr", 1),
    ("sherpa-store", 1),
    ("sherpa-tools", 1),
    ("sherpa-ir", 2),
    ("sherpa-sem", 2),
    ("sherpa-uml", 2),
    ("sherpa-pack", 2),
    ("sherpa-model", 2),
    ("sherpa-sign", 2),
    ("sherpa-engine", 3),
    ("sherpa-protocol", 4),
    ("sherpa-server", 5),
    ("sherpa-cli", 5),
];

/// Crates that are not part of the layered engine.
const DEV: &[&str] = &["sherpa-testkit", "xtask"];

fn main() -> Result<()> {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        Some("ci") => ci(),
        Some("layers") => layers(),
        _ => bail!("usage: cargo xtask <ci|layers>"),
    }
}

fn ci() -> Result<()> {
    cargo(&["fmt", "--all", "--check"])?;
    cargo(&[
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ])?;
    cargo(&["test", "--workspace", "--quiet"])?;
    cargo(&["deny", "check"])?;
    layers()?;
    println!("ci: all checks passed");
    Ok(())
}

fn cargo(args: &[&str]) -> Result<()> {
    println!("ci: cargo {}", args.join(" "));
    let status = Command::new("cargo")
        .args(args)
        .status()
        .with_context(|| format!("could not run cargo {}", args.join(" ")))?;
    if !status.success() {
        bail!("cargo {} failed", args.join(" "));
    }
    Ok(())
}

/// Refuses a dependency edge that points to the same or a higher layer, and a crate with no layer.
fn layers() -> Result<()> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .context("could not run cargo metadata")?;
    if !output.status.success() {
        bail!("cargo metadata failed");
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)?;
    let layer: BTreeMap<&str, u8> = LAYERS.iter().copied().collect();
    let mut problems = Vec::new();
    for package in metadata["packages"].as_array().into_iter().flatten() {
        let name = package["name"].as_str().unwrap_or_default();
        if DEV.contains(&name) {
            continue;
        }
        let Some(&own) = layer.get(name) else {
            problems.push(format!("{name} has no layer in xtask's LAYERS"));
            continue;
        };
        for dependency in package["dependencies"].as_array().into_iter().flatten() {
            let target = dependency["name"].as_str().unwrap_or_default();
            if dependency["kind"].as_str() == Some("dev") {
                continue;
            }
            if let Some(&theirs) = layer.get(target) {
                if theirs >= own {
                    problems.push(format!(
                        "{name} (layer {own}) depends on {target} (layer {theirs})"
                    ));
                }
            } else if target.starts_with("sherpa-") && !DEV.contains(&target) {
                problems.push(format!("{name} depends on {target}, which has no layer"));
            }
        }
    }
    if problems.is_empty() {
        println!("layers: every edge points down");
        Ok(())
    } else {
        bail!("layers:\n  {}", problems.join("\n  "))
    }
}
