//! `cargo xtask parity`: the parity ledger (plan, "Test porting and the parity metric").
//!
//! - `diff/parity-tests.json` is the inventory: every TypeScript test as `<file> > <describe> > <title>`, from
//!   `npx vitest list --json` (`--inventory` writes it again; it needs Node, the check does not).
//! - `diff/parity.toml` is the ledger: one entry per test, `rust = "<file>::<fn>"`, `diff = "<case id>"`,
//!   `waived = {reason, kind}`, or `pending = true` (with `partial = "<file>::<fn>"` when a Rust test holds part of it).
//! - A Rust test names what it moves with `// ts: "<file> > <describe> > <title>"` above it (`<…>` in a title stands for
//!   the names a TypeScript loop gives its tests), or `// ts-partial: "…"` when it holds only part of it.
//!
//! The check fails on an annotation that names no test, on a ledger entry for a test the inventory does not have, on a
//! `rust` entry whose test is not there or is ignored; with `--strict` (the R8 gate), also on a test still pending.

use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::process::{Command, ExitCode};

const INVENTORY: &str = "diff/parity-tests.json";
const LEDGER: &str = "diff/parity.toml";
const KINDS: [&str; 4] = ["node-only", "dead-code", "superseded-by", "merged-into"];

#[derive(Clone, Default, PartialEq)]
struct Entry {
    rust: Option<String>,
    diff: Option<String>,
    waived: Option<(String, String)>,
    partial: Option<String>,
}

/// A `// ts:` annotation and the test function under it.
struct Annotation {
    pattern: String,
    partial: bool,
    test: String,
}

