//! The trace from brief to elements (FS-WRITE-33): the matrix of 02 FS-IR-85, the only map writing
//! uses; exported for a flow's drafts to `.sherpa/reports/trace-<flow>.json` in canonical JSON.

use std::collections::BTreeSet;
use std::path::Path;

use sherpa_base::RecordId;
use sherpa_brief::Brief;
use sherpa_ir::project::Snapshot;
use sherpa_ir::trace::Matrix;

use crate::interview::InterviewError;

/// The folder of reports.
pub const REPORTS_DIR: &str = ".sherpa/reports";

/// The path of flow `id`'s trace export.
#[must_use]
pub fn path(id: &RecordId) -> String {
    format!("{REPORTS_DIR}/trace-{id}.json")
}

/// The matrix of the project's drafts against `brief`'s entries.
#[must_use]
pub fn matrix(snapshot: &Snapshot, brief: &Brief) -> Matrix {
    let ids: BTreeSet<String> = brief.entries().iter().map(|e| e.id().to_string()).collect();
    sherpa_ir::trace::matrix(snapshot, &ids)
}

/// The statements no draft element cites, for G2's coverage (FS-WRITE-33).
#[must_use]
pub fn uncited(snapshot: &Snapshot, brief: &Brief) -> Vec<String> {
    matrix(snapshot, brief).uncited_entries
}

/// Writes the matrix of the flow's drafts to its export, in canonical JSON (FS-WRITE-33). The
/// green-light packet is 08's; this is the export it calls.
///
/// # Errors
///
/// [`InterviewError`] when the project cannot be read or the file written.
pub fn export(root: &Path, id: &RecordId, brief: &Brief) -> Result<String, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    let text = sherpa_base::to_canonical_file(&matrix(&snapshot, brief))?;
    let p = path(id);
    sherpa_store::write_atomic(&root.join(&p), text.as_bytes())?;
    Ok(p)
}
