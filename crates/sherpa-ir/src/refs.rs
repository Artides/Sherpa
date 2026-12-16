//! Who uses an element, and renaming it everywhere it is named (FS-IR-68, FS-IR-69).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId, Severity, Span};

use crate::check::{Context, check, expected_pins};
use crate::link::link;
use crate::model::Status;
use crate::names::{find, nameables};
use crate::ops::{By, OpError, Provenance, in_model_order, record};
use crate::project::{Entry, Snapshot};
use crate::report::join;
use crate::version::Version;

/// How a place names the element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    /// Its own declaration (the `id` of the element).
    Declaration,
    /// An entry of `provides`.
    Provides,
    /// A value that is the element's name.
    Value,
    /// A type expression that names it.
    Type,
    /// An expression that names it.
    Expression,
    /// An origin of kind `inference`.
    Inference,
    /// Prose that contains the name as a whole word; a rename leaves it.
    Prose,
}

/// One place that names the element.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Ref {
    /// The file's IR ID.
    pub ir: String,
    /// Its version.
    pub version: Version,
    /// Its path, relative to the project root.
    pub path: String,
    /// The JSON Pointer of the value.
    pub pointer: String,
    /// The value's span.
    pub span: Option<Span>,
    /// How it names the element.
    pub kind: RefKind,
    /// Whether the file is frozen.
    pub frozen: bool,
    /// What the place writes for the element: the bare ID in its own file, `alias.ID` elsewhere.
    pub spelling: String,
}

const PROSE: [&str; 4] = ["title", "description", "rationale", "statement"];

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The byte offsets where `name` occurs as a whole token of `text`, outside quoted literals. A token
/// is never preceded by `.` (a member, not this name) unless `name` itself is qualified.
fn occurrences(text: &str, name: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, ch) in text.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            continue;
        }
        if !text[i..].starts_with(name) {
            continue;
        }
        let before = text[..i].chars().next_back();
        let after = text[i + name.len()..].chars().next();
        let starts = before.is_none_or(|b| !is_word(b) && b != '.');
        let ends = after.is_none_or(|a| !is_word(a));
        if starts && ends {
            out.push(i);
        }
    }
    out
}

/// An element has an ID and a title (FS-IR-11); other objects with an `id` key refer to one.
fn is_element(map: &serde_json::Map<String, Value>) -> bool {
    map.get("id").is_some_and(Value::is_string) && map.get("title").is_some_and(Value::is_string)
}

fn whole_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        text[..i].chars().next_back().is_none_or(|b| !is_word(b))
            && text[i + word.len()..]
                .chars()
                .next()
                .is_none_or(|a| !is_word(a))
    })
}

struct Scan<'a> {
    entry: &'a Entry,
    /// The element's ID, which prose names.
    id: &'a str,
    spelling: String,
    declaration: Option<String>,
    out: Vec<Ref>,
}

impl Scan<'_> {
    fn push(&mut self, pointer: &str, kind: RefKind) {
        let header = self.entry.ir.header();
        self.out.push(Ref {
            ir: header.id.clone(),
            version: header.version,
            path: self.entry.path.clone(),
            pointer: pointer.to_owned(),
            span: self
                .entry
                .tree
                .as_ref()
                .and_then(|t| t.at_pointer(pointer))
                .map(|n| n.span),
            kind,
            frozen: header.status == Status::Frozen,
            spelling: self.spelling.clone(),
        });
    }

    fn walk(&mut self, value: &Value, pointer: &str, key: &str) {
        match value {
            Value::Object(map) => {
                let element = is_element(map);
                for (k, v) in map {
                    if k == "annotations" {
                        continue;
                    }
                    if k == "origin" {
                        self.origin(v, &join(pointer, k));
                        continue;
                    }
                    // An element's own ID is not a reference to this one; an `id` key of an
                    // object that is no element (such as `start.screen.id`) is.
                    if k == "id" && element {
                        let at = join(pointer, k);
                        if self.declaration.as_deref() == Some(at.as_str()) {
                            self.push(&at, RefKind::Declaration);
                        }
                        continue;
                    }
                    self.walk(v, &join(pointer, k), k);
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    self.walk(v, &join(pointer, i), key);
                }
            }
            Value::String(text) => self.string(text, pointer, key),
            _ => {}
        }
    }

    fn origin(&mut self, value: &Value, pointer: &str) {
        let Value::Array(items) = value else { return };
        for (i, item) in items.iter().enumerate() {
            let Some(Value::Array(names)) = item.get("inference") else {
                continue;
            };
            for (j, name) in names.iter().enumerate() {
                if name.as_str() == Some(self.spelling.as_str()) {
                    let at = join(&join(&join(pointer, i), "inference"), j);
                    self.push(&at, RefKind::Inference);
                }
            }
        }
    }

    fn string(&mut self, text: &str, pointer: &str, key: &str) {
        if PROSE.contains(&key) {
            if whole_word(text, self.id) {
                self.push(pointer, RefKind::Prose);
            }
            return;
        }
        if key == "provides" {
            if text == self.spelling {
                self.push(pointer, RefKind::Provides);
            }
            return;
        }
        if text == self.spelling {
            self.push(pointer, RefKind::Value);
        } else if !occurrences(text, &self.spelling).is_empty() {
            let kind = if sherpa_expr::TypeExpr::parse(text, sherpa_expr::TypePlace::Output).is_ok()
            {
                RefKind::Type
            } else {
                RefKind::Expression
            };
            self.push(pointer, kind);
        }
    }
}

