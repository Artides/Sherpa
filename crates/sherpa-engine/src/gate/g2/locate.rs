//! What G2's checks read of their subject: elements located by reference, their values and
//! hashes, the texts a quote is verified in (FS-GATE-08, FS-GATE-13).

use serde::Serialize;
use serde_json::Value;
use sherpa_base::{Hash, Hashed, hash_of};
use sherpa_brief::{Brief, EntryId};
use sherpa_ir::names::nameables;
use sherpa_ir::project::{Entry, Snapshot};

use crate::gate::finding::{Element, Quote, quote_found};
use crate::write::revise::resolve;

/// The subject of a G2 run, as its checks read it.
pub(crate) struct Ctx<'s> {
    /// The project's IR files.
    pub snapshot: &'s Snapshot,
    /// The draft.
    pub entry: &'s Entry,
    /// Its IR ID.
    pub ir: &'s str,
    /// The brief it rests on.
    pub brief: &'s Brief,
    /// Its data hash.
    pub hash: Hash,
    /// The project's targets, in order.
    pub targets: &'s [String],
}

#[derive(Serialize)]
struct ElementValue<'a>(&'a Value);

impl Hashed for ElementValue<'_> {
    const PURPOSE: &'static str = "g2-element/1";
}

/// The value hash of `value` as an element hash (FS-GATE-07).
pub(crate) fn value_hash(value: &Value) -> Hash {
    hash_of(&ElementValue(value)).unwrap_or_else(|_| Hash::of_bytes(value.to_string().as_bytes()))
}

/// The first object under `value` (document order) with `id` equal to `id` and a title: an
/// element, nested or not; its JSON Pointer.
fn find_nested(value: &Value, id: &str, at: &str) -> Option<String> {
    match value {
        Value::Object(map) => {
            if map.get("id").and_then(Value::as_str) == Some(id) && map.contains_key("title") {
                return Some(at.to_owned());
            }
            map.iter()
                .filter(|(k, _)| k.as_str() != "origin" && k.as_str() != "annotations")
                .find_map(|(k, v)| find_nested(v, id, &format!("{at}/{}", escape(k))))
        }
        Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(i, v)| find_nested(v, id, &format!("{at}/{i}"))),
        _ => None,
    }
}

fn escape(seg: &str) -> String {
    seg.replace('~', "~0").replace('/', "~1")
}

impl Ctx<'_> {
    /// The data of IR file `ir` in the project.
    pub fn data_of(&self, ir: &str) -> Option<&Value> {
        self.snapshot.working.get(ir).map(|e| &e.data).or_else(|| {
            self.snapshot
                .frozen
                .get(ir)
                .and_then(|v| v.values().next_back())
                .map(|e| &e.data)
        })
    }

    /// The file and JSON Pointer an element reference names: `<alias>.<Name>` for an element of a
    /// required file, an element path (`screens/LoanDetail`), or an element ID of the draft,
    /// nested or not.
    pub fn locate(&self, element: &str) -> Option<(String, String)> {
        if element.contains('/') {
            return resolve(&self.entry.data, element).map(|p| (self.ir.to_owned(), p));
        }
        if let Some((alias, name)) = element.split_once('.') {
            let provider = self
                .entry
                .ir
                .header()
                .requires
                .iter()
                .find(|r| r.alias == alias)
                .map(|r| r.ir.clone())?;
            let data = self.data_of(&provider)?;
            let from_names = self
                .snapshot
                .working
                .get(&provider)
                .and_then(|e| nameables(&e.ir).into_iter().find(|n| n.id == name))
                .map(|n| n.pointer);
            let pointer = from_names.or_else(|| find_nested(data, name, ""))?;
            return Some((provider, pointer));
        }
        nameables(&self.entry.ir)
            .into_iter()
            .find(|n| n.id == element)
            .map(|n| n.pointer)
            .or_else(|| find_nested(&self.entry.data, element, ""))
            .map(|p| (self.ir.to_owned(), p))
    }

    /// The value of a located element.
    pub fn value(&self, element: &str) -> Option<Value> {
        let (ir, pointer) = self.locate(element)?;
        self.data_of(&ir)?.pointer(&pointer).cloned()
    }

    /// The brief entry `id` names, when the brief has it.
    pub fn entry_id(&self, id: &str) -> Option<EntryId> {
        let parsed: EntryId = id.parse().ok()?;
        self.brief.entry(parsed).map(|_| parsed)
    }

    /// An element of a finding, with whether it exists in the subject or a file it requires.
    pub fn element(&self, id: &str) -> Element {
        Element {
            id: id.to_owned(),
            exists: self.locate(id).is_some() || self.entry_id(id).is_some(),
        }
    }

    /// The text of the source a quote names: a brief entry's text, or an IR file's canonical text.
    pub fn source_text(&self, source: &str) -> Option<String> {
        if let Some(id) = self.entry_id(source) {
            return self.brief.entry(id).map(|e| e.text().to_owned());
        }
        let data = self.data_of(source)?;
        sherpa_text::to_yaml(data).ok()
    }

    /// A quote of `source`, verified by the engine's one quote check (FS-GATE-08).
    pub fn quote(&self, source: &str, text: &str) -> Quote {
        let found = self
            .source_text(source)
            .is_some_and(|s| quote_found(text, &s));
        Quote {
            source: source.to_owned(),
            text: text.to_owned(),
            found,
        }
    }

    /// The draft's canonical text.
    pub fn text(&self) -> String {
        sherpa_text::to_yaml(&self.entry.data).unwrap_or_default()
    }

    /// The file an element reference belongs to: a required file for `<alias>.<Name>`, the draft
    /// otherwise.
    pub fn file_of(&self, element: &str) -> Option<String> {
        self.locate(element).map(|(ir, _)| ir)
    }

    /// The hash of what a finding naming `elements` was raised on (FS-GATE-07): the first element
    /// that locates, otherwise the brief entries named, otherwise the draft.
    pub fn element_hash(&self, elements: &[String]) -> Hash {
        if let Some(v) = elements.iter().find_map(|e| self.value(e)) {
            return value_hash(&v);
        }
        let texts: Vec<Value> = elements
            .iter()
            .filter_map(|e| self.entry_id(e))
            .filter_map(|id| self.brief.entry(id).map(|e| e.to_json()))
            .collect();
        if texts.is_empty() {
            self.hash
        } else {
            value_hash(&Value::Array(texts))
        }
    }
}
