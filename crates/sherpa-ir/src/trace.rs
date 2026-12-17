//! Which elements each brief entry reaches, and what each element cites (FS-IR-85). A read.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::project::Snapshot;
use crate::report::join;
use crate::version::Version;

/// An element of a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Element {
    /// The file's IR ID.
    pub ir: String,
    /// Its version.
    pub version: String,
    /// The element's JSON Pointer.
    pub path: String,
    /// Its title.
    pub title: String,
}

/// What an element cites, its own or inherited from its container (FS-IR-13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cites {
    /// The element.
    #[serde(flatten)]
    pub element: Element,
    /// Brief statements (`R-n`, `G-n`, `X-n`, `N-n`, `A-n`).
    pub brief: Vec<String>,
    /// Decision records.
    pub decisions: Vec<String>,
    /// Team rules.
    pub rules: Vec<String>,
}

/// The matrix of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Matrix {
    /// Per brief entry, the elements that cite it.
    pub entries: BTreeMap<String, Vec<Element>>,
    /// Per element, what it cites.
    pub elements: Vec<Cites>,
    /// Brief entries no element cites.
    #[serde(rename = "uncitedEntries")]
    pub uncited_entries: Vec<String>,
    /// Top-level elements that cite no brief entry.
    #[serde(rename = "uncitedElements")]
    pub uncited_elements: Vec<Element>,
}

#[derive(Default, Clone)]
struct Origins {
    brief: BTreeSet<String>,
    decisions: BTreeSet<String>,
    rules: BTreeSet<String>,
}

fn origins(map: &Map<String, Value>) -> Option<Origins> {
    let Value::Array(items) = map.get("origin")? else {
        return None;
    };
    let mut out = Origins::default();
    for item in items {
        let pick = |key: &str| item.get(key).and_then(Value::as_str).map(str::to_owned);
        if let Some(b) = pick("brief") {
            out.brief.insert(b);
        }
        if let Some(d) = pick("decision") {
            out.decisions.insert(d);
        }
        if let Some(r) = pick("rule") {
            out.rules.insert(r);
        }
    }
    Some(out)
}

fn is_element(map: &Map<String, Value>) -> bool {
    map.get("id").is_some_and(Value::is_string) && map.get("title").is_some_and(Value::is_string)
}

struct Walk<'a> {
    ir: &'a str,
    version: Version,
    out: Vec<(Element, Origins, bool)>,
}

impl Walk<'_> {
    fn value(&mut self, value: &Value, pointer: &str, inherited: Option<&Origins>) {
        match value {
            Value::Object(map) => {
                let mut here = inherited.cloned();
                if is_element(map) {
                    let own = origins(map);
                    let top = inherited.is_none();
                    let cites = own.or_else(|| inherited.cloned()).unwrap_or_default();
                    let title = map.get("title").and_then(Value::as_str).unwrap_or_default();
                    self.out.push((
                        Element {
                            ir: self.ir.to_owned(),
                            version: self.version.to_string(),
                            path: pointer.to_owned(),
                            title: title.to_owned(),
                        },
                        cites.clone(),
                        top,
                    ));
                    here = Some(cites);
                }
                for (k, v) in map {
                    if k != "origin" && k != "annotations" {
                        self.value(v, &join(pointer, k), here.as_ref());
                    }
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    self.value(v, &join(pointer, i), inherited);
                }
            }
            _ => {}
        }
    }
}

/// The matrix of the working files of `snapshot` against the brief's entries.
#[must_use]
pub fn matrix(snapshot: &Snapshot, brief: &BTreeSet<String>) -> Matrix {
    let mut all = Vec::new();
    for (id, entry) in &snapshot.working {
        let mut walk = Walk {
            ir: id,
            version: entry.ir.header().version,
            out: Vec::new(),
        };
        // The file's own header is not an element of the matrix; its body's elements are.
        if let Value::Object(map) = &entry.data {
            for (k, v) in map {
                if k != "origin" && k != "annotations" {
                    walk.value(v, &join("", k), None);
                }
            }
        }
        all.extend(walk.out);
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let mut entries: BTreeMap<String, Vec<Element>> =
        brief.iter().map(|e| (e.clone(), Vec::new())).collect();
    let mut elements = Vec::new();
    let mut uncited_elements = Vec::new();
    for (element, cites, top) in all {
        for entry in &cites.brief {
            entries
                .entry(entry.clone())
                .or_default()
                .push(element.clone());
        }
        if top && cites.brief.is_empty() {
            uncited_elements.push(element.clone());
        }
        elements.push(Cites {
            element,
            brief: cites.brief.into_iter().collect(),
            decisions: cites.decisions.into_iter().collect(),
            rules: cites.rules.into_iter().collect(),
        });
    }
    let uncited_entries = entries
        .iter()
        .filter(|(_, v)| v.is_empty())
        .map(|(k, _)| k.clone())
        .collect();
    Matrix {
        entries,
        elements,
        uncited_entries,
        uncited_elements,
    }
}