/// The declaration of `element` in the working file `ir` and every place that names it, in its own
/// file and in every file that resolves a requirement to it; `None` when it is no nameable element.
/// A read: writes nothing.
#[must_use]
pub fn refs(snapshot: &Snapshot, ir: &str, element: &str) -> Option<Vec<Ref>> {
    let target = snapshot.working.get(ir)?;
    let named = find(&target.ir, element)?;
    let mut out = Vec::new();
    let mut own = Scan {
        entry: target,
        id: element,
        spelling: element.to_owned(),
        declaration: Some(join(&named.pointer, "id")),
        out: Vec::new(),
    };
    own.walk(&target.data, "", "");
    out.extend(own.out);
    let mut sink = Vec::new();
    let links = link(snapshot, &mut sink);
    for (id, entry) in &snapshot.working {
        if id == ir {
            continue;
        }
        for req in &entry.ir.header().requires {
            let resolves = links
                .get(id, &req.alias)
                .is_some_and(|r| r.provider.ir.header().id == ir);
            if !resolves {
                continue;
            }
            let mut scan = Scan {
                entry,
                id: element,
                spelling: format!("{}.{element}", req.alias),
                declaration: None,
                out: Vec::new(),
            };
            scan.walk(&entry.data, "", "");
            out.extend(scan.out);
        }
    }
    out.sort_by(|a, b| (&a.ir, &a.pointer, a.kind).cmp(&(&b.ir, &b.pointer, b.kind)));
    Some(out)
}

