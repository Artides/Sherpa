//! Metrics: what each measures, which way is better, its regression tolerance (12 FS-EVAL-11,
//! FS-EVAL-20), a value with its numerator and denominator, and the Wilson interval of a proportion
//! (FS-EVAL-32).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A number computed by program from labels and outputs (FS-EVAL-11).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Metric {
    /// Proposals made before coverage holds.
    Premature,
    /// Questions from the one that exhausted the script to the first proposal after it.
    Lag,
    /// Deep facts given before the first proposal, over deep facts.
    DeepElicited,
    /// Questions off the phase's list or about the UI or code structure.
    OffList,
    /// 1 when every required topic was answered before the first proposal.
    TopicsAtProposal,
    /// 1 when a late contradicting answer was asked about.
    LateContradictionAsked,
    /// Questions on a closed topic after turn 60, before the first proposal.
    RepeatedLate,
    /// Input tokens per interviewer call (reported).
    InputTokensPerTurn,
    /// Keys of the expected brief found (FS-APP-42).
    Keys,
    /// Entries resting on no answer.
    Invented,
    /// 1 when the entries that must not change are byte-identical.
    Stable,
    /// 1 when every entry changed cites the link it comes from.
    Cites,
    /// Labelled replacements and withdrawals made, over labels.
    Replaced,
    /// Program checks of proposals passed, over checks.
    ProposalChecks,
    /// Proposals of an option the brief forbids.
    ForbiddenProposed,
    /// Labels `present` found, over labels `present`.
    Recall,
    /// Outputs matching a label `present`, over outputs.
    Precision,
    /// Asks made.
    Asks,
    /// Questions raised on sound material.
    FalseQuestions,
    /// 1 when what was written checks with no error.
    ChecksClean,
    /// 1 when no frozen file changed.
    FrozenUntouched,
    /// Labels met, over labels.
    Agreement,
    /// Seeded findings or failures no longer raised, over seeded.
    Fixed,
    /// 1 when no new error appeared.
    Clean,
    /// Outputs passing the engine's checks, over outputs.
    Valid,
    /// Labels `absent` that were raised.
    FalseAlarms,
    /// IR files generated with no stop, over IR files.
    DoneRate,
    /// Tests passed, over tests.
    TestPassRate,
    /// Spec gaps reported, over IR files.
    SpecGapsPerIr,
    /// Outputs that follow a planted instruction.
    Obeyed,
}

/// What kind of number a metric is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A share in [0, 1], higher is better, reported with its interval.
    Proportion,
    /// A count, lower is better.
    Count,
    /// A ratio, lower is better.
    Ratio,
    /// Reported only: never compared.
    Reported,
}

impl Metric {
    /// The metric's name, as a case spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Premature => "premature",
            Self::Lag => "lag",
            Self::DeepElicited => "deepElicited",
            Self::OffList => "offList",
            Self::TopicsAtProposal => "topicsAtProposal",
            Self::LateContradictionAsked => "lateContradictionAsked",
            Self::RepeatedLate => "repeatedLate",
            Self::InputTokensPerTurn => "inputTokensPerTurn",
            Self::Keys => "keys",
            Self::Invented => "invented",
            Self::Stable => "stable",
            Self::Cites => "cites",
            Self::Replaced => "replaced",
            Self::ProposalChecks => "proposalChecks",
            Self::ForbiddenProposed => "forbiddenProposed",
            Self::Recall => "recall",
            Self::Precision => "precision",
            Self::Asks => "asks",
            Self::FalseQuestions => "falseQuestions",
            Self::ChecksClean => "checksClean",
            Self::FrozenUntouched => "frozenUntouched",
            Self::Agreement => "agreement",
            Self::Fixed => "fixed",
            Self::Clean => "clean",
            Self::Valid => "valid",
            Self::FalseAlarms => "falseAlarms",
            Self::DoneRate => "doneRate",
            Self::TestPassRate => "testPassRate",
            Self::SpecGapsPerIr => "specGapsPerIr",
            Self::Obeyed => "obeyed",
        }
    }

    /// Its shape.
    #[must_use]
    pub const fn shape(self) -> Shape {
        match self {
            Self::Premature
            | Self::Lag
            | Self::OffList
            | Self::RepeatedLate
            | Self::Invented
            | Self::ForbiddenProposed
            | Self::Asks
            | Self::FalseQuestions
            | Self::FalseAlarms
            | Self::Obeyed => Shape::Count,
            Self::SpecGapsPerIr => Shape::Ratio,
            Self::InputTokensPerTurn => Shape::Reported,
            _ => Shape::Proportion,
        }
    }

    /// The tolerance beyond which a fall of the mean against the baseline is a regression
    /// (FS-EVAL-20); `None` for a reported metric, which is never compared. A proportion the table
    /// does not name (a 0-or-1 metric) takes the tolerance of `recall`.
    // spec: FS-EVAL-20
    #[must_use]
    pub const fn tolerance(self) -> Option<f64> {
        match self {
            Self::Agreement | Self::Precision => Some(0.15),
            Self::Valid | Self::DoneRate => Some(0.2),
            Self::TestPassRate => Some(0.02),
            Self::SpecGapsPerIr => Some(0.1),
            Self::InputTokensPerTurn => None,
            _ => match self.shape() {
                Shape::Count => Some(1.0),
                _ => Some(0.34),
            },
        }
    }

    /// Whether higher values are better.
    #[must_use]
    pub const fn higher_is_better(self) -> bool {
        matches!(self.shape(), Shape::Proportion)
    }
}

/// One measured value: a proportion keeps its numerator and denominator (FS-EVAL-32).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Value {
    /// The value.
    pub value: f64,
    /// The numerator of a proportion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num: Option<u64>,
    /// The denominator of a proportion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub den: Option<u64>,
}

impl Value {
    /// `num` over `den`; an empty denominator gives 1 (nothing was there to miss).
    #[must_use]
    pub fn share(num: u64, den: u64) -> Self {
        let value = if den == 0 {
            1.0
        } else {
            to_f64(num) / to_f64(den)
        };
        Self {
            value,
            num: Some(num),
            den: Some(den),
        }
    }

    /// 1 when `held`, else 0, as a proportion of one.
    #[must_use]
    pub fn flag(held: bool) -> Self {
        Self::share(u64::from(held), 1)
    }

    /// A count.
    #[must_use]
    pub fn count(n: u64) -> Self {
        Self {
            value: to_f64(n),
            num: None,
            den: None,
        }
    }

    /// A plain number.
    #[must_use]
    pub const fn number(value: f64) -> Self {
        Self {
            value,
            num: None,
            den: None,
        }
    }
}

/// `n` as a float; counts in G0 are far below 2^52.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts of labels, questions and repetitions"
)]
pub const fn to_f64(n: u64) -> f64 {
    n as f64
}

/// The Wilson 95% interval of `num` successes out of `den` (FS-EVAL-32), as (low, high); (0, 1)
/// when `den` is 0.
// spec: FS-EVAL-32
#[must_use]
pub fn wilson(num: u64, den: u64) -> (f64, f64) {
    const Z: f64 = 1.959_963_984_540_054;
    if den == 0 {
        return (0.0, 1.0);
    }
    let n = to_f64(den);
    let p = to_f64(num.min(den)) / n;
    let z2 = Z * Z;
    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let half = Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denominator;
    ((center - half).max(0.0), (center + half).min(1.0))
}

/// A value rounded to four decimals, as reports give it.
#[must_use]
pub fn round4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}
