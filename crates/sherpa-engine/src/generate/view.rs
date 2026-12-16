//! The frozen state a target is generated from (FS-GEN-02, FS-GEN-03): each IR ID at its highest
//! frozen version, requirements resolved among those only; a file whose requirement does not
//! resolve waits, and so does every file that requires it.

use std::collections::{BTreeMap, BTreeSet};

use sherpa_base::{Diagnostic, RuleId};
use sherpa_ir::IrFile;
use sherpa_ir::project::Snapshot;

/// The frozen view of a project.
#[derive(Debug)]
pub struct FrozenView {
    /// The highest frozen copy of each IR ID, as the working files of a snapshot, so the linker
    /// resolves among them only.
    pub snapshot: Snapshot,
    /// The IDs that wait, each with why (`gen/waiting`).
    pub waiting: BTreeMap<String, Diagnostic>,
}

impl FrozenView {
    /// The IDs generated on `target`: every file that does not wait, and a composition only on the
    /// targets its app names.
    #[must_use]
    pub fn ids_for(&self, target: &str) -> Vec<String> {
        self.snapshot
            .working
            .iter()
            .filter(|(id, _)| !self.waiting.contains_key(*id))
            .filter(|(_, e)| match &e.ir {
                IrFile::Composition(c) => c.body.app.targets.iter().any(|t| t == target),
                _ => true,
            })
            .map(|(id, _)| id.clone())
            .collect()
    }
}

impl FrozenView {
    /// The order IR files are generated in (FS-GEN-21): each after every file it requires; files
    /// with no order between them by ID. Waiting files are left out.
    #[must_use]
    pub fn order(&self) -> Vec<String> {
        let mut done: Vec<String> = Vec::new();
        let mut left: BTreeSet<&String> = self
            .snapshot
            .working
            .keys()
            .filter(|id| !self.waiting.contains_key(*id))
            .collect();
        while let Some(next) = left
            .iter()
            .find(|id| {
                self.snapshot.working[**id]
                    .ir
                    .header()
                    .requires
                    .iter()
                    .all(|r| !left.contains(&r.ir))
            })
            .copied()
        {
            left.remove(next);
            done.push(next.clone());
        }
        // A cycle never reaches here: the linker refuses it before a freeze.
        done.extend(left.into_iter().cloned());
        done
    }
}

/// The frozen view of `snapshot`.
#[must_use]
pub fn frozen_view(snapshot: &Snapshot) -> FrozenView {
    let working = snapshot
        .frozen
        .iter()
        .filter_map(|(id, versions)| {
            versions
                .last_key_value()
                .map(|(_, e)| (id.clone(), e.clone()))
        })
        .collect();
    let view = Snapshot {
        working,
        frozen: BTreeMap::new(),
        logs: BTreeMap::new(),
        invalid: BTreeSet::new(),
        diagnostics: Vec::new(),
    };
    let mut sink = Vec::new();
    let links = sherpa_ir::link::link_generation(&view, &mut sink);
    let mut waiting: BTreeMap<String, Diagnostic> = BTreeMap::new();
    for (id, entry) in &view.working {
        for r in &entry.ir.header().requires {
            if links.get(id, &r.alias).is_none() {
                waiting.entry(id.clone()).or_insert_with(|| {
                    Diagnostic::error(RuleId::new("gen/waiting"))
                        .with("ir", id.clone())
                        .with("requirement", r.ir.clone())
                        .with("range", r.version.to_string())
                });
            }
        }
    }
    // A file that requires a waiting file waits too.
    loop {
        let mut grew = false;
        for (id, entry) in &view.working {
            if waiting.contains_key(id) {
                continue;
            }
            if let Some(r) = entry
                .ir
                .header()
                .requires
                .iter()
                .find(|r| waiting.contains_key(&r.ir))
            {
                waiting.insert(
                    id.clone(),
                    Diagnostic::error(RuleId::new("gen/waiting"))
                        .with("ir", id.clone())
                        .with("requirement", r.ir.clone())
                        .with("reason", "the requirement waits"),
                );
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    drop(links);
    FrozenView {
        snapshot: view,
        waiting,
    }
}
