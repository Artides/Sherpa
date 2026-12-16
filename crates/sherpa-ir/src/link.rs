//! The linker: each requirement of each working file resolves to one version of its provider
//! (FS-IR-61…65).

use std::collections::{BTreeMap, BTreeSet};

use sherpa_base::Diagnostic;

use crate::model::{IrFile, Kind, Status};
use crate::names::nameables;
use crate::project::{Entry, Snapshot};
use crate::report::{Sink, join};
use crate::version::Version;

/// One resolved requirement.
#[derive(Debug, Clone, Copy)]
pub struct Resolution<'s> {
    /// The provider at the version resolved.
    pub provider: &'s Entry,
    /// That version.
    pub version: Version,
    /// Whether it is a frozen copy (else the working draft).
    pub frozen: bool,
}

/// What the linker resolved: per working file, per alias.
#[derive(Debug, Default)]
pub struct Links<'s> {
    resolved: BTreeMap<String, BTreeMap<String, Resolution<'s>>>,
    failed: BTreeMap<String, BTreeSet<String>>,
}

impl<'s> Links<'s> {
    /// The resolution of `alias` in the file `id`.
    #[must_use]
    pub fn get(&self, id: &str, alias: &str) -> Option<Resolution<'s>> {
        self.resolved.get(id)?.get(alias).copied()
    }

    /// Whether the requirement `alias` of the file `id` failed to link: references through it report
    /// nothing more (FS-IR-05).
    #[must_use]
    pub fn failed(&self, id: &str, alias: &str) -> bool {
        self.failed.get(id).is_some_and(|f| f.contains(alias))
    }

    /// Every resolved requirement of the file `id`, by alias.
    #[must_use]
    pub fn of(&self, id: &str) -> Option<&BTreeMap<String, Resolution<'s>>> {
        self.resolved.get(id)
    }
}

/// Whether a file of kind `dependent` may require one of kind `provider` (FS-IR-62).
#[must_use]
pub const fn may_require(dependent: Kind, provider: Kind) -> bool {
    matches!(
        (dependent, provider),
        (Kind::Domain | Kind::Port, Kind::Domain)
            | (Kind::Feature, Kind::Domain | Kind::Port)
            | (Kind::Composition, Kind::Feature | Kind::Port | Kind::Domain)
    )
}

fn resolve<'s>(
    snapshot: &'s Snapshot,
    dependent: &IrFile,
    ir: &str,
    range: crate::Range,
    pinned: Option<Version>,
) -> Result<Resolution<'s>, &'static str> {
    let frozen = snapshot.frozen.get(ir);
    if dependent.header().status == Status::Frozen {
        let version = pinned.ok_or("ir/link/pin")?;
        let provider = frozen.and_then(|f| f.get(&version)).ok_or("ir/link/pin")?;
        return Ok(Resolution {
            provider,
            version,
            frozen: true,
        });
    }
    if let Some((version, provider)) =
        frozen.and_then(|f| f.iter().rev().find(|(v, _)| range.contains(**v)))
    {
        return Ok(Resolution {
            provider,
            version: *version,
            frozen: true,
        });
    }
    match snapshot.working.get(ir) {
        Some(provider) if range.contains(provider.ir.header().version) => Ok(Resolution {
            provider,
            version: provider.ir.header().version,
            frozen: false,
        }),
        Some(_) => Err("ir/link/version"),
        None if frozen.is_some() => Err("ir/link/version"),
        None if snapshot.invalid.contains(ir) => Err("ir/link/invalid-provider"),
        None => Err("ir/link/unknown-ir"),
    }
}

/// Links every working file of `snapshot`, reporting into `out`.
#[must_use]
pub fn link<'s>(snapshot: &'s Snapshot, out: &mut Vec<Diagnostic>) -> Links<'s> {
    let mut links = Links::default();
    for (id, entry) in &snapshot.working {
        let mut sink = Sink::new(&entry.path, entry.tree.as_ref(), out);
        let header = entry.ir.header();
        let own: BTreeSet<String> = nameables(&entry.ir).into_iter().map(|n| n.id).collect();
        let mut aliases = BTreeSet::new();
        let mut irs = BTreeSet::new();
        let mut resolved = BTreeMap::new();
        let mut failed = BTreeSet::new();
        for (i, req) in header.requires.iter().enumerate() {
            let at = join("/requires", i);
            if !aliases.insert(req.alias.as_str()) || own.contains(&req.alias) {
                sink.error("ir/link/alias", &join(&at, "as"), &[("alias", &req.alias)]);
                continue;
            }
            if !irs.insert(req.ir.as_str()) {
                sink.error("ir/link/alias", &join(&at, "ir"), &[("ir", &req.ir)]);
                continue;
            }
            match resolve(
                snapshot,
                &entry.ir,
                &req.ir,
                req.version,
                req.pinned.as_ref().map(|p| p.version),
            ) {
                Ok(r) => {
                    let kind = r.provider.ir.kind();
                    if may_require(header.kind, kind) {
                        resolved.insert(req.alias.clone(), r);
                    } else {
                        sink.error(
                            "ir/link/kind",
                            &join(&at, "ir"),
                            &[("dependent", header.kind.name()), ("provider", kind.name())],
                        );
                        failed.insert(req.alias.clone());
                    }
                }
                Err(rule) => {
                    sink.error(
                        rule,
                        &at,
                        &[("ir", &req.ir), ("range", &req.version.to_string())],
                    );
                    failed.insert(req.alias.clone());
                }
            }
        }
        for (i, name) in header.provides.iter().enumerate() {
            if !own.contains(name) {
                sink.error("ir/link/provides", &join("/provides", i), &[("name", name)]);
            }
        }
        if header.kind == Kind::Composition && !header.provides.is_empty() {
            sink.error("ir/link/provides", "/provides", &[]);
        }
        links.resolved.insert(id.clone(), resolved);
        links.failed.insert(id.clone(), failed);
    }
    report_cycles(snapshot, &links, out);
    links
}

fn report_cycles(snapshot: &Snapshot, links: &Links<'_>, out: &mut Vec<Diagnostic>) {
    let edges: BTreeMap<&str, Vec<&str>> = links
        .resolved
        .iter()
        .map(|(id, r)| {
            (
                id.as_str(),
                r.values()
                    .map(|res| res.provider.ir.header().id.as_str())
                    .collect(),
            )
        })
        .collect();
    let mut in_cycle = BTreeSet::new();
    for start in edges.keys() {
        // A file is in a cycle when it can reach itself.
        let mut seen = BTreeSet::new();
        let mut stack: Vec<&str> = edges.get(start).cloned().unwrap_or_default();
        while let Some(next) = stack.pop() {
            if next == *start {
                in_cycle.insert(*start);
                break;
            }
            if seen.insert(next) {
                stack.extend(edges.get(next).into_iter().flatten().copied());
            }
        }
    }
    for id in in_cycle {
        if let Some(entry) = snapshot.working.get(id) {
            Sink::new(&entry.path, entry.tree.as_ref(), out).error(
                "ir/link/cycle",
                "/requires",
                &[],
            );
        }
    }
}
