//! Writing a plan (FS-GEN-13, FS-GEN-15, FS-GEN-26): the files of every unit and the lock, in one
//! journaled apply, and the code hash of an IR on a target.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sherpa_base::{CanonicalError, Diagnostic, Hash, Hashed, RuleId, hash_of};
use sherpa_ir::IrFile;
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;
use sherpa_store::{Change, apply};

use super::lock::{self, FORMAT, Lock, LockEntry, Origin, PackRef, Provenance};
use super::plan::{Plan, Planned, State, body, has_header, header_line, target_root};

/// A model unit's body, as the implementer wrote it, with who wrote it.
#[derive(Debug, Clone)]
pub struct Written {
    /// The body, without a header line.
    pub body: String,
    /// Who wrote it.
    pub provenance: Provenance,
}

/// Why a plan could not be written.
#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    /// The plan is refused.
    #[error("the plan is refused")]
    Refused(Vec<Diagnostic>),
    /// A model unit has no body.
    #[error("no body for the model unit {0}")]
    NoBody(String),
    /// A value has no canonical form.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// The apply failed.
    #[error(transparent)]
    Store(#[from] sherpa_store::StoreError),
}

fn entry(p: &Planned, content: Hash, provenance: Option<Provenance>) -> LockEntry {
    let writer = match p.unit.decl.writer {
        Writer::Template => "template",
        Writer::Data => "data",
        Writer::Model => "model",
    };
    LockEntry {
        unit: p.unit.id.clone(),
        writer: writer.to_owned(),
        ir: p.unit.ir.as_ref().map(|(i, _)| i.clone()),
        version: p.unit.ir.as_ref().map(|(_, v)| v.clone()),
        key: p.key,
        validated_under: p.key,
        inputs: p.halves.map(|h| h.inputs),
        process: p.halves.map(|h| h.process),
        content,
        origin: Origin::Engine,
        rung: None,
        provenance,
    }
}

/// Writes every unit of `plan` that is not `current` and the lock, removing what the plan lists
/// for removal, in one journaled apply. Model units take their bodies from `bodies` (by path);
/// a `current` unit keeps its bytes and only gets the plan's header line.
///
/// # Errors
///
/// [`WriteError`] when the plan is refused, a model unit lacks a body or the apply fails.
pub fn commit(
    root: &Path,
    plan: &Plan,
    pack: &Pack,
    bodies: &BTreeMap<String, Written>,
) -> Result<Lock, WriteError> {
    let (changes, lock) = prepare(root, plan, pack, bodies)?;
    apply(root, &changes)?;
    Ok(lock)
}

/// The changes [`commit`] applies and the lock they write, for a caller that applies them with
/// more of its own.
///
/// # Errors
///
/// As [`commit`], short of the apply.
pub fn changes_and_lock(
    root: &Path,
    plan: &Plan,
    pack: &Pack,
    bodies: &BTreeMap<String, Written>,
) -> Result<(Vec<Change>, Lock), WriteError> {
    prepare(root, plan, pack, bodies)
}

/// The changes [`commit`] applies, for a caller that applies them with more of its own.
///
/// # Errors
///
/// As [`commit`], short of the apply.
pub fn changes(
    root: &Path,
    plan: &Plan,
    pack: &Pack,
    bodies: &BTreeMap<String, Written>,
) -> Result<Vec<Change>, WriteError> {
    prepare(root, plan, pack, bodies).map(|(c, _)| c)
}

