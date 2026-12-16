//! Journaled applies (FS-REC-17): a multi-file change is staged, journaled, then put in place, so a
//! stop at any point leaves the project as it was before or as it is after.
//!
//! The caller holds the writer lock ([`crate::WriterLock`]) for the whole apply, and runs
//! [`finish`] before anything else it writes.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sherpa_base::Hash;

use crate::{StoreError, write_atomic};

/// The folder an apply stages in, relative to the project root.
pub const APPLY_DIR: &str = ".sherpa/apply";
const JOURNAL: &str = "journal.json";
const FORMAT: u32 = 1;

/// One file of an apply: its new bytes, or its removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Its path, relative to the project root, with `/` separators.
    pub path: String,
    /// Its new bytes; `None` removes it.
    pub bytes: Option<Vec<u8>>,
}

impl Change {
    /// A write of `bytes` at `path`.
    #[must_use]
    pub fn write(path: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            path: path.into(),
            bytes: Some(bytes.into()),
        }
    }

    /// The removal of `path`.
    #[must_use]
    pub fn remove(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            bytes: None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    format: u32,
    entries: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Entry {
    Write {
        path: String,
        hash: String,
        staged: String,
    },
    Remove {
        path: String,
    },
}

fn hash(bytes: &[u8]) -> String {
    Hash::of_bytes(bytes).short(64)
}

fn dir(root: &Path) -> PathBuf {
    root.join(APPLY_DIR)
}

/// Whether `path` is a plain relative path that stays in the project.
fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// Whether an apply is staged or journaled and not finished (`apply/pending` for a read).
#[must_use]
pub fn pending(root: &Path) -> bool {
    dir(root).exists()
}

/// Stages `changes` and writes the journal (steps 1 and 2): files that already hold their new bytes,
/// and removals of files that do not exist, are left out. Nothing outside `.sherpa/apply/` changes.
///
/// # Errors
///
/// [`StoreError::Io`] when a file cannot be read or written; a path that leaves the project is
/// refused as [`StoreError::Io`] with `InvalidInput`.
pub fn stage(root: &Path, changes: &[Change]) -> Result<(), StoreError> {
    let folder = dir(root);
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(StoreError::io("remove", &folder))?;
    }
    let mut entries = Vec::new();
    for (i, change) in changes.iter().enumerate() {
        if !inside(&change.path) {
            return Err(StoreError::Io {
                action: "stage",
                path: PathBuf::from(&change.path),
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "the path leaves the project",
                ),
            });
        }
        let target = root.join(&change.path);
        match &change.bytes {
            Some(bytes) => {
                if fs::read(&target).is_ok_and(|old| old == *bytes) {
                    continue;
                }
                let staged = format!("files/{i}");
                write_atomic(&folder.join(&staged), bytes)?;
                entries.push(Entry::Write {
                    path: change.path.clone(),
                    hash: hash(bytes),
                    staged,
                });
            }
            None => {
                if target.exists() {
                    entries.push(Entry::Remove {
                        path: change.path.clone(),
                    });
                }
            }
        }
    }
    let journal = Journal {
        format: FORMAT,
        entries,
    };
    let json = serde_json::to_vec(&journal).map_err(|source| StoreError::Json {
        path: folder.join(JOURNAL),
        line: 0,
        source,
    })?;
    write_atomic(&folder.join(JOURNAL), &json)
}

/// Finishes a pending apply (steps 3 and 4), at most `limit` entries when given: a journaled apply
/// is put in place in the journal's order, skipping a file that already has its new bytes; a staged
/// folder without a journal is removed. Returns whether there was anything to finish.
///
/// `limit` exists for crash tests, which stop an apply after some renames.
///
/// # Errors
///
/// [`StoreError::Io`] or [`StoreError::Json`] when the journal or a staged file cannot be read, or a
/// file cannot be put in place.
pub fn finish_at_most(root: &Path, limit: Option<usize>) -> Result<bool, StoreError> {
    let folder = dir(root);
    if !folder.exists() {
        return Ok(false);
    }
    let journal_path = folder.join(JOURNAL);
    let Ok(text) = fs::read(&journal_path) else {
        // Stopped before the journal: the project was never touched.
        fs::remove_dir_all(&folder).map_err(StoreError::io("remove", &folder))?;
        return Ok(true);
    };
    let journal: Journal = serde_json::from_slice(&text).map_err(|source| StoreError::Json {
        path: journal_path.clone(),
        line: 0,
        source,
    })?;
    for (done, entry) in journal.entries.iter().enumerate() {
        if limit.is_some_and(|n| done >= n) {
            return Ok(true);
        }
        match entry {
            Entry::Write {
                path,
                hash: h,
                staged,
            } => {
                let target = root.join(path);
                if fs::read(&target).is_ok_and(|b| hash(&b) == *h) {
                    continue;
                }
                let from = folder.join(staged);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(StoreError::io("create folder", parent))?;
                }
                fs::rename(&from, &target).map_err(StoreError::io("rename onto", &target))?;
            }
            Entry::Remove { path } => {
                let target = root.join(path);
                if target.exists() {
                    fs::remove_file(&target).map_err(StoreError::io("remove", &target))?;
                }
            }
        }
    }
    fs::remove_file(&journal_path).map_err(StoreError::io("remove", &journal_path))?;
    fs::remove_dir_all(&folder).map_err(StoreError::io("remove", &folder))?;
    Ok(true)
}

/// Finishes a pending apply, if any (see [`finish_at_most`]).
///
/// # Errors
///
/// As [`finish_at_most`].
pub fn finish(root: &Path) -> Result<bool, StoreError> {
    finish_at_most(root, None)
}

/// Applies `changes` whole: finishes any pending apply, stages, journals and puts every file in
/// place. The caller holds the writer lock and orders `changes` with the flow record first.
///
/// # Errors
///
/// As [`stage`] and [`finish`]. A failure after the journal leaves an apply that the next
/// [`finish`] completes.
pub fn apply(root: &Path, changes: &[Change]) -> Result<(), StoreError> {
    finish(root)?;
    stage(root, changes)?;
    finish(root).map(|_| ())
}
