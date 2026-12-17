//! The fixed set of ways a call ends without a usable answer (FS-MODEL-21).

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, RuleId};

/// What stopped a call, with its exit code.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StopKind {
    /// A role outside the closed list.
    UnknownRole,
    /// The tier map is not valid.
    TierInvalid,
    /// A model without prices.
    Unpinned,
    /// An undeclared provider or an unknown kind.
    UnknownProvider,
    /// The evaluator would use the writer's model.
    EvaluatorSameModel,
    /// The harmonise checks would use the writer's tier or model.
    JudgeSameModel,
    /// The provider lacks a capability the call needs.
    Capability,
    /// The prompt holds a leak.
    Redaction,
    /// G0 has not measured the role as it is.
    G0Blocked,
    /// Another model answered.
    Mismatch,
    /// A recording has no answer.
    Unrecorded,
    /// The call ran past the role's time.
    Timeout,
    /// The model refused.
    RefusedByModel,
    /// The answer was cut at the output token limit.
    Truncated,
    /// The answer is not JSON or does not follow its schema.
    OutputInvalid,
    /// The provider stayed unavailable after the retries.
    ProviderUnavailable,
    /// The provider refused the call with its own words (not unavailability).
    ProviderFailed,
    /// A person cancelled the run.
    Cancelled,
    /// A model-only loop reached its bound.
    BoundReached,
}

impl StopKind {
    /// The diagnostic's rule.
    #[must_use]
    pub const fn rule(self) -> RuleId {
        RuleId::new(match self {
            Self::UnknownRole => "model/unknown-role",
            Self::TierInvalid => "model/tier-invalid",
            Self::Unpinned => "model/unpinned",
            Self::UnknownProvider => "model/unknown-provider",
            Self::EvaluatorSameModel => "model/evaluator-same-model",
            Self::JudgeSameModel => "model/judge-same-model",
            Self::Capability => "model/capability",
            Self::Redaction => "model/redaction",
            Self::G0Blocked => "model/g0-blocked",
            Self::Mismatch => "model/mismatch",
            Self::Unrecorded => "model/unrecorded",
            Self::Timeout => "model/timeout",
            Self::RefusedByModel => "model/refused-by-model",
            Self::Truncated => "model/truncated",
            Self::OutputInvalid => "model/output-invalid",
            Self::ProviderUnavailable => "model/provider-unavailable",
            Self::ProviderFailed => "model/provider-failed",
            Self::Cancelled => "model/cancelled",
            Self::BoundReached => "model/bound-reached",
        })
    }

    /// The process exit code of the stop (FS-PRIN-18).
    #[must_use]
    pub const fn exit(self) -> u8 {
        match self {
            Self::Unrecorded
            | Self::Timeout
            | Self::RefusedByModel
            | Self::Truncated
            | Self::OutputInvalid
            | Self::ProviderFailed => 1,
            Self::BoundReached => 3,
            Self::ProviderUnavailable | Self::Cancelled => 4,
            _ => 5,
        }
    }

    /// Whether a model-only loop counts the stop as one failed attempt (FS-MODEL-27, 32).
    #[must_use]
    pub const fn is_attempt_failure(self) -> bool {
        self.exit() == 1
    }
}

/// A stopped call: its kind and the diagnostic that says why.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
#[error("{}", diagnostic.rule)]
pub struct Stop {
    /// What stopped it.
    pub kind: StopKind,
    /// The located diagnostic, with its parameters.
    pub diagnostic: Box<Diagnostic>,
}

impl Stop {
    /// A stop of `kind` with no parameter yet.
    #[must_use]
    pub fn new(kind: StopKind) -> Self {
        Self {
            kind,
            diagnostic: Box::new(Diagnostic::error(kind.rule())),
        }
    }

    /// The same stop with one more parameter.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        *self.diagnostic =
            std::mem::replace(&mut *self.diagnostic, Diagnostic::error(self.kind.rule()))
                .with(name, value);
        self
    }

    /// The exit code.
    #[must_use]
    pub const fn exit(&self) -> u8 {
        self.kind.exit()
    }
}
