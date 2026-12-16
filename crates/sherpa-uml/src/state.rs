//! D3, state machines (domain lifecycles, a port's protocol, a screen's view-state), and D6, a
//! feature's navigation as a «navigation» state machine.

use sherpa_ir::IrFile;
use sherpa_ir::model::feature::Effect;
use sherpa_ir::model::machine::{Ignored, State, Transition};
use sherpa_ir::project::Entry;
use sherpa_ir::report::join;

use crate::build::{Builder, element_id, member, source};
use crate::class::word;
use crate::model::{
    CompartmentKind, Diagram, DiagramKind, EdgeEnd, EdgeKind, Label, Member, NodeKind, Stereotype,
};

/// An effect in words.
fn effect(e: &Effect) -> String {
    match e {
        Effect::Run(r) => format!("run {}", r.use_case),
        Effect::Navigate(route) => format!("navigate {route}"),
        Effect::Exit(x) => format!("exit {}", x.id),
    }
}

/// A transition's effects in words: assignments, then effects.
fn effects(t: &Transition) -> Option<String> {
    let parts: Vec<String> = t
        .assign
        .iter()
        .map(|(k, v)| format!("{k} := {v}"))
        .chain(t.effects.iter().map(effect))
        .collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// The parts of a machine, by pointer.
struct Parts<'m> {
    base: String,
    initial: &'m str,
    states: &'m [State],
    transitions: &'m [Transition],
    ignored: &'m [Ignored],
}

fn draw(b: &mut Builder<'_>, m: &Parts<'_>) {
    let entry = b.entry();
    let state_id = |k: usize| element_id(entry, &join(&join(&m.base, "states"), k));
    for (k, s) in m.states.iter().enumerate() {
        let sp = join(&join(&m.base, "states"), k);
        let id = state_id(k);
        let on_entry: Vec<Member> = s
            .entry
            .iter()
            .enumerate()
            .map(|(j, e)| {
                let ep = join(&join(&sp, "entry"), j);
                let mut mm = member(&id, &ep, &effect(e), None, Some(source(entry, &ep)));
                mm.text = Some(effect(e));
                mm
            })
            .collect();
        let internal: Vec<Member> = m
            .ignored
            .iter()
            .enumerate()
            .filter(|(_, ig)| ig.states.contains(&s.meta.id))
            .flat_map(|(j, ig)| {
                let ip = join(&join(&m.base, "ignored"), j);
                let id = id.clone();
                ig.events.iter().map(move |ev| {
                    let mut mm = member(
                        &id,
                        &format!("{ip}/{ev}"),
                        ev,
                        None,
                        Some(source(entry, &ip)),
                    );
                    mm.text = Some(ig.rationale.clone());
                    mm
                })
            })
            .collect();
        let kind = if s.terminal {
            NodeKind::Final
        } else {
            NodeKind::State
        };
        b.element(entry, &sp, kind, &s.meta.id, &s.meta.title)
            .compartment(CompartmentKind::Entry, on_entry)
            .compartment(CompartmentKind::Internal, internal);
    }
    let initial = b.synthetic("initial");
    b.node(initial.clone(), NodeKind::Initial, "initial");
    if let Some(k) = m.states.iter().position(|s| s.meta.id == m.initial) {
        let to = state_id(k);
        let src = source(entry, &join(&m.base, "initial"));
        b.link(EdgeKind::Transition, &initial, &to, "initial")
            .source(src);
    }
    for (i, t) in m.transitions.iter().enumerate() {
        let tp = join(&join(&m.base, "transitions"), i);
        let Some(to) = m.states.iter().position(|s| s.meta.id == t.to) else {
            continue;
        };
        for (f, from) in t.from.iter().enumerate() {
            let Some(k) = m.states.iter().position(|s| &s.meta.id == from) else {
                continue;
            };
            let id = if t.from.len() == 1 {
                element_id(entry, &tp)
            } else {
                element_id(entry, &join(&join(&tp, "from"), f))
            };
            let label = Label {
                event: Some(t.event.clone()),
                guard: t.guard.clone(),
                effect: effects(t),
                text: None,
            };
            let src = source(entry, &tp);
            b.edge(
                id,
                EdgeKind::Transition,
                EdgeEnd::at(state_id(k)),
                EdgeEnd::at(state_id(to)),
            )
            .label(label)
            .tag("transition", t.meta.id.clone())
            .source(src);
        }
    }
}

