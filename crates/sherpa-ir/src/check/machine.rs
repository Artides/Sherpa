//! Machines (FS-IR-19…24): lifecycles, protocols and screen machines share one form.

use std::collections::BTreeSet;

use super::Checker;
use crate::model::machine::{Ignored, State, Transition};
use crate::report::join;

/// Which machine is checked: what it may do differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flavour {
    /// A domain lifecycle: pure.
    Lifecycle,
    /// A port's protocol: pure; its events are the port's operations and events, all of them used or not.
    Protocol,
    /// A screen's machine: may assign and ask for effects.
    Screen,
}

/// A machine as the checks see it.
pub(crate) struct MachineView<'m> {
    pub pointer: String,
    pub initial: &'m str,
    pub states: &'m [State],
    /// The event IDs (for a protocol, the port's operations and events).
    pub events: Vec<&'m str>,
    pub transitions: &'m [Transition],
    pub ignored: &'m [Ignored],
    pub flavour: Flavour,
}

impl MachineView<'_> {
    fn at(&self, key: &str) -> String {
        join(&self.pointer, key)
    }

    fn state_ids(&self) -> BTreeSet<&str> {
        self.states.iter().map(|s| s.meta.id.as_str()).collect()
    }

    /// The transitions of the group `(state, event)`, by index, in order.
    fn group(&self, state: &str, event: &str) -> Vec<usize> {
        self.transitions
            .iter()
            .enumerate()
            .filter(|(_, t)| t.event == event && t.from.iter().any(|f| f == state))
            .map(|(i, _)| i)
            .collect()
    }
}

/// Checks one machine, structurally.
pub(crate) fn check(c: &mut Checker<'_>, m: &MachineView<'_>) {
    c.unique(&m.at("states"), m.states.iter().map(|s| &s.meta));
    c.unique(&m.at("transitions"), m.transitions.iter().map(|t| &t.meta));
    names(c, m);
    purity(c, m);
    totality(c, m);
    guards(c, m);
    reachability(c, m);
}

/// FS-IR-20: every state and event named exists, and nothing leaves a terminal state.
fn names(c: &mut Checker<'_>, m: &MachineView<'_>) {
    let states = m.state_ids();
    let terminal: BTreeSet<&str> = m
        .states
        .iter()
        .filter(|s| s.terminal)
        .map(|s| s.meta.id.as_str())
        .collect();
    let events: BTreeSet<&str> = m.events.iter().copied().collect();
    if !states.contains(m.initial) {
        c.error(
            "ir/machine/unknown-state",
            &m.at("initial"),
            &[("state", m.initial)],
        );
    }
    for (i, t) in m.transitions.iter().enumerate() {
        let at = join(&m.at("transitions"), i);
        for (j, from) in t.from.iter().enumerate() {
            let fp = join(&join(&at, "from"), j);
            if !states.contains(from.as_str()) {
                c.error("ir/machine/unknown-state", &fp, &[("state", from)]);
            } else if terminal.contains(from.as_str()) {
                c.error("ir/machine/terminal", &fp, &[("state", from)]);
            }
        }
        if !states.contains(t.to.as_str()) {
            c.error(
                "ir/machine/unknown-state",
                &join(&at, "to"),
                &[("state", &t.to)],
            );
        }
        if !events.contains(t.event.as_str()) {
            c.error(
                "ir/machine/unknown-event",
                &join(&at, "event"),
                &[("event", &t.event)],
            );
        }
    }
    for (i, ignored) in m.ignored.iter().enumerate() {
        let at = join(&m.at("ignored"), i);
        for (j, s) in ignored.states.iter().enumerate() {
            if !states.contains(s.as_str()) {
                c.error(
                    "ir/machine/unknown-state",
                    &join(&join(&at, "states"), j),
                    &[("state", s)],
                );
            }
        }
        for (j, e) in ignored.events.iter().enumerate() {
            if !events.contains(e.as_str()) {
                c.error(
                    "ir/machine/unknown-event",
                    &join(&join(&at, "events"), j),
                    &[("event", e)],
                );
            }
        }
    }
}

/// FS-IR-24: only a screen's machine assigns, asks for effects or has entry effects.
fn purity(c: &mut Checker<'_>, m: &MachineView<'_>) {
    if m.flavour == Flavour::Screen {
        return;
    }
    for (i, t) in m.transitions.iter().enumerate() {
        if !t.assign.is_empty() || !t.effects.is_empty() {
            c.error("ir/machine/pure", &join(&m.at("transitions"), i), &[]);
        }
    }
    for (i, s) in m.states.iter().enumerate() {
        if !s.entry.is_empty() {
            c.error(
                "ir/machine/pure",
                &join(&join(&m.at("states"), i), "entry"),
                &[],
            );
        }
    }
}

/// FS-IR-21: every pair of a non-terminal state and an event is handled or ignored, never both.
fn totality(c: &mut Checker<'_>, m: &MachineView<'_>) {
    for state in m.states.iter().filter(|s| !s.terminal) {
        let s = state.meta.id.as_str();
        for event in &m.events {
            let handled = !m.group(s, event).is_empty();
            let ignored = m
                .ignored
                .iter()
                .any(|ig| ig.states.iter().any(|x| x == s) && ig.events.iter().any(|x| x == event));
            if handled == ignored {
                let found = if handled { "both" } else { "neither" };
                c.error(
                    "ir/machine/total",
                    &m.pointer,
                    &[("state", s), ("event", event), ("found", found)],
                );
            }
        }
    }
}

/// FS-IR-22: in each `(state, event)` group, the last transition is unguarded and every other is guarded.
fn guards(c: &mut Checker<'_>, m: &MachineView<'_>) {
    for state in m.state_ids() {
        for event in &m.events {
            let group = m.group(state, event);
            for (k, &i) in group.iter().enumerate() {
                let last = k + 1 == group.len();
                let guarded = m.transitions.get(i).is_some_and(|t| t.guard.is_some());
                if last == guarded {
                    c.error(
                        "ir/machine/guard-group",
                        &join(&m.at("transitions"), i),
                        &[("state", state), ("event", event)],
                    );
                }
            }
        }
    }
}

/// FS-IR-23: every state is reachable and, outside a protocol, every event is used.
fn reachability(c: &mut Checker<'_>, m: &MachineView<'_>) {
    let targets: BTreeSet<&str> = m.transitions.iter().map(|t| t.to.as_str()).collect();
    for (i, s) in m.states.iter().enumerate() {
        if s.meta.id != m.initial && !targets.contains(s.meta.id.as_str()) {
            c.error(
                "ir/machine/unreachable",
                &join(&m.at("states"), i),
                &[("state", &s.meta.id)],
            );
        }
    }
    if m.flavour == Flavour::Protocol {
        return;
    }
    let used: BTreeSet<&str> = m.transitions.iter().map(|t| t.event.as_str()).collect();
    for (i, e) in m.events.iter().enumerate() {
        if !used.contains(e) {
            c.error(
                "ir/machine/unused-event",
                &join(&m.at("events"), i),
                &[("event", e)],
            );
        }
    }
}
