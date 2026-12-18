//! The interview (`docs/rewrite/spec/05-interview-brief.md`) as the steps and acts of a flow's
//! `interview` phase (08 FS-FLOW-15).
//!
//! Steps, each run by one `flow next` and each resumable: the interviewer's question or read-back
//! ([`ask`]), the review that writes the brief, runs G1 and stages the phase packet ([`review`]),
//! and the architect's proposals ([`propose`]). Acts, typed, each writing its turn before any
//! other effect and given again without writing twice ([`acts`]): start, answer, review, ready,
//! propose, accept and amend. Where the flow stands, who acts next and what is allowed is a pure
//! read ([`status`]); [`next`] runs exactly one machine step.

pub mod acts;
pub mod ask;
pub mod prompt;
pub mod propose;
pub mod review;
pub mod settings;
pub mod status;
pub mod view;

use std::path::Path;

use sherpa_base::{Clock, Diagnostic, IdSource, RecordId, RuleId};
use sherpa_brief::check::Context as BriefContext;
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::question::PlatformWords;
use sherpa_model::{Runner, Stop};

use crate::flow::{self, FlowRecord, RecordError};
use crate::gate::GateError;

pub use acts::{Accept, AcceptChange, Acted, Amend, Ready, answer, start};
pub use settings::Settings;
pub use status::{Act, Next, Phase as FlowPhase, Status, Waiting, status};

/// An act given where the flow's wait does not name it (08 FS-FLOW-11, exit 5).
pub const NOT_WAITING: RuleId = RuleId::new("flow/not-waiting");
/// A packet hash no packet of the flow had (FS-PRIN-09, exit 5).
pub const PACKET_UNSEEN: RuleId = RuleId::new("packet/unseen");
/// A person's text holds a leak (FS-BRIEF-15, exit 5).
pub const ANSWER_LEAK: RuleId = RuleId::new("answer/leak");

/// The points a test may stop a write at, as if the process were killed there (FS-BRIEF-42). A
/// stop leaves every file as the writes before it left them.
pub trait Failpoints: Send + Sync {
    /// Whether the process "dies" on reaching `point`.
    fn reached(&self, point: &'static str) -> bool;
}

/// No failpoint: the production value.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFailpoints;

impl Failpoints for NoFailpoints {
    fn reached(&self, _: &'static str) -> bool {
        false
    }
}

/// What the steps and acts of the interview need.
pub struct Env<'a> {
    /// The project.
    pub root: &'a Path,
    /// The model calls.
    pub runner: &'a Runner,
    /// Where new IDs are drawn.
    pub ids: &'a dyn IdSource,
    /// The clock acts read their time from.
    pub clock: &'a dyn Clock,
    /// The interview's settings.
    pub settings: &'a Settings,
    /// What the brief checks need from the project (its targets).
    pub context: &'a BriefContext,
    /// The platform words and names of the installed packs (FS-BRIEF-13).
    pub platform: &'a PlatformWords,
    /// What the installed packs let the architecture offer (FS-BRIEF-33).
    pub vocabulary: &'a Vocabulary,
    /// Where a test stops a write.
    pub failpoints: &'a dyn Failpoints,
    /// What the steps after Verify need: packs, tools, implementers (08 FS-FLOW-28). Without it
    /// the flow stops before staging its green-light packet.
    pub code: Option<&'a crate::flow::Code<'a>>,
    /// What signs and verifies the person's acts in a project that signs; `None` reads every act
    /// as given and signs none (13 FS-REL-15…21, [`crate::flow::seal`]).
    pub acts: Option<&'a dyn crate::flow::seal::Acts>,
}

impl Env<'_> {
    /// Stops here when the test says so.
    pub(crate) fn fail(&self, point: &'static str) -> Result<(), InterviewError> {
        if self.failpoints.reached(point) {
            Err(InterviewError::Killed(point))
        } else {
            Ok(())
        }
    }

    /// The flow record of `id`.
    pub(crate) fn record(&self, id: &RecordId) -> Result<FlowRecord, InterviewError> {
        let record = flow::read(self.root, id).map_err(InterviewError::from)?;
        Ok(flow::seal::counted(self.root, self.acts, record))
    }
}

/// One leak in a person's text: its kind and where it is in the text given, never its value.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PersonLeak {
    /// The kind of leak (11 FS-MODEL-34).
    pub kind: sherpa_model::redact::LeakKind,
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1, in Unicode scalar values.
    pub column: usize,
}

