//! UML diagrams of the IR (plan §7): a typed model with stable IDs and no geometry, the mappers
//! D1–D9 from the IR to that model, and PlantUML and Mermaid text. Every function here is a pure
//! read over a snapshot.

pub mod activity;
pub mod build;
pub mod class;
pub mod component;
pub mod model;
pub mod state;
pub mod text;

use std::path::Path;

use serde::Serialize;
use sherpa_base::hash::Hash;
use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_ir::project::Snapshot;
use sherpa_sem::scenarios::Prepared;

pub use model::{Diagram, DiagramKind, Subject};

/// A diagram in the list: what a client needs to decide whether to ask for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramRef {
    /// Its ID.
    pub id: String,
    /// What it draws.
    pub kind: DiagramKind,
    /// Its title.
    pub title: String,
    /// What it is about.
    pub subject: Subject,
    /// Its hash.
    pub hash: Hash,
}

impl From<&Diagram> for DiagramRef {
    fn from(d: &Diagram) -> Self {
        Self {
            id: d.id.clone(),
            kind: d.kind,
            title: d.title.clone(),
            subject: d.subject.clone(),
            hash: d.hash,
        }
    }
}

/// Every diagram of the working file `id`, in a fixed order. `root` is the project folder, for
/// the string catalogue a scenario's labels read.
#[must_use]
pub fn diagrams_of(
    snapshot: &Snapshot,
    links: &Links<'_>,
    id: &str,
    root: Option<&Path>,
) -> Vec<Diagram> {
    let Some(entry) = snapshot.working.get(id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match &entry.ir {
        IrFile::Domain(_) => {
            out.extend(class::domain(entry, links));
            out.extend(state::machines(entry));
        }
        IrFile::Port(_) => {
            out.extend(class::port(entry, links));
            out.extend(state::machines(entry));
        }
        IrFile::Feature(f) => {
            out.extend(state::machines(entry));
            out.extend(activity::activities(entry));
            let prepared = Prepared::new(snapshot, links, entry, root);
            let prog = prepared.program();
            for s in &f.body.scenarios {
                out.extend(activity::sequence(&prog, &s.meta.id));
            }
            out.extend(state::navigation(entry));
        }
        IrFile::Composition(_) => {
            out.extend(component::components(entry));
            out.extend(component::deployment(entry, links));
            out.extend(component::packages(entry, snapshot));
        }
    }
    out
}

/// The list of every diagram of the project, or of one file.
#[must_use]
pub fn list(
    snapshot: &Snapshot,
    links: &Links<'_>,
    id: Option<&str>,
    root: Option<&Path>,
) -> Vec<DiagramRef> {
    snapshot
        .working
        .keys()
        .filter(|k| id.is_none_or(|i| i == k.as_str()))
        .flat_map(|k| diagrams_of(snapshot, links, k, root))
        .map(|d| DiagramRef::from(&d))
        .collect()
}

/// One diagram by its ID.
#[must_use]
pub fn diagram(
    snapshot: &Snapshot,
    links: &Links<'_>,
    id: &str,
    root: Option<&Path>,
) -> Option<Diagram> {
    let file = id.split_once('#').map_or(id, |(f, _)| f);
    diagrams_of(snapshot, links, file, root)
        .into_iter()
        .find(|d| d.id == id)
}
