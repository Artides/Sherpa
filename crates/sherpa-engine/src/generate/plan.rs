//! The plan of a target (FS-GEN-12, FS-GEN-16): every unit with its key and state, the files to
//! remove, the unknown files and the waiting IR files. A read: no write, no model, no tool.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use globset::{GlobSet, GlobSetBuilder};
use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, RuleId, Severity};
use sherpa_ir::catalogue::Catalogue;
use sherpa_ir::link::link_generation;
use sherpa_ir::model::header::AssetFormat;
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;
use sherpa_pack::scope::Stamp;
use sherpa_pack::units::{Delivery, Project, Unit, plan_units, serialize};

use super::data;
use super::key::{Halves, Process, data_key, model_key, slice, template_key};
use super::lock::{self, Lock, LockEntry, Origin};
use super::view::frozen_view;

/// The state of a unit or file (FS-GEN-16), in the order the table decides them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// The lock has an entry; the file is gone.
    Missing,
    /// Never generated: no entry and no file.
    New,
    /// The body differs from the lock and a person declared the edit.
    InChange,
    /// The body differs from the lock with no declaration.
    Edited,
    /// A model unit whose body still holds the stub marker.
    Stub,
    /// A person unit whose record holds, validated under the plan's key.
    Person,
    /// A person unit whose key changed.
    NeedsRevalidation,
    /// Validated under the plan's key.
    Current,
    /// A model unit whose process half alone changed.
    Revalidate,
    /// Any other change of key.
    Stale,
    /// A file no unit plans and the lock does not record.
    Unknown,
}

impl State {
    /// Whether the state blocks a commit (drift exits 1).
    #[must_use]
    pub const fn blocks(self) -> bool {
        matches!(self, Self::Missing | Self::Edited | Self::Unknown)
    }

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::New => "new",
            Self::InChange => "in-change",
            Self::Edited => "edited",
            Self::Stub => "stub",
            Self::Person => "person",
            Self::NeedsRevalidation => "needs-revalidation",
            Self::Current => "current",
            Self::Revalidate => "revalidate",
            Self::Stale => "stale",
            Self::Unknown => "unknown",
        }
    }
}

/// What the plan needs besides the project's files.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// Every target of the project.
    pub targets: Vec<String>,
    /// Whether view tests are on for this target.
    pub view_tests: bool,
    /// The resolved `identity` and `project` settings of the target.
    pub values: BTreeMap<String, Value>,
    /// The implementer, for model units' process halves.
    pub process: Process,
    /// Paths (relative to the target's root) whose edit a person declared (`in-change`).
    pub declared: BTreeSet<String>,
}

/// One planned unit.
#[derive(Debug, Clone)]
pub struct Planned {
    /// The unit.
    pub unit: Unit,
    /// Its key.
    pub key: Hash,
    /// For a model unit, its halves.
    pub halves: Option<Halves>,
    /// For a program unit, the bytes generation writes (header line included).
    pub bytes: Option<Vec<u8>>,
    /// For a model unit, its rendered stub's body.
    pub stub: Option<String>,
    /// For a model unit, its slice (FS-GEN-10).
    pub slice: Option<Value>,
    /// Its state.
    pub state: State,
}

/// A file of the tree that no unit plans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stray {
    /// Its path, relative to the target's root.
    pub path: String,
    /// `edited` or `current` for a file the lock records (to remove), `unknown` otherwise.
    pub state: State,
}

/// The plan of one target.
#[derive(Debug, Default)]
pub struct Plan {
    /// The target.
    pub target: String,
    /// Every unit, in path order.
    pub units: Vec<Planned>,
    /// Files the lock records that no unit plans: generation removes them.
    pub removals: Vec<Stray>,
    /// Files neither planned nor recorded.
    pub unknown: Vec<String>,
    /// The IR files that wait, with why (`gen/waiting`).
    pub waiting: Vec<Diagnostic>,
    /// What refuses the plan (a pack, a lock, a collision): when any is an error, `units` is empty.
    pub diagnostics: Vec<Diagnostic>,
    /// The lock as read.
    pub lock: Option<Lock>,
}

