//! The decision log (FS-BRIEF-44) and the conventions (FS-BRIEF-45): append-only records whose
//! entries are superseded, never changed.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sherpa_base::{RecordId, RecordKind, Timestamp};

use super::{ConventionsRecord, DecisionsRecord, Format};
use crate::id::{ConventionId, EntryId};

/// The decision log of a brief, `.sherpa/decisions/<brief>.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DecisionLog {
    /// The format version, `"1.0"`.
    pub sherpa: Format,
    /// The record kind, `decisions`.
    pub record: DecisionsRecord,
    /// The brief whose log it is.
    #[schemars(regex(pattern = r"^[a-z][a-z0-9-]*$"))]
    pub brief: String,
    /// The decisions, oldest first.
    pub entries: Vec<Decision>,
    /// In a project that signs, the seal of each decision taken outside a flow
    /// (13-targets-release.md FS-REL-19; reading of 2026-12-18 (M10)): an act about
    /// `<brief>#decision:<D-id>` on the hash of the decision. Append-only like the decisions;
    /// empty, and not written, when the project does not sign.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub acts: Vec<sherpa_sign::Act>,
}

/// Where a decision was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DecisionSource {
    /// Stated in the brief.
    Brief,
    /// Taken while the IR was written.
    Spec,
    /// Taken by a person at a gate.
    Gate,
    /// Taken about the code.
    Code,
}

/// Which readers a decision is for (decision 0052).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    /// The IR's writers read it.
    Spec,
    /// Read only by writers of the elements it touches.
    Code,
}

/// One decision (FS-BRIEF-44).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    /// Its record ID, `D-<uuid>`.
    #[schemars(with = "String", regex(pattern = r"^D-[0-9a-f-]{36}$"))]
    pub id: RecordId,
    /// What a person reads beside the ID.
    #[schemars(length(min = 1))]
    pub title: String,
    /// The decision, in the person's words.
    #[schemars(length(min = 1))]
    pub decision: String,
    /// Where it was taken.
    pub source: DecisionSource,
    /// Which readers it is for.
    pub side: Side,
    /// The IR elements it touches, for the `code` side.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<String>,
    /// The statements it serves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirements: Vec<EntryId>,
    /// The open question (`Q-n`) or the question record (`Q-<uuid>`) it closes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^Q-([1-9][0-9]*|[0-9a-f-]{36})$"))]
    pub closes: Option<String>,
    /// The earlier decision it supersedes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>", regex(pattern = r"^D-[0-9a-f-]{36}$"))]
    pub supersedes: Option<RecordId>,
    /// The flow it was taken in; none for a brief's question answered outside a flow
    /// (14-protocol.md FS-PROTO-38, `source: gate`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>", regex(pattern = r"^CH-[0-9a-f-]{36}$"))]
    pub flow: Option<RecordId>,
    /// The person who took it.
    #[schemars(length(min = 1))]
    pub author: String,
    /// When.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// Why an entry cannot be appended to a log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppendError {
    /// The ID is not of the log's kind, or is already in the log.
    #[error("{0} is not a new ID of this log")]
    Id(String),
    /// `supersedes` names no earlier entry.
    #[error("{0} supersedes {1}, which is no earlier entry")]
    Supersedes(String, String),
}

impl DecisionLog {
    /// An empty log of `brief`.
    #[must_use]
    pub fn new(brief: impl Into<String>) -> Self {
        Self {
            sherpa: Format::V1,
            record: DecisionsRecord::Marker,
            brief: brief.into(),
            entries: Vec::new(),
            acts: Vec::new(),
        }
    }

    /// Appends `decision`; earlier entries never change (FS-BRIEF-44).
    ///
    /// # Errors
    ///
    /// [`AppendError`] when its ID is not a new decision ID or it supersedes no earlier entry.
    pub fn append(&mut self, decision: Decision) -> Result<(), AppendError> {
        if decision.id.kind() != RecordKind::Decision
            || self.entries.iter().any(|d| d.id == decision.id)
        {
            return Err(AppendError::Id(decision.id.to_string()));
        }
        if let Some(earlier) = decision.supersedes
            && !self.entries.iter().any(|d| d.id == earlier)
        {
            return Err(AppendError::Supersedes(
                decision.id.to_string(),
                earlier.to_string(),
            ));
        }
        self.entries.push(decision);
        Ok(())
    }

    /// The decision that closes `question` (`Q-n` or a question record ID), if any: a question is
    /// open while none does (FS-BRIEF-07).
    #[must_use]
    pub fn closing(&self, question: &str) -> Option<&Decision> {
        self.entries
            .iter()
            .find(|d| d.closes.as_deref() == Some(question))
    }
}

/// The conventions of a project, `.sherpa/conventions.yaml` (FS-BRIEF-45).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Conventions {
    /// The format version, `"1.0"`.
    pub sherpa: Format,
    /// The record kind, `conventions`.
    pub record: ConventionsRecord,
    /// The conventions, oldest first.
    pub entries: Vec<Convention>,
}

/// One convention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Convention {
    /// Its ID, `C-n`.
    pub id: ConventionId,
    /// The convention, in the person's words.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The decision recording the answer it was born from.
    #[schemars(with = "String", regex(pattern = r"^D-[0-9a-f-]{36}$"))]
    pub from: RecordId,
    /// When.
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// The convention it supersedes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<ConventionId>,
}

impl Default for Conventions {
    fn default() -> Self {
        Self {
            sherpa: Format::V1,
            record: ConventionsRecord::Marker,
            entries: Vec::new(),
        }
    }
}

impl Conventions {
    /// Adds a convention born from the answer recorded by decision `from`, and gives its ID: the
    /// next number (FS-BRIEF-45). Earlier entries never change.
    ///
    /// # Errors
    ///
    /// [`AppendError`] when `from` is not a decision ID or `supersedes` names no entry.
    pub fn add(
        &mut self,
        text: impl Into<String>,
        from: RecordId,
        at: Timestamp,
        supersedes: Option<ConventionId>,
    ) -> Result<ConventionId, AppendError> {
        if from.kind() != RecordKind::Decision {
            return Err(AppendError::Id(from.to_string()));
        }
        let id = ConventionId(self.entries.iter().map(|c| c.id.0).max().unwrap_or(0) + 1);
        if let Some(earlier) = supersedes
            && !self.entries.iter().any(|c| c.id == earlier)
        {
            return Err(AppendError::Supersedes(id.to_string(), earlier.to_string()));
        }
        self.entries.push(Convention {
            id,
            text: text.into(),
            from,
            at,
            supersedes,
        });
        Ok(id)
    }
}
