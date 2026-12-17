//! The scoring of `verifier` cases (12 FS-EVAL-08, FS-EVAL-11): labels name G2 finding keys; a
//! label is matched when a finding raised on the material has that key.
//!
//! - `recall`: labels `present` matched, over them;
//! - `falseAlarms`: labels `absent` matched.
//!
//! Running the cases needs material at a flow's Verify step; until a point of the reference app
//! stands there, the kind is `not-run` (`super::runs`), and only its scoring is defined here.

use std::collections::BTreeMap;

use crate::eval::case::{Expect, Label};
use crate::eval::metric::{Metric, Value as MetricValue};

/// The metrics of a verifier repetition whose run raised the finding keys `raised`.
#[must_use]
pub fn score(labels: &[Label], raised: &[String]) -> BTreeMap<Metric, MetricValue> {
    let hit = |l: &Label| raised.iter().any(|k| *k == l.matches.trim());
    let n = |x: usize| u64::try_from(x).unwrap_or(u64::MAX);
    let present: Vec<&Label> = labels
        .iter()
        .filter(|l| l.expect == Expect::Present)
        .collect();
    let found = present.iter().filter(|l| hit(l)).count();
    let alarms = labels
        .iter()
        .filter(|l| l.expect == Expect::Absent && hit(l))
        .count();
    BTreeMap::from([
        (
            Metric::Recall,
            MetricValue::share(n(found), n(present.len())),
        ),
        (Metric::FalseAlarms, MetricValue::count(n(alarms))),
    ])
}
