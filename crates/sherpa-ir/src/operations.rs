//! The operation log (src/core/ir/operations.ts): for each IR file, every operation that wrote it, in order. A draft is valid
//! only as the end of a chain of recorded operations that a program can apply again, with no model, to get the same bytes.
//!
//! A `set` operation is applied by the engine's own editor (`sherpa_yaml::edit`, OD-30), so a chain recorded by this engine
//! replays here, and a chain the TypeScript engine recorded does not: its `to` hashes are eemeli's bytes.

use crate::js::sha256;
use serde_json::{Map, Value, json};
use sherpa_store::store::{append_text, json_lines, list_files, write_text};
use std::path::{Path, PathBuf};

type Line = Value;

fn dir_of(root: &Path) -> PathBuf {
    root.join(".sherpa").join("ir").join("operations")
}

/// The log of `.sherpa/ir/notes.domain.yaml` is `.sherpa/ir/operations/notes.domain.jsonl`.
pub fn log_path(root: &Path, file: &str) -> PathBuf {
    let name = Path::new(file)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = name.strip_suffix(".yaml").unwrap_or(&name);
    dir_of(root).join(format!("{base}.jsonl"))
}

pub fn read_log(root: &Path, file: &str) -> Result<Vec<Line>, String> {
    match std::fs::read_to_string(log_path(root, file)) {
        Ok(text) => json_lines(&text),
        Err(_) => Ok(Vec::new()),
    }
}

fn hash(text: &Option<String>) -> Value {
    match text {
        Some(t) => json!(sha256(t.as_bytes())),
        None => Value::Null,
    }
}

fn paths(v: Option<&Value>) -> Vec<Value> {
    v.and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Applies one operation to the bytes of a file. Pure: the replay and the engine apply the same function.
pub fn apply(text: Option<&str>, op: &Value) -> Result<Option<String>, String> {
    match op.get("kind").and_then(Value::as_str) {
        Some("write") => Ok(Some(
            op.get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        )),
        Some("remove") => Ok(None),
        _ => {
            let by = op.get("by").and_then(Value::as_str).unwrap_or_default();
            let Some(text) = text else {
                return Err(format!("a {by} on a file that does not exist"));
            };
            let set: Vec<(Vec<Value>, Value)> = paths(op.get("set"))
                .iter()
                .map(|s| {
                    (
                        paths(s.get("path")),
                        s.get("value").cloned().unwrap_or(Value::Null),
                    )
                })
                .collect();
            let remove: Vec<Vec<Value>> = paths(op.get("remove"))
                .iter()
                .map(|p| paths(Some(p)))
                .collect();
            sherpa_yaml::edit::apply_set(text, &set, &remove).map(Some)
        }
    }
}

/// Who recorded an operation.
#[derive(Default)]
pub struct Who {
    pub role: Option<String>,
    pub model: Option<String>,
    pub run: Option<String>,
    pub conventions: Option<String>,
    /// Milliseconds since the epoch; the engine's clock when absent.
    pub at: Option<i64>,
}

/// Records an operation that took the file from `before` to `after` (its bytes, or None when absent).
pub fn record(
    root: &Path,
    file: &str,
    before: Option<String>,
    after: Option<String>,
    op: &Value,
    who: &Who,
) -> Result<(), String> {
    let mut line = Map::new();
    line.insert("from".into(), hash(&before));
    line.insert("to".into(), hash(&after));
    line.insert("op".into(), op.clone());
    for (key, value) in [
        ("role", &who.role),
        ("model", &who.model),
        ("run", &who.run),
        ("conventions", &who.conventions),
    ] {
        if let Some(v) = value.as_ref().filter(|v| !v.is_empty()) {
            line.insert(key.into(), json!(v));
        }
    }
    let at = who.at.unwrap_or_else(sherpa_store::clock::now_ms);
    line.insert("at".into(), json!(sherpa_store::clock::to_iso(at)));
    // An operation that changes no byte is not a step of the chain (S1-00).
    if !line["from"].is_null() && line["from"] == line["to"] {
        return Ok(());
    }
    let path = log_path(root, file);
    let lines = read_log(root, file)?;
    // A last line that starts from these bytes and was never written is dropped (S1-00).
    if let Some(last) = lines.last()
        && last.get("from") == line.get("from")
        && last.get("to") != line.get("from")
    {
        let kept: String = lines[..lines.len() - 1]
            .iter()
            .map(|l| format!("{}\n", sherpa_js::stringify(l)))
            .collect();
        write_text(&path, kept.as_bytes()).map_err(|e| e.to_string())?;
    }
    append_text(
        &path,
        &format!("{}\n", sherpa_js::stringify(&Value::Object(line))),
    )
    .map_err(|e| e.to_string())
}

/// Applies a program operation to a file on disk and records it. Gives the new bytes; the caller writes them.
pub fn apply_and_record(root: &Path, file: &str, op: &Value, who: &Who) -> Result<String, String> {
    let before = std::fs::read_to_string(root.join(file)).map_err(|e| e.to_string())?;
    let after = apply(Some(&before), op)?.unwrap_or_default();
    record(root, file, Some(before), Some(after.clone()), op, who)?;
    Ok(after)
}

fn is_freeze(l: &Line) -> bool {
    l.pointer("/op/kind").and_then(Value::as_str) == Some("set")
        && l.pointer("/op/by").and_then(Value::as_str) == Some("freeze")
}

/// The chain a replay checks: the operations since the last freeze or, when the file is frozen and none followed, those
/// that led to its freeze, the freeze included (0059 §20).
fn chain_to_check(lines: &[Line]) -> &[Line] {
    let last = lines.iter().rposition(is_freeze);
    let current = &lines[last.map_or(0, |n| n + 1)..];
    if !current.is_empty() || lines.is_empty() {
        return current;
    }
    let before = lines[..lines.len() - 1].iter().rposition(is_freeze);
    &lines[before.map_or(0, |n| n + 1)..]
}

/// The frozen copies of the project, by the hash of their bytes.
fn frozen_by_hash(root: &Path, hash: &str) -> Option<String> {
    let dir = root.join(".sherpa").join("ir").join("frozen");
    let ids = std::fs::read_dir(&dir).ok()?;
    for id in ids.filter_map(Result::ok) {
        for file in list_files(&id.path(), ".yaml") {
            if let Ok(text) = std::fs::read_to_string(&file)
                && sha256(text.as_bytes()) == hash
            {
                return Some(text);
            }
        }
    }
    None
}

/// Why a draft is not the end of its recorded chain, or nothing when it is.
pub fn hand_edited(root: &Path, file: &str, text: &str) -> Result<Option<String>, String> {
    let lines = read_log(root, file)?;
    let Some(last) = lines.last() else {
        return Ok(Some(format!(
            "{file} has no operation log: only engine operations write an IR draft"
        )));
    };
    if last.get("to") != Some(&json!(sha256(text.as_bytes()))) {
        return Ok(Some(format!(
            "{file} is not what its last recorded operation wrote: it was edited outside the engine"
        )));
    }
    Ok(None)
}

fn replayed(file: &str, ok: bool, operations: usize, problem: Option<String>) -> Value {
    let mut out = json!({"file": file, "ok": ok, "operations": operations});
    if let Some(p) = problem {
        out["problem"] = json!(p);
    }
    out
}

fn shown(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        _ => "null".into(),
    }
}

