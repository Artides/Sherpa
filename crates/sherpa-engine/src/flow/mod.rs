//! The flow record (08 FS-FLOW-01, FS-FLOW-03), with only the fields the interview phases need:
//! what the flow was started for, by whom and when, the brief it writes, the brief confirmation
//! (05 FS-BRIEF-26) and the flow's own questions (FS-FLOW-12). M8 extends it with the IR, gate and
//! apply fields. Its packets are the files under `.sherpa/changes/CH-<uuid>/packets/`, the links it
//! opened are the links of the chain whose `flow` names it: neither is copied here, so a stop
//! between two writes never leaves the record behind what it would repeat.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId, Timestamp};
use sherpa_brief::write::WriteError;
use sherpa_brief::{EntryId, LinkId};
use sherpa_ir::Kind as IrKind;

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
/// which ready turn of which link, and the hashes it was carried to along verified clarify links
/// (06 FS-WRITE-09).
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
    /// The confirmation carried along clarify links, in order (FS-WRITE-09).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carried: Vec<Carried>,
}

impl Confirmed {
    /// The same confirmation without its carried items: what a ready turn gives.
    #[must_use]
    pub fn readied(&self) -> Self {
        Self {
            carried: Vec::new(),
            ..self.clone()
        }
    }
}

/// One carried item of the confirmation (FS-WRITE-09): the hash before the link's first merge,
/// the hash after its clean harmonise pass, the link, and the entries its merges changed, added
/// or withdrew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Carried {
    /// The confirmed hash it starts from.
    pub from: Hash,
    /// The hash it confirms.
    pub to: Hash,
    /// The clarify link.
    pub link: LinkId,
    /// The entries the link's merges changed, added or withdrew.
    pub changed: Vec<EntryId>,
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

/// What one of the flow's questions is about: the link or the IR kind whose step reached its
/// bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Subject {
    /// A link of the brief.
    Link(LinkId),
    /// A kind of IR file, or an IR file, by name.
    Ir(String),
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Link(l) => write!(f, "{l}"),
            Self::Ir(n) => f.write_str(n),
        }
    }
}

/// One of the flow's own questions, kept in its record (FS-FLOW-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// Its ID, `Q-<uuid>`.
    pub id: RecordId,
    /// Who asks.
    pub by: Source,
    /// What it is about: the link or the kind whose step reached its bound.
    pub subject: Subject,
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
    /// Where the writing of the IR stands (06).
    #[serde(default, skip_serializing_if = "Writing::is_empty")]
    pub writing: Writing,
}

/// The progress of the IR phase that no other record shows (06 FS-WRITE-03, FS-WRITE-12,
/// FS-WRITE-17, FS-WRITE-28, FS-WRITE-32).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Writing {
    /// The brief hashes whose pre-flight returned no ask after the filter: writing starts there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cleared: Vec<Hash>,
    /// The kinds whose turn ended, in the order they ended, with the files written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<KindTurn>,
    /// The kind's turn in progress: where each file's operations log stood when it started, so a
    /// turn run again after a stop recognises the operations it already recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<TurnMark>,
    /// The files whose scenarios the scenario writer added in this flow.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub scenarios: BTreeSet<String>,
}

impl Writing {
    /// Whether nothing was recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cleared.is_empty()
            && self.kinds.is_empty()
            && self.turn.is_none()
            && self.scenarios.is_empty()
    }

    /// Whether writing started: a pre-flight returned no ask.
    #[must_use]
    pub fn started(&self) -> bool {
        !self.cleared.is_empty()
    }

    /// The turn of `kind` that ended, if any.
    #[must_use]
    pub fn done(&self, kind: IrKind) -> Option<&KindTurn> {
        self.kinds.iter().rev().find(|k| k.kind == kind)
    }
}

/// A kind's turn that ended (FS-WRITE-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindTurn {
    /// The kind.
    pub kind: IrKind,
    /// The brief hash it was written on.
    pub brief: Hash,
    /// The files it wrote or changed, by IR ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// Where a kind's turn, or the scenario writer's step on one file, started (FS-WRITE-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnMark {
    /// The kind.
    pub kind: IrKind,
    /// The brief hash.
    pub brief: Hash,
    /// The file, for the scenario writer's step on it (FS-WRITE-28).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ir: Option<String>,
    /// The number of lines of each file's operations log at the start.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub logs: BTreeMap<String, usize>,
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
