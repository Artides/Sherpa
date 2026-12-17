//! The reference app, Lend, as a project: copied from the IR fixture, every file written by the
//! engine, frozen in dependency order, with its stored oracles written (FS-SEM-38).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sherpa_ir::check::Context;
use sherpa_ir::hash::content_hash;
use sherpa_ir::lifecycle::{LifecycleError, bump, freeze};
use sherpa_ir::link::link;
use sherpa_ir::load::load;
use sherpa_ir::ops::{By, OpError, Provenance, record};
use sherpa_ir::project::Snapshot;
use sherpa_ir::version::Level;
use sherpa_sem::oracle::{Oracle, compute};
use sherpa_sem::scenarios::Prepared;

/// The time every recorded act of the fixture carries.
pub const AT: &str = "2027-01-02T03:04:05Z";

/// Why the fixture could not be made.
#[derive(Debug, thiserror::Error)]
pub enum LendError {
    /// Reading or writing a file failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// Recording an operation failed.
    #[error(transparent)]
    Op(#[from] OpError),
    /// A freeze was refused.
    #[error("freezing {0}: {1}")]
    Freeze(String, LifecycleError),
    /// A file did not load.
    #[error("{0} does not load")]
    Load(String),
    /// Some file could never be frozen: its providers never were.
    #[error("these files cannot be frozen: {0:?}")]
    Stuck(Vec<String>),
    /// An oracle could not be computed.
    #[error("the oracle of {0}: {1}")]
    Oracle(String, String),
}

/// The IR fixture's folder.
#[must_use]
pub fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherpa-ir/tests/fixtures/lend")
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()))?;
        } else {
            fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

fn provenance() -> Provenance {
    Provenance {
        role: Some("ir-writer".into()),
        model: None,
        run: Some("CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f".into()),
        at: Some(AT.into()),
    }
}

/// The context freezes are checked in.
#[must_use]
pub fn context(root: &Path) -> Context {
    Context {
        root: Some(root.to_owned()),
        brief: Some(
            ["R", "G", "X", "N", "A"]
                .iter()
                .flat_map(|k| (1..=40).map(move |i| format!("{k}-{i}")))
                .collect(),
        ),
        targets: Some(["ios", "android"].map(str::to_owned).into()),
        ..Context::default()
    }
}

/// Writes Lend into `root`: catalogues and tokens copied, every IR file written by the engine.
///
/// # Errors
///
/// [`LendError`] when a file cannot be read, loaded or recorded.
pub fn write(root: &Path) -> Result<(), LendError> {
    write_with(root, |_, _| {})
}

/// As [`write`], with `edit` applied to each file's data (by ID) before it is recorded.
///
/// # Errors
///
/// As [`write`].
pub fn write_with(root: &Path, edit: impl Fn(&str, &mut Value)) -> Result<(), LendError> {
    for folder in ["strings", "tokens"] {
        copy_dir(&fixture().join(folder), &root.join(folder))?;
    }
    let ir = fixture().join(".sherpa/ir");
    let mut names: Vec<String> = fs::read_dir(&ir)?
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| Path::new(n).extension().is_some_and(|e| e == "yaml"))
        .collect();
    names.sort();
    for name in names {
        let text = fs::read_to_string(ir.join(&name))?;
        let mut data = load(&text, &name)
            .file
            .ok_or_else(|| LendError::Load(name.clone()))?
            .to_json()
            .map_err(|_| LendError::Load(name.clone()))?;
        let id = name.trim_end_matches(".yaml");
        edit(id, &mut data);
        record(root, id, None, &data, By::Write, provenance())?;
    }
    Ok(())
}

/// Freezes every draft of the project at `root`, providers first.
///
/// # Errors
///
/// [`LendError`] when a freeze is refused or some file can never be frozen.
pub fn freeze_all(root: &Path) -> Result<(), LendError> {
    let mut done: BTreeSet<String> = BTreeSet::new();
    loop {
        let snapshot = Snapshot::read(root)?;
        let ready: Vec<String> = snapshot
            .working
            .iter()
            .filter(|(id, e)| {
                !done.contains(*id)
                    && e.ir.header().status != sherpa_ir::model::Status::Frozen
                    && e.ir.header().requires.iter().all(|r| done.contains(&r.ir))
            })
            .map(|(id, _)| id.clone())
            .collect();
        let left: Vec<String> = snapshot
            .working
            .iter()
            .filter(|(id, e)| {
                !done.contains(*id) && e.ir.header().status != sherpa_ir::model::Status::Frozen
            })
            .map(|(id, _)| id.clone())
            .collect();
        if left.is_empty() {
            return Ok(());
        }
        let Some(id) = ready.first() else {
            return Err(LendError::Stuck(left));
        };
        freeze_one(root, &snapshot, id)?;
        done.insert(id.clone());
    }
}

