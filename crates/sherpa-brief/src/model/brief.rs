//! The brief: what a person asked for, as numbered entries traced to turns (FS-BRIEF-03…07).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, Hashed};

use super::{BriefRecord, Format, LinkKind};
use crate::id::{EntryId, LinkId, ProposalId, Section};
use crate::topic::{OptionKind, Topic};

/// The brief of one app, `.sherpa/briefs/<brief>.brief.yaml` (FS-BRIEF-03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Brief {
    /// The format version, `"1.0"`.
    pub sherpa: Format,
    /// The record kind, `brief`.
    pub record: BriefRecord,
    /// The brief ID, lowercase; the file's name.
    #[schemars(regex(pattern = r"^[a-z][a-z0-9-]*$"))]
    pub id: String,
    /// The app's name as a person reads it.
    #[schemars(length(min = 1))]
    pub title: String,
    /// One item per link the brief was written from, in chain order.
    #[schemars(length(min = 1))]
    pub chain: Vec<ChainItem>,
    /// The domain: a summary and the terms.
    pub domain: Domain,
    /// Results, `R-n`.
    #[schemars(length(min = 1))]
    pub results: Vec<Statement>,
    /// Guardrails, `G-n`, each with a criterion.
    pub guardrails: Vec<Measured>,
    /// Out of scope, `X-n`.
    pub out_of_scope: Vec<Statement>,
    /// Non-functional entries, `N-n`, each with a criterion.
    pub non_functional: Vec<Measured>,
    /// Architecture entries, `A-n`.
    pub architecture: Vec<ArchitectureEntry>,
    /// Open questions, `Q-n`.
    pub open_questions: Vec<OpenQuestion>,
    /// Entries withdrawn by the flow that added them.
    pub withdrawn: Vec<Withdrawn>,
}

impl Hashed for Brief {
    const PURPOSE: &'static str = "brief/1";
}

impl Brief {
    /// The brief hash: the value hash of its data (purpose `brief/1`).
    ///
    /// # Errors
    ///
    /// [`sherpa_base::CanonicalError`] when a value has no canonical form.
    pub fn hash(&self) -> Result<Hash, sherpa_base::CanonicalError> {
        sherpa_base::hash_of(self)
    }

    /// The file name, `<id>.brief.yaml`.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("{}.brief.yaml", self.id)
    }

    /// Every numbered entry, section by section, as a uniform view.
    #[must_use]
    pub fn entries(&self) -> Vec<EntryView<'_>> {
        let mut out = Vec::new();
        out.extend(self.results.iter().map(EntryView::Statement));
        out.extend(self.guardrails.iter().map(EntryView::Measured));
        out.extend(self.out_of_scope.iter().map(EntryView::Statement));
        out.extend(self.non_functional.iter().map(EntryView::Measured));
        out.extend(self.architecture.iter().map(EntryView::Architecture));
        out.extend(self.open_questions.iter().map(EntryView::OpenQuestion));
        out
    }

    /// The numbered entry `id`, if the brief holds it.
    #[must_use]
    pub fn entry(&self, id: EntryId) -> Option<EntryView<'_>> {
        self.entries().into_iter().find(|e| e.id() == id)
    }

    /// The IDs of the statements of the brief (`R`, `G`, `X`, `N`, `A`).
    #[must_use]
    pub fn statement_ids(&self) -> Vec<EntryId> {
        self.entries()
            .iter()
            .map(EntryView::id)
            .filter(|id| id.is_statement())
            .collect()
    }

    /// The next free number of `section`: one more than every ID it ever had, withdrawn ones
    /// included (FS-BRIEF-05).
    #[must_use]
    pub fn next_number(&self, section: Section) -> u32 {
        self.entries()
            .iter()
            .map(EntryView::id)
            .chain(self.withdrawn.iter().map(|w| w.id))
            .filter(|id| id.section == section)
            .map(|id| id.n)
            .max()
            .unwrap_or(0)
            + 1
    }
}

