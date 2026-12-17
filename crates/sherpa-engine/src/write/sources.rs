//! Citation snapshots (FS-WRITE-20): the cited excerpt with its URL, version and retrieval date is
//! kept in `.sherpa/sources/<hash12>.txt`, named by the hash of its bytes, and never changed.

use std::path::Path;

use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, RuleId};

use crate::interview::InterviewError;

/// The folder of citation snapshots.
pub const SOURCES_DIR: &str = ".sherpa/sources";

/// A citation whose snapshot is missing or differs from its name (FS-WRITE-20).
pub const SNAPSHOT: RuleId = RuleId::new("write/snapshot");

/// The bytes of a citation's snapshot.
fn bytes_of(citation: &Value) -> String {
    let s = |k: &str| citation.get(k).and_then(Value::as_str).unwrap_or_default();
    format!(
        "{}\n{}\n{}\n\n{}\n",
        s("url"),
        s("version"),
        s("retrieved"),
        s("excerpt")
    )
}

fn citations_mut(data: &mut Value) -> Vec<&mut Value> {
    data.get_mut("citations")
        .and_then(Value::as_array_mut)
        .map_or_else(Vec::new, |a| a.iter_mut().collect())
}

/// Writes the snapshot of every citation of `data` that has none, and names it in the citation.
///
/// # Errors
///
/// [`InterviewError::Io`] when a snapshot cannot be written.
pub fn snapshot(root: &Path, data: &mut Value) -> Result<(), InterviewError> {
    for c in citations_mut(data) {
        let text = bytes_of(c);
        let hash = Hash::of_bytes(text.as_bytes());
        let path = format!("{SOURCES_DIR}/{}.txt", hash.short(12));
        let file = root.join(&path);
        if !file.exists() {
            sherpa_store::write_atomic(&file, text.as_bytes())?;
        }
        if let Some(o) = c.as_object_mut() {
            o.insert("snapshot".into(), Value::String(path));
        }
    }
    Ok(())
}

/// The citations of `data` whose snapshot is missing or differs from its name (`write/snapshot`).
#[must_use]
pub fn check(root: &Path, data: &Value) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(list) = data.get("citations").and_then(Value::as_array) else {
        return out;
    };
    for (i, c) in list.iter().enumerate() {
        let Some(path) = c.get("snapshot").and_then(Value::as_str) else {
            continue;
        };
        let ok = std::fs::read(root.join(path)).is_ok_and(|b| {
            Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|stem| Hash::of_bytes(&b).short(12) == stem)
        });
        if !ok {
            out.push(
                Diagnostic::error(SNAPSHOT)
                    .pointer(format!("/citations/{i}/snapshot"))
                    .with("snapshot", path.to_owned()),
            );
        }
    }
    out
}
