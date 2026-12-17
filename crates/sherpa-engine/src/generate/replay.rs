//! Replay (FS-GEN-42): what `generate` would do, drift, the replay of every draft's chain and the
//! check of every stored oracle, with no model, no tool and no write. Passes only on nothing.

use std::path::Path;

use sherpa_base::{Diagnostic, RuleId};
use sherpa_ir::link::link;
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;
use sherpa_sem::oracle::{Oracle, check};
use sherpa_sem::scenarios::Prepared;

use super::drift::drift;
use super::lock;
use super::plan::{Plan, State, has_header, target_root};

fn difference(kind: &str, target: &str, path: &str) -> Diagnostic {
    Diagnostic::error(RuleId::new("replay/difference"))
        .with("kind", kind.to_owned())
        .with("target", target.to_owned())
        .with("path", path.to_owned())
}

/// What `generate` would do on one planned target: writes, removals, calls and checks.
#[must_use]
pub fn generation(root: &Path, plan: &Plan, pack: &Pack) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let t = &plan.target;
    let dir = target_root(root, t);
    for p in &plan.units {
        let path = &p.unit.path;
        match (p.unit.decl.writer, p.state) {
            (_, State::Current | State::Person) => {
                let on_disk = std::fs::read(dir.join(path)).unwrap_or_default();
                let header = has_header(pack, &p.unit);
                let restamp = header
                    && super::plan::header_line(pack, &p.unit, &p.key).is_ok_and(|line| {
                        let first = on_disk.split(|b| *b == b'\n').next().unwrap_or_default();
                        first != line.as_bytes()
                    });
                if restamp {
                    out.push(difference("restamp", t, path));
                }
            }
            (_, State::Revalidate | State::NeedsRevalidation) => {
                out.push(difference("check", t, path));
            }
            (Writer::Model, _) => out.push(difference("call", t, path)),
            _ => out.push(difference("write", t, path)),
        }
    }
    for s in &plan.removals {
        out.push(difference("remove", t, &s.path));
    }
    let would_change_lock = out
        .iter()
        .any(|d| d.params.get("kind").map(String::as_str) != Some("check"))
        || plan.units.iter().any(|p| {
            plan.lock
                .as_ref()
                .and_then(|l| l.files.get(&p.unit.path))
                .is_some_and(|e| e.version != p.unit.ir.as_ref().map(|(_, v)| v.clone()))
        })
        || plan.lock.is_none();
    if would_change_lock {
        out.push(difference("write", t, &lock::path(t)));
    }
    out
}

/// The draft chains that do not replay and the stored oracles that do not hold.
#[must_use]
pub fn records(root: &Path, snapshot: &Snapshot) -> Vec<Diagnostic> {
    let mut out = sherpa_ir::integrity::replay(snapshot);
    let mut sink = Vec::new();
    let links = link(snapshot, &mut sink);
    // The highest frozen version of each file: the one generation reads (FS-SEM-38). An earlier
    // version's oracles were checked while it was current; its providers may have moved since
    // (a rename's major version), so it is not computed again.
    for versions in snapshot.frozen.values() {
        if let Some((version, entry)) = versions.iter().next_back() {
            let id = &entry.ir.header().id;
            let prepared = Prepared::new(snapshot, &links, entry, Some(root));
            for oracle in Oracle::of(&entry.ir) {
                let rel = format!(".sherpa/{}", oracle.path(id, &version.to_string()));
                let stored = std::fs::read_to_string(root.join(&rel)).ok();
                match check(&prepared.program(), *oracle, &rel, stored.as_deref()) {
                    Ok(Some(d)) => out.push(d),
                    Ok(None) => {}
                    Err(e) => out.push(
                        Diagnostic::error(RuleId::new("oracle/compute"))
                            .at(&rel, None)
                            .with("reason", e.to_string()),
                    ),
                }
            }
        }
    }
    out
}

/// The replay of one target's plan: generation, drift and the records. Exit 0 when empty.
#[must_use]
pub fn replay(root: &Path, snapshot: &Snapshot, plan: &Plan, pack: &Pack) -> Vec<Diagnostic> {
    let mut out = generation(root, plan, pack);
    out.extend(drift(plan).diagnostics);
    out.extend(records(root, snapshot));
    out
}