/// D3: every state machine of a file, by the element it belongs to.
#[must_use]
pub fn machines(entry: &Entry) -> Vec<Diagram> {
    let title = &entry.ir.header().title;
    let mut out = Vec::new();
    let mut one = |element: &str, name: String, parts: Parts<'_>| {
        let mut b = Builder::new(entry, DiagramKind::StateMachine, Some(element), name);
        draw(&mut b, &parts);
        out.push(b.finish());
    };
    match &entry.ir {
        IrFile::Domain(d) => {
            for (i, l) in d.body.lifecycles.iter().enumerate() {
                one(
                    &l.meta.id,
                    format!("{title}: {}", l.meta.title),
                    Parts {
                        base: join("/lifecycles", i),
                        initial: &l.machine.initial,
                        states: &l.machine.states,
                        transitions: &l.machine.transitions,
                        ignored: &l.machine.ignored,
                    },
                );
            }
        }
        IrFile::Port(p) => {
            let pr = &p.body.protocol;
            one(
                "protocol",
                format!("{title}: protocol"),
                Parts {
                    base: "/protocol".to_owned(),
                    initial: &pr.initial,
                    states: &pr.states,
                    transitions: &pr.transitions,
                    ignored: &pr.ignored,
                },
            );
        }
        IrFile::Feature(f) => {
            for (i, s) in f.body.screens.iter().enumerate() {
                let m = &s.machine;
                one(
                    &s.meta.id,
                    format!("{title}: {}", s.meta.title),
                    Parts {
                        base: join(&join("/screens", i), "machine"),
                        initial: &m.initial,
                        states: &m.states,
                        transitions: &m.transitions,
                        ignored: &m.ignored,
                    },
                );
            }
        }
        IrFile::Composition(_) => {}
    }
    out
}

/// D6: a feature's navigation.
#[must_use]
pub fn navigation(entry: &Entry) -> Option<Diagram> {
    let IrFile::Feature(f) = &entry.ir else {
        return None;
    };
    let body = &f.body;
    let mut b = Builder::new(
        entry,
        DiagramKind::Navigation,
        None,
        format!("{}: navigation", f.header.title),
    );
    let screen_id = |id: &str| {
        body.screens
            .iter()
            .position(|s| s.meta.id == id)
            .map(|i| element_id(entry, &join("/screens", i)))
    };
    for (i, s) in body.screens.iter().enumerate() {
        b.element(
            entry,
            &join("/screens", i),
            NodeKind::State,
            &s.meta.id,
            &s.meta.title,
        )
        .stereotypes(&[Stereotype::Navigation]);
    }
    let nav = &body.navigation;
    for (i, e) in nav.entries.iter().enumerate() {
        let p = join("/navigation/entries", i);
        let id = b
            .element(entry, &p, NodeKind::EntryPoint, &e.meta.id, &e.meta.title)
            .id();
        if let Some(to) = screen_id(&e.screen) {
            let src = source(entry, &p);
            b.link(EdgeKind::Transition, &id, &to, "entry").source(src);
        }
    }
    for (i, r) in nav.routes.iter().enumerate() {
        let p = join("/navigation/routes", i);
        let (Some(from), Some(to)) = (screen_id(&r.from), screen_id(&r.to)) else {
            continue;
        };
        let mut label = Label::text(format!("{} ({})", r.meta.id, word(&r.kind)));
        label.event = r.on_arrive.as_ref().map(|s| s.event.clone());
        let src = source(entry, &p);
        b.edge(
            element_id(entry, &p),
            EdgeKind::Transition,
            EdgeEnd::at(from),
            EdgeEnd::at(to),
        )
        .label(label)
        .tag("kind", word(&r.kind))
        .source(src);
    }
    for (i, x) in nav.exits.iter().enumerate() {
        let p = join("/navigation/exits", i);
        let id = b
            .element(entry, &p, NodeKind::ExitPoint, &x.meta.id, &x.meta.title)
            .id();
        if let Some(from) = screen_id(&x.from) {
            let src = source(entry, &p);
            b.link(EdgeKind::Transition, &from, &id, "exit").source(src);
        }
    }
    Some(b.finish())
}