/// A numbered entry of any section, borrowed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EntryView<'a> {
    /// A result or an out-of-scope statement.
    Statement(&'a Statement),
    /// A guardrail or a non-functional entry.
    Measured(&'a Measured),
    /// An architecture entry.
    Architecture(&'a ArchitectureEntry),
    /// An open question.
    OpenQuestion(&'a OpenQuestion),
}

impl EntryView<'_> {
    /// The entry's ID.
    #[must_use]
    pub const fn id(&self) -> EntryId {
        match self {
            Self::Statement(e) => e.id,
            Self::Measured(e) => e.id,
            Self::Architecture(e) => e.id,
            Self::OpenQuestion(e) => e.id,
        }
    }

    /// Its words: the statement, or the question.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Statement(e) => &e.statement,
            Self::Measured(e) => &e.statement,
            Self::Architecture(e) => &e.statement,
            Self::OpenQuestion(e) => &e.question,
        }
    }

    /// The turns it cites.
    #[must_use]
    pub fn turns(&self) -> &[u32] {
        match self {
            Self::Statement(e) => &e.turns,
            Self::Measured(e) => &e.turns,
            Self::Architecture(e) => &e.turns,
            Self::OpenQuestion(e) => &e.turns,
        }
    }

    /// The link that added it.
    #[must_use]
    pub const fn added(&self) -> &LinkId {
        match self {
            Self::Statement(e) => &e.added,
            Self::Measured(e) => &e.added,
            Self::Architecture(e) => &e.added,
            Self::OpenQuestion(e) => &e.added,
        }
    }

    /// The link whose merge last set it.
    #[must_use]
    pub const fn link(&self) -> &LinkId {
        match self {
            Self::Statement(e) => &e.link,
            Self::Measured(e) => &e.link,
            Self::Architecture(e) => &e.link,
            Self::OpenQuestion(e) => &e.link,
        }
    }

    /// The entry as JSON, for comparing two versions of it.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Self::Statement(e) => serde_json::to_value(e),
            Self::Measured(e) => serde_json::to_value(e),
            Self::Architecture(e) => serde_json::to_value(e),
            Self::OpenQuestion(e) => serde_json::to_value(e),
        }
        .unwrap_or_default()
    }
}

/// One item of the chain (FS-BRIEF-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChainItem {
    /// The link.
    pub link: LinkId,
    /// Its kind.
    pub kind: LinkKind,
    /// The last turn read.
    #[schemars(range(min = 1))]
    pub last: u32,
    /// The value hash of the link's turns up to `last`.
    #[schemars(with = "String", regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub hash: Hash,
    /// Whether a person readied the link.
    pub ready: bool,
}

/// The domain section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Domain {
    /// What the app is about, in a few sentences.
    #[schemars(length(min = 1))]
    pub summary: String,
    /// The words of the domain, keyed by their term.
    #[schemars(length(min = 1))]
    pub terms: Vec<Term>,
}

/// A term of the domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    /// The term.
    #[schemars(length(min = 1))]
    pub term: String,
    /// What it means.
    #[schemars(length(min = 1))]
    pub definition: String,
    /// The turns it rests on.
    #[schemars(length(min = 1))]
    pub turns: Vec<u32>,
}

/// A result or an out-of-scope statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Statement {
    /// Its ID.
    pub id: EntryId,
    /// The statement.
    #[schemars(length(min = 1))]
    pub statement: String,
    /// The turns it rests on.
    #[schemars(length(min = 1))]
    pub turns: Vec<u32>,
    /// The link that added it.
    pub added: LinkId,
    /// The link whose merge last set it.
    pub link: LinkId,
}

