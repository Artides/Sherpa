//! The map of a project's records (01-records.md FS-REC-01, FS-REC-02, FS-REC-07): the class of
//! each path under `.sherpa/`, the `.gitignore` that lists exactly the machine paths, the
//! records' layout check, and `records.normalize` (14-protocol.md FS-PROTO-40), which rewrites
//! layout only.

use std::path::Path;

use sherpa_base::{Diagnostic, RuleId, Severity};

/// The engine's folder.
pub const DIR: &str = ".sherpa";
/// `record/unknown`: a file under `.sherpa/` that matches no path of the map (a warning).
pub const UNKNOWN: RuleId = RuleId::new("record/unknown");
/// `record/not-canonical`: a committed record whose bytes are not its data's canonical form.
pub const NOT_CANONICAL: RuleId = RuleId::new("record/not-canonical");
/// `record/invalid`: a committed record that does not read, left as it is by normalize.
pub const INVALID: RuleId = RuleId::new("record/invalid");

/// The class of a path of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// The engine writes it and git keeps it.
    Committed,
    /// The engine writes it and git ignores it.
    Machine,
    /// People write it and the engine reads it.
    Human,
}

/// The machine paths of the map, relative to `.sherpa/`, as `.sherpa/.gitignore` lists them
/// (FS-REC-02): a folder ends with `/`.
pub const MACHINE: &[&str] = &[
    "lock",
    "apply/",
    "cache/calls/",
    "cache/checks/",
    "cache/units/",
    "cache/slices/",
    "cache/build/",
    "cache/staging/",
    "cache/eval/",
    "runs/",
    "run/",
];

/// The suffix of a write in progress (FS-REC-15), a machine path anywhere.
pub const TEMPORARY: &str = ".sherpa-tmp";

const HUMAN: &[&str] = &["config.yaml", "rules/", "profiles/", "packs/"];

const COMMITTED: &[&str] = &[
    ".gitignore",
    "settings.yaml",
    "briefs/",
    "sources/",
    "decisions/",
    "conventions.yaml",
    "ir/",
    "tests/",
    "mutants/",
    "views/",
    "questions/",
    "findings/",
    "verdicts/",
    "policy/",
    "calibration/",
    "approvals/",
    "approvers/",
    "changes/",
    "followups/",
    "units/",
    "reports/",
    "evals/",
    "release/",
    "locks/",
];

fn matches(rel: &str, pattern: &str) -> bool {
    pattern
        .strip_suffix('/')
        .map_or(rel == pattern, |dir| rel.starts_with(&format!("{dir}/")))
}

/// The class of `rel`, a path relative to `.sherpa/` with `/` separators; `None` when the map has
/// no such path (FS-REC-01).
#[must_use]
pub fn class_of(rel: &str) -> Option<Class> {
    if rel.ends_with(TEMPORARY) || MACHINE.iter().any(|p| matches(rel, p)) {
        return Some(Class::Machine);
    }
    if HUMAN.iter().any(|p| matches(rel, p)) {
        return Some(Class::Human);
    }
    COMMITTED
        .iter()
        .any(|p| matches(rel, p))
        .then_some(Class::Committed)
}

/// The text of `.sherpa/.gitignore`: exactly the machine paths of the map (FS-REC-02).
#[must_use]
pub fn gitignore_text() -> String {
    let mut text = String::new();
    for p in MACHINE {
        text.push('/');
        text.push_str(p);
        text.push('\n');
    }
    text.push('*');
    text.push_str(TEMPORARY);
    text.push('\n');
    text
}

/// Writes `.sherpa/.gitignore` when it differs from [`gitignore_text`]; whether it wrote.
///
/// # Errors
///
/// When the file cannot be written.
// spec: FS-REC-02
pub fn write_gitignore(root: &Path) -> Result<bool, sherpa_store::StoreError> {
    let path = root.join(DIR).join(".gitignore");
    let text = gitignore_text();
    if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
        return Ok(false);
    }
    sherpa_store::write_atomic(&path, text.as_bytes())?;
    Ok(true)
}

/// Every file under `.sherpa/`, relative to it, sorted; machine folders are not entered.
fn files(root: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.filter_map(Result::ok) {
            let path = e.path();
            let Ok(rel) = path.strip_prefix(base) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            if is_dir {
                if class_of(&format!("{rel}/x")) == Some(Class::Machine)
                    || matches!(rel.as_str(), "cache" | "run" | "apply")
                {
                    continue;
                }
                walk(base, &path, out);
            } else {
                out.push(rel);
            }
        }
    }
    let base = root.join(DIR);
    let mut out = Vec::new();
    walk(&base, &base, &mut out);
    out.sort();
    out
}

/// Whether a committed path is a YAML record whose layout this module checks: the IR files are
/// checked by the IR's own check (`ir/hand-edited`, 06-ir-writing.md) and never normalized.
fn layout_checked(rel: &str) -> bool {
    std::path::Path::new(rel)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yaml"))
        && !rel.starts_with("ir/")
        && class_of(rel) == Some(Class::Committed)
}

/// The canonical text of a YAML record's text, or why it does not read.
fn canonical(text: &str, path: &str) -> Result<String, Box<Diagnostic>> {
    let source = sherpa_text::read(text, path);
    if let Some(d) = source
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
    {
        return Err(Box::new(d.clone()));
    }
    let value = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
    sherpa_text::to_yaml(&value).map_err(|e| {
        Box::new(
            Diagnostic::error(INVALID)
                .at(path, None)
                .with("reason", e.to_string()),
        )
    })
}

/// The records' checks of `check` (FS-REC-01, FS-REC-07): `record/unknown` (a warning) for each
/// file under `.sherpa/` outside the map, and `record/not-canonical` for each committed YAML
/// record whose bytes are not the canonical form of its own data. Writes nothing.
// spec: FS-REC-01, FS-REC-07
#[must_use]
pub fn check(root: &Path) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for rel in files(root) {
        let path = format!("{DIR}/{rel}");
        if class_of(&rel).is_none() {
            out.push(Diagnostic::warning(UNKNOWN).at(&path, None));
            continue;
        }
        if !layout_checked(&rel) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
            continue;
        };
        match canonical(&text, &path) {
            Ok(c) if c != text => out.push(Diagnostic::error(NOT_CANONICAL).at(&path, None)),
            Ok(_) => {}
            Err(d) => out.push(*d),
        }
    }
    out
}

/// What `records.normalize` did.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Normalized {
    /// The records rewritten in canonical form, by path.
    pub rewritten: Vec<String>,
    /// The records whose data does not read, left as they are.
    pub invalid: Vec<Diagnostic>,
}

/// Rewrites in canonical form each committed YAML record (of `only`, when given) whose data reads
/// and whose bytes are not canonical (FS-PROTO-40); never an IR file, a human file or a record
/// that does not read. The data of each record read back equals the data before.
///
/// # Errors
///
/// When a file cannot be written.
// spec: FS-PROTO-40
pub fn normalize(
    root: &Path,
    only: Option<&[String]>,
) -> Result<Normalized, sherpa_store::StoreError> {
    let mut out = Normalized::default();
    for rel in files(root) {
        let path = format!("{DIR}/{rel}");
        if only.is_some_and(|o| !o.iter().any(|p| p == &path)) || !layout_checked(&rel) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
            continue;
        };
        match canonical(&text, &path) {
            Ok(c) if c != text => {
                sherpa_store::write_atomic(&root.join(&path), c.as_bytes())?;
                out.rewritten.push(path);
            }
            Ok(_) => {}
            Err(d) => out.invalid.push(*d),
        }
    }
    Ok(out)
}
