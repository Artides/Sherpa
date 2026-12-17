//! The rows of new string keys (FS-WRITE-19): a strings catalogue is a committed record the engine
//! writes. For every key a feature declares that has no row, the step adds one with the texts the
//! writer returned; an existing row keeps its bytes.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::interview::InterviewError;

/// The texts a writer returned for a file's keys: per key, per language, the text.
pub type Texts = BTreeMap<String, BTreeMap<String, String>>;

/// One field, quoted only when it must be (RFC 4180).
fn field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// The records of a catalogue as their raw text, without the line end; a quoted field may hold a
/// line end.
fn records(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                current.push(c);
            }
            '\n' if !quoted => {
                let line = current.trim_end_matches('\r').to_owned();
                if !line.is_empty() {
                    out.push(line);
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// The first field of a raw record, unquoted.
fn key_of(record: &str) -> String {
    sherpa_ir::catalogue::rows(record)
        .into_iter()
        .next()
        .and_then(|r| r.into_iter().next())
        .unwrap_or_default()
}

/// Whether an asset path is a string catalogue the engine writes (FS-WRITE-19).
#[must_use]
pub fn is_catalogue(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
}

/// The catalogue a feature's data declares: its path, its source language and its keys.
#[must_use]
pub fn catalogue_of(data: &Value) -> Option<(String, String, Vec<String>)> {
    let strings = data.get("strings")?;
    let catalog = strings.get("catalog")?.as_str()?;
    let language = strings.get("language")?.as_str()?.to_owned();
    let keys = strings
        .get("keys")?
        .as_array()?
        .iter()
        .filter_map(|k| k.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    let path = data
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| a.get("id").and_then(Value::as_str) == Some(catalog))?
        .get("path")?
        .as_str()?
        .to_owned();
    Some((path, language, keys))
}

/// The catalogue text after adding a row for every key of `keys` it lacks, from `texts`; `None`
/// when nothing is added. The header is kept; a new catalogue's columns are the source language,
/// then the other languages of `texts` in order.
#[must_use]
pub fn with_rows(
    existing: Option<&str>,
    language: &str,
    keys: &[String],
    texts: &Texts,
) -> Option<String> {
    let mut lines = existing.map_or_else(Vec::new, records);
    let header = if lines.is_empty() {
        let mut languages = vec![language.to_owned()];
        for t in texts.values() {
            for l in t.keys() {
                if !languages.contains(l) {
                    languages.push(l.clone());
                }
            }
        }
        languages[1..].sort();
        let mut h = vec!["key".to_owned()];
        h.extend(languages);
        h
    } else {
        let first = lines.remove(0);
        sherpa_ir::catalogue::rows(&first)
            .into_iter()
            .next()
            .unwrap_or_default()
    };
    let mut rows: BTreeMap<String, String> = lines.into_iter().map(|r| (key_of(&r), r)).collect();
    let mut added = false;
    for key in keys {
        if rows.contains_key(key) {
            continue;
        }
        let Some(t) = texts.get(key) else {
            continue;
        };
        let mut fields = vec![field(key)];
        for l in header.iter().skip(1) {
            fields.push(field(t.get(l).map_or("", String::as_str)));
        }
        rows.insert(key.clone(), fields.join(","));
        added = true;
    }
    if !added {
        return None;
    }
    let mut out = header
        .iter()
        .map(|h| field(h))
        .collect::<Vec<_>>()
        .join(",");
    out.push('\n');
    for r in rows.values() {
        out.push_str(r);
        out.push('\n');
    }
    Some(out)
}

/// Adds the rows of the new keys of a feature's `data` to its catalogue (FS-WRITE-19), creating it
/// when missing. Returns whether the catalogue changed.
///
/// # Errors
///
/// [`InterviewError::Io`] when it cannot be written.
pub fn add_rows(root: &Path, data: &Value, texts: &Texts) -> Result<bool, InterviewError> {
    let Some((path, language, keys)) = catalogue_of(data) else {
        return Ok(false);
    };
    let existing = std::fs::read_to_string(root.join(&path)).ok();
    let Some(text) = with_rows(existing.as_deref(), &language, &keys, texts) else {
        return Ok(false);
    };
    sherpa_store::write_atomic(&root.join(&path), text.as_bytes())?;
    Ok(true)
}

/// Sets each asset's `hash` from its file's bytes, when the file exists (02 FS-IR-80).
pub fn hash_assets(root: &Path, data: &mut Value) {
    let Some(assets) = data.get_mut("assets").and_then(Value::as_array_mut) else {
        return;
    };
    for a in assets {
        let Some(path) = a.get("path").and_then(Value::as_str) else {
            continue;
        };
        if let Ok(bytes) = std::fs::read(root.join(path))
            && let Some(o) = a.as_object_mut()
        {
            o.insert(
                "hash".into(),
                Value::String(sherpa_base::Hash::of_bytes(&bytes).to_string()),
            );
        }
    }
}