fn freeze_one(root: &Path, snapshot: &Snapshot, id: &str) -> Result<(), LendError> {
    let shown = content_hash(&snapshot.working[id].data)
        .map_err(|e| LendError::Oracle(id.to_owned(), e.to_string()))?;
    freeze(
        root,
        snapshot,
        &context(root),
        id,
        "A-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f",
        AT,
        &shown,
    )
    .map_err(|e| LendError::Freeze(id.to_owned(), e))?;
    Ok(())
}

/// Bumps the frozen `id` at `level` into a draft and applies `change` to it, recorded as a
/// revision: a draft the frozen view does not see.
///
/// # Errors
///
/// [`LendError`] when the bump or the record fails.
pub fn draft_version(
    root: &Path,
    id: &str,
    level: Level,
    change: impl FnOnce(&mut Value),
) -> Result<(), LendError> {
    let snapshot = Snapshot::read(root)?;
    bump(root, &snapshot, id, level, provenance())
        .map_err(|e| LendError::Freeze(id.to_owned(), e))?;
    let snapshot = Snapshot::read(root)?;
    let before = snapshot.working[id].data.clone();
    let mut after = before.clone();
    change(&mut after);
    if after != before {
        record(root, id, Some(&before), &after, By::Revise, provenance())?;
    }
    repin(root, id)
}

/// Writes the pins the linker expects into the draft `id`, as the IR writer does (FS-IR-66).
fn repin(root: &Path, id: &str) -> Result<(), LendError> {
    let snapshot = Snapshot::read(root)?;
    let pins = sherpa_ir::check::expected_pins(&snapshot, &context(root));
    let Some(pins) = pins.get(id) else {
        return Ok(());
    };
    let before = snapshot.working[id].data.clone();
    let mut after = before.clone();
    if let Some(Value::Array(reqs)) = after.get_mut("requires") {
        for r in reqs {
            let alias = r.get("as").and_then(Value::as_str).map(str::to_owned);
            if let (Some(alias), Value::Object(m)) = (alias, r)
                && let Some(pin) = pins.get(&alias)
            {
                let value = serde_json::to_value(pin)
                    .map_err(|e| LendError::Oracle(id.to_owned(), e.to_string()))?;
                m.insert("pinned".to_owned(), value);
            }
        }
    }
    if after != before {
        record(root, id, Some(&before), &after, By::Write, provenance())?;
    }
    Ok(())
}

/// As [`draft_version`], then freezes the draft and writes the stored oracles of every highest
/// frozen version.
///
/// # Errors
///
/// [`LendError`] as [`draft_version`], [`freeze_all`] and [`write_oracles`].
pub fn new_version(
    root: &Path,
    id: &str,
    level: Level,
    change: impl FnOnce(&mut Value),
) -> Result<(), LendError> {
    draft_version(root, id, level, change)?;
    let snapshot = Snapshot::read(root)?;
    freeze_one(root, &snapshot, id)?;
    write_oracles(root)
}

/// Writes the stored oracles of every frozen file's highest version (FS-SEM-38).
///
/// # Errors
///
/// [`LendError`] when an oracle cannot be computed or written.
pub fn write_oracles(root: &Path) -> Result<(), LendError> {
    let snapshot = Snapshot::read(root)?;
    let mut sink = Vec::new();
    let links = link(&snapshot, &mut sink);
    for (id, entry) in &snapshot.working {
        let version = entry.ir.header().version.to_string();
        let prepared = Prepared::new(&snapshot, &links, entry, Some(root));
        for oracle in Oracle::of(&entry.ir) {
            let text = compute(&prepared.program(), *oracle)
                .map_err(|e| LendError::Oracle(id.clone(), e.to_string()))?;
            let path = root.join(".sherpa").join(oracle.path(id, &version));
            sherpa_store::write_atomic(&path, text.as_bytes())
                .map_err(|e| LendError::Oracle(id.clone(), e.to_string()))?;
        }
    }
    Ok(())
}

/// A temporary project holding Lend frozen, with its stored oracles.
///
/// # Errors
///
/// [`LendError`] as [`write`], [`freeze_all`] and [`write_oracles`].
pub fn frozen() -> Result<tempfile::TempDir, LendError> {
    frozen_with(|_, _| {})
}

/// As [`frozen`], with `edit` applied to each file's data before it is recorded.
///
/// # Errors
///
/// As [`frozen`].
pub fn frozen_with(edit: impl Fn(&str, &mut Value)) -> Result<tempfile::TempDir, LendError> {
    let dir = tempfile::tempdir()?;
    write_with(dir.path(), edit)?;
    freeze_all(dir.path())?;
    write_oracles(dir.path())?;
    Ok(dir)
}
