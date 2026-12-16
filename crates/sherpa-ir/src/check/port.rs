//! Port files (FS-IR-29…38).

use std::collections::BTreeSet;

use sherpa_expr::TypePlace;

use super::Checker;
use super::machine::{self, Flavour, MachineView};
use crate::model::Doc;
use crate::model::header::RiskLevel;
use crate::model::port::{Operation, PortBody, PortDefault};
use crate::report::join;

pub(crate) fn check(c: &mut Checker<'_>, d: &Doc<PortBody>) {
    let body = &d.body;
    c.namespace();
    super::domain::types(c, "/types", &body.types);
    for (i, e) in body.errors.iter().enumerate() {
        c.fields(&join(&join("/errors", i), "fields"), &e.fields);
    }
    for (i, e) in body.events.iter().enumerate() {
        c.fields(&join(&join("/events", i), "fields"), &e.fields);
    }
    let errors: BTreeSet<&str> = body.errors.iter().map(|e| e.meta.id.as_str()).collect();
    let mut raised = BTreeSet::new();
    for (i, op) in body.operations.iter().enumerate() {
        raised.extend(operation(
            c,
            &join("/operations", i),
            op,
            &errors,
            body.optional,
        ));
    }
    for (i, e) in body.errors.iter().enumerate() {
        if !raised.contains(e.meta.id.as_str()) {
            c.error(
                "ir/error/unused",
                &join("/errors", i),
                &[("error", &e.meta.id)],
            );
        }
    }
    // FS-IR-36: the protocol is total over the operations and pushed events, and pure.
    let view = MachineView {
        pointer: "/protocol".to_owned(),
        initial: &body.protocol.initial,
        states: &body.protocol.states,
        events: body
            .operations
            .iter()
            .map(|o| o.meta.id.as_str())
            .chain(body.events.iter().map(|e| e.meta.id.as_str()))
            .collect(),
        transitions: &body.protocol.transitions,
        ignored: &body.protocol.ignored,
        flavour: Flavour::Protocol,
    };
    machine::check(c, &view);
    // FS-IR-37: a capability is listed once.
    let mut caps = BTreeSet::new();
    for (i, cap) in body.capabilities.iter().enumerate() {
        if !caps.insert(cap.capability) {
            c.error(
                "ir/app/purpose",
                &join("/capabilities", i),
                &[("reason", "listed twice")],
            );
        }
    }
    // FS-IR-38: a port that is not optional is high risk.
    if !body.optional && d.header.risk.level != RiskLevel::High {
        c.error("ir/risk/port", "/risk/level", &[]);
    }
    // FS-IR-34: targets are written as targets and modules sit under native/<target>/.
    for (target, implementation) in &body.implementations {
        let at = join("/implementations", target);
        let valid_target = target.starts_with(|ch: char| ch.is_ascii_lowercase())
            && target
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-');
        if !valid_target
            || !implementation
                .module
                .starts_with(&format!("native/{target}/"))
        {
            c.error("ir/port/implementation", &at, &[("target", target)]);
        }
    }
}

/// One operation (FS-IR-31…35). Returns the errors it raises.
fn operation<'o>(
    c: &mut Checker<'_>,
    at: &str,
    op: &'o Operation,
    errors: &BTreeSet<&str>,
    optional: bool,
) -> BTreeSet<&'o str> {
    c.fields(&join(at, "input"), &op.input);
    c.type_expr(&join(at, "output"), &op.output, TypePlace::Output);
    c.unique(
        &join(at, "preconditions"),
        op.preconditions.iter().map(|x| &x.meta),
    );
    c.unique(
        &join(at, "postconditions"),
        op.postconditions.iter().map(|x| &x.meta),
    );
    // FS-IR-32: every raise names an error of the port, once.
    let mut named = BTreeSet::new();
    for (j, r) in op.raises.iter().enumerate() {
        let rp = join(&join(at, "raises"), j);
        if !errors.contains(r.error.as_str()) {
            c.error(
                "ir/ref/unresolved",
                &join(&rp, "error"),
                &[("name", &r.error), ("expected", "error")],
            );
        } else if !named.insert(r.error.as_str()) {
            c.error("ir/ids/unique", &join(&rp, "error"), &[("id", &r.error)]);
        }
    }
    // FS-IR-33: a timeout ends with an error the operation raises.
    if !named.contains(op.timing.on_timeout.as_str()) {
        c.error(
            "ir/port/timeout-error",
            &join(&join(at, "timing"), "onTimeout"),
            &[("error", &op.timing.on_timeout)],
        );
    }
    // FS-IR-35: an optional port answers every operation with a result by a default.
    match (&op.default, optional) {
        (Some(_), false) => {
            c.error(
                "ir/port/optional-default",
                &join(at, "default"),
                &[("reason", "the port is not optional")],
            );
        }
        (None, true) if op.output != "unit" => {
            c.error("ir/port/optional-default", at, &[("reason", "missing")]);
        }
        (Some(PortDefault::Fails(e)), true) if !named.contains(e.as_str()) => {
            c.error(
                "ir/port/optional-default",
                &join(&join(at, "default"), "fails"),
                &[("reason", "not raised"), ("error", e)],
            );
        }
        _ => {}
    }
    op.raises.iter().map(|r| r.error.as_str()).collect()
}
