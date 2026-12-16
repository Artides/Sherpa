//! Runs a case on one engine in its own sandbox and gathers what it did, as data.

use crate::case::{Case, setup_source};
use crate::engine::{Engine, sha};
use anyhow::Result;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Folders never copied from a setup and never observed: machine caches and build output (N9 does not apply: they are not
/// the engine's behaviour, they are per machine).
const SKIPPED: &[&str] = &[
    ".sherpa/cache",
    ".build",
    ".gradle",
    ".kotlin",
    ".swiftpm",
    "DerivedData",
    "node_modules",
];

/// One run's sandbox: the project, SHERPA_HOME, TMPDIR and the logs, under one temporary folder.
pub struct Sandbox {
    _dir: tempfile::TempDir,
    pub root: PathBuf,
    pub home: PathBuf,
    pub tmp: PathBuf,
    pub logs: PathBuf,
}

impl Sandbox {
    pub fn new(repo: &Path, setup: &str) -> Result<Sandbox> {
        let dir = tempfile::Builder::new().prefix("sherpa-diff-").tempdir()?;
        // The real path: macOS's /var is a link to /private/var, and the engines print the resolved one.
        let base = dir.path().canonicalize()?;
        let sandbox = Sandbox {
            root: base.join("project"),
            home: base.join("home"),
            tmp: base.join("tmp"),
            logs: base.join("logs"),
            _dir: dir,
        };
        for d in [&sandbox.home, &sandbox.tmp, &sandbox.logs] {
            std::fs::create_dir_all(d)?;
        }
        match setup_source(repo, setup)? {
            Some(source) => copy_tree(&source, &sandbox.root)?,
            None => std::fs::create_dir_all(&sandbox.root)?,
        }
        Ok(sandbox)
    }
}

fn skipped(rel: &str) -> bool {
    SKIPPED.iter().any(|s| {
        rel == *s
            || rel.starts_with(&format!("{s}/"))
            || rel.contains(&format!("/{s}/"))
            || rel.ends_with(&format!("/{s}"))
    }) || rel
        .split('/')
        .any(|p| p == "build" && rel.contains("generated/android"))
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in walkdir::WalkDir::new(from).sort_by_file_name() {
        let entry = entry?;
        let rel = entry.path().strip_prefix(from)?;
        let rel_text = rel.to_string_lossy();
        if !rel_text.is_empty() && skipped(&rel_text) {
            continue;
        }
        // Per machine, ignored by git: a run's log is not part of a project's state.
        if rel_text.starts_with(".sherpa/runs") || rel_text.ends_with(".sherpa/.lock") {
            continue;
        }
        let target = to.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Expands `{repo}`, `{root}`, `{home}`, `{tmp}` and `{logs}` in a case's text.
fn expand(text: &str, repo: &Path, sb: &Sandbox) -> String {
    text.replace("{repo}", &repo.display().to_string())
        .replace("{root}", &sb.root.display().to_string())
        .replace("{home}", &sb.home.display().to_string())
        .replace("{tmp}", &sb.tmp.display().to_string())
        .replace("{logs}", &sb.logs.display().to_string())
}

/// What one engine did on a case: each step's exit and output, the files of the project and of SHERPA_HOME, and the call and
/// exec logs. Not yet normalised.
pub fn observe(repo: &Path, engine: &dyn Engine, case: &Case) -> Result<(Value, Sandbox)> {
    let sb = Sandbox::new(repo, &case.setup)?;
    let (program, prefix) = engine.command();
    let mut steps = Vec::new();
    for step in &case.steps {
        let mut command = Command::new(&program);
        command
            .args(&prefix)
            .args(step.cli.iter().map(|w| expand(w, repo, &sb)));
        if step.root {
            command.arg("--root").arg(&sb.root);
        }
        // A clean environment: only what a run needs, and what the case gives. No SHERPA_* of the person running the harness.
        command.env_clear();
        for key in ["PATH", "HOME", "USER", "LANG", "SHELL"] {
            if let Ok(v) = std::env::var(key) {
                command.env(key, v);
            }
        }
        command
            .env("SHERPA_HOME", &sb.home)
            .env("TMPDIR", &sb.tmp)
            .env("SHERPA_CALL_LOG", sb.logs.join("calls.jsonl"))
            .env("SHERPA_EXEC_LOG", sb.logs.join("execs.jsonl"))
            .env("NO_COLOR", "1");
        for (k, v) in case.env.iter().chain(step.env.iter()) {
            command.env(k, expand(v, repo, &sb));
        }
        command
            .current_dir(&sb.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn()?;
        if let Some(input) = &step.stdin {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(expand(input, repo, &sb).as_bytes())?;
        } else {
            drop(child.stdin.take());
        }
        let out = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        steps.push(json!({
            "cli": step.cli,
            "exit": out.status.code(),
            "stdout": as_data(&stdout, "json"),
            "stderr": Value::String(String::from_utf8_lossy(&out.stderr).to_string()),
        }));
    }
    let observed = json!({
        "steps": steps,
        "files": tree(&sb.root)?,
        "home": tree(&sb.home)?,
        "calls": lines(&sb.logs.join("calls.jsonl")),
        "execs": lines(&sb.logs.join("execs.jsonl")),
    });
    Ok((observed, sb))
}

/// Output as data when it parses (JSON output of `--json`, JSON lines of the probe), otherwise as text.
fn as_data(text: &str, kind: &str) -> Value {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Value::String(String::new());
    }
    if kind == "json" {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            return json!({ "json": v });
        }
        let parsed: Vec<Option<Value>> = trimmed
            .lines()
            .map(|l| serde_json::from_str(l).ok())
            .collect();
        if parsed.iter().all(Option::is_some) && parsed.len() > 1 {
            return json!({ "jsonl": parsed.into_iter().flatten().collect::<Vec<_>>() });
        }
    }
    Value::String(text.to_string())
}

fn lines(path: &Path) -> Value {
    match std::fs::read_to_string(path) {
        Ok(text) => Value::Array(
            text.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).unwrap_or(Value::String(l.to_string())))
                .collect(),
        ),
        Err(_) => Value::Array(vec![]),
    }
}