/// Applies the recorded operations of the chain again, from its start, and compares the bytes at each step and at the
/// end with the file. Calls no model and writes nothing.
pub fn replay(root: &Path, file: &str) -> Result<Value, String> {
    let all = read_log(root, file)?;
    let lines = chain_to_check(&all);
    let disk = std::fs::read_to_string(root.join(file)).ok();
    let Some(first) = lines.first() else {
        return Ok(replayed(
            file,
            false,
            0,
            Some("no operation is recorded for this file".into()),
        ));
    };
    let mut text: Option<String> = match first.get("from").and_then(Value::as_str) {
        None => None,
        Some(start) => match frozen_by_hash(root, start) {
            Some(t) => Some(t),
            None => {
                return Ok(replayed(
                    file,
                    false,
                    0,
                    Some(format!(
                        "the chain starts at {start}, which is no frozen copy"
                    )),
                ));
            }
        },
    };
    for (i, line) in lines.iter().enumerate() {
        let at = hash(&text);
        if line.get("from") != Some(&at) {
            let problem = format!(
                "operation {} starts from {}, and the bytes before it are {}",
                i + 1,
                shown(line.get("from")),
                shown(Some(&at))
            );
            return Ok(replayed(file, false, i, Some(problem)));
        }
        text = match apply(text.as_deref(), line.get("op").unwrap_or(&Value::Null)) {
            Ok(t) => t,
            Err(e) => {
                return Ok(replayed(
                    file,
                    false,
                    i,
                    Some(format!("operation {} cannot be applied: {e}", i + 1)),
                ));
            }
        };
        let now = hash(&text);
        if line.get("to") != Some(&now) {
            let problem = format!(
                "operation {} gives {}, and the log says {}",
                i + 1,
                shown(Some(&now)),
                shown(line.get("to"))
            );
            return Ok(replayed(file, false, i + 1, Some(problem)));
        }
    }
    if text != disk {
        return Ok(replayed(
            file,
            false,
            lines.len(),
            Some("the operations give other bytes than the file".into()),
        ));
    }
    Ok(replayed(file, true, lines.len(), None))
}

/// The drafts of the project: every IR file whose status is not frozen.
pub fn drafts(root: &Path) -> Vec<String> {
    list_files(&root.join(".sherpa").join("ir"), ".yaml")
        .into_iter()
        .filter(|p| {
            let Ok(text) = std::fs::read_to_string(p) else {
                return true;
            };
            !status_is_frozen(&text)
        })
        .filter_map(|p| {
            p.file_name()
                .map(|n| format!(".sherpa/ir/{}", n.to_string_lossy()))
        })
        .collect()
}

/// `parseDocument(text).get("status") === "frozen"`: the document's top map, read even when the text has errors.
fn status_is_frozen(text: &str) -> bool {
    use sherpa_yaml::compose::Kind;
    use sherpa_yaml::scalars::Value as Scalar;
    let Ok(doc) = sherpa_yaml::document::SourceDocument::parse(text) else {
        return false;
    };
    let Some(node) = &doc.doc.contents else {
        return false;
    };
    let Kind::Map(pairs) = &node.kind else {
        return false;
    };
    let key: Vec<u16> = "status".encode_utf16().collect();
    let frozen: Vec<u16> = "frozen".encode_utf16().collect();
    pairs.iter().any(|p| {
        matches!(&p.key.kind, Kind::Scalar(Scalar::Str(k)) if *k == key)
            && matches!(p.value.as_ref().map(|v| &v.kind), Some(Kind::Scalar(Scalar::Str(v))) if *v == frozen)
    })
}
