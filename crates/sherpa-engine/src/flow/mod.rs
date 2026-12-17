//! The flow record (08 FS-FLOW-01, FS-FLOW-03), with only the fields the interview phases need:
//! what the flow was started for, by whom and when, the brief it writes, the brief confirmation
//! (05 FS-BRIEF-26) and the flow's own questions (FS-FLOW-12). M8 extends it with the IR, gate and
//! apply fields. Its packets are the files under `.sherpa/changes/CH-<uuid>/packets/`, the links it
//! opened are the links of the chain whose `flow` names it: neither is copied here, so a stop
//! between two writes never leaves the record behind what it would repeat.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId, Timestamp};
use sherpa_brief::LinkId;
use sherpa_brief::write::WriteError;

use crate::gate::CHANGES_DIR;

/// A well-formed flow ID that names no flow of the project (FS-FLOW-01, exit 2).
pub const UNKNOWN: RuleId = RuleId::new("flow/unknown");
/// A flow record that does not read (exit 1).
pub const UNREADABLE: RuleId = RuleId::new("flow/unreadable");

/// The format of the flow record, written `sherpa: "1.0"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Format {
    /// Format 1.0.
    #[default]
    #[serde(rename = "1.0")]
    V1,
}

/// The record kind, written `record: flow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FlowMarker {
    /// The only value.
    #[default]
    #[serde(rename = "flow")]
    Flow,
}

/// What a flow was started for (FS-FLOW-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// A new app.
    Create,
    /// A change of an app's specification.
    Spec,
}

/// How a flow entered (FS-FLOW-02); only the interview's entries are built so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Entry {
    /// A creation flow's interview.
    Interview,
    /// A new feature of an existing app.
    Feature,
}

/// The state of a flow (FS-FLOW-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Running.
    Open,
    /// Parked by a person.
    Parked,
    /// Living in a worktree.
    Elsewhere,
    /// Applied.
    Done,
    /// Closed without applying.
    Closed,
}

/// The brief confirmation (05 FS-BRIEF-26): the brief hash a person readied, on which packet, by
/// which ready turn of which link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Confirmed {
    /// The confirmed brief hash.
    pub brief: Hash,
    /// The packet the person was shown.
    pub packet: Hash,
    /// The ready turn.
    pub turn: u32,
    /// The link that holds it.
    pub link: LinkId,
}

/// Who asks one of the flow's own questions (FS-FLOW-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// A model-only loop reached its bound (11 FS-MODEL-32).
    Cap,
}

/// A person's answer to one of the flow's questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answered {
    /// The words.
    pub text: String,
    /// The act's author.
    pub author: String,
    /// When it was given.
    pub at: Timestamp,
}

/// One of the flow's own questions, kept in its record (FS-FLOW-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// Its ID, `Q-<uuid>`.
    pub id: RecordId,
    /// Who asks.
    pub by: Source,
    /// What it is about: the link whose step reached its bound.
    pub subject: LinkId,
    /// The step that asks, as its label's area and kind (`brief.merge`).
    pub step: String,
    /// The bound's name in `limits`.
    pub limit: String,
    /// The bound's value.
    pub bound: u32,
    /// The question in words.
    pub question: String,
    /// The person's answer, once given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answered>,
}

/// The flow record `.sherpa/changes/CH-<uuid>.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowRecord {
    /// `"1.0"`.
    pub sherpa: Format,
    /// `flow`.
    pub record: FlowMarker,
    /// The flow ID.
    pub id: RecordId,
    /// The request, in the person's words.
    pub title: String,
    /// What it was started for.
    pub kind: Kind,
    /// How it entered.
    pub entry: Entry,
    /// When it opened: the time of the start act.
    pub opened: Timestamp,
    /// Who started it.
    pub author: String,
    /// Its state.
    pub state: State,
    /// The brief it writes.
    pub brief: String,
    /// The brief confirmation, once given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<Confirmed>,
    /// Whether the IR writer made its first call: from then on the brief changes only when sherpa
    /// asks (FS-BRIEF-38). Set by the IR phase.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ir_started: bool,
    /// The flow's own questions, in the order they were asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<Question>,
}

impl FlowRecord {
    /// The flow's questions no person has answered.
    pub fn open_questions(&self) -> impl Iterator<Item = &Question> {
        self.questions.iter().filter(|q| q.answer.is_none())
    }
}

/// The project-relative path of the record of flow `id`.
#[must_use]
pub fn record_path(id: &RecordId) -> String {
    format!("{CHANGES_DIR}/{id}.yaml")
}

/// Why a flow record could not be read.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    /// No record has this ID (`flow/unknown`, exit 2).
    #[error("no flow {0}")]
    Unknown(RecordId),
    /// The record does not read or is not canonical (exit 1).
    #[error("the flow record does not read: {}", .0.rule)]
    Unreadable(Box<Diagnostic>),
}

impl RecordError {
    /// The diagnostic of the error.
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        match self {
            Self::Unknown(id) => Diagnostic::error(UNKNOWN).with("flow", id.to_string()),
            Self::Unreadable(d) => (**d).clone(),
        }
    }
}

/// Reads the record of flow `id` in the project at `root`; a read.
///
/// # Errors
///
/// [`RecordError::Unknown`] when there is no such record, [`RecordError::Unreadable`] when it does
/// not read, does not have the record's shape or is not in canonical form.
pub fn read(root: &Path, id: &RecordId) -> Result<FlowRecord, RecordError> {
    let path = record_path(id);
    let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
        return Err(RecordError::Unknown(*id));
    };
    let unreadable = |reason: String| {
        RecordError::Unreadable(Box::new(
            Diagnostic::error(UNREADABLE)
                .at(path.clone(), None)
                .with("reason", reason),
        ))
    };
    let source = sherpa_text::read(&text, &path);
    if let Some(d) = source.diagnostics.first() {
        return Err(RecordError::Unreadable(Box::new(d.clone())));
    }
    let data = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
    let record: FlowRecord = serde_json::from_value(data).map_err(|e| unreadable(e.to_string()))?;
    if sherpa_brief::write::to_text(&record).ok().as_deref() != Some(text.as_str()) {
        return Err(RecordError::Unreadable(Box::new(
            Diagnostic::error(sherpa_brief::load::NOT_CANONICAL).at(path, None),
        )));
    }
    Ok(record)
}

/// Writes `record` whole, in canonical form; writing the same bytes again changes nothing.
///
/// # Errors
///
/// [`WriteError`] when it cannot be encoded or written.
pub fn write(root: &Path, record: &FlowRecord) -> Result<(), WriteError> {
    let text = sherpa_brief::write::to_text(record)?;
    let path = root.join(record_path(&record.id));
    if std::fs::read(&path).is_ok_and(|b| b == text.as_bytes()) {
        return Ok(());
    }
    sherpa_store::write_atomic(&path, text.as_bytes())?;
    Ok(())
}

/// The records of every flow of the project, in ID order; records that do not read are left out.
#[must_use]
pub fn all(root: &Path) -> Vec<FlowRecord> {
    let Ok(entries) = std::fs::read_dir(root.join(CHANGES_DIR)) else {
        return Vec::new();
    };
    let mut ids: Vec<RecordId> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".yaml"))
                .and_then(|n| n.parse().ok())
        })
        .collect();
    ids.sort();
    ids.iter().filter_map(|id| read(root, id).ok()).collect()
}
