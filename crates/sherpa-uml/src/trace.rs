//! D11, the trace diagram of a brief (FS-UML-17): brief statements, the elements that cite them, the
//! scenarios that cover those elements and the units generated from them. What this crate cannot
//! compute (the brief's entries, the generated units) comes in [`TraceInput`], filled by the caller.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;
use sherpa_brief::Brief;
use sherpa_ir::project::Snapshot;
use sherpa_ir::trace::matrix;

use crate::build::{Builder, element_id, source};
use crate::model::{Diagram, DiagramKind, EdgeKind, NodeKind, Stereotype, Subject};
use crate::path::{escape, id_path};
use crate::rules;

/// A unit generated from an element for a target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceUnit {
    /// The element's IR ID.
    pub ir: String,
    /// The element: its JSON Pointer in the working file (as the trace matrix gives it) or its ID
    /// path.
    pub element: String,
    /// The target's ID.
    pub target: String,
    /// The unit: its path or ID, as the generator names it.
    pub unit: String,
}

/// What the trace diagram of one brief draws from besides the IR.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceInput {
    /// The brief's name.
    pub brief: String,
    /// The IDs of its statements (`R-2`, `G-4`, …), in the brief's order. Their words are not
    /// drawn: a diagram names only what the IR names (FS-UML-06).
    pub entries: Vec<String>,
    /// The units generated from elements, per target.
    pub units: Vec<TraceUnit>,
}

impl TraceInput {
    /// The input of `brief`, with its statements and no units yet.
    #[must_use]
    pub fn from_brief(brief: &Brief) -> Self {
        Self {
            brief: brief.id.clone(),
            entries: brief
                .entries()
                .iter()
                .map(sherpa_brief::model::EntryView::id)
                .filter(|id| id.is_statement())
                .map(|id| id.to_string())
                .collect(),
            units: Vec::new(),
        }
    }

    /// The diagram's ID, `brief:<name>#trace`.
    #[must_use]
    pub fn diagram_id(&self) -> String {
        format!("brief:{}#{}", self.brief, DiagramKind::Trace.word())
    }
}

