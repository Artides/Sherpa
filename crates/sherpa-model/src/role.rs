//! Roles, tiers, efforts and gates: the closed vocabularies a call is resolved from (FS-MODEL-01).

use std::fmt;

use serde::{Deserialize, Serialize};

/// The job a call is made for. The list is closed: a call for any other role cannot be built.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// Functional and architecture questions, read-backs, the brief writers.
    Interviewer,
    /// Proposals per architecture topic.
    Architect,
    /// IR files, the pre-flight clarification, asks during writing, repairs.
    IrWriter,
    /// Answers and operations for findings.
    IrReviser,
    /// Scenarios.
    ScenarioWriter,
    /// G1 contradictions and traces, G2 checks, the G3 checklist.
    Verifier,
    /// The cross-reference check of G1 in harmonise mode.
    HarmoniseJudge,
    /// The two readings of G2.
    Probe,
    /// The high-risk review of G2 and G3.
    HighRiskReviewer,
    /// The blind-scenario judge.
    BlindScenarioJudge,
    /// The intent judge.
    IntentJudge,
    /// The independent evaluation before the green light.
    Evaluator,
    /// Model-written units and their repair loop.
    Implementer,
    /// Units after the implementer's attempts are spent.
    EscalationImplementer,
    /// Questions on a code diff.
    DiffReader,
}

impl Role {
    /// Every role, in the order of the table of FS-MODEL-01.
    pub const ALL: [Self; 15] = [
        Self::Interviewer,
        Self::Architect,
        Self::IrWriter,
        Self::IrReviser,
        Self::ScenarioWriter,
        Self::Verifier,
        Self::HarmoniseJudge,
        Self::Probe,
        Self::HighRiskReviewer,
        Self::BlindScenarioJudge,
        Self::IntentJudge,
        Self::Evaluator,
        Self::Implementer,
        Self::EscalationImplementer,
        Self::DiffReader,
    ];

    /// The tier used when the configuration names none for this role.
    // spec: FS-MODEL-01
    #[must_use]
    pub const fn default_tier(self) -> Tier {
        match self {
            Self::Interviewer
            | Self::Architect
            | Self::IrWriter
            | Self::IrReviser
            | Self::ScenarioWriter
            | Self::HighRiskReviewer => Tier::Top,
            Self::HarmoniseJudge
            | Self::BlindScenarioJudge
            | Self::IntentJudge
            | Self::Evaluator
            | Self::EscalationImplementer
            | Self::DiffReader => Tier::Balanced,
            Self::Verifier | Self::Probe | Self::Implementer => Tier::Low,
        }
    }

    /// The role's name as the configuration and the run log spell it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Interviewer => "interviewer",
            Self::Architect => "architect",
            Self::IrWriter => "irWriter",
            Self::IrReviser => "irReviser",
            Self::ScenarioWriter => "scenarioWriter",
            Self::Verifier => "verifier",
            Self::HarmoniseJudge => "harmoniseJudge",
            Self::Probe => "probe",
            Self::HighRiskReviewer => "highRiskReviewer",
            Self::BlindScenarioJudge => "blindScenarioJudge",
            Self::IntentJudge => "intentJudge",
            Self::Evaluator => "evaluator",
            Self::Implementer => "implementer",
            Self::EscalationImplementer => "escalationImplementer",
            Self::DiffReader => "diffReader",
        }
    }

    /// The role named `name`, if it is one.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.as_str() == name)
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A class of models the project maps to a concrete one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    /// The strongest.
    Top,
    /// The middle.
    Balanced,
    /// The cheapest.
    Low,
}

impl Tier {
    /// The tier's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Balanced => "balanced",
            Self::Low => "low",
        }
    }

    /// The tier named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Top, Self::Balanced, Self::Low]
            .into_iter()
            .find(|t| t.as_str() == name)
    }
}

/// How hard a model is asked to think.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Effort {
    /// Least.
    Low,
    /// Default for routine work.
    Medium,
    /// More.
    High,
    /// Between high and max.
    Xhigh,
    /// Most.
    Max,
}

impl Effort {
    /// The effort's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }

    /// The effort named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max]
            .into_iter()
            .find(|e| e.as_str() == name)
    }

    /// The output token limit that follows from the effort when a role sets none.
    // spec: FS-MODEL-07
    #[must_use]
    pub const fn default_max_tokens(self) -> u32 {
        match self {
            Self::Low => 4000,
            Self::Medium => 8000,
            Self::High => 32000,
            Self::Xhigh | Self::Max => 64000,
        }
    }
}

/// A gate in which calls may be made.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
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

impl Gate {
    /// The gate's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::G1 => "G1",
            Self::G2 => "G2",
            Self::G3 => "G3",
            Self::G4 => "G4",
            Self::G5 => "G5",
        }
    }

    /// The gate named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::G1, Self::G2, Self::G3, Self::G4, Self::G5]
            .into_iter()
            .find(|g| g.as_str() == name)
    }

    /// The judge roles a gate calls, for the check of unused overrides (FS-MODEL-03).
    #[must_use]
    pub const fn roles(self) -> &'static [Role] {
        match self {
            Self::G1 => &[Role::Verifier, Role::HarmoniseJudge],
            Self::G2 => &[
                Role::Verifier,
                Role::Probe,
                Role::HighRiskReviewer,
                Role::BlindScenarioJudge,
                Role::IntentJudge,
                Role::Evaluator,
            ],
            Self::G3 => &[Role::Verifier, Role::HighRiskReviewer, Role::Evaluator],
            Self::G4 | Self::G5 => &[],
        }
    }
}
