//! A link: one append-only transcript of the chain (FS-BRIEF-01, FS-BRIEF-02).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, Hashed, RecordId, Timestamp};

use super::{Format, LinkRecord};
use crate::id::{EntryId, LinkId, ProposalId};
use crate::topic::{OptionKind, Phase, Settled, Topic};

/// The kind of a link (FS-BRIEF-01).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum LinkKind {
    /// The functional phase.
    Functional,
    /// The architecture phase.
    Architecture,
    /// Questions of the IR writer.
    Clarify,
    /// A correction after architectural ready.
    Amendment,
}

impl LinkKind {
    /// The kind as written, the last part of the link's file name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Functional => "functional",
            Self::Architecture => "architecture",
            Self::Clarify => "clarify",
            Self::Amendment => "amendment",
        }
    }

    /// The interview phase the link holds, for the two phase kinds.
    #[must_use]
    pub const fn phase(self) -> Option<Phase> {
        match self {
            Self::Functional => Some(Phase::Functional),
            Self::Architecture => Some(Phase::Architecture),
            Self::Clarify | Self::Amendment => None,
        }
    }
}

/// A link file, `.sherpa/briefs/<brief>.<n>.<kind>.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    /// The format version, `"1.0"`.
    pub sherpa: Format,
    /// The record kind, `link`.
    pub record: LinkRecord,
    /// The link ID, `<brief>.<n>`.
    pub id: LinkId,
    /// The brief's ID.
    #[schemars(regex(pattern = r"^[a-z][a-z0-9-]*$"))]
    pub brief: String,
    /// The link's kind.
    pub kind: LinkKind,
    /// The flow that opened it.
    #[schemars(with = "String", regex(pattern = r"^CH-[0-9a-f-]{36}$"))]
    pub flow: RecordId,
    /// Its first turn number: 1 for link 1, otherwise one more than the last turn of the link before.
    #[schemars(range(min = 1))]
    pub from: u32,
    /// The turns, in order; only ever appended.
    pub turns: Vec<Turn>,
}

impl Link {
    /// The file name of the link, `<brief>.<n>.<kind>.yaml`.
    #[must_use]
    pub fn file_name(&self) -> String {
        file_name(&self.id, self.kind)
    }

    /// The number of its last turn, or `from - 1` when it has none.
    #[must_use]
    pub fn last(&self) -> u32 {
        self.turns
            .last()
            .map_or_else(|| self.from.saturating_sub(1), |t| t.n)
    }

    /// The turn numbered `n`, if this link holds it.
    #[must_use]
    pub fn turn(&self, n: u32) -> Option<&Turn> {
        let index = n.checked_sub(self.from)?;
        self.turns
            .get(usize::try_from(index).ok()?)
            .filter(|t| t.n == n)
    }

    /// The value hash of turns `from…last` (the chain item's `hash`, FS-BRIEF-03).
    ///
    /// # Errors
    ///
    /// [`sherpa_base::CanonicalError`] when a turn has no canonical form.
    pub fn hash_through(&self, last: u32) -> Result<Hash, sherpa_base::CanonicalError> {
        let turns: Vec<&Turn> = self.turns.iter().filter(|t| t.n <= last).collect();
        sherpa_base::hash_of(&LinkTurns(&turns))
    }
}

/// The file name of link `id` of `kind`.
#[must_use]
pub fn file_name(id: &LinkId, kind: LinkKind) -> String {
    format!("{id}.{}.yaml", kind.name())
}

/// Turns of a link, hashed for a chain item.
#[derive(Serialize)]
#[serde(transparent)]
struct LinkTurns<'a>(&'a [&'a Turn]);

impl Hashed for LinkTurns<'_> {
    const PURPOSE: &'static str = "link-turns/1";
}

/// Who wrote a turn (FS-BRIEF-02).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum By {
    /// A person, through an act.
    Developer,
    /// The interviewer role.
    Interviewer,
    /// The IR writer.
    IrWriter,
    /// The gate G1.
    G1,
    /// The harmonise pass.
    Harmonise,
    /// The reviser.
    Reviser,
    /// The judge.
    Judge,
    /// A program of the engine.
    Engine,
}

impl By {
    /// Whether this writer may write a turn of `kind` (`link/kind`, FS-BRIEF-08): a person writes
    /// the acts' turns; the interviewer questions and read-backs; every other writer questions.
    #[must_use]
    pub const fn may_write(self, kind: TurnKind) -> bool {
        use TurnKind as K;
        match self {
            Self::Developer => matches!(
                kind,
                K::Request
                    | K::Answer
                    | K::Review
                    | K::Ready
                    | K::Propose
                    | K::Accept
                    | K::Change
                    | K::Amendment
            ),
            Self::Interviewer => matches!(kind, K::Question | K::Readback),
            _ => matches!(kind, K::Question),
        }
    }
}