impl Plan {
    /// Whether the plan is refused.
    #[must_use]
    pub fn refused(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}

/// The target's root, `generated/<target>/`.
#[must_use]
pub fn target_root(root: &Path, target: &str) -> PathBuf {
    root.join("generated").join(target)
}

/// Whether the unit's file carries a header line: a template or model unit whose path the pack's
/// read rule `sources` matches (FS-PACK-13).
#[must_use]
pub fn has_header(pack: &Pack, unit: &Unit) -> bool {
    unit.decl.writer != Writer::Data
        && regex::Regex::new(&pack.manifest.read.sources).is_ok_and(|r| r.is_match(&unit.path))
}

/// The body of a file: without its first line when the unit carries a header (FS-GEN-07).
#[must_use]
pub fn body(bytes: &[u8], header: bool) -> &[u8] {
    if !header {
        return bytes;
    }
    bytes
        .iter()
        .position(|b| *b == b'\n')
        .map_or(&[][..], |i| &bytes[i + 1..])
}

/// The header line of a unit with key `key` (FS-PACK-13).
///
/// # Errors
///
/// The render error, as a diagnostic.
pub fn header_line(pack: &Pack, unit: &Unit, key: &Hash) -> Result<String, Box<Diagnostic>> {
    let mut scope = unit.scope.clone();
    scope.stamp = Some(Stamp {
        ir: unit
            .ir
            .as_ref()
            .map_or_else(|| "project".to_owned(), |(i, _)| i.clone()),
        version: unit.ir.as_ref().map(|(_, v)| v.clone()),
        unit: unit.id.clone(),
        key: key.short(12),
        pack: format!("{}@{}", pack.manifest.target, pack.manifest.version),
    });
    pack.templates
        .render_inline(
            "pack.yaml#/header",
            &pack.manifest.header,
            &serialize(&scope),
        )
        .map(|h| h.trim_end_matches('\n').to_owned())
        .map_err(|e| Box::new(e.diagnostic(None).with("unit", unit.id.clone())))
}

/// The ignore globs of the pack and its delivery forms.
fn ignored(pack: &Pack) -> GlobSet {
    let mut b = GlobSetBuilder::new();
    let forms = [&pack.manifest.deliver.app, &pack.manifest.deliver.library];
    let globs = pack
        .manifest
        .ignore
        .iter()
        .chain(forms.into_iter().flatten().flat_map(|f| f.ignore.iter()));
    for g in globs {
        if let Ok(glob) = globset::GlobBuilder::new(g).literal_separator(true).build() {
            b.add(glob);
        }
    }
    b.build().unwrap_or_else(|_| {
        GlobSetBuilder::new()
            .build()
            .unwrap_or_else(|_| GlobSet::empty())
    })
}

/// Every file under the target's root, by relative path, that the pack does not ignore.
fn files_on_disk(dir: &Path, ignore: &GlobSet) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let Ok(rel) = path.strip_prefix(dir) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if ignore.is_match(&rel) {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else {
                out.insert(rel);
            }
        }
    }
    out
}

/// The languages of every strings asset of the frozen files, by asset ID.
fn catalogs(root: &Path, view: &Snapshot) -> BTreeMap<String, Catalogue> {
    let mut out = BTreeMap::new();
    for e in view.working.values() {
        for a in &e.ir.header().assets {
            if a.format == AssetFormat::Strings
                && let Ok(text) = std::fs::read_to_string(root.join(&a.path))
            {
                out.insert(a.meta.id.clone(), Catalogue::parse(&text));
            }
        }
    }
    out
}

