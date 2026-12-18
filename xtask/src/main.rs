//! Repository tasks. `cargo xtask ci` runs everything CI runs.

use std::collections::BTreeMap;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// The rank of each crate: plan §3.1's layers refined into a strict order, so that crates of one layer
/// that build on each other (the semantics on the IR, the diagrams on both) have distinct ranks.
/// A crate may depend only on crates of a lower rank. `sherpa-testkit` and `xtask` are development
/// crates and may depend on anything.
const LAYERS: &[(&str, u8)] = &[
    ("sherpa-base", 0),
    ("sherpa-text", 1),
    ("sherpa-expr", 1),
    ("sherpa-store", 1),
    ("sherpa-tools", 2),
    ("sherpa-ir", 3),
    // Signing runs `ssh-keygen` and `git` through the tool runner, so it ranks above it.
    ("sherpa-sign", 3),
    ("sherpa-model", 3),
    ("sherpa-sem", 4),
    ("sherpa-pack", 4),
    ("sherpa-brief", 4),
    ("sherpa-uml", 5),
    ("sherpa-engine", 6),
    ("sherpa-protocol", 7),
    ("sherpa-server", 8),
    // `sherpa serve` starts the server (14 FS-PROTO-13, FS-PROTO-16): the binary ranks above it
    // (plan §3.1, amended 2026-12-18 at M9).
    ("sherpa-cli", 9),
];

/// Crates that are not part of the layered engine.
const DEV: &[&str] = &["sherpa-testkit", "xtask"];

mod trace;

fn main() -> Result<()> {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        Some("ci") => ci(),
        Some("layers") => layers(),
        Some("trace") => trace::run(std::env::args().any(|a| a == "--list")),
        Some("cel-conformance") => cel_conformance(std::env::args().any(|a| a == "--bless")),
        Some("scale") => scale(std::env::args().nth(2).as_deref()),
        Some("protocol") => protocol(),
        _ => bail!(
            "usage: cargo xtask <ci|layers|trace [--list]|cel-conformance [--bless]|scale [copies]|protocol>"
        ),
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
    trace::run(false)?;
    println!("ci: all checks passed");
    Ok(())
}

/// Runs the cel-conformance suites over the CEL profile (FS-EXPR-40); `--bless` rewrites the
/// exclusion list from the run. `ci` runs the same test as part of the workspace's tests.
fn cel_conformance(bless: bool) -> Result<()> {
    let args = [
        "test",
        "-p",
        "sherpa-expr",
        "--test",
        "conformance",
        "--quiet",
    ];
    println!("cel-conformance: cargo {}", args.join(" "));
    let mut command = Command::new("cargo");
    command.args(args);
    if bless {
        command.env("SHERPA_BLESS", "1");
    }
    let status = command.status().context("could not run cargo test")?;
    if !status.success() {
        bail!("the conformance run failed");
    }
    Ok(())
}

/// The mutation search measured on Lend's loans feature copied `copies` times (FS-SEM-58), in
/// release mode; on demand, not part of `ci`.
fn scale(copies: Option<&str>) -> Result<()> {
    let copies = copies.unwrap_or("10");
    if copies.parse::<usize>().map_or(true, |n| n == 0) {
        bail!("usage: cargo xtask scale [copies], copies a positive number");
    }
    let args = [
        "test",
        "--release",
        "-p",
        "sherpa-sem",
        "--test",
        "spec",
        "fs_sem_58_scale",
        "--",
        "--ignored",
        "--nocapture",
    ];
    println!("scale: SHERPA_SCALE={copies} cargo {}", args.join(" "));
    let status = Command::new("cargo")
        .args(args)
        .env("SHERPA_SCALE", copies)
        .status()
        .context("could not run cargo test")?;
    if !status.success() {
        bail!("the scale measurement failed");
    }
    Ok(())
}

/// Writes the protocol reference from the method table (FS-PROTO-41, Q-PROTO-13); `ci` checks
/// it through the same test without writing.
fn protocol() -> Result<()> {
    let args = [
        "test",
        "-p",
        "sherpa-protocol",
        "--test",
        "table",
        "fs_proto_41",
        "--quiet",
    ];
    println!("protocol: SHERPA_BLESS=1 cargo {}", args.join(" "));
    let status = Command::new("cargo")
        .args(args)
        .env("SHERPA_BLESS", "1")
        .status()
        .context("could not run cargo test")?;
    if !status.success() {
        bail!("writing the protocol reference failed");
    }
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
        println!("layers: every edge points to a lower rank");
        Ok(())
    } else {
        bail!("layers:\n  {}", problems.join("\n  "))
    }
}
