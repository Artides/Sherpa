//! The slice of an element for a judge (FS-WRITE-34; 11 FS-MODEL-19), computed by program from the
//! project snapshot and the brief: the element with its nested elements, the elements it
//! references transitively, and the brief entries, decisions and team rules its origin cites,
//! directly or by inheritance. Canonical JSON in path order: equal inputs give equal bytes.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;
use sherpa_brief::Brief;
use sherpa_ir::names::nameables;
use sherpa_ir::project::Snapshot;

use super::revise::resolve;
use crate::interview::InterviewError;

/// One element in a slice.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    /// Its file.
    pub ir: String,
    /// Its JSON Pointer.
    pub path: String,
    /// Its value, nested elements included.
    pub value: Value,
}

/// One cited record in a slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cited {
    /// Its ID.
    pub id: String,
    /// Its text.
    pub text: String,
}

/// A slice (FS-WRITE-34).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Slice {
    /// The element.
    pub element: Part,
    /// The elements it references, transitively, in path order.
    pub references: Vec<Part>,
    /// The brief entries its origin cites, with their statements.
    pub brief: Vec<Cited>,
    /// The decisions it cites.
    pub decisions: Vec<String>,
    /// The team rules it cites.
    pub rules: Vec<String>,
}

/// The words of `value`'s strings, as identifiers that may name an element (`Name` or
/// `alias.Name`).
fn words(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::String(s) => {
            let mut word = String::new();
            for c in s.chars().chain(std::iter::once(' ')) {
                if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
                    word.push(c);
                } else if !word.is_empty() {
                    let w = word.trim_matches('.');
                    let parts: Vec<&str> = w.split('.').collect();
                    for n in 1..=parts.len().min(2) {
                        out.insert(parts[..n].join("."));
                    }
                    out.insert(w.to_owned());
                    word.clear();
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| words(v, out)),
        Value::Object(o) => o
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "title" | "description" | "rationale"))
            .for_each(|(_, v)| words(v, out)),
        _ => {}
    }
}

/// The aliases of `ir`'s requirements: alias → provider IR ID.
fn aliases(data: &Value) -> BTreeMap<String, String> {
    data.get("requires")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some((
                r.get("as")?.as_str()?.to_owned(),
                r.get("ir")?.as_str()?.to_owned(),
            ))
        })
        .collect()
}

/// The slice of the element at `path` (an element path) of the working file `ir`.
///
/// # Errors
///
/// [`InterviewError::Canonical`] never in practice; `None`-like misses give an empty slice part.
pub fn slice(
    snapshot: &Snapshot,
    brief: &Brief,
    ir: &str,
    path: &str,
) -> Result<Option<Slice>, InterviewError> {
    let Some(entry) = snapshot.working.get(ir) else {
        return Ok(None);
    };
    let Some(pointer) = resolve(&entry.data, path) else {
        return Ok(None);
    };
    slice_at(snapshot, brief, ir, &pointer)
}

/// The slice of the element at JSON Pointer `pointer` of the working file `ir`, as [`slice`].
///
/// # Errors
///
/// As [`slice`].
pub fn slice_at(
    snapshot: &Snapshot,
    brief: &Brief,
    ir: &str,
    pointer: &str,
) -> Result<Option<Slice>, InterviewError> {
    let pointer = pointer.to_owned();
    let Some(entry) = snapshot.working.get(ir) else {
        return Ok(None);
    };
    let Some(value) = entry.data.pointer(&pointer).cloned() else {
        return Ok(None);
    };
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    seen.insert((ir.to_owned(), pointer.clone()));
    let mut queue = vec![(ir.to_owned(), value.clone())];
    let mut references = Vec::new();
    while let Some((file, v)) = queue.pop() {
        let Some(e) = snapshot.working.get(&file) else {
            continue;
        };
        let mut ws = BTreeSet::new();
        words(&v, &mut ws);
        let alias = aliases(&e.data);
        let mut targets: Vec<(String, String)> = Vec::new();
        for n in nameables(&e.ir) {
            if ws.contains(&n.id) {
                targets.push((file.clone(), n.pointer));
            }
        }
        for (a, provider) in &alias {
            let Some(p) = snapshot.working.get(provider) else {
                continue;
            };
            for n in nameables(&p.ir) {
                if ws.contains(&format!("{a}.{}", n.id)) {
                    targets.push((provider.clone(), n.pointer));
                }
            }
        }
        for (f, ptr) in targets {
            if seen
                .iter()
                .any(|(sf, sp)| *sf == f && (ptr == *sp || ptr.starts_with(&format!("{sp}/"))))
            {
                continue;
            }
            seen.insert((f.clone(), ptr.clone()));
            let Some(rv) = snapshot
                .working
                .get(&f)
                .and_then(|x| x.data.pointer(&ptr))
                .cloned()
            else {
                continue;
            };
            // Another screen is a reference by navigation: it is held, not followed, or every
            // screen of the app would reach every other one through the navigation graph.
            if !ptr.starts_with("/screens/") {
                queue.push((f.clone(), rv.clone()));
            }
            references.push(Part {
                ir: f,
                path: ptr,
                value: rv,
            });
        }
    }
    references.sort_by(|a, b| (&a.ir, &a.path).cmp(&(&b.ir, &b.path)));
    let ids: BTreeSet<String> = brief.entries().iter().map(|e| e.id().to_string()).collect();
    let matrix = sherpa_ir::trace::matrix(snapshot, &ids);
    let mut cited: BTreeSet<String> = BTreeSet::new();
    let mut decisions: BTreeSet<String> = BTreeSet::new();
    let mut rules: BTreeSet<String> = BTreeSet::new();
    for c in &matrix.elements {
        if c.element.ir == ir
            && (c.element.path == pointer || c.element.path.starts_with(&format!("{pointer}/")))
        {
            cited.extend(c.brief.iter().cloned());
            decisions.extend(c.decisions.iter().cloned());
            rules.extend(c.rules.iter().cloned());
        }
    }
    let mut entries: Vec<_> = cited
        .iter()
        .filter_map(|id| id.parse::<sherpa_brief::EntryId>().ok())
        .collect();
    entries.sort();
    let brief_cited = entries
        .into_iter()
        .filter_map(|id| {
            brief.entry(id).map(|e| Cited {
                id: id.to_string(),
                text: e.text().to_owned(),
            })
        })
        .collect();
    Ok(Some(Slice {
        element: Part {
            ir: ir.to_owned(),
            path: pointer,
            value,
        },
        references,
        brief: brief_cited,
        decisions: decisions.into_iter().collect(),
        rules: rules.into_iter().collect(),
    }))
}

/// The canonical bytes of a slice (RFC 8785).
///
/// # Errors
///
/// [`InterviewError::Canonical`] when it has no canonical form.
pub fn bytes(slice: &Slice) -> Result<Vec<u8>, InterviewError> {
    Ok(sherpa_base::to_canonical_bytes(slice)?)
}
