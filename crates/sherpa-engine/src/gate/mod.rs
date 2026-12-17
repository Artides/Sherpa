//! Gates (`docs/rewrite/spec/07-gates.md`): the core every gate shares and G1 on the brief.
//!
//! The core: gate results with layers run in a fixed order under the stop rule (FS-GATE-02,
//! FS-GATE-03); findings with stable keys, evidence verified by program, severities and the merge
//! of reports by key (FS-GATE-07…10); questions with `about` and a proposed answer (FS-GATE-13);
//! judge checks as calls of a declared role, sampled and aggregated (FS-GATE-18, FS-GATE-19);
//! the committed findings and verdict records, replayed with no call (FS-GATE-20…22); the packet
//! language rule (FS-GATE-49). G1 runs in review and harmonise mode (FS-GATE-24…28), and the phase
//! packet is staged from its result (FS-BRIEF-24). G2 runs its six layers on an IR draft
//! (FS-GATE-29…36); its questions are answered by `finding.decide` ([`decide`]) and kept for
//! calibration ([`calibration`]); the evaluator ([`evaluator`]) and the shadow policy ([`policy`])
//! run on the flow's drafts before the green light (FS-GATE-37…39).
//!
//! Every gate reads committed records only (FS-GATE-04) and never changes its subject (FS-GATE-01):
//! G1 appends its questions to a link of the brief and never writes the brief.

pub mod calibration;
pub mod decide;
pub mod evaluator;
pub mod finding;
pub mod g1;
pub mod g2;
pub mod judge;
pub mod language;
pub mod packet;
pub mod policy;
pub mod records;
pub mod result;
pub mod rules;

use sherpa_base::Diagnostic;
use sherpa_model::Stop;

pub use finding::{Aggregate, Evidence, Finding, FindingKey, Raised, Report, Severity, State};
pub use language::{LanguageRule, PACKET_LANGUAGE};
pub use result::{GateResult, LayerKind, LayerResult, Layers, Mode, Provenance, Status};
pub use sherpa_model::Gate;

/// The folder of findings records, relative to the project.
pub const FINDINGS_DIR: &str = ".sherpa/findings";
/// The folder of verdict records, relative to the project.
pub const VERDICTS_DIR: &str = ".sherpa/verdicts";
/// The folder of flow records, relative to the project.
pub const CHANGES_DIR: &str = ".sherpa/changes";

/// Why a gate did not give a result.
#[derive(Debug, thiserror::Error)]
pub enum GateError {
    /// The model layer stopped a call; its exit is the stop's (FS-MODEL-21).
    #[error("a model call stopped: {}", .0.diagnostic.rule)]
    Stopped(Box<Stop>),
    /// A text a person would read fails the language rule (`packet/language`, exit 1): it is not
    /// shown and nothing was written.
    #[error("a text a person reads fails the language rule")]
    Language(Vec<Diagnostic>),
    /// A committed record the gate reads is unusable (`record/not-canonical` and the like, exit 1).
    #[error("a record the gate reads is unusable: {}", .0.rule)]
    Record(Box<Diagnostic>),
    /// The subject or a record could not be read or written.
    #[error(transparent)]
    Write(#[from] sherpa_brief::write::WriteError),
    /// The store refused a write.
    #[error(transparent)]
    Store(#[from] sherpa_store::StoreError),
    /// A value has no canonical form.
    #[error(transparent)]
    Canonical(#[from] sherpa_base::CanonicalError),
    /// A record has no JSON form.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A record has no YAML form.
    #[error(transparent)]
    Yaml(#[from] sherpa_text::WriteError),
    /// The project could not be read.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The act is refused (exit 5): a configuration or a state the step may not run on.
    #[error("refused: {}", .0.rule)]
    Refused(Box<Diagnostic>),
    /// The act names something that is not there, or an option that is not offered (exit 2).
    #[error("usage: {}", .0.rule)]
    Usage(Box<Diagnostic>),
}

impl GateError {
    /// The exit code of the step that met this error (FS-PRIN-18).
    #[must_use]
    pub const fn exit(&self) -> u8 {
        match self {
            Self::Stopped(stop) => stop.exit(),
            Self::Language(_)
            | Self::Record(_)
            | Self::Write(_)
            | Self::Store(_)
            | Self::Canonical(_)
            | Self::Json(_)
            | Self::Yaml(_)
            | Self::Io(_) => 1,
            Self::Usage(_) => 2,
            Self::Refused(_) => 5,
        }
    }
}

impl GateError {
    /// The rule of the error, when it has one.
    #[must_use]
    pub fn rule(&self) -> Option<String> {
        match self {
            Self::Stopped(s) => Some(s.diagnostic.rule.to_string()),
            Self::Language(_) => Some(PACKET_LANGUAGE.to_string()),
            Self::Record(d) | Self::Refused(d) | Self::Usage(d) => Some(d.rule.to_string()),
            _ => None,
        }
    }
}

impl From<Stop> for GateError {
    fn from(stop: Stop) -> Self {
        Self::Stopped(Box::new(stop))
    }
}