/// Why a step or an act did not complete.
#[derive(Debug, thiserror::Error)]
pub enum InterviewError {
    /// A parameter is missing or wrong (exit 2).
    #[error("usage: {}", .0.rule)]
    Usage(Box<Diagnostic>),
    /// The act or step is refused by a rule; nothing was written (exit 5).
    #[error("refused: {}", .0.rule)]
    Refused(Box<Diagnostic>),
    /// A person's text holds leaks; nothing was written (`answer/leak`, exit 5).
    #[error("the text holds {} leak(s)", .0.len())]
    Leak(Vec<PersonLeak>),
    /// A model call stopped; the exit is the stop's.
    #[error("a model call stopped: {}", .0.diagnostic.rule)]
    Stopped(Box<Stop>),
    /// The gate did not give a result.
    #[error(transparent)]
    Gate(#[from] GateError),
    /// A committed record is unusable (exit 1).
    #[error("a record is unusable: {}", .0.rule)]
    Record(Box<Diagnostic>),
    /// A record could not be written (exit 1).
    #[error(transparent)]
    Write(#[from] sherpa_brief::write::WriteError),
    /// A value has no canonical form (exit 1).
    #[error(transparent)]
    Canonical(#[from] sherpa_base::CanonicalError),
    /// An IR file could not be recorded or written (exit 1).
    #[error(transparent)]
    Ir(Box<sherpa_ir::ops::OpError>),
    /// A file could not be read or written (exit 1).
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A failpoint stopped the write here (tests only).
    #[error("stopped at the failpoint {0}")]
    Killed(&'static str),
    /// A person cancelled the step (exit 4, 08 FS-FLOW-35, FS-FLOW-58).
    #[error("cancelled")]
    Cancelled,
    /// Another process holds the writer lock (`write/locked`, exit 4, 08 FS-FLOW-63).
    #[error("the project is being changed by another process: {}", .0.rule)]
    Locked(Box<Diagnostic>),
}

impl From<sherpa_ir::ops::OpError> for InterviewError {
    fn from(e: sherpa_ir::ops::OpError) -> Self {
        Self::Ir(Box::new(e))
    }
}

impl From<sherpa_ir::lifecycle::LifecycleError> for InterviewError {
    fn from(e: sherpa_ir::lifecycle::LifecycleError) -> Self {
        match e {
            sherpa_ir::lifecycle::LifecycleError::Op(op) => Self::Ir(Box::new(op)),
            sherpa_ir::lifecycle::LifecycleError::Stale => Self::Refused(Box::new(
                Diagnostic::error(crate::gate::packet::PACKET_STALE),
            )),
            sherpa_ir::lifecycle::LifecycleError::Refused(ds) => Self::Refused(Box::new(
                ds.into_iter()
                    .next()
                    .unwrap_or_else(|| Diagnostic::error(RuleId::new("ir/freeze"))),
            )),
            other => Self::Refused(Box::new(
                Diagnostic::error(RuleId::new("ir/freeze")).with("reason", other.to_string()),
            )),
        }
    }
}

impl From<sherpa_store::StoreError> for InterviewError {
    fn from(e: sherpa_store::StoreError) -> Self {
        Self::Ir(Box::new(sherpa_ir::ops::OpError::Store(e)))
    }
}

impl InterviewError {
    /// The exit code (CLAUDE.md: 1 failed, 2 usage, 5 refused; a stop's own).
    #[must_use]
    pub const fn exit(&self) -> u8 {
        match self {
            Self::Usage(_) => 2,
            Self::Refused(_) | Self::Leak(_) => 5,
            Self::Stopped(stop) => stop.exit(),
            Self::Gate(e) => e.exit(),
            Self::Record(_)
            | Self::Write(_)
            | Self::Canonical(_)
            | Self::Ir(_)
            | Self::Io(_)
            | Self::Killed(_) => 1,
            Self::Cancelled | Self::Locked(_) => 4,
        }
    }

    /// The rule of the error, when it has one.
    #[must_use]
    pub fn rule(&self) -> Option<String> {
        match self {
            Self::Usage(d) | Self::Refused(d) | Self::Record(d) | Self::Locked(d) => {
                Some(d.rule.to_string())
            }
            Self::Leak(_) => Some(ANSWER_LEAK.to_string()),
            Self::Stopped(s) => Some(s.diagnostic.rule.to_string()),
            Self::Gate(e) => e.rule(),
            _ => None,
        }
    }

    pub(crate) fn usage(rule: RuleId) -> Self {
        Self::Usage(Box::new(Diagnostic::error(rule)))
    }

    pub(crate) fn refused(d: Diagnostic) -> Self {
        Self::Refused(Box::new(d))
    }
}

impl From<Stop> for InterviewError {
    fn from(stop: Stop) -> Self {
        Self::Stopped(Box::new(stop))
    }
}

impl From<RecordError> for InterviewError {
    fn from(e: RecordError) -> Self {
        match e {
            RecordError::Unknown(_) => Self::Usage(Box::new(e.diagnostic())),
            RecordError::Unreadable(d) => Self::Record(d),
        }
    }
}

/// How many times a person answered the bound question of step `step` (its label without the
/// attempt): each answer is "try again" and grants a new bound (FS-BRIEF-30, 11 FS-MODEL-32).
pub(crate) fn rounds_answered(record: &FlowRecord, step: &str) -> u32 {
    let n = record
        .questions
        .iter()
        .filter(|q| q.step == step && q.answer.is_some())
        .count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Ends a model-only loop at its bound with a question to a person (11 FS-MODEL-32): it names the
/// link, the bound and the last reasons, and the flow waits on it.
pub(crate) fn ask_person(
    env: &Env<'_>,
    record: &FlowRecord,
    link: &sherpa_brief::Link,
    step: &str,
    limit: &str,
    bound: u32,
    reasons: &[String],
) -> Result<(), InterviewError> {
    ask_about(
        env,
        record,
        flow::Subject::Link(link.id.clone()),
        step,
        limit,
        bound,
        reasons,
    )
}

/// As [`ask_person`], about any subject: a link, or a kind or file of the IR (06 FS-WRITE-16).
pub(crate) fn ask_about(
    env: &Env<'_>,
    record: &FlowRecord,
    subject: flow::Subject,
    step: &str,
    limit: &str,
    bound: u32,
    reasons: &[String],
) -> Result<(), InterviewError> {
    let mut record = record.clone();
    let question = format!(
        "The step {step} on {subject} reached its bound: limits.{limit} allows {bound} attempt(s). The last reasons were: {}. Answer to try again with a new bound.",
        if reasons.is_empty() {
            "none given".to_owned()
        } else {
            reasons.join("; ")
        }
    );
    record.questions.push(flow::Question {
        id: RecordId::draw(sherpa_base::RecordKind::Question, env.ids),
        by: flow::Source::Cap,
        subject,
        step: step.to_owned(),
        limit: limit.to_owned(),
        bound,
        question,
        options: Vec::new(),
        proposed: None,
        about: Vec::new(),
        attempt: None,
        answer: None,
        asked: Some(env.clock.now()),
    });
    flow::write(env.root, &record)?;
    Ok(())
}

/// The platform words and name patterns of the installed packs (FS-BRIEF-13, 10 FS-PACK-05). A
/// pattern that does not compile is left out: the pack's own checks report it.
#[must_use]
pub fn platform_words(platforms: &[&sherpa_pack::model::Platform]) -> PlatformWords {
    let mut out = PlatformWords::default();
    for p in platforms {
        out.words.extend(p.words.iter().cloned());
        out.names
            .extend(p.names.iter().filter_map(|n| regex::Regex::new(n).ok()));
    }
    out
}

/// What one `flow next` did (FS-FLOW-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ran {
    /// A person must act; nothing ran (exit 3).
    Waits,
    /// The step ran; the status after it says what follows.
    Step(Next),
    /// The next step needs the code side, which the caller did not give (08 FS-FLOW-28).
    Elsewhere(Next),
}

/// Runs the one machine step the flow's status names (FS-FLOW-09): the flow's driver,
/// [`crate::flow::drive::next`].
///
/// # Errors
///
/// [`InterviewError`] from the step; a step that ends in a wait for a person returns normally.
pub fn next(env: &Env<'_>, id: &RecordId) -> Result<(Ran, Status), InterviewError> {
    crate::flow::drive::next(env, id)
}

/// Runs the interview or IR step `step` of flow `id`.
pub(crate) fn run_spec_step(
    env: &Env<'_>,
    id: &RecordId,
    step: &Next,
) -> Result<(), InterviewError> {
    match step {
        Next::Ask { .. } => ask::run(env, id),
        Next::Review { .. } => review::run(env, id),
        Next::Propose { .. } => propose::run(env, id),
        _ => crate::write::run(env, id, step),
    }
}

/// The exit of a `flow next` that returned `status` (FS-FLOW-09): 3 when a person must act, 0
/// otherwise.
#[must_use]
pub fn exit_of(status: &Status) -> u8 {
    if status.waiting.is_some() { 3 } else { 0 }
}