/// The brief entries an element's own origin cites.
fn own_citations(value: &Value) -> Vec<String> {
    value
        .get("origin")
        .and_then(Value::as_array)
        .map_or_default(|items| {
            items
                .iter()
                .filter_map(|o| o.get("brief").and_then(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
}

/// The node kind an element is drawn as: its use cases and scenarios as such, the rest as classes.
fn kind_of(path: &str) -> NodeKind {
    if path.starts_with("/useCases/") && path.matches('/').count() == 2 {
        NodeKind::UseCase
    } else if path.starts_with("/scenarios/") && path.matches('/').count() == 2 {
        NodeKind::Scenario
    } else {
        NodeKind::Class
    }
}

/// D11: the trace diagram of the brief `input` names, over the working files of `snapshot`.
#[must_use]
pub fn trace(snapshot: &Snapshot, input: &TraceInput) -> Diagram {
    let mut b = Builder::new(
        Subject::Brief {
            brief: input.brief.clone(),
        },
        DiagramKind::Trace,
        format!("{}: trace", input.brief),
    );
    let statements: BTreeSet<String> = input.entries.iter().cloned().collect();
    let m = matrix(snapshot, &statements);
    let mut entry_nodes = BTreeMap::new();
    for e in &input.entries {
        let id = b.synthetic(&format!("entry/{}", escape(e)));
        b.node(id.clone(), NodeKind::Requirement, e);
        if m.uncited_entries.contains(e) {
            b.diagnostic(&id, rules::TRACE_UNCITED_ENTRY.as_str(), BTreeMap::new());
        }
        entry_nodes.insert(e.clone(), id);
    }
    let uncited: BTreeSet<(&str, &str)> = m
        .uncited_elements
        .iter()
        .map(|e| (e.ir.as_str(), e.path.as_str()))
        .collect();
    // Elements that cite an entry by their own origin, and top-level elements that cite none; the
    // elements below them that only inherit are implied by containment.
    for c in &m.elements {
        let Some(file) = snapshot.working.get(&c.element.ir) else {
            continue;
        };
        let Some(value) = file.data.pointer(&c.element.path) else {
            continue;
        };
        let own: Vec<String> = own_citations(value)
            .into_iter()
            .filter(|x| entry_nodes.contains_key(x))
            .collect();
        let is_uncited = uncited.contains(&(c.element.ir.as_str(), c.element.path.as_str()));
        if own.is_empty() && !is_uncited {
            continue;
        }
        let path = id_path(&file.data, &c.element.path);
        let group = b.synthetic(&format!("file/{}", c.element.ir));
        b.group(&group, &c.element.ir, Vec::new(), None);
        b.uses(file);
        let name = value
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or(&c.element.title)
            .to_owned();
        let node = b
            .element(
                file,
                &c.element.path,
                kind_of(&path),
                &name,
                &c.element.title,
            )
            .group(&group)
            .id();
        if is_uncited {
            b.diagnostic(
                &node,
                rules::TRACE_UNCITED_ELEMENT.as_str(),
                BTreeMap::new(),
            );
        }
        for e in own {
            if let Some(to) = entry_nodes.get(&e)
                && let Some(mut edge) = b.link_once(EdgeKind::Dependency, &node, to, "trace")
            {
                edge.stereotypes(&[Stereotype::Trace])
                    .source(source(file, &c.element.path));
            }
        }
    }
    verifications(&mut b, snapshot);
    derivations(&mut b, snapshot, &input.units);
    b.finish()
}

/// Scenarios and journeys covering a drawn element, each with a «verify» to it.
fn verifications(b: &mut Builder, snapshot: &Snapshot) {
    for (ir, file) in &snapshot.working {
        let Some(scenarios) = file.data.get("scenarios").and_then(Value::as_array) else {
            continue;
        };
        for (i, s) in scenarios.iter().enumerate() {
            let pointer = format!("/scenarios/{i}");
            let Some(covers) = s.get("covers").and_then(Value::as_array) else {
                continue;
            };
            for covered in covers.iter().filter_map(Value::as_str) {
                let Some(target) = ["useCases", "errors", "navigation"]
                    .iter()
                    .map(|list| format!("{ir}#/{list}/{}", escape(covered)))
                    .find(|id| b.has(id))
                else {
                    continue;
                };
                let node = element_id(file, &pointer);
                if !b.has(&node) {
                    let group = b.synthetic(&format!("file/{ir}"));
                    let name = s.get("id").and_then(Value::as_str).unwrap_or_default();
                    let title = s.get("title").and_then(Value::as_str).unwrap_or_default();
                    b.element(file, &pointer, NodeKind::Scenario, name, title)
                        .group(&group);
                }
                if let Some(mut edge) = b.link_once(EdgeKind::Dependency, &node, &target, "verify")
                {
                    edge.stereotypes(&[Stereotype::Verify]);
                }
            }
        }
    }
}

/// Units generated from a drawn element, each in its target's group with a «derive» to it.
fn derivations(b: &mut Builder, snapshot: &Snapshot, units: &[TraceUnit]) {
    for u in units {
        let Some(file) = snapshot.working.get(&u.ir) else {
            continue;
        };
        let element = format!("{}#{}", u.ir, id_path(&file.data, &u.element));
        if !b.has(&element) {
            continue;
        }
        let group = b.synthetic(&format!("target/{}", escape(&u.target)));
        b.group(&group, &u.target, Vec::new(), None);
        let unit = b.synthetic(&format!("unit/{}/{}", escape(&u.target), escape(&u.unit)));
        if !b.has(&unit) {
            b.node(unit.clone(), NodeKind::Artifact, &u.unit)
                .group(&group);
        }
        if let Some(mut edge) = b.link_once(EdgeKind::Dependency, &unit, &element, "derive") {
            edge.stereotypes(&[Stereotype::Derive]);
        }
    }
}
