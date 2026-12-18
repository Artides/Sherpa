//! D10, a feature's use cases: the feature as the system boundary, the person and the owners of
//! third-party and platform ports as the only actors, and a «trace» to each brief entry a use case
//! cites (FS-UML-16, Q-UML-8).

use std::collections::BTreeSet;

use serde_json::Value;
use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_ir::model::feature::{Effect, FeatureBody, Step};
use sherpa_ir::model::port::Party;
use sherpa_ir::project::Entry;
use sherpa_ir::report::join;

use crate::build::{Builder, source};
use crate::class::word;
use crate::model::{Diagram, DiagramKind, EdgeKind, NodeKind, Stereotype};
use crate::path::escape;

/// The use cases a screen of the feature runs, from a state's entry or a transition's effects.
fn run_by_screens(body: &FeatureBody) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    for screen in &body.screens {
        let m = &screen.machine;
        let effects = m
            .states
            .iter()
            .flat_map(|s| &s.entry)
            .chain(m.transitions.iter().flat_map(|t| &t.effects));
        for e in effects {
            if let Effect::Run(r) = e {
                out.insert(r.use_case.as_str());
            }
        }
    }
    out
}

/// The port aliases a use case calls, directly or through another use case of the feature.
fn aliases_reached<'b>(body: &'b FeatureBody, use_case: &str) -> Vec<&'b str> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut todo = vec![use_case];
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(u) = body.use_cases.iter().find(|u| u.meta.id == id) else {
            continue;
        };
        for step in &u.steps {
            if let Step::Call(c) = step {
                match c.operation.split_once('.') {
                    Some((alias, _)) => {
                        if !out.contains(&alias) {
                            out.push(alias);
                        }
                    }
                    None => todo.push(c.operation.as_str()),
                }
            }
        }
    }
    out
}

/// The brief entries the value's elements cite in their origins, at any depth, in first-cited order.
fn cited(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::Array(origins)) = map.get("origin") {
                for o in origins {
                    if let Some(b) = o.get("brief").and_then(Value::as_str)
                        && !out.iter().any(|x| x == b)
                    {
                        out.push(b.to_owned());
                    }
                }
            }
            for (k, v) in map {
                if k != "origin" {
                    cited(v, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| cited(v, out)),
        _ => {}
    }
}

/// D10: the use-case diagram of a feature.
#[must_use]
pub fn use_cases(entry: &Entry, links: &Links<'_>) -> Option<Diagram> {
    let IrFile::Feature(f) = &entry.ir else {
        return None;
    };
    let body = &f.body;
    let ir = &f.header.id;
    let mut b = Builder::of(
        entry,
        DiagramKind::UseCase,
        None,
        format!("{}: use cases", f.header.title),
    );
    let boundary = b.synthetic("boundary");
    b.group(&boundary, &f.header.title, Vec::new(), None);
    let person = b.synthetic("person");
    b.node(person.clone(), NodeKind::Actor, "person");
    let run = run_by_screens(body);
    for (i, u) in body.use_cases.iter().enumerate() {
        let p = join("/useCases", i);
        let uc = b
            .element(entry, &p, NodeKind::UseCase, &u.meta.id, &u.meta.title)
            .group(&boundary)
            .id();
        if run.contains(u.meta.id.as_str()) {
            b.link(EdgeKind::Association, &person, &uc, "runs");
        }
        for alias in aliases_reached(body, &u.meta.id) {
            let Some(provider) = links.get(ir, alias).map(|r| r.provider) else {
                continue;
            };
            let IrFile::Port(port) = &provider.ir else {
                continue;
            };
            let owner = &port.body.owner;
            if owner.party == Party::Us {
                continue;
            }
            let actor = b.synthetic(&format!("actor/{}", escape(&owner.name)));
            if !b.has(&actor) {
                b.uses(provider);
                b.node(actor.clone(), NodeKind::Actor, &owner.name)
                    .tag("party", word(&owner.party))
                    .source(source(provider, "/owner"));
            }
            let id = format!("{uc}->{actor}:{}:secondary", EdgeKind::Association.word());
            if !b.has_edge(&id) {
                b.link(EdgeKind::Association, &uc, &actor, "secondary")
                    .tag("port", alias);
            }
        }
        let mut entries = Vec::new();
        if let Some(value) = entry.data.pointer(&p) {
            cited(value, &mut entries);
        }
        for e in entries {
            let req = b.synthetic(&format!("entry/{}", escape(&e)));
            if !b.has(&req) {
                b.node(req.clone(), NodeKind::Requirement, &e);
            }
            b.link(EdgeKind::Dependency, &uc, &req, "trace")
                .stereotypes(&[Stereotype::Trace]);
        }
    }
    Some(b.finish())
}
