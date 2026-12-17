//! Recording the drafts a step changes (FS-WRITE-13, FS-WRITE-31, FS-WRITE-32): each change is one
//! operation of [`sherpa_ir::ops`], appended before its file is written. A step run again after a
//! stop recognises the operations it already recorded (a turn's mark, then a cursor per file), and
//! an operation whose file was not written is finished before anything else.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use sherpa_base::Hash;
use sherpa_ir::hash::data_hash;
use sherpa_ir::ops::{
    By, Log, Operation, Provenance, in_model_order, log_path, record, working_path,
};
use sherpa_ir::project::Snapshot;

use crate::interview::InterviewError;

/// The lines of the operations log of `id`, complete lines only.
#[must_use]
pub fn log_of(root: &Path, id: &str) -> Log {
    let path = log_path(id);
    let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
    Log::parse(path, &text)
}

/// The number of lines of every working file's log: a turn's mark (FS-WRITE-32).
///
/// # Errors
///
/// [`InterviewError::Io`] when the IR folder cannot be read.
pub fn marks(root: &Path) -> Result<BTreeMap<String, usize>, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    Ok(snapshot
        .logs
        .iter()
        .map(|(id, log)| (id.clone(), log.lines.len()))
        .collect())
}

/// The data of the working file `id`, if it exists and loads.
#[must_use]
pub fn working_data(root: &Path, id: &str) -> Option<Value> {
    let path = working_path(id);
    let text = std::fs::read_to_string(root.join(&path)).ok()?;
    sherpa_ir::load::load(&text, &path).file?.to_json().ok()
}

/// Records changes of drafts for one step, recognising those a stopped run of the same step
/// already recorded.
pub struct Recorder<'a> {
    root: &'a Path,
    cursors: BTreeMap<String, usize>,
}

impl<'a> Recorder<'a> {
    /// A recorder from the logs' lengths at the step's start (`marks`; a file not named had no
    /// log).
    #[must_use]
    pub const fn new(root: &'a Path, marks: BTreeMap<String, usize>) -> Self {
        Self {
            root,
            cursors: marks,
        }
    }

    /// Moves the draft `id` to `after`, recorded as one operation `by`. Nothing is written when the
    /// log already holds, at this step's cursor, an operation to `after` (the step run again after
    /// a stop), or when the draft's data already is `after` (FS-WRITE-17: an unchanged file gets no
    /// operation). Returns whether an operation was appended.
    ///
    /// # Errors
    ///
    /// [`InterviewError::Ir`] when `after` is not a valid IR file (nothing is written) or a file
    /// cannot be written.
    pub fn apply(
        &mut self,
        id: &str,
        after: &Value,
        by: By,
        provenance: Provenance,
    ) -> Result<bool, InterviewError> {
        let after = in_model_order(after).unwrap_or_else(|| after.clone());
        let to = data_hash(&after)?;
        let log = log_of(self.root, id);
        let cursor = self.cursors.get(id).copied().unwrap_or(0);
        if let Some(Ok(op)) = log.lines.get(cursor)
            && op.to == to
        {
            self.cursors.insert(id.to_owned(), cursor + 1);
            return Ok(false);
        }
        let before = working_data(self.root, id);
        if before.as_ref().map(data_hash).transpose()? == Some(to) {
            return Ok(false);
        }
        record(self.root, id, before.as_ref(), &after, by, provenance)?;
        self.cursors.insert(id.to_owned(), log.lines.len() + 1);
        Ok(true)
    }
}

/// Finishes every operation whose file was not written (FS-WRITE-32): when a draft's data hash is
/// the `from` of the last operation of its log (or the file is missing and the operation starts a
/// new file), the operation is applied and the file written. Returns the files finished.
///
/// # Errors
///
/// [`InterviewError`] when a file cannot be read or written.
pub fn finish_dangling(root: &Path) -> Result<Vec<String>, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    let mut done = Vec::new();
    for (id, log) in &snapshot.logs {
        let Some(Ok(op)) = log.lines.last() else {
            continue;
        };
        if matches!(op.by, By::Freeze) {
            continue;
        }
        let current = snapshot.working.get(id).map(|e| &e.data);
        let current_hash: Option<Hash> = current.map(data_hash).transpose()?;
        if current_hash == Some(op.to) {
            continue;
        }
        let missing = !root.join(working_path(id)).exists();
        let starts = if missing {
            op.from.is_none()
        } else {
            current_hash == op.from
        };
        if !starts {
            continue;
        }
        write_result(root, id, op, current)?;
        done.push(id.clone());
    }
    Ok(done)
}

fn write_result(
    root: &Path,
    id: &str,
    op: &Operation,
    before: Option<&Value>,
) -> Result<(), InterviewError> {
    let data = op.apply(before)?;
    let data = in_model_order(&data).unwrap_or(data);
    let text = sherpa_text::to_yaml(&data).map_err(sherpa_ir::ops::OpError::from)?;
    sherpa_store::write_atomic(&root.join(working_path(id)), text.as_bytes())?;
    Ok(())
}
