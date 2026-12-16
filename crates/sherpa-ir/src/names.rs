//! The nameable elements of a file: the IDs other files may name (FS-IR-12, FS-IR-64, FS-IR-67).

use crate::model::{IrFile, domain::TypeDef};
use crate::report::join;

/// What a nameable element is, so a reference can be checked for the kind its place needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameKind {
    /// A domain or port type.
    Type,
    /// A domain lifecycle.
    Lifecycle,
    /// A domain, port or feature error.
    Error,
    /// A domain or port event.
    Event,
    /// A port operation.
    Operation,
    /// A feature use case.
    UseCase,
    /// A feature screen.
    Screen,
    /// A feature entry.
    Entry,
    /// A feature route.
    Route,
    /// A feature exit.
    Exit,
}

impl NameKind {
    /// The kind's name in diagnostics.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Lifecycle => "lifecycle",
            Self::Error => "error",
            Self::Event => "event",
            Self::Operation => "operation",
            Self::UseCase => "use case",
            Self::Screen => "screen",
            Self::Entry => "entry",
            Self::Route => "route",
            Self::Exit => "exit",
        }
    }
}

/// A nameable element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// Its ID.
    pub id: String,
    /// What it is.
    pub kind: NameKind,
    /// Its JSON Pointer in the file.
    pub pointer: String,
}

fn push(out: &mut Vec<Named>, id: &str, kind: NameKind, pointer: String) {
    out.push(Named {
        id: id.to_owned(),
        kind,
        pointer,
    });
}

fn types(out: &mut Vec<Named>, types: &[TypeDef]) {
    for (i, t) in types.iter().enumerate() {
        let tag = match t {
            TypeDef::Entity(_) => "entity",
            TypeDef::Value(_) => "value",
            TypeDef::Enum(_) => "enum",
        };
        push(
            out,
            &t.meta().id,
            NameKind::Type,
            join(&join("/types", i), tag),
        );
    }
}

/// The nameable elements of `file`, in document order.
#[must_use]
pub fn nameables(file: &IrFile) -> Vec<Named> {
    let mut out = Vec::new();
    match file {
        IrFile::Domain(d) => {
            types(&mut out, &d.body.types);
            for (i, l) in d.body.lifecycles.iter().enumerate() {
                push(
                    &mut out,
                    &l.meta.id,
                    NameKind::Lifecycle,
                    join("/lifecycles", i),
                );
            }
            for (i, e) in d.body.errors.iter().enumerate() {
                push(&mut out, &e.meta.id, NameKind::Error, join("/errors", i));
            }
            for (i, e) in d.body.events.iter().enumerate() {
                push(&mut out, &e.meta.id, NameKind::Event, join("/events", i));
            }
        }
        IrFile::Port(d) => {
            types(&mut out, &d.body.types);
            for (i, o) in d.body.operations.iter().enumerate() {
                push(
                    &mut out,
                    &o.meta.id,
                    NameKind::Operation,
                    join("/operations", i),
                );
            }
            for (i, e) in d.body.errors.iter().enumerate() {
                push(&mut out, &e.meta.id, NameKind::Error, join("/errors", i));
            }
            for (i, e) in d.body.events.iter().enumerate() {
                push(&mut out, &e.meta.id, NameKind::Event, join("/events", i));
            }
        }
        IrFile::Feature(d) => {
            for (i, u) in d.body.use_cases.iter().enumerate() {
                push(
                    &mut out,
                    &u.meta.id,
                    NameKind::UseCase,
                    join("/useCases", i),
                );
            }
            for (i, e) in d.body.errors.iter().enumerate() {
                push(&mut out, &e.meta.id, NameKind::Error, join("/errors", i));
            }
            for (i, s) in d.body.screens.iter().enumerate() {
                push(&mut out, &s.meta.id, NameKind::Screen, join("/screens", i));
            }
            let nav = &d.body.navigation;
            for (i, e) in nav.entries.iter().enumerate() {
                push(
                    &mut out,
                    &e.meta.id,
                    NameKind::Entry,
                    join("/navigation/entries", i),
                );
            }
            for (i, r) in nav.routes.iter().enumerate() {
                push(
                    &mut out,
                    &r.meta.id,
                    NameKind::Route,
                    join("/navigation/routes", i),
                );
            }
            for (i, x) in nav.exits.iter().enumerate() {
                push(
                    &mut out,
                    &x.meta.id,
                    NameKind::Exit,
                    join("/navigation/exits", i),
                );
            }
        }
        IrFile::Composition(_) => {}
    }
    out
}

/// The nameable element `id` of `file`, if any.
#[must_use]
pub fn find(file: &IrFile, id: &str) -> Option<Named> {
    nameables(file).into_iter().find(|n| n.id == id)
}