/// The state of a planned unit (FS-GEN-16).
fn state_of(
    entry: Option<&LockEntry>,
    disk: Option<&[u8]>,
    header: bool,
    key: &Hash,
    halves: Option<&Halves>,
    stub_marker: Option<&str>,
    declared: bool,
) -> State {
    let Some(entry) = entry else {
        return if disk.is_some() {
            State::Edited
        } else {
            State::New
        };
    };
    let Some(bytes) = disk else {
        return State::Missing;
    };
    let content = Hash::of_bytes(body(bytes, header));
    if content != entry.content {
        return if declared {
            State::InChange
        } else {
            State::Edited
        };
    }
    if let Some(marker) = stub_marker
        && String::from_utf8_lossy(body(bytes, header)).contains(marker)
    {
        return State::Stub;
    }
    if entry.origin == Origin::Person {
        return if entry.validated_under == *key {
            State::Person
        } else {
            State::NeedsRevalidation
        };
    }
    if entry.validated_under == *key {
        return State::Current;
    }
    match (halves, entry.inputs) {
        (Some(h), Some(inputs)) if h.inputs == inputs => State::Revalidate,
        _ => State::Stale,
    }
}

/// Computes the plan of `target` for the project at `root` with `pack` (FS-GEN-12).
#[must_use]
pub fn plan(
    root: &Path,
    snapshot: &Snapshot,
    target: &str,
    pack: &Pack,
    settings: &Settings,
) -> Plan {
    let mut out = Plan {
        target: target.to_owned(),
        ..Plan::default()
    };
    let dir = target_root(root, target);
    out.lock = match lock::read(&dir, target) {
        Ok(l) => l,
        Err(d) => {
            out.diagnostics.push(*d);
            return out;
        }
    };
    let view = frozen_view(snapshot);
    out.waiting = view.waiting.values().cloned().collect();
    let ids = view.ids_for(target);
    let mut sink = Vec::new();
    let links = link_generation(&view.snapshot, &mut sink);
    let delivery = view
        .snapshot
        .working
        .iter()
        .filter(|(id, e)| ids.contains(id) && matches!(e.ir, sherpa_ir::IrFile::Composition(_)))
        .map(|(id, _)| (id.clone(), Delivery::App))
        .collect();
    let project = Project {
        snapshot: &view.snapshot,
        links: &links,
        files: ids
            .iter()
            .filter_map(|id| view.snapshot.working.get(id))
            .collect(),
        targets: settings.targets.clone(),
        view_tests: settings.view_tests,
        catalogs: catalogs(root, &view.snapshot),
        delivery,
        settings: settings.values.clone(),
        profiles: BTreeMap::new(),
    };
    let planned = plan_units(pack, &project);
    out.diagnostics.extend(planned.diagnostics);
    if out.refused() {
        return out;
    }
    let ignore = ignored(pack);
    let on_disk = files_on_disk(&dir, &ignore);
    let empty = BTreeMap::new();
    let recorded = out.lock.as_ref().map_or(&empty, |l| &l.files);
    for unit in planned.units {
        match keyed(root, &view.snapshot, &links, pack, &settings.process, unit) {
            Ok(mut p) => {
                let disk = std::fs::read(dir.join(&p.unit.path)).ok();
                let header = has_header(pack, &p.unit);
                let marker = (p.unit.decl.writer == Writer::Model)
                    .then_some(pack.manifest.stub_marker.as_str());
                p.state = state_of(
                    recorded.get(&p.unit.path),
                    disk.as_deref(),
                    header,
                    &p.key,
                    p.halves.as_ref(),
                    marker,
                    settings.declared.contains(&p.unit.path),
                );
                out.units.push(p);
            }
            Err(d) => out.diagnostics.push(*d),
        }
    }
    if out.refused() {
        out.units.clear();
        return out;
    }
    out.units.sort_by(|a, b| a.unit.path.cmp(&b.unit.path));
    let planned_paths: BTreeSet<&str> = out.units.iter().map(|p| p.unit.path.as_str()).collect();
    out.removals = removals(&dir, pack, recorded, &planned_paths);
    out.unknown = on_disk
        .into_iter()
        .filter(|p| {
            p != lock::LOCK && !planned_paths.contains(p.as_str()) && !recorded.contains_key(p)
        })
        .collect();
    out
}