/// The kind of a turn, without its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TurnKind {
    /// The request that starts a flow.
    Request,
    /// A question.
    Question,
    /// A read-back of what was understood.
    Readback,
    /// A person's answer.
    Answer,
    /// The review act.
    Review,
    /// The ready act.
    Ready,
    /// The propose act.
    Propose,
    /// The accept act.
    Accept,
    /// A change of a proposal in the accept act.
    Change,
    /// An amendment.
    Amendment,
}

/// One numbered utterance of a link (FS-BRIEF-02). Its kind and the kind's fields are in `body`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    /// Its number, unique in the chain.
    #[schemars(range(min = 1))]
    pub n: u32,
    /// Who wrote it.
    pub by: By,
    /// Its kind and the kind's fields.
    #[serde(flatten)]
    pub body: TurnBody,
}

/// A turn's kind with its fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TurnBody {
    /// The request that starts a flow (FS-BRIEF-10).
    Request(Said),
    /// A question (FS-BRIEF-12).
    Question(Question),
    /// A read-back (FS-BRIEF-16).
    Readback(Readback),
    /// A person's answer (FS-BRIEF-14).
    Answer(Answer),
    /// The review act (FS-BRIEF-23).
    Review(Review),
    /// The ready act (FS-BRIEF-25).
    Ready(Ready),
    /// The propose act (FS-BRIEF-32).
    Propose(Said),
    /// The accept act (FS-BRIEF-36).
    Accept(Accept),
    /// One change of the accept act (FS-BRIEF-36).
    Change(Change),
    /// An amendment (FS-BRIEF-38).
    Amendment(Amendment),
}

impl Turn {
    /// The turn's kind.
    #[must_use]
    pub const fn kind(&self) -> TurnKind {
        match &self.body {
            TurnBody::Request(_) => TurnKind::Request,
            TurnBody::Question(_) => TurnKind::Question,
            TurnBody::Readback(_) => TurnKind::Readback,
            TurnBody::Answer(_) => TurnKind::Answer,
            TurnBody::Review(_) => TurnKind::Review,
            TurnBody::Ready(_) => TurnKind::Ready,
            TurnBody::Propose(_) => TurnKind::Propose,
            TurnBody::Accept(_) => TurnKind::Accept,
            TurnBody::Change(_) => TurnKind::Change,
            TurnBody::Amendment(_) => TurnKind::Amendment,
        }
    }

    /// The turn's text.
    #[must_use]
    pub fn text(&self) -> &str {
        match &self.body {
            TurnBody::Request(t) | TurnBody::Propose(t) => &t.text,
            TurnBody::Question(t) => &t.text,
            TurnBody::Readback(t) => &t.text,
            TurnBody::Answer(t) => &t.text,
            TurnBody::Review(t) => &t.text,
            TurnBody::Ready(t) => &t.text,
            TurnBody::Accept(t) => &t.text,
            TurnBody::Change(t) => &t.text,
            TurnBody::Amendment(t) => &t.text,
        }
    }

    /// Whether it is a turn of the person (`by: developer`).
    #[must_use]
    pub fn is_person(&self) -> bool {
        self.by == By::Developer
    }

    /// Whether an entry may rest on it (FS-BRIEF-04): a person's request, answer, accept, change or
    /// amendment.
    #[must_use]
    pub fn is_citable_person_turn(&self) -> bool {
        self.is_person()
            && matches!(
                self.kind(),
                TurnKind::Request
                    | TurnKind::Answer
                    | TurnKind::Accept
                    | TurnKind::Change
                    | TurnKind::Amendment
            )
    }

    /// The entries the turn names in `about` (an amendment's, or a question's that names brief
    /// entries); IR IDs a question may also name are left out.
    #[must_use]
    pub fn about_entries(&self) -> Vec<EntryId> {
        match &self.body {
            TurnBody::Amendment(a) => a.about.clone(),
            TurnBody::Question(q) => q.about.iter().filter_map(|a| a.parse().ok()).collect(),
            _ => Vec::new(),
        }
    }

    /// The question, when the turn is one.
    #[must_use]
    pub const fn as_question(&self) -> Option<&Question> {
        match &self.body {
            TurnBody::Question(q) => Some(q),
            _ => None,
        }
    }
}

