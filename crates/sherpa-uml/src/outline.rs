//! The outline of an IR file (FS-UML-25): the tree of its elements in written order, each with its
//! kind, ID, title, node ID and source reference.

use serde::Serialize;
use serde_json::{Map, Value};
use sherpa_base::hash::Hash;
use sherpa_ir::project::Entry;
use sherpa_ir::report::join;

use crate::build::{element_id, source};
use crate::class::word;
use crate::model::SourceRef;

/// One element of the outline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineItem {
    /// What it is: `use-case`, `screen`, `state`, `entity`, `call`, …
    pub kind: String,
    /// Its ID, or its key for an item the IR keys otherwise (a requirement's alias, a consumer, an
    /// ignored pair's states and events).
    pub id: String,
    /// Its title, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Its node ID, as every diagram builds it (FS-UML-03).
    pub node: String,
    /// Where it is written.
    pub source: SourceRef,
    /// The elements inside it, in written order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<OutlineItem>,
}

/// The outline of one IR file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outline {
    /// The IR ID.
    pub id: String,
    /// Its kind.
    pub kind: String,
    /// Its status.
    pub status: String,
    /// Its version.
    pub version: String,
    /// Its project-relative path.
    pub file: String,
    /// The file's version: the hash of its bytes.
    pub file_version: Hash,
    /// Its top-level elements, in written order.
    pub elements: Vec<OutlineItem>,
}

/// The kind word of an item of the list `list`.
fn kind_of(list: &str) -> String {
    let word = match list {
        "fields" => "field",
        "invariants" => "invariant",
        "values" => "value",
        "lifecycles" => "lifecycle",
        "states" => "state",
        "events" => "event",
        "transitions" => "transition",
        "errors" => "error",
        "useCases" => "use-case",
        "screens" => "screen",
        "entries" => "entry",
        "routes" => "route",
        "exits" => "exit",
        "scenarios" => "scenario",
        "keys" => "string",
        "features" => "feature",
        "navigation" => "link",
        "operations" => "operation",
        "params" => "param",
        "input" => "input",
        "requires" => "requirement",
        "ignored" => "ignored",
        "consumers" => "consumer",
        "assets" => "asset",
        "profiles" => "profile",
        "nonFunctional" => "non-functional",
        "discretion" => "discretion",
        "hooks" => "hook",
        "preconditions" => "precondition",
        "postconditions" => "postcondition",
        "derived" => "derived",
        other => other,
    };
    word.to_owned()
}

fn text<'v>(v: &'v Value, key: &str) -> Option<&'v str> {
    v.get(key).and_then(Value::as_str)
}

/// The item a list member is, if it is an element or a keyed item: its kind, key, pointer and value.
fn item<'v>(
    list: &str,
    pointer: &str,
    value: &'v Value,
) -> Option<(String, String, String, &'v Value)> {
    if let Some(id) = text(value, "id") {
        return Some((kind_of(list), id.to_owned(), pointer.to_owned(), value));
    }
    if let Value::Object(map) = value
        && map.len() == 1
        && let Some((tag, inner)) = map.iter().next()
        && let (Some(id), Some(_)) = (text(inner, "id"), text(inner, "title"))
    {
        return Some((tag.clone(), id.to_owned(), join(pointer, tag), inner));
    }
    match list {
        "requires" => {
            text(value, "as").map(|a| (kind_of(list), a.to_owned(), pointer.to_owned(), value))
        }
        "ignored" => {
            crate::path::item_key(value).map(|(k, _)| (kind_of(list), k, pointer.to_owned(), value))
        }
        "consumers" => value
            .as_str()
            .map(|c| (kind_of(list), c.to_owned(), pointer.to_owned(), value)),
        _ => None,
    }
}

fn members(entry: &Entry, map: &Map<String, Value>, pointer: &str, out: &mut Vec<OutlineItem>) {
    for (k, v) in map {
        if k != "origin" && k != "annotations" {
            walk(entry, k, v, &join(pointer, k), out);
        }
    }
}

/// The elements under `value` (the member `key` of its parent), appended to `out`.
fn walk(entry: &Entry, key: &str, value: &Value, pointer: &str, out: &mut Vec<OutlineItem>) {
    match value {
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let p = join(pointer, i);
                match item(key, &p, v) {
                    Some((kind, id, ep, inner)) => {
                        let mut children = Vec::new();
                        if let Value::Object(m) = inner {
                            members(entry, m, &ep, &mut children);
                        }
                        out.push(OutlineItem {
                            kind,
                            id,
                            title: text(inner, "title").map(str::to_owned),
                            node: element_id(entry, &ep),
                            source: source(entry, &ep),
                            children,
                        });
                    }
                    None => walk(entry, key, v, &p, out),
                }
            }
        }
        Value::Object(map) => members(entry, map, pointer, out),
        _ => {}
    }
}

/// The outline of the file `entry`.
#[must_use]
pub fn outline(entry: &Entry) -> Outline {
    let h = entry.ir.header();
    let mut elements = Vec::new();
    if let Value::Object(map) = &entry.data {
        members(entry, map, "", &mut elements);
    }
    Outline {
        id: h.id.clone(),
        kind: word(&h.kind),
        status: word(&h.status),
        version: h.version.to_string(),
        file: entry.path.clone(),
        file_version: Hash::of_bytes(entry.text.as_bytes()),
        elements,
    }
}