/// The files the lock records that no unit plans, each `current` or `edited` against its entry,
/// or `missing` (FS-GEN-16, FS-GEN-26).
fn removals(
    dir: &Path,
    pack: &Pack,
    recorded: &BTreeMap<String, LockEntry>,
    planned: &BTreeSet<&str>,
) -> Vec<Stray> {
    let sources = regex::Regex::new(&pack.manifest.read.sources).ok();
    recorded
        .iter()
        .filter(|(path, _)| !planned.contains(path.as_str()))
        .map(|(path, entry)| {
            let state = match std::fs::read(dir.join(path)) {
                Err(_) => State::Missing,
                Ok(bytes) => {
                    let header = entry.writer != "data"
                        && sources.as_ref().is_some_and(|r| r.is_match(path));
                    if Hash::of_bytes(body(&bytes, header)) == entry.content {
                        State::Current
                    } else {
                        State::Edited
                    }
                }
            };
            Stray {
                path: path.clone(),
                state,
            }
        })
        .collect()
}

/// The key, halves and program bytes of one unit; its state is set by the caller.
fn keyed(
    root: &Path,
    view: &Snapshot,
    links: &sherpa_ir::link::Links<'_>,
    pack: &Pack,
    process: &Process,
    unit: Unit,
) -> Result<Planned, Box<Diagnostic>> {
    let projection = serialize(&unit.scope);
    let canonical = |e: sherpa_base::CanonicalError| {
        Box::new(
            Diagnostic::error(RuleId::new("gen/key"))
                .with("unit", unit.id.clone())
                .with("reason", e.to_string()),
        )
    };
    match unit.decl.writer {
        Writer::Template => {
            let key = template_key(pack, &unit, &projection).map_err(canonical)?;
            let name = unit.decl.template.clone().unwrap_or_default();
            let rendered = pack
                .templates
                .render_file(&name, &projection)
                .map_err(|e| {
                    Box::new(
                        e.diagnostic(pack.templates.source(&name))
                            .with("unit", unit.id.clone()),
                    )
                })?;
            let bytes = if has_header(pack, &unit) {
                format!("{}\n{rendered}", header_line(pack, &unit, &key)?).into_bytes()
            } else {
                rendered.into_bytes()
            };
            Ok(Planned {
                unit,
                key,
                halves: None,
                bytes: Some(bytes),
                stub: None,
                slice: None,
                state: State::New,
            })
        }
        Writer::Data => {
            let bytes = data::bytes(root, view, &unit)?;
            let kind = unit.decl.data.map_or("data", data::kind);
            let key = data_key(kind, &bytes).map_err(canonical)?;
            Ok(Planned {
                unit,
                key,
                halves: None,
                bytes: Some(bytes),
                stub: None,
                slice: None,
                state: State::New,
            })
        }
        Writer::Model => {
            let name = unit.decl.stub.clone().unwrap_or_default();
            let stub = pack
                .templates
                .render_file(&name, &projection)
                .map_err(|e| {
                    Box::new(
                        e.diagnostic(pack.templates.source(&name))
                            .with("unit", unit.id.clone()),
                    )
                })?;
            let (id, _) = unit.ir.clone().unwrap_or_default();
            let entry = view.working.get(&id);
            let element = unit.scope.element.as_ref();
            let sl = match (entry, element) {
                (Some(e), Some(el)) => slice(e, links, &el.path, &el.id),
                (Some(e), None) => slice(e, links, "", ""),
                _ => Value::Null,
            };
            let halves = model_key(pack, &unit, &sl, &stub, process).map_err(canonical)?;
            Ok(Planned {
                unit,
                key: halves.key,
                halves: Some(halves),
                bytes: None,
                stub: Some(stub),
                slice: Some(sl),
                state: State::New,
            })
        }
    }
}
