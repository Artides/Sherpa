//! Gate results: layers in a fixed order and the stop rule (FS-GATE-02), statuses, exits and
//! provenance (FS-GATE-03), the result's shape (FS-GATE-01).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sherpa_base::Hash;
use sherpa_model::Gate;

use super::finding::{Finding, Severity};

/// The status of a layer or a gate.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Nothing blocks and nothing is asked.
    Pass,
    /// A program or tool layer failed, or a judge raised a blocking finding.
    Fail,
    /// A question waits for a person.
    Waits,
    /// The layer did not run, because an earlier one failed; or no result is recorded.
    NotRun,
}

impl Status {
    /// The exit of running a gate with this status (FS-GATE-03): 0 on `pass`, 1 on `fail`, 3 on
    /// `waits`. A read of a gate that has no result (`not-run`) exits 0.
    #[must_use]
    pub const fn exit(self) -> u8 {
        match self {
            Self::Pass | Self::NotRun => 0,
            Self::Fail => 1,
            Self::Waits => 3,
        }
    }
}

/// The kind of a layer (07, Concepts).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerKind {
    /// A deterministic check by the engine.
    Program,
    /// Model calls of one judge role, checked by program.
    Judge,
    /// A pack command run by the engine.
    Tool,
    /// A person's act (G5 only).
    Act,
}

/// Where a layer's result comes from (FS-GATE-03).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provenance {
    /// A program layer.
    Deterministic,
    /// A judge layer whose calls were made: `k` of `n` samples raised at least one finding.
    Sampled {
        /// Samples that raised a finding.
        k: u32,
        /// Samples of the layer's checks.
        n: u32,
    },
    /// Every check of the layer came from a verdict record (FS-GATE-21).
    Replayed,
    /// A tool layer whose commands needed `flaky` re-runs (FS-GATE-23).
    Tool {
        /// Re-runs needed.
        flaky: u32,
    },
}

impl fmt::Display for Provenance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Deterministic => f.write_str("deterministic"),
            Self::Sampled { k, n } => write!(f, "sampled ({k}/{n})"),
            Self::Replayed => f.write_str("replayed"),
            Self::Tool { flaky: 0 } => f.write_str("tool"),
            Self::Tool { flaky } => write!(f, "tool (flaky ×{flaky})"),
        }
    }
}

/// Text that is not a provenance.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a provenance: {0}")]
pub struct ProvenanceError(String);

impl FromStr for Provenance {
    type Err = ProvenanceError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || ProvenanceError(text.to_owned());
        match text {
            "deterministic" => return Ok(Self::Deterministic),
            "replayed" => return Ok(Self::Replayed),
            "tool" => return Ok(Self::Tool { flaky: 0 }),
            _ => {}
        }
        if let Some(inner) = text
            .strip_prefix("sampled (")
            .and_then(|t| t.strip_suffix(')'))
        {
            let (k, n) = inner.split_once('/').ok_or_else(bad)?;
            return Ok(Self::Sampled {
                k: k.parse().map_err(|_| bad())?,
                n: n.parse().map_err(|_| bad())?,
            });
        }
        let flaky = text
            .strip_prefix("tool (flaky ×")
            .and_then(|t| t.strip_suffix(')'))
            .ok_or_else(bad)?;
        Ok(Self::Tool {
            flaky: flaky.parse().map_err(|_| bad())?,
        })
    }
}

impl Serialize for Provenance {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Provenance {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// G1's two modes (FS-GATE-24, FS-GATE-26).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// At a phase review.
    Review,
    /// After a clarify merge or an amendment merged after architectural ready.
    Harmonise,
}

/// One layer's result (FS-GATE-01).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerResult {
    /// The layer's name.
    pub name: String,
    /// Its kind.
    pub kind: LayerKind,
    /// Its status.
    pub status: Status,
    /// Where its result comes from; none when it did not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
    /// What it found.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
}

impl LayerResult {
    /// A layer's status from its findings (FS-GATE-02): `fail` on a blocking finding, `waits` on a
    /// question still open, `pass` otherwise.
    #[must_use]
    pub fn status_of(findings: &[Finding]) -> Status {
        if findings.iter().any(|f| f.severity == Severity::Blocking) {
            Status::Fail
        } else if findings.iter().any(Finding::is_open_question) {
            Status::Waits
        } else {
            Status::Pass
        }
    }
}

/// A gate's result (FS-GATE-01).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateResult {
    /// The gate.
    pub gate: Gate,
    /// G1's mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// The subject: a brief ID, an IR ID, `<ir>@<target>`, …
    pub subject: String,
    /// The hash the result is bound to.
    pub subject_hash: Hash,
    /// The gate's status.
    pub status: Status,
    /// The brief's open questions overdue at this gate (FS-GATE-02): they never fail the gate and
    /// never stop a layer; the gate is not clear while one is open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overdue: Vec<Finding>,
    /// The layers, in the gate's order.
    pub layers: Vec<LayerResult>,
}

