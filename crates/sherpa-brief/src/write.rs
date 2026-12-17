//! Writing the records in canonical form (FS-BRIEF-09, [01-records.md] FS-REC-05), whole and
//! atomically (FS-REC-15). A link is never edited: appending a turn rewrites the whole file with
//! every earlier turn as it was.

use std::path::Path;

use serde::Serialize;
use sherpa_base::{Diagnostic, RuleId};

use crate::Brief;
use crate::id::LinkId;
use crate::model::{Conventions, DecisionLog, Link, LinkKind, Turn, file_name};

/// The folder of briefs and links, relative to the project.
pub const BRIEFS_DIR: &str = ".sherpa/briefs";
/// The folder of decision logs, relative to the project.
pub const DECISIONS_DIR: &str = ".sherpa/decisions";
/// The conventions file, relative to the project.
pub const CONVENTIONS: &str = ".sherpa/conventions.yaml";

/// A turn whose number does not continue the link (`link/numbering`).
pub const LINK_NUMBERING: RuleId = RuleId::new("link/numbering");
/// A turn of a kind its writer may not write (`link/kind`).
pub const LINK_KIND: RuleId = RuleId::new("link/kind");
/// A turn given to a link that is not the last of the chain (FS-BRIEF-01).
pub const LINK_CLOSED: RuleId = RuleId::new("link/closed");

/// Why a record could not be written.
#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    /// The file system refused.
    #[error(transparent)]
    Store(#[from] sherpa_store::StoreError),
    /// The value has no JSON form.
    #[error("the record has no JSON form: {0}")]
    Json(#[from] serde_json::Error),
    /// The value has no YAML form.
    #[error(transparent)]
    Yaml(#[from] sherpa_text::WriteError),
    /// Reading the folder of links failed.
    #[error("reading {0}: {1}")]
    Io(String, std::io::Error),
    /// The turn was refused; nothing was written.
    #[error("the turn is refused under {}", .0.rule)]
    Refused(Box<Diagnostic>),
}

/// The canonical text of a record: its typed value written by the one YAML writer.
///
/// # Errors
///
/// [`WriteError`] when the value has no JSON or YAML form.
pub fn to_text<T: Serialize>(value: &T) -> Result<String, WriteError> {
    Ok(sherpa_text::to_yaml(&serde_json::to_value(value)?)?)
}

/// The project-relative path of brief `id`.
#[must_use]
pub fn brief_path(id: &str) -> String {
    format!("{BRIEFS_DIR}/{id}.brief.yaml")
}

/// The project-relative path of link `id` of `kind`.
#[must_use]
pub fn link_path(id: &LinkId, kind: LinkKind) -> String {
    format!("{BRIEFS_DIR}/{}", file_name(id, kind))
}

/// The project-relative path of the decision log of `brief`.
#[must_use]
pub fn decisions_path(brief: &str) -> String {
    format!("{DECISIONS_DIR}/{brief}.yaml")
}

fn write<T: Serialize>(root: &Path, path: &str, value: &T) -> Result<(), WriteError> {
    let text = to_text(value)?;
    sherpa_store::write_atomic(&root.join(path), text.as_bytes())?;
    Ok(())
}

/// Writes `brief` whole, in canonical form.
///
/// # Errors
///
/// [`WriteError`] when it cannot be encoded or written.
pub fn write_brief(root: &Path, brief: &Brief) -> Result<(), WriteError> {
    write(root, &brief_path(&brief.id), brief)
}

/// Writes `link` whole, in canonical form.
///
/// # Errors
///
/// [`WriteError`] when it cannot be encoded or written.
pub fn write_link(root: &Path, link: &Link) -> Result<(), WriteError> {
    write(root, &link_path(&link.id, link.kind), link)
}

/// Writes the decision log whole, in canonical form.
///
/// # Errors
///
/// [`WriteError`] when it cannot be encoded or written.
pub fn write_decisions(root: &Path, log: &DecisionLog) -> Result<(), WriteError> {
    write(root, &decisions_path(&log.brief), log)
}

/// Writes the conventions whole, in canonical form.
///
/// # Errors
///
/// [`WriteError`] when it cannot be encoded or written.
pub fn write_conventions(root: &Path, conventions: &Conventions) -> Result<(), WriteError> {
    write(root, CONVENTIONS, conventions)
}

/// Whether the turn may be appended to `link`: its number continues the link and its writer may
/// write its kind (FS-BRIEF-02, FS-BRIEF-08).
///
/// # Errors
///
/// The diagnostic that refuses it: `link/numbering` or `link/kind`.
pub fn check_append(link: &Link, turn: &Turn) -> Result<(), Box<Diagnostic>> {
    if turn.n != link.last() + 1 {
        return Err(Box::new(
            Diagnostic::error(LINK_NUMBERING)
                .with("link", link.id.to_string())
                .with("turn", turn.n.to_string())
                .with("expected", (link.last() + 1).to_string()),
        ));
    }
    if !turn.by.may_write(turn.kind()) {
        return Err(Box::new(
            Diagnostic::error(LINK_KIND)
                .with("link", link.id.to_string())
                .with("turn", turn.n.to_string()),
        ));
    }
    Ok(())
}

/// Appends `turn` to `link` and writes the link whole (FS-BRIEF-02): the earlier turns are written
/// as they were. A link that is not the last of its brief's chain on disk is closed (FS-BRIEF-01).
/// On a refusal nothing is written and `link` is unchanged.
///
/// # Errors
///
/// [`WriteError::Refused`] with `link/numbering`, `link/kind` or `link/closed`; other
/// [`WriteError`]s when the file cannot be written.
pub fn append_turn(root: &Path, link: &mut Link, turn: Turn) -> Result<(), WriteError> {
    check_append(link, &turn).map_err(WriteError::Refused)?;
    let later = crate::load::link_files(root, &link.brief)?
        .into_iter()
        .any(|(id, _)| id.n > link.id.n);
    if later {
        return Err(WriteError::Refused(Box::new(
            Diagnostic::error(LINK_CLOSED).with("link", link.id.to_string()),
        )));
    }
    let mut next = link.clone();
    next.turns.push(turn);
    write_link(root, &next)?;
    *link = next;
    Ok(())
}