fn prepare(
    root: &Path,
    plan: &Plan,
    pack: &Pack,
    bodies: &BTreeMap<String, Written>,
) -> Result<(Vec<Change>, Lock), WriteError> {
    if plan.refused() {
        return Err(WriteError::Refused(plan.diagnostics.clone()));
    }
    let dir = target_root(root, &plan.target);
    let prefix = format!("generated/{}/", plan.target);
    let mut changes = Vec::new();
    let mut files = BTreeMap::new();
    let previous = plan.lock.as_ref().map(|l| &l.files);
    for p in &plan.units {
        let header = has_header(pack, &p.unit);
        let line = if header {
            Some(header_line(pack, &p.unit, &p.key).map_err(|d| WriteError::Refused(vec![*d]))?)
        } else {
            None
        };
        let with_header = |b: &[u8]| -> Vec<u8> {
            line.as_ref().map_or_else(
                || b.to_vec(),
                |l| {
                    let mut out = format!("{l}\n").into_bytes();
                    out.extend_from_slice(b);
                    out
                },
            )
        };
        let old = previous.and_then(|f| f.get(&p.unit.path));
        // A held edit keeps its bytes and its entry: the flow that holds it decides what becomes
        // of it (08 FS-FLOW-39).
        if p.state == State::InChange {
            if let Some(old) = old {
                files.insert(p.unit.path.clone(), old.clone());
            }
            continue;
        }
        if p.state == State::Current
            && let Some(old) = old
        {
            if let Ok(bytes) = std::fs::read(dir.join(&p.unit.path)) {
                let restamped = with_header(body(&bytes, header));
                if restamped != bytes {
                    changes.push(Change::write(format!("{prefix}{}", p.unit.path), restamped));
                }
            }
            let mut kept = old.clone();
            kept.version = p.unit.ir.as_ref().map(|(_, v)| v.clone());
            files.insert(p.unit.path.clone(), kept);
            continue;
        }
        let (bytes, provenance) = match p.unit.decl.writer {
            Writer::Model => {
                let w = bodies
                    .get(&p.unit.path)
                    .ok_or_else(|| WriteError::NoBody(p.unit.id.clone()))?;
                (with_header(w.body.as_bytes()), Some(w.provenance.clone()))
            }
            _ => (p.bytes.clone().unwrap_or_default(), None),
        };
        let content = Hash::of_bytes(body(&bytes, header));
        // A person unit whose bytes the check passed on keeps them and its origin; its
        // `validatedUnder` moves (FS-GEN-37). A seed written again is the engine's.
        if let Some(old) = old.filter(|o| {
            o.origin == Origin::Person
                && o.content == content
                && matches!(p.state, State::Person | State::NeedsRevalidation)
        }) {
            let mut kept = old.clone();
            kept.validated_under = p.key;
            kept.version = p.unit.ir.as_ref().map(|(_, v)| v.clone());
            files.insert(p.unit.path.clone(), kept);
            if std::fs::read(dir.join(&p.unit.path)).ok().as_deref() != Some(bytes.as_slice()) {
                changes.push(Change::write(format!("{prefix}{}", p.unit.path), bytes));
            }
            continue;
        }
        let mut e = entry(p, content, provenance);
        if p.state == State::Revalidate
            && let Some(old) = previous.and_then(|f| f.get(&p.unit.path))
            && old.content == content
        {
            // Revalidated bytes keep the key they were written under (FS-GEN-25).
            e.key = old.key;
        }
        files.insert(p.unit.path.clone(), e);
        changes.push(Change::write(format!("{prefix}{}", p.unit.path), bytes));
    }
    for s in &plan.removals {
        changes.push(Change::remove(format!("{prefix}{}", s.path)));
    }
    let lock = Lock {
        format: FORMAT,
        target: plan.target.clone(),
        pack: PackRef {
            target: pack.manifest.target.clone(),
            version: pack.manifest.version.clone(),
            hash: pack.hash,
        },
        files,
    };
    let text = lock::bytes(&lock)?;
    let lock_path = lock::path(&plan.target);
    if std::fs::read(root.join(&lock_path)).ok().as_deref() != Some(text.as_bytes()) {
        changes.push(Change::write(lock_path, text.into_bytes()));
    }
    Ok((changes, lock))
}

#[derive(Serialize)]
struct CodeInput<'a> {
    units: Vec<(&'a str, Hash)>,
    native: Vec<(String, Hash)>,
}

impl Hashed for CodeInput<'_> {
    const PURPOSE: &'static str = "code/1";
}

/// Every file under `dir`, by path relative to `root`, with the hash of its bytes.
fn native_files(root: &Path, dir: &Path, out: &mut Vec<(String, Hash)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            native_files(root, &path, out);
        } else if let (Ok(bytes), Ok(rel)) = (std::fs::read(&path), path.strip_prefix(root)) {
            out.push((
                rel.to_string_lossy().replace('\\', "/"),
                Hash::of_bytes(&bytes),
            ));
        }
    }
}

/// The code hash of `id` on the lock's target (FS-GEN-15): its units' bodies in path order and,
/// for a port, the files of its implementation module; for a feature, its hook bodies in the
/// pack's hooks folder (FS-PACK-42).
///
/// # Errors
///
/// `gen/code-hash` when the IR has no unit in the lock.
pub fn code_hash(
    root: &Path,
    view: &Snapshot,
    pack: &Pack,
    lock: &Lock,
    id: &str,
) -> Result<Hash, Box<Diagnostic>> {
    let units: Vec<(&str, Hash)> = lock
        .files
        .iter()
        .filter(|(_, e)| e.ir.as_deref() == Some(id))
        .map(|(p, e)| (p.as_str(), e.content))
        .collect();
    if units.is_empty() {
        return Err(Box::new(
            Diagnostic::error(RuleId::new("gen/code-hash"))
                .with("ir", id.to_owned())
                .with("target", lock.target.clone()),
        ));
    }
    let mut native = Vec::new();
    match view.working.get(id).map(|e| &e.ir) {
        Some(IrFile::Port(port)) => {
            if let Some(i) = port.body.implementations.get(&lock.target) {
                native_files(root, &root.join(&i.module), &mut native);
            }
        }
        Some(IrFile::Feature(feature)) => {
            // One file per hook, named after it, in the pack's folder for the feature (FS-PACK-42).
            if let Some(dir) = pack.hooks_dir(id) {
                let mut all = Vec::new();
                native_files(root, &root.join(&dir), &mut all);
                native.extend(all.into_iter().filter(|(path, _)| {
                    let stem = Path::new(path)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned());
                    feature
                        .body
                        .hooks
                        .iter()
                        .any(|h| Some(&h.meta.id) == stem.as_ref())
                }));
            }
        }
        _ => {}
    }
    native.sort();
    hash_of(&CodeInput { units, native }).map_err(|e| {
        Box::new(Diagnostic::error(RuleId::new("gen/code-hash")).with("reason", e.to_string()))
    })
}