impl GateResult {
    /// The gate's status from its layers and overdue questions (FS-GATE-03): `fail` when a layer
    /// failed, otherwise `waits` when a layer waits or an overdue question is open, otherwise `pass`.
    #[must_use]
    pub fn status_of(layers: &[LayerResult], overdue: &[Finding]) -> Status {
        if layers.iter().any(|l| l.status == Status::Fail) {
            Status::Fail
        } else if layers.iter().any(|l| l.status == Status::Waits)
            || overdue.iter().any(Finding::is_open_question)
        {
            Status::Waits
        } else {
            Status::Pass
        }
    }

    /// The exit of running the gate (FS-GATE-03).
    #[must_use]
    pub const fn exit(&self) -> u8 {
        self.status.exit()
    }

    /// Whether the gate is clear: `pass` and no question still open (07, Concepts).
    #[must_use]
    pub fn is_clear(&self) -> bool {
        self.status == Status::Pass && !self.findings().any(Finding::is_open_question)
    }

    /// Every finding of the result: overdue questions first, then the layers' in order.
    pub fn findings(&self) -> impl Iterator<Item = &Finding> {
        self.overdue
            .iter()
            .chain(self.layers.iter().flat_map(|l| l.findings.iter()))
    }

    /// The layer named `name`.
    #[must_use]
    pub fn layer(&self, name: &str) -> Option<&LayerResult> {
        self.layers.iter().find(|l| l.name == name)
    }

    /// A result with no run: every layer `not-run` (the read of a subject with no record).
    #[must_use]
    pub fn not_run(
        gate: Gate,
        subject: &str,
        subject_hash: Hash,
        layers: &[(&str, LayerKind)],
    ) -> Self {
        Self {
            gate,
            mode: None,
            subject: subject.to_owned(),
            subject_hash,
            status: Status::NotRun,
            overdue: Vec::new(),
            layers: layers
                .iter()
                .map(|(name, kind)| LayerResult {
                    name: (*name).to_owned(),
                    kind: *kind,
                    status: Status::NotRun,
                    provenance: None,
                    findings: Vec::new(),
                })
                .collect(),
        }
    }
}

/// What a layer that ran gives: its findings and its provenance.
#[derive(Clone, Debug)]
pub struct Ran {
    /// The findings.
    pub findings: Vec<Finding>,
    /// The provenance.
    pub provenance: Provenance,
}

/// Runs layers in order under the stop rule (FS-GATE-02): once a layer fails, every later layer is
/// `not-run` and its work is never started, so a judge is never asked about a subject a program
/// already refused. A layer that only asks does not stop the gate.
#[derive(Clone, Debug, Default)]
pub struct Layers {
    done: Vec<LayerResult>,
}

impl Layers {
    /// No layer has run yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { done: Vec::new() }
    }

    /// Whether a layer failed.
    #[must_use]
    pub fn stopped(&self) -> bool {
        self.done.iter().any(|l| l.status == Status::Fail)
    }

    /// Runs the layer `name` with `work`, unless an earlier layer failed.
    ///
    /// # Errors
    ///
    /// The error of `work`.
    pub fn run<E>(
        &mut self,
        name: &str,
        kind: LayerKind,
        work: impl FnOnce() -> Result<Ran, E>,
    ) -> Result<(), E> {
        if self.stopped() {
            self.done.push(LayerResult {
                name: name.to_owned(),
                kind,
                status: Status::NotRun,
                provenance: None,
                findings: Vec::new(),
            });
            return Ok(());
        }
        let ran = work()?;
        self.done.push(LayerResult {
            name: name.to_owned(),
            kind,
            status: LayerResult::status_of(&ran.findings),
            provenance: Some(ran.provenance),
            findings: ran.findings,
        });
        Ok(())
    }

    /// The layers run so far.
    #[must_use]
    pub fn done(&self) -> &[LayerResult] {
        &self.done
    }

    /// The layers, mutably, to set the findings' state after the run.
    pub fn done_mut(&mut self) -> &mut [LayerResult] {
        &mut self.done
    }

    /// Computes each layer's status again, once its findings' states are known (an answered
    /// question no longer waits). Failing never depends on a state, so the stop rule holds.
    pub fn restatus(&mut self) {
        for layer in &mut self.done {
            if layer.status != Status::NotRun {
                layer.status = LayerResult::status_of(&layer.findings);
            }
        }
    }

    /// The layers.
    #[must_use]
    pub fn into_layers(self) -> Vec<LayerResult> {
        self.done
    }
}

/// The provenance of a judge layer from its checks (FS-GATE-03): `replayed` when every check was,
/// otherwise `sampled (k/n)` over every check's samples.
#[must_use]
pub fn judge_provenance(checks: &[super::judge::Ran]) -> Provenance {
    if !checks.is_empty() && checks.iter().all(|c| c.replayed) {
        return Provenance::Replayed;
    }
    let (k, n) = checks
        .iter()
        .map(|c| c.entry.raised())
        .fold((0, 0), |(k, n), (a, b)| (k + a, n + b));
    Provenance::Sampled { k, n }
}
