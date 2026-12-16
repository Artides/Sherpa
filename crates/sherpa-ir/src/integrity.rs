//! The integrity of versions and drafts: a frozen version never changes, a draft is the end of its
//! recorded chain, a new version keeps what its level promises, and replay reproduces every draft
//! (FS-IR-70, FS-IR-72, FS-IR-75, FS-IR-76). Every check here is a read.

use std::collections::BTreeSet;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId};

use crate::hash::{content_hash, data_hash, interface_of};
use crate::model::Status;
use crate::names::find;
use crate::ops::{Log, in_model_order};
use crate::project::{Entry, Snapshot};
use crate::version::{Level, Version};

fn at(entry: &Entry, rule: &'static str, pointer: &str) -> Diagnostic {
    let node = entry.tree.as_ref().and_then(|t| t.at_pointer(pointer));
    let d = Diagnostic::error(RuleId::new(rule)).at(&entry.path, node.map(|n| n.span));
    if pointer.is_empty() {
        d
    } else {
        d.pointer(pointer)
    }
}

/// Frozen copies, frozen working files, draft versions and draft chains (FS-IR-70, 72, 75).
#[must_use]
pub fn check(snapshot: &Snapshot) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for copies in snapshot.frozen.values() {
        for copy in copies.values() {
            let recorded = copy.ir.header().frozen.as_ref().map(|f| f.hash.clone());
            let actual = content_hash(&copy.data).ok().map(|h| h.to_string());
            if copy.ir.header().status != Status::Frozen || recorded.is_none() || recorded != actual
            {
                out.push(at(copy, "ir/freeze/tampered", "/frozen/hash"));
            }
        }
    }
    for (id, entry) in &snapshot.working {
        let header = entry.ir.header();
        let copies = snapshot.frozen.get(id);
        if header.status == Status::Frozen {
            let copy = copies.and_then(|c| c.get(&header.version));
            if copy.is_none_or(|c| c.text != entry.text) {
                out.push(at(entry, "ir/freeze/changed", ""));
            }
            continue;
        }
        if copies.is_some_and(|c| c.contains_key(&header.version)) {
            out.push(
                at(entry, "ir/version/frozen", "/version")
                    .with("version", header.version.to_string()),
            );
        } else if let Some(later) =
            copies.and_then(|c| c.keys().copied().filter(|v| *v > header.version).max())
        {
            out.push(at(entry, "ir/version/order", "/version").with("frozen", later.to_string()));
        } else if let Some(previous) = copies.and_then(|c| c.values().next_back()) {
            level(previous, entry, &mut out);
        }
        if let Some(reason) = chain_break(entry, snapshot.logs.get(id)) {
            out.push(at(entry, "ir/hand-edited", "").with("reason", reason));
        }
    }
    out
}

/// The level of the step from `previous` to `next`.
fn level_of(previous: Version, next: Version) -> Level {
    if next.major != previous.major {
        Level::Major
    } else if next.minor != previous.minor {
        Level::Minor
    } else {
        Level::Patch
    }
}

/// FS-IR-70: a minor version keeps every provided interface; a patch also adds nothing. (A patch
/// also keeps the vectors, which the semantics layer checks: 04-semantics.)
fn level(previous: &Entry, next: &Entry, out: &mut Vec<Diagnostic>) {
    let rule = match level_of(previous.ir.header().version, next.ir.header().version) {
        Level::Major => return,
        Level::Minor => "ir/version/minor",
        Level::Patch => "ir/version/patch",
    };
    let interface = |entry: &Entry, name: &str| -> Option<(String, Value)> {
        let named = find(&entry.ir, name)?;
        let element = entry.data.pointer(&named.pointer)?;
        Some((named.pointer, interface_of(element)))
    };
    let old: BTreeSet<&String> = previous.ir.header().provides.iter().collect();
    let new: BTreeSet<&String> = next.ir.header().provides.iter().collect();
    for name in &old {
        let before = interface(previous, name).map(|(_, i)| i);
        match (new.contains(name), interface(next, name)) {
            (true, Some((pointer, after))) if Some(&after) != before.as_ref() => {
                out.push(at(next, rule, &pointer).with("element", name.as_str()));
            }
            (true, Some(_)) => {}
            _ => out.push(at(next, rule, "/provides").with("element", name.as_str())),
        }
    }
    if rule == "ir/version/patch" {
        for name in new.difference(&old) {
            out.push(at(next, rule, "/provides").with("element", name.as_str()));
        }
    }
}

/// FS-IR-75: why a draft is not the end of its recorded chain, if it is not.
fn chain_break(entry: &Entry, log: Option<&Log>) -> Option<String> {
    let Some(log) = log.filter(|l| !l.lines.is_empty()) else {
        return Some("no recorded operation".into());
    };
    let mut last = None;
    for (i, line) in log.lines.iter().enumerate() {
        let Ok(op) = line else {
            return Some(format!("line {} of the log is not an operation", i + 1));
        };
        if op.from != last {
            return Some(format!("line {} does not continue the chain", i + 1));
        }
        last = Some(op.to);
    }
    if last != data_hash(&entry.data).ok() {
        return Some("the data is not the end of the chain".into());
    }
    if sherpa_text::to_yaml(&entry.data).ok().as_deref() != Some(entry.text.as_str()) {
        return Some("the bytes are not the engine's form of the data".into());
    }
    None
}

/// FS-IR-76: applies every draft's log again from its start and reports the first operation whose
/// result differs, or a final emission that is not the file. Writes nothing and calls no model.
#[must_use]
pub fn replay(snapshot: &Snapshot) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (id, entry) in &snapshot.working {
        if entry.ir.header().status != Status::Draft {
            continue;
        }
        let Some(log) = snapshot.logs.get(id) else {
            continue;
        };
        let mismatch = |line: String, reason: String| {
            Diagnostic::error(RuleId::new("ir/replay/mismatch"))
                .at(&log.path, None)
                .with("ir", id.as_str())
                .with("line", line)
                .with("reason", reason)
        };
        let mut data: Option<Value> = None;
        let mut failed = false;
        for (i, line) in log.lines.iter().enumerate() {
            let step = line
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|op| op.apply(data.as_ref()).map_err(|e| e.to_string()));
            match step {
                Ok(next) => data = Some(next),
                Err(reason) => {
                    out.push(mismatch((i + 1).to_string(), reason));
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            continue;
        }
        let emitted = data
            .as_ref()
            .and_then(in_model_order)
            .and_then(|d| sherpa_text::to_yaml(&d).ok());
        if emitted.as_deref() != Some(entry.text.as_str()) {
            out.push(mismatch(
                "end".into(),
                "the replayed data is not the file".into(),
            ));
        }
    }
    out
}