pub fn run(repo: &Path, args: &[String]) -> Result<ExitCode> {
    let flag = |f: &str| args.iter().any(|a| a == f);
    if flag("--inventory") {
        write_inventory(repo)?;
    }
    let inventory: Vec<String> =
        serde_json::from_str(&std::fs::read_to_string(repo.join(INVENTORY)).with_context(
            || format!("{INVENTORY} is missing: run cargo xtask parity --inventory"),
        )?)?;
    let (annotations, tests) = scan(repo)?;
    let mut problems = Vec::new();

    // Each annotation names tests of the inventory: an exact title first, else a title with `<…>` stood for.
    let mut found: HashMap<String, (String, bool)> = HashMap::new();
    let placeholder = regex::Regex::new(r"<[^<>]+>")?;
    for exact in [true, false] {
        for a in &annotations {
            if placeholder.is_match(&a.pattern) == exact {
                continue;
            }
            let matches: Vec<&String> = if exact {
                inventory.iter().filter(|t| **t == a.pattern).collect()
            } else {
                // `<name>`: what a loop puts there.
                let pieces: Vec<String> =
                    placeholder.split(&a.pattern).map(regex::escape).collect();
                let re = regex::Regex::new(&format!("^{}$", pieces.join(".+")))?;
                inventory
                    .iter()
                    .filter(|t| re.is_match(t) && !found.contains_key(*t))
                    .collect()
            };
            if matches.is_empty() {
                problems.push(format!(
                    "{} names no TypeScript test: {}",
                    a.test, a.pattern
                ));
            }
            for t in matches {
                match found.get(t) {
                    // A test two Rust tests hold whole is held; one that only one holds in part stays partial.
                    Some((_, false)) => {}
                    _ => {
                        found.insert(t.clone(), (a.test.clone(), a.partial));
                    }
                }
            }
        }
    }

    let before = read_ledger(repo)?;
    for name in before.keys() {
        if !inventory.contains(name) {
            problems.push(format!(
                "the ledger has an entry for a test the inventory does not have: {name}"
            ));
        }
    }
    let mut ledger: BTreeMap<String, Entry> = BTreeMap::new();
    for t in &inventory {
        let mut e = before.get(t).cloned().unwrap_or_default();
        e.rust = None;
        e.partial = None;
        match found.get(t) {
            Some((test, false)) => e.rust = Some(test.clone()),
            Some((test, true)) => e.partial = Some(test.clone()),
            None => {}
        }
        if let Some((_, kind)) = &e.waived
            && !KINDS
                .iter()
                .any(|k| kind == k || kind.starts_with(&format!("{k} ")))
        {
            problems.push(format!(
                "{t}: a waiver of kind {kind}, which is none of {}",
                KINDS.join(", ")
            ));
        }
        if let Some(r) = &e.rust {
            match tests.get(r) {
                None => problems.push(format!("{t}: the Rust test {r} is not there")),
                Some(true) => problems.push(format!("{t}: the Rust test {r} is ignored")),
                Some(false) => {}
            }
        }
        ledger.insert(t.clone(), e);
    }

    let count = |f: &dyn Fn(&Entry) -> bool| ledger.values().filter(|e| f(e)).count();
    let rust = count(&|e| e.rust.is_some());
    let diff = count(&|e| e.rust.is_none() && e.diff.is_some());
    let waived = count(&|e| e.rust.is_none() && e.diff.is_none() && e.waived.is_some());
    let partial = count(&|e| {
        e.rust.is_none() && e.diff.is_none() && e.waived.is_none() && e.partial.is_some()
    });
    let pending = ledger.len() - rust - diff - waived;
    let share = |n: usize| 100.0 * n as f64 / ledger.len().max(1) as f64;
    println!(
        "parity: {} TypeScript tests; {rust} rust, {diff} diff, {waived} waived ({:.1} % accounted for, {:.1} % rust or diff); {pending} pending, {partial} of them held in part",
        ledger.len(),
        share(rust + diff + waived),
        share(rust + diff)
    );
    let mut by_file: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (t, e) in &ledger {
        let file = t.split(" > ").next().unwrap_or_default().to_string();
        let at = by_file.entry(file).or_default();
        at.1 += 1;
        if e.rust.is_some() || e.diff.is_some() || e.waived.is_some() {
            at.0 += 1;
        }
    }
    if flag("--files") {
        for (file, (done, all)) in &by_file {
            println!("  {file}: {done}/{all}");
        }
    }

    if flag("--write") || flag("--inventory") {
        std::fs::write(repo.join(LEDGER), render(&ledger))?;
        println!("written {LEDGER}");
    } else if render(&ledger) != std::fs::read_to_string(repo.join(LEDGER)).unwrap_or_default() {
        problems.push(format!(
            "{LEDGER} is not what the annotations give: run cargo xtask parity --write"
        ));
    }
    if flag("--strict") && pending > 0 {
        problems.push(format!("{pending} tests are still pending"));
    }
    for p in &problems {
        eprintln!("parity: {p}");
    }
    Ok(if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `npx vitest list --json`, as `<file> > <name>`.
fn write_inventory(repo: &Path) -> Result<()> {
    let out = Command::new("npx")
        .args(["vitest", "list", "--json", "--maxWorkers=4"])
        .current_dir(repo)
        .output()
        .context("npx vitest list")?;
    if !out.status.success() {
        bail!(
            "npx vitest list failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let listed: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout)?;
    let mut names: Vec<String> = listed
        .iter()
        .map(|t| {
            let file = t["file"].as_str().unwrap_or_default();
            let base = file.rsplit('/').next().unwrap_or(file);
            format!("{base} > {}", t["name"].as_str().unwrap_or_default())
        })
        .collect();
    names.sort();
    names.dedup();
    std::fs::write(
        repo.join(INVENTORY),
        serde_json::to_string_pretty(&names)? + "\n",
    )?;
    println!("written {INVENTORY}: {} tests", names.len());
    Ok(())
}

/// The annotations of every Rust test file, and every test function there (`true` when it is ignored).
fn scan(repo: &Path) -> Result<(Vec<Annotation>, HashMap<String, bool>)> {
    let mut annotations = Vec::new();
    let mut tests = HashMap::new();
    let crates = repo.join("crates");
    let mut files = Vec::new();
    for c in std::fs::read_dir(&crates)? {
        let c = c?.path();
        if c.file_name().is_some_and(|n| n == "vendor") {
            continue;
        }
        let dir = c.join("tests");
        if let Ok(read) = std::fs::read_dir(&dir) {
            for f in read {
                let f = f?.path();
                if f.extension().is_some_and(|x| x == "rs") {
                    files.push(f);
                }
            }
        }
    }
    files.sort();
    let quoted = regex::Regex::new(r#"^\s*// ts(-partial)?: "(.*)""#)?;
    let func = regex::Regex::new(r"^\s*(?:pub\s+)?fn\s+([A-Za-z0-9_]+)\s*\(")?;
    for f in files {
        let rel = f.strip_prefix(repo)?.to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&f)?;
        let mut waiting: Vec<(String, bool)> = Vec::new();
        let (mut is_test, mut ignored) = (false, false);
        for line in text.lines() {
            let t = line.trim();
            if let Some(c) = quoted.captures(line) {
                waiting.push((c[2].replace("\\\"", "\""), c.get(1).is_some()));
            } else if t == "#[test]" {
                is_test = true;
            } else if t.starts_with("#[ignore") {
                ignored = true;
            } else if let Some(c) = func.captures(line) {
                let id = format!("{rel}::{}", &c[1]);
                if is_test {
                    tests.insert(id.clone(), ignored);
                }
                for (pattern, partial) in waiting.drain(..) {
                    annotations.push(Annotation {
                        pattern,
                        partial,
                        test: id.clone(),
                    });
                }
                is_test = false;
                ignored = false;
            }
        }
    }
    Ok((annotations, tests))
}

fn read_ledger(repo: &Path) -> Result<HashMap<String, Entry>> {
    let Ok(text) = std::fs::read_to_string(repo.join(LEDGER)) else {
        return Ok(HashMap::new());
    };
    let doc: toml::Value = toml::from_str(&text).context(LEDGER)?;
    let mut out = HashMap::new();
    for t in doc
        .get("test")
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let s = |k: &str| t.get(k).and_then(toml::Value::as_str).map(str::to_string);
        let Some(ts) = s("ts") else { continue };
        let waived = t.get("waived").map(|w| {
            let g = |k: &str| {
                w.get(k)
                    .and_then(toml::Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            (g("reason"), g("kind"))
        });
        out.insert(
            ts,
            Entry {
                rust: s("rust"),
                diff: s("diff"),
                waived,
                partial: s("partial"),
            },
        );
    }
    Ok(out)
}

fn render(ledger: &BTreeMap<String, Entry>) -> String {
    let q = |s: &str| toml::Value::String(s.to_string()).to_string();
    let mut out = String::from(
        "# The parity ledger (plan, \"Test porting and the parity metric\"): one entry per TypeScript test.\n\
         # cargo xtask parity --write fills rust and partial from the // ts: annotations; write diff and waived by hand.\n",
    );
    for (ts, e) in ledger {
        out.push_str("\n[[test]]\n");
        out.push_str(&format!("ts = {}\n", q(ts)));
        if let Some(r) = &e.rust {
            out.push_str(&format!("rust = {}\n", q(r)));
        }
        if let Some(d) = &e.diff {
            out.push_str(&format!("diff = {}\n", q(d)));
        }
        if let Some((reason, kind)) = &e.waived {
            out.push_str(&format!(
                "waived = {{ reason = {}, kind = {} }}\n",
                q(reason),
                q(kind)
            ));
        }
        if e.rust.is_none() && e.diff.is_none() && e.waived.is_none() {
            out.push_str("pending = true\n");
            if let Some(p) = &e.partial {
                out.push_str(&format!("partial = {}\n", q(p)));
            }
        }
    }
    out
}
