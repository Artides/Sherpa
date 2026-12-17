//! A case's result: each repetition's metrics, their means with intervals, the floors met in every
//! repetition (pass^k), and the outcome (12 FS-EVAL-11, FS-EVAL-16, FS-EVAL-19, FS-EVAL-32).

use std::collections::BTreeMap;

use serde::Serialize;
use sherpa_base::Hash;

use super::case::{Case, Kind, Over};
use super::metric::{Metric, Shape, Value, round4, to_f64, wilson};

/// What a run cost (FS-EVAL-19): reported, never a condition of anything.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    /// US dollars.
    pub usd: f64,
    /// Whether it is notional (the subscription, FS-MODEL-40).
    pub notional: bool,
}

impl Cost {
    /// The sum of two costs.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            usd: self.usd + other.usd,
            notional: self.notional || other.notional,
        }
    }
}

/// One repetition's measurement.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repetition {
    /// The metrics, by name.
    pub metrics: BTreeMap<Metric, Value>,
    /// Why it stopped before it could be scored, which fails it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
    /// What its calls cost.
    #[serde(skip)]
    pub cost: Cost,
}

/// A metric's mean over the repetitions, with its interval when it is a proportion (FS-EVAL-32).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mean {
    /// The mean.
    pub value: f64,
    /// The pooled numerator of a proportion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num: Option<u64>,
    /// The pooled denominator of a proportion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub den: Option<u64>,
    /// The Wilson 95% interval of a proportion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interval: Option<(f64, f64)>,
}

/// A floor not met, or a repetition that stopped.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    /// The repetition (from 1), or none for a floor over the mean.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repetition: Option<u32>,
    /// The metric whose floor failed, or none when the repetition stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metric: Option<Metric>,
    /// What happened, in words.
    pub reason: String,
}

/// A case's outcome (FS-EVAL-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// pass^k holds.
    Pass,
    /// Some floor failed in some repetition, or some repetition stopped.
    Fail,
    /// The case could not run here.
    NotRun,
}

/// The result of one case.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseResult {
    /// The case.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: Kind,
    /// Its hash.
    pub hash: Hash,
    /// Its repetitions asked.
    pub k: u32,
    /// Each repetition, in order.
    pub repetitions: Vec<Repetition>,
    /// The means.
    pub means: BTreeMap<Metric, Mean>,
    /// Whether every repetition met every floor over all and the means met every floor over the
    /// mean.
    pub pass_k: bool,
    /// The outcome.
    pub outcome: Outcome,
    /// What failed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<Failure>,
    /// Why it did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_run: Option<String>,
    /// What its calls cost.
    pub cost: Cost,
}

impl CaseResult {
    /// The metrics whose floor failed, in order, without repeats.
    #[must_use]
    pub fn failed_metrics(&self) -> Vec<Metric> {
        let mut out: Vec<Metric> = Vec::new();
        for m in self.failed.iter().filter_map(|f| f.metric) {
            if !out.contains(&m) {
                out.push(m);
            }
        }
        out
    }

    /// Each repetition's value of `metric`, in order.
    #[must_use]
    pub fn values(&self, metric: Metric) -> Vec<Option<f64>> {
        self.repetitions
            .iter()
            .map(|r| r.metrics.get(&metric).map(|v| v.value))
            .collect()
    }
}

/// The result of a case that did not run.
#[must_use]
pub fn not_run(case: &Case, reason: String) -> CaseResult {
    CaseResult {
        id: case.id().to_owned(),
        title: case.file.title.clone(),
        kind: case.kind(),
        hash: case.hash,
        k: case.k(),
        repetitions: Vec::new(),
        means: BTreeMap::new(),
        pass_k: false,
        outcome: Outcome::NotRun,
        failed: Vec::new(),
        not_run: Some(reason),
        cost: Cost::default(),
    }
}

/// The means of every metric measured in some repetition: a proportion pooled over its
/// numerators and denominators, with its Wilson interval; any other metric the plain mean.
#[must_use]
pub fn means(reps: &[Repetition]) -> BTreeMap<Metric, Mean> {
    let mut by: BTreeMap<Metric, Vec<Value>> = BTreeMap::new();
    for r in reps {
        for (m, v) in &r.metrics {
            by.entry(*m).or_default().push(*v);
        }
    }
    by.into_iter()
        .map(|(m, values)| {
            let pooled = values
                .iter()
                .map(|v| v.num.zip(v.den))
                .collect::<Option<Vec<(u64, u64)>>>();
            let mean = if let (Shape::Proportion, Some(pairs)) = (m.shape(), pooled) {
                {
                    let num: u64 = pairs.iter().map(|p| p.0).sum();
                    let den: u64 = pairs.iter().map(|p| p.1).sum();
                    let (low, high) = wilson(num, den);
                    Mean {
                        value: round4(Value::share(num, den).value),
                        num: Some(num),
                        den: Some(den),
                        interval: Some((round4(low), round4(high))),
                    }
                }
            } else {
                {
                    let n = to_f64(u64::try_from(values.len()).unwrap_or(u64::MAX));
                    Mean {
                        value: round4(values.iter().map(|v| v.value).sum::<f64>() / n.max(1.0)),
                        num: None,
                        den: None,
                        interval: None,
                    }
                }
            };
            (m, mean)
        })
        .collect()
}

/// Scores `case` from its repetitions (FS-EVAL-16): pass^k holds when no repetition stopped,
/// every repetition met every floor `over: all`, and the means met every floor `over: mean`.
// spec: FS-EVAL-16
#[must_use]
pub fn score(case: &Case, reps: Vec<Repetition>) -> CaseResult {
    let mut failed = Vec::new();
    for (i, r) in reps.iter().enumerate() {
        let repetition = u32::try_from(i + 1).ok();
        if let Some(reason) = &r.stopped {
            failed.push(Failure {
                repetition,
                metric: None,
                reason: format!("stopped: {reason}"),
            });
            continue;
        }
        for floor in case.file.expect.iter().filter(|f| f.over == Over::All) {
            match r.metrics.get(&floor.metric) {
                Some(v) if floor.op.holds(v.value, floor.value) => {}
                Some(v) => failed.push(Failure {
                    repetition,
                    metric: Some(floor.metric),
                    reason: format!(
                        "{} is {} where the floor is {} {}",
                        floor.metric.name(),
                        round4(v.value),
                        floor.op.as_str(),
                        floor.value
                    ),
                }),
                None => failed.push(Failure {
                    repetition,
                    metric: Some(floor.metric),
                    reason: format!("{} was not measured", floor.metric.name()),
                }),
            }
        }
    }
    let means = means(&reps);
    for floor in case.file.expect.iter().filter(|f| f.over == Over::Mean) {
        let held = means
            .get(&floor.metric)
            .is_some_and(|m| floor.op.holds(m.value, floor.value));
        if !held {
            failed.push(Failure {
                repetition: None,
                metric: Some(floor.metric),
                reason: format!(
                    "the mean of {} misses its floor {} {}",
                    floor.metric.name(),
                    floor.op.as_str(),
                    floor.value
                ),
            });
        }
    }
    let pass_k = failed.is_empty() && !reps.is_empty();
    let cost = reps.iter().fold(Cost::default(), |c, r| c.plus(r.cost));
    CaseResult {
        id: case.id().to_owned(),
        title: case.file.title.clone(),
        kind: case.kind(),
        hash: case.hash,
        k: case.k(),
        repetitions: reps,
        means,
        pass_k,
        outcome: if pass_k { Outcome::Pass } else { Outcome::Fail },
        failed,
        not_run: None,
        cost,
    }
}
