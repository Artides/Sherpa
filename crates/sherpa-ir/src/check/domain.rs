//! Domain files (FS-IR-25…28).

use sherpa_expr::{TypeExpr, TypePlace};

use super::Checker;
use super::machine::{self, Flavour, MachineView};
use crate::model::Doc;
use crate::model::domain::{DomainBody, TypeDef};
use crate::report::join;

pub(crate) fn check(c: &mut Checker<'_>, d: &Doc<DomainBody>) {
    c.namespace();
    types(c, "/types", &d.body.types);
    for (i, e) in d.body.errors.iter().enumerate() {
        c.fields(&join(&join("/errors", i), "fields"), &e.fields);
    }
    for (i, e) in d.body.events.iter().enumerate() {
        c.fields(&join(&join("/events", i), "fields"), &e.fields);
    }
    for (i, l) in d.body.lifecycles.iter().enumerate() {
        let at = join("/lifecycles", i);
        c.unique(
            &join(&at, "events"),
            l.machine.events.iter().map(|e| &e.meta),
        );
        let view = MachineView {
            pointer: at.clone(),
            initial: &l.machine.initial,
            states: &l.machine.states,
            events: l
                .machine
                .events
                .iter()
                .map(|e| e.meta.id.as_str())
                .collect(),
            transitions: &l.machine.transitions,
            ignored: &l.machine.ignored,
            flavour: Flavour::Lifecycle,
        };
        machine::check(c, &view);
        subject(c, &at, d, l);
    }
}

/// Checks type definitions: field types, identities, enum values (FS-IR-26).
pub(crate) fn types(c: &mut Checker<'_>, pointer: &str, types: &[TypeDef]) {
    for (i, t) in types.iter().enumerate() {
        let (tag, at) = match t {
            TypeDef::Entity(_) => ("entity", join(&join(pointer, i), "entity")),
            TypeDef::Value(_) => ("value", join(&join(pointer, i), "value")),
            TypeDef::Enum(_) => ("enum", join(&join(pointer, i), "enum")),
        };
        let _ = tag;
        match t {
            TypeDef::Entity(e) => {
                c.fields(&join(&at, "fields"), &e.fields);
                c.unique(
                    &join(&at, "invariants"),
                    e.invariants.iter().map(|v| &v.meta),
                );
                if !e.fields.iter().any(|f| f.meta.id == e.identity) {
                    c.error(
                        "ir/ref/unresolved",
                        &join(&at, "identity"),
                        &[("name", &e.identity), ("expected", "field")],
                    );
                }
            }
            TypeDef::Value(v) => {
                c.fields(&join(&at, "fields"), &v.fields);
                c.unique(
                    &join(&at, "invariants"),
                    v.invariants.iter().map(|x| &x.meta),
                );
            }
            TypeDef::Enum(e) => c.unique(&join(&at, "values"), e.values.iter()),
        }
    }
}

/// FS-IR-27: a lifecycle runs on one enum field of its subject, and its states are that enum's values.
fn subject(
    c: &mut Checker<'_>,
    at: &str,
    d: &Doc<DomainBody>,
    l: &crate::model::domain::Lifecycle,
) {
    let fail = |c: &mut Checker<'_>, why: &str| {
        c.error(
            "ir/machine/subject",
            &join(at, "subject"),
            &[("reason", why)],
        );
    };
    let Some(subject) = d.body.types.iter().find(|t| t.meta().id == l.subject.ty) else {
        return fail(c, "the subject is not a type of the file");
    };
    let Some(field) = subject
        .fields()
        .iter()
        .find(|f| f.meta.id == l.subject.field)
    else {
        return fail(c, "the subject has no such field");
    };
    let Ok(TypeExpr::Named(name)) = TypeExpr::parse(&field.ty, TypePlace::Value) else {
        return fail(c, "the field is not of an enum type");
    };
    let values = match (
        &name.alias,
        d.body.types.iter().find(|t| t.meta().id == name.name),
    ) {
        (None, Some(TypeDef::Enum(e))) => &e.values,
        _ => return fail(c, "the field is not of an enum type of the file"),
    };
    let mut states: Vec<&str> = l
        .machine
        .states
        .iter()
        .map(|s| s.meta.id.as_str())
        .collect();
    let mut enum_values: Vec<&str> = values.iter().map(|v| v.id.as_str()).collect();
    states.sort_unstable();
    enum_values.sort_unstable();
    if states != enum_values {
        fail(c, "the states are not the enum's values");
    }
}