/// A guardrail or a non-functional entry: a statement with a criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Measured {
    /// Its ID.
    pub id: EntryId,
    /// The statement.
    #[schemars(length(min = 1))]
    pub statement: String,
    /// How it is measured.
    pub criterion: Criterion,
    /// The turns it rests on.
    #[schemars(length(min = 1))]
    pub turns: Vec<u32>,
    /// The link that added it.
    pub added: LinkId,
    /// The link whose merge last set it.
    pub link: LinkId,
}

/// A measurable criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    /// What is measured.
    #[schemars(length(min = 1))]
    pub metric: String,
    /// How it compares.
    pub operator: Operator,
    /// The bound.
    pub value: serde_json::Number,
    /// The unit of `value`.
    #[schemars(length(min = 1))]
    pub unit: String,
}

/// A comparison of a criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Operator {
    /// Less than.
    #[serde(rename = "<")]
    Less,
    /// At most.
    #[serde(rename = "<=")]
    AtMost,
    /// Equal.
    #[serde(rename = "==")]
    Equal,
    /// At least.
    #[serde(rename = ">=")]
    AtLeast,
    /// More than.
    #[serde(rename = ">")]
    More,
}

/// An architecture entry (FS-BRIEF-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArchitectureEntry {
    /// Its ID.
    pub id: EntryId,
    /// Its architecture topic.
    pub topic: Topic,
    /// The choice.
    #[schemars(length(min = 1))]
    pub statement: String,
    /// What the choice means for the person who uses the app.
    #[schemars(length(min = 1))]
    pub consequence: String,
    /// The turns it rests on.
    #[schemars(length(min = 1))]
    pub turns: Vec<u32>,
    /// The link that added it.
    pub added: LinkId,
    /// The link whose merge last set it.
    pub link: LinkId,
    /// Who provides the port: on every `port` entry and no other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Owner>,
    /// Per target of the project, what is delivered: on a `delivery` entry.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forms: BTreeMap<String, DeliveryForm>,
    /// The proposal it was accepted from (FS-BRIEF-37).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<ProposalRef>,
}

/// Who provides a port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Owner {
    /// We write it.
    Us,
    /// A third party.
    ThirdParty,
    /// The platform.
    Platform,
}

/// What is delivered for one target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum DeliveryForm {
    /// An app to publish.
    App,
    /// A library for another app.
    Library,
}

/// The proposal an entry was accepted from, and the option kind accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProposalRef {
    /// The proposal.
    pub id: ProposalId,
    /// The option's kind.
    pub kind: OptionKind,
}

/// The gate that does not pass while a question is open.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum Gate {
    /// G1.
    G1,
    /// G2.
    G2,
    /// G3.
    G3,
    /// G4.
    G4,
    /// G5.
    G5,
}

/// An open question (FS-BRIEF-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpenQuestion {
    /// Its ID.
    pub id: EntryId,
    /// The question.
    #[schemars(length(min = 1))]
    pub question: String,
    /// Who is expected to answer, in words.
    #[schemars(length(min = 1))]
    pub owner: String,
    /// The gate that does not pass while it is open.
    pub closes_at: Gate,
    /// The answer sherpa would propose; it counts only when a person gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    /// Closed only by an answer in the person's own words.
    pub high_risk: bool,
    /// The statements it concerns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<EntryId>,
    /// The topic it leaves open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<Topic>,
    /// The turns it rests on.
    #[schemars(length(min = 1))]
    pub turns: Vec<u32>,
    /// The link that added it.
    pub added: LinkId,
    /// The link whose merge last set it.
    pub link: LinkId,
}

/// An entry withdrawn by the flow that added it (FS-BRIEF-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Withdrawn {
    /// Its ID, never used again.
    pub id: EntryId,
    /// Its words when withdrawn.
    #[schemars(length(min = 1))]
    pub statement: String,
    /// The turns that withdrew it.
    #[schemars(length(min = 1))]
    pub turns: Vec<u32>,
    /// The link whose merge withdrew it.
    pub link: LinkId,
}