/// A turn that is only words and its act's author: a request or a propose act.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    /// The words.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The act's author (FS-PRIN-11).
    #[schemars(length(min = 1))]
    pub author: String,
    /// When the act was given.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// The model's flag that the phase looks covered (FS-BRIEF-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Flag {
    /// Whether the model proposes moving on.
    pub propose: bool,
    /// Why.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

/// A question (FS-BRIEF-02, FS-BRIEF-12). It holds `topic` during an interview phase, or `about`
/// for a question during the IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    /// The question as written for the person, with its options numbered (FS-BRIEF-12).
    #[schemars(length(min = 1))]
    pub text: String,
    /// The topic of the open phase it asks about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<Topic>,
    /// Brief entries or IR IDs it is about.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
    /// The kinds of IR file or the IR elements the answer affects (an ask of the IR writer,
    /// 06 FS-WRITE-04).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affects: Vec<String>,
    /// The options, at most four texts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 4))]
    pub options: Vec<String>,
    /// The option sherpa proposes, word for word one of `options`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    /// What the person's last answer added, per topic (the interviewer's label).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settled: BTreeMap<Topic, Settled>,
    /// The interviewer's flag that the phase looks covered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag: Option<Flag>,
}

/// One point of a read-back (FS-BRIEF-16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// What was understood.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The person's turns it rests on.
    #[schemars(length(min = 1))]
    pub turns: Vec<u32>,
}

/// A read-back (FS-BRIEF-16).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Readback {
    /// The read-back as written for the person.
    #[schemars(length(min = 1))]
    pub text: String,
    /// Its points.
    #[schemars(length(min = 1))]
    pub points: Vec<Point>,
    /// What the person's last answer added, per topic.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settled: BTreeMap<Topic, Settled>,
}

/// A person's answer (FS-BRIEF-14).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// The person's text, as given.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The option's text, when the answer picked one by number or as the proposed one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chose: Option<String>,
    /// The act's author.
    #[schemars(length(min = 1))]
    pub author: String,
    /// When it was given.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// The review act (FS-BRIEF-23).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    /// The act's words.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The phase reviewed.
    pub phase: Phase,
    /// The act's author.
    #[schemars(length(min = 1))]
    pub author: String,
    /// When it was given.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// What a functional ready opens next (FS-BRIEF-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Then {
    /// Interview the architecture.
    Interview,
    /// Let the architect propose.
    Propose,
    /// The feature changes no architecture (new-feature flows only).
    Unchanged,
}

/// The ready act (FS-BRIEF-25).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    /// The act's words.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The phase readied.
    pub phase: Phase,
    /// The hash of the phase packet the person was shown.
    #[schemars(with = "String", regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub packet: Hash,
    /// What comes next, for a functional ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<Then>,
    /// The act's author.
    #[schemars(length(min = 1))]
    pub author: String,
    /// When it was given.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// The accept act (FS-BRIEF-36).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Accept {
    /// For each accepted proposal: its topic, the proposed option's text and its consequence.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The hash of the proposals packet.
    #[schemars(with = "String", regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub packet: Hash,
    /// The proposals accepted.
    #[schemars(length(min = 1))]
    pub accepts: Vec<ProposalId>,
    /// The act's author.
    #[schemars(length(min = 1))]
    pub author: String,
    /// When it was given.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// One change of the accept act (FS-BRIEF-36).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// The person's words, or the picked option quoted.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The proposal changed.
    pub proposal: ProposalId,
    /// The listed option picked by its number, when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<OptionKind>,
    /// The act's author.
    #[schemars(length(min = 1))]
    pub author: String,
    /// When it was given.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// An amendment (FS-BRIEF-38).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Amendment {
    /// The person's correction.
    #[schemars(length(min = 1))]
    pub text: String,
    /// The entries it corrects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<EntryId>,
    /// The act's author.
    #[schemars(length(min = 1))]
    pub author: String,
    /// When it was given.
    #[schemars(with = "String")]
    pub at: Timestamp,
}

impl TurnBody {
    /// The time of a person's act, when the turn is one.
    #[must_use]
    pub const fn at(&self) -> Option<Timestamp> {
        match self {
            Self::Request(t) | Self::Propose(t) => Some(t.at),
            Self::Answer(t) => Some(t.at),
            Self::Review(t) => Some(t.at),
            Self::Ready(t) => Some(t.at),
            Self::Accept(t) => Some(t.at),
            Self::Change(t) => Some(t.at),
            Self::Amendment(t) => Some(t.at),
            Self::Question(_) | Self::Readback(_) => None,
        }
    }
}
