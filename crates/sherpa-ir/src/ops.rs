//! Recorded operations: every change of an IR file is one line of its log, an RFC 6902 patch between
//! two data hashes, appended before the file is written (FS-IR-74…76).

use std::path::Path;

use json_patch::Patch;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{CanonicalError, Diagnostic, Hash, Severity};
use sherpa_store::StoreError;
use sherpa_text::WriteError;

use crate::hash::data_hash;
use crate::load::load;
use crate::model::{IrFile, Kind};
use crate::project::IR_DIR;

/// The folder of operation logs, relative to the project root.
pub const OPS_DIR: &str = ".sherpa/ir/operations";

/// What made an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// The IR writer's first write of a file.
    Write,
    /// A reviser's change.
    Revise,
    /// The scenario writer.
    Scenario,
    /// The linker writing pins.
    Link,
    /// An asset change.
    Asset,
    /// A bump opening the next version.
    Bump,
    /// A freeze.
    Freeze,
    /// A rename refactoring.
    Rename,
    /// A backport from code.
    Backport,
    /// A rebase moving a draft's requirements to new versions (08 FS-FLOW-57).
    Rebase,
    /// A closed flow's draft going back to its last frozen version (08 FS-FLOW-55).
    Revert,
}

/// Who and when, where it applies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Provenance {
    /// The model role.
    pub role: Option<String>,
    /// The model.
    pub model: Option<String>,
    /// The flow run.
    pub run: Option<String>,
    /// The time, RFC 3339.
    pub at: Option<String>,
}

/// One recorded operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    /// The data hash before; `None` for the first write of a file.
    pub from: Option<Hash>,
    /// The data hash after.
    pub to: Hash,
    /// The change, on the file's data.
    pub patch: Patch,
    /// What made it.
    pub by: By,
    /// The model role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The flow run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// Why an operation was not made or does not apply.
#[derive(Debug, thiserror::Error)]
pub enum OpError {
    /// The data has no canonical form.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
    /// The patch does not apply to the data.
    #[error("the patch does not apply: {0}")]
    Patch(#[from] json_patch::PatchError),
    /// The result's data hash is not the operation's `to`.
    #[error("the result's data hash is not {expected}")]
    Mismatch {
        /// The recorded `to`.
        expected: Hash,
    },
    /// The data was not the operation's `from`.
    #[error("the data is not the operation's starting point")]
    Stale,
    /// The result is not a valid IR file; nothing was written (FS-IR-74).
    #[error("the result is not a valid IR file")]
    Invalid(Vec<Diagnostic>),
    /// The data cannot be written as YAML.
    #[error(transparent)]
    Emit(#[from] WriteError),
    /// A file could not be written.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Operation {
    /// The operation that turns `before` (`None` for a new file) into `after`.
    ///
    /// # Errors
    ///
    /// [`OpError::Canonical`] when either has no canonical form.
    pub fn between(
        before: Option<&Value>,
        after: &Value,
        by: By,
        provenance: Provenance,
    ) -> Result<Self, OpError> {
        Ok(Self {
            from: before.map(data_hash).transpose()?,
            to: data_hash(after)?,
            patch: json_patch::diff(before.unwrap_or(&Value::Null), after),
            by,
            role: provenance.role,
            model: provenance.model,
            run: provenance.run,
            at: provenance.at,
        })
    }

    /// Applies the operation to `before` (`None` for a new file) and checks both hashes.
    ///
    /// # Errors
    ///
    /// [`OpError::Stale`] when `before` is not `from`, [`OpError::Patch`] when the patch does not apply,
    /// [`OpError::Mismatch`] when the result is not `to`.
    pub fn apply(&self, before: Option<&Value>) -> Result<Value, OpError> {
        let start = before.map(data_hash).transpose()?;
        if start != self.from {
            return Err(OpError::Stale);
        }
        let mut data = before.cloned().unwrap_or(Value::Null);
        json_patch::patch(&mut data, &self.patch)?;
        if data_hash(&data)? != self.to {
            return Err(OpError::Mismatch { expected: self.to });
        }
        Ok(data)
    }
}

/// The log of one file as read: each complete line, decoded or not.
#[derive(Debug, Clone, Default)]
pub struct Log {
    /// The log's path, relative to the project root.
    pub path: String,
    /// Each complete line, 1-based by position; a line that is not an operation holds its reason.
    pub lines: Vec<Result<Operation, String>>,
}

impl Log {
    /// Reads a log's text: complete lines only, a torn last line left out (FS-REC-09).
    #[must_use]
    pub fn parse(path: String, text: &str) -> Self {
        let complete = text.rfind('\n').map_or("", |end| &text[..=end]);
        let lines = complete
            .split('\n')
            .filter(|l| !l.is_empty())
            .map(|l| serde_json::from_str(l).map_err(|e| e.to_string()))
            .collect();
        Self { path, lines }
    }

    /// The operations of the current version: those after the last freeze (FS-IR-75).
    #[must_use]
    pub fn current(&self) -> &[Result<Operation, String>] {
        let start = self
            .lines
            .iter()
            .rposition(|l| l.as_ref().is_ok_and(|op| op.by == By::Freeze))
            .map_or(0, |i| i + 1);
        &self.lines[start..]
    }
}

/// `data` with its keys in the model's order, which the engine writes; `None` when it is not a file
/// of its kind.
#[must_use]
pub fn in_model_order(data: &Value) -> Option<Value> {
    let kind: Kind = serde_json::from_value(data.get("kind")?.clone()).ok()?;
    IrFile::from_json(kind, data.clone()).ok()?.to_json().ok()
}

/// The path of a file's log.
#[must_use]
pub fn log_path(id: &str) -> String {
    format!("{OPS_DIR}/{id}.jsonl")
}

/// The path of a working file.
#[must_use]
pub fn working_path(id: &str) -> String {
    format!("{IR_DIR}/{id}.yaml")
}

/// Records the change of the working file `id` from `before` (`None` for a new file) to `after`, then
/// writes it: the result is validated, the operation appended and synced, then the file replaced.
/// Returns the operation and the bytes written.
///
/// # Errors
///
/// [`OpError::Invalid`] when `after` is not a valid IR file (nothing is written); otherwise the store's
/// or the hash's error.
pub fn record(
    root: &Path,
    id: &str,
    before: Option<&Value>,
    after: &Value,
    by: By,
    provenance: Provenance,
) -> Result<(Operation, String), OpError> {
    let path = working_path(id);
    let loaded = load(&sherpa_text::to_yaml(after)?, &path);
    let errors: Vec<Diagnostic> = loaded
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    let Some(file) = loaded.file.filter(|_| errors.is_empty()) else {
        return Err(OpError::Invalid(errors));
    };
    // The data is written in the model's key order: the engine's one form of it (FS-IR-75).
    let after = file.to_json().map_err(|_| OpError::Invalid(Vec::new()))?;
    let text = sherpa_text::to_yaml(&after)?;
    let op = Operation::between(before, &after, by, provenance)?;
    sherpa_store::append_line(&root.join(log_path(id)), &op)?;
    sherpa_store::write_atomic(&root.join(&path), text.as_bytes())?;
    Ok((op, text))
}