/// The files under a folder, by path, sorted (N9): YAML and JSON as data, JSON lines as a list, other text as text, other
/// bytes by hash. A file's mode is observed when it is executable.
fn tree(dir: &Path) -> Result<Value> {
    let mut out = BTreeMap::new();
    if !dir.exists() {
        return Ok(Value::Object(Map::new()));
    }
    for entry in walkdir::WalkDir::new(dir).sort_by_file_name() {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(dir)?
            .to_string_lossy()
            .replace('\\', "/");
        if skipped(&rel) {
            continue;
        }
        let bytes = std::fs::read(entry.path())?;
        let mut value = content(&rel, &bytes);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if entry.metadata()?.permissions().mode() & 0o111 != 0 {
                value = json!({ "executable": value });
            }
        }
        out.insert(rel, value);
    }
    Ok(Value::Object(out.into_iter().collect()))
}

pub fn content(path: &str, bytes: &[u8]) -> Value {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return json!({ "bytes": sha(bytes) });
    };
    let lower = path.to_ascii_lowercase();
    if (lower.ends_with(".yaml") || lower.ends_with(".yml"))
        && let Ok(v) = serde_saphyr::from_str::<Value>(text)
    {
        return json!({ "yaml": v });
    }
    if lower.ends_with(".json")
        && let Ok(v) = serde_json::from_str::<Value>(text)
    {
        return json!({ "json": v });
    }
    if lower.ends_with(".jsonl") {
        return json!({ "jsonl": lines_of(text) });
    }
    Value::String(text.to_string())
}

fn lines_of(text: &str) -> Vec<Value> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or(Value::String(l.to_string())))
        .collect()
}
