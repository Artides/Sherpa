//! Spec traceability: every `// spec: FS-…` annotation in the code names a rule of
//! `docs/rewrite/spec/`, and the report says which rules have no test yet.
//!
//! An annotation naming no rule fails. A rule with no test is reported, not failed, until the
//! milestone that implements its area (plan §5): the report is the to-do list.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

const SPEC: &str = "docs/rewrite/spec";
const CODE: &[&str] = &["crates", "xtask"];

/// Checks the annotations and prints the coverage; with `list`, also every uncovered rule.
pub fn run(list: bool) -> Result<()> {
    let rules = rules()?;
    let mut cited: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut files = Vec::new();
    for root in CODE {
        rust_files(Path::new(root), &mut files)?;
    }
    for file in &files {
        let text =
            fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
        for (n, line) in text.lines().enumerate() {
            let Some(ids) = line.trim_start().strip_prefix("// spec:") else {
                continue;
            };
            for id in ids.split(',').map(str::trim).filter(|id| !id.is_empty()) {
                cited.entry(id.to_owned()).or_default().push(format!(
                    "{}:{}",
                    file.display(),
                    n + 1
                ));
            }
        }
    }
    let unknown: Vec<String> = cited
        .iter()
        .filter(|(id, _)| !rules.contains(*id))
        .map(|(id, at)| format!("{id} (cited at {})", at.join(", ")))
        .collect();
    let mut by_area: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for rule in &rules {
        let area = rule.split('-').nth(1).unwrap_or("?");
        let entry = by_area.entry(area).or_default();
        entry.0 += 1;
        if cited.contains_key(rule) {
            entry.1 += 1;
        }
    }
    let summary: Vec<String> = by_area
        .iter()
        .map(|(area, (all, tested))| format!("{area} {tested}/{all}"))
        .collect();
    println!("trace: rules with a test: {}", summary.join(", "));
    if list {
        for rule in rules.iter().filter(|r| !cited.contains_key(*r)) {
            println!("  untested: {rule}");
        }
    }
    if unknown.is_empty() {
        Ok(())
    } else {
        bail!(
            "trace: annotations naming no rule:\n  {}",
            unknown.join("\n  ")
        )
    }
}

/// Every rule ID declared as a heading `#### FS-AREA-nn …` in the spec.
fn rules() -> Result<BTreeSet<String>> {
    let mut rules = BTreeSet::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(SPEC)
        .with_context(|| format!("reading {SPEC}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for file in entries
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
    {
        for line in fs::read_to_string(file)?.lines() {
            let Some(rest) = line.strip_prefix("#### ") else {
                continue;
            };
            let id = rest.split_whitespace().next().unwrap_or("");
            if id.starts_with("FS-") && !rules.insert(id.to_owned()) {
                bail!(
                    "trace: {id} is declared twice (again in {})",
                    file.display()
                );
            }
        }
    }
    Ok(rules)
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                rust_files(&path, out)?;
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    Ok(())
}