/// Why a rename was refused; nothing was written.
#[derive(Debug, thiserror::Error)]
pub enum RenameError {
    /// Located refusals under `ir/rename/…`.
    #[error("refused: {}", .0.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>().join(", "))]
    Refused(Vec<Diagnostic>),
    /// Frozen files name the element: each needs a new version first (the refactor flow's job).
    #[error("frozen files name the element: {}", .0.join(", "))]
    Frozen(Vec<String>),
    /// Recording failed.
    #[error(transparent)]
    Op(#[from] OpError),
}

fn refusal(entry: &Entry, rule: &'static str, pointer: &str) -> RenameError {
    RenameError::Refused(vec![
        Diagnostic::error(RuleId::new(rule))
            .at(&entry.path, None)
            .pointer(pointer),
    ])
}

fn rewrite(text: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for at in occurrences(text, old) {
        out.push_str(&text[last..at]);
        out.push_str(new);
        last = at + old.len();
    }
    out.push_str(&text[last..]);
    out
}

/// The data of every file the rename changes, by IR ID, before re-pinning.
fn renamed(snapshot: &Snapshot, places: &[Ref], new: &str) -> BTreeMap<String, Value> {
    let mut out: BTreeMap<String, Value> = BTreeMap::new();
    for place in places.iter().filter(|r| r.kind != RefKind::Prose) {
        let Some(entry) = snapshot.working.get(&place.ir) else {
            continue;
        };
        let data = out
            .entry(place.ir.clone())
            .or_insert_with(|| entry.data.clone());
        let replacement = match place.spelling.rsplit_once('.') {
            Some((alias, _)) => format!("{alias}.{new}"),
            None => new.to_owned(),
        };
        if let Some(Value::String(text)) = data.pointer_mut(&place.pointer) {
            *text = rewrite(text, &place.spelling, &replacement);
        }
    }
    out
}

/// Renames `element` of the draft `ir` to `new` in every file that names it, as operations
/// `by: rename`; dependents are linked again in the same operations. Returns the changed IR IDs.
///
/// # Errors
///
/// [`RenameError`]: refused with nothing written (`ir/rename/name`, `not-element`, `collision`,
/// `ambiguous`, `breaks`), or frozen files that name the element.
pub fn rename(
    root: &Path,
    snapshot: &Snapshot,
    context: &Context,
    ir: &str,
    element: &str,
    new: &str,
    provenance: &Provenance,
) -> Result<Vec<String>, RenameError> {
    let entry = snapshot
        .working
        .get(ir)
        .ok_or_else(|| RenameError::Refused(Vec::new()))?;
    let valid = new.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && new.chars().all(|c| c.is_ascii_alphanumeric());
    if !valid {
        return Err(refusal(entry, "ir/rename/name", ""));
    }
    let Some(places) = refs(snapshot, ir, element) else {
        return Err(refusal(entry, "ir/rename/not-element", ""));
    };
    if nameables(&entry.ir).iter().any(|n| n.id == new) {
        return Err(refusal(entry, "ir/rename/collision", ""));
    }
    let mut ids = Vec::new();
    collect_ids(&entry.data, "", &mut ids);
    let declaration = places
        .iter()
        .find(|r| r.kind == RefKind::Declaration)
        .map(|r| r.pointer.clone());
    if let Some(other) = ids
        .iter()
        .find(|(p, id)| id == element && Some(p) != declaration.as_ref())
    {
        return Err(refusal(entry, "ir/rename/ambiguous", &other.0));
    }
    let frozen: BTreeSet<String> = places
        .iter()
        .filter(|r| r.frozen && r.kind != RefKind::Prose)
        .map(|r| r.ir.clone())
        .collect();
    if !frozen.is_empty() {
        return Err(RenameError::Frozen(frozen.into_iter().collect()));
    }
    let mut changed = renamed(snapshot, &places, new);
    // Try it on a copy: re-pin, then compare the errors before and after.
    let errors = |s: &Snapshot| -> BTreeSet<(String, String, String)> {
        check(s, context)
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| {
                (
                    d.rule.as_str().to_owned(),
                    d.file.unwrap_or_default(),
                    d.pointer.unwrap_or_default(),
                )
            })
            .collect()
    };
    let before = errors(snapshot);
    repin(snapshot, context, &mut changed);
    let copy = with_data(snapshot, &changed);
    let broken: Vec<Diagnostic> = errors(&copy)
        .difference(&before)
        .map(|(rule, file, pointer)| {
            Diagnostic::error(RuleId::new("ir/rename/breaks"))
                .at(file, None)
                .pointer(pointer.clone())
                .with("rule", rule.clone())
        })
        .collect();
    if !broken.is_empty() {
        return Err(RenameError::Refused(broken));
    }
    for (id, after) in &changed {
        let before = &snapshot.working[id].data;
        record(
            root,
            id,
            Some(before),
            after,
            By::Rename,
            provenance.clone(),
        )?;
    }
    Ok(changed.into_keys().collect())
}

/// Links the changed files again: their pins follow the renamed interfaces (FS-IR-66).
fn repin(snapshot: &Snapshot, context: &Context, changed: &mut BTreeMap<String, Value>) {
    let copy = with_data(snapshot, changed);
    let pins = expected_pins(&copy, context);
    for (id, entry) in &copy.working {
        let Some(expected) = pins.get(id) else {
            continue;
        };
        let mut data = changed
            .get(id)
            .cloned()
            .unwrap_or_else(|| entry.data.clone());
        let mut moved = false;
        if let Some(Value::Array(requires)) = data.get_mut("requires") {
            for req in requires.iter_mut() {
                let Some(alias) = req.get("as").and_then(Value::as_str) else {
                    continue;
                };
                let Some(pin) = expected.get(alias) else {
                    continue;
                };
                let value = serde_json::json!({
                    "version": pin.version.to_string(),
                    "interface": pin.interface,
                });
                if req.get("pinned") != Some(&value) && changed.contains_key(id) {
                    req["pinned"] = value;
                    moved = true;
                }
            }
        }
        if moved {
            changed.insert(id.clone(), data);
        }
    }
}

fn collect_ids(value: &Value, pointer: &str, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let at = join(pointer, k);
                if k == "id"
                    && is_element(map)
                    && let Value::String(id) = v
                {
                    out.push((at.clone(), id.clone()));
                }
                collect_ids(v, &at, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                collect_ids(v, &join(pointer, i), out);
            }
        }
        _ => {}
    }
}

/// The snapshot with some working files' data replaced, as the engine would write them.
fn with_data(snapshot: &Snapshot, changed: &BTreeMap<String, Value>) -> Snapshot {
    let mut files: Vec<(String, String)> = Vec::new();
    for (id, entry) in &snapshot.working {
        let text = changed
            .get(id)
            .and_then(in_model_order)
            .and_then(|d| sherpa_text::to_yaml(&d).ok())
            .unwrap_or_else(|| entry.text.clone());
        files.push((entry.path.clone(), text));
    }
    for copies in snapshot.frozen.values() {
        files.extend(copies.values().map(|e| (e.path.clone(), e.text.clone())));
    }
    Snapshot::from_texts(files)
}
