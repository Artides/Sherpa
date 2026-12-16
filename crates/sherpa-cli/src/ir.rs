//! `sherpa ir check`, `ir refs` and `ir replay`: reads of the IR (FS-IR-68, FS-IR-75, FS-IR-83).

use std::path::PathBuf;

use anyhow::Context as _;
use sherpa_base::Diagnostic;
use sherpa_ir::check::{CACHE_DIR, Context, check_cached};
use sherpa_ir::project::Snapshot;
use sherpa_ir::{integrity, refs};

use crate::Exit;

/// The options every IR read takes, and its operands.
struct Options {
    root: PathBuf,
    json: bool,
    operands: Vec<String>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut root = None;
    let mut json = false;
    let mut operands = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--root" => root = Some(PathBuf::from(it.next().ok_or("--root needs a folder")?)),
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            operand => operands.push(operand.to_owned()),
        }
    }
    let root = match root {
        Some(r) => r,
        None => std::env::current_dir().map_err(|e| e.to_string())?,
    };
    Ok(Options {
        root,
        json,
        operands,
    })
}

/// Runs `sherpa ir <command> …`.
pub fn run(args: &[String]) -> anyhow::Result<Exit> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(Exit::Usage(String::new()));
    };
    let options = match options(rest) {
        Ok(o) => o,
        Err(why) => return Ok(Exit::Usage(why)),
    };
    match (command.as_str(), options.operands.as_slice()) {
        ("check", []) => check(&options),
        ("replay", []) => replay(&options),
        ("refs", [ir, element]) => refs_of(&options, ir, element),
        _ => Ok(Exit::Usage(format!("ir {command}: wrong operands"))),
    }
}

fn snapshot(options: &Options) -> anyhow::Result<Snapshot> {
    Snapshot::read(&options.root)
        .with_context(|| format!("could not read {}", options.root.display()))
}

/// One line per diagnostic: `path:line:column: severity rule key=value…`.
fn line(d: &Diagnostic) -> String {
    let mut at = d.file.clone().unwrap_or_default();
    if let Some(span) = d.span {
        at = format!("{at}:{}:{}", span.start.line, span.start.column);
    } else if let Some(pointer) = &d.pointer {
        at = format!("{at}#{pointer}");
    }
    let params: Vec<String> = d.params.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let severity = format!("{:?}", d.severity).to_lowercase();
    format!("{at}: {severity} {} {}", d.rule, params.join(" "))
        .trim_end()
        .to_owned()
}

fn report(options: &Options, found: &[Diagnostic]) -> anyhow::Result<Exit> {
    if options.json {
        println!("{}", serde_json::to_string_pretty(found)?);
    } else {
        for d in found {
            println!("{}", line(d));
        }
    }
    let failed = found
        .iter()
        .any(|d| d.severity == sherpa_base::Severity::Error);
    Ok(if failed { Exit::Failed } else { Exit::Ok })
}

/// The deterministic check and the integrity of versions and logs. Writes only the check cache.
fn check(options: &Options) -> anyhow::Result<Exit> {
    let snapshot = snapshot(options)?;
    let context = Context {
        root: Some(options.root.clone()),
        brief: None,
        decisions: None,
        rules: None,
        targets: None,
        context_tokens: None,
    };
    let mut found = check_cached(&snapshot, &context, &options.root.join(CACHE_DIR)).diagnostics;
    found.extend(integrity::check(&snapshot));
    found.sort_by(|a, b| (&a.file, &a.pointer, &a.rule).cmp(&(&b.file, &b.pointer, &b.rule)));
    found.dedup();
    report(options, &found)
}

/// Replays every operation log and compares it with its file.
fn replay(options: &Options) -> anyhow::Result<Exit> {
    report(options, &integrity::replay(&snapshot(options)?))
}

/// Every place that names an element.
fn refs_of(options: &Options, ir: &str, element: &str) -> anyhow::Result<Exit> {
    let snapshot = snapshot(options)?;
    let Some(mut found) = refs::refs(&snapshot, ir, element) else {
        eprintln!("sherpa: no element {element} in {ir}");
        return Ok(Exit::Failed);
    };
    found.sort_by(|a, b| {
        (&a.path, a.span.map(|s| s.start.byte), &a.pointer).cmp(&(
            &b.path,
            b.span.map(|s| s.start.byte),
            &b.pointer,
        ))
    });
    if options.json {
        println!("{}", serde_json::to_string_pretty(&found)?);
    } else {
        for r in &found {
            let at = r.span.map_or_else(
                || format!("{}#{}", r.path, r.pointer),
                |s| format!("{}:{}:{}", r.path, s.start.line, s.start.column),
            );
            let frozen = if r.frozen { " frozen" } else { "" };
            let kind = format!("{:?}", r.kind).to_lowercase();
            println!("{at}: {kind} {}{frozen}", r.spelling);
        }
    }
    Ok(Exit::Ok)
}
