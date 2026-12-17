//! `clarify` cases (12 FS-EVAL-08, FS-EVAL-11): the IR writer's pre-flight clarification on the
//! material's brief, through the program filter (06 FS-WRITE-03…05), scored over the asks a person
//! would get. A label `present` names entry IDs (separated by spaces or commas) and words; an ask
//! matches it when its `about` holds every ID and its question one of the words.
//!
//! - `recall`: labels `present` matched by some ask, over labels `present`;
//! - `precision`: asks matching some label `present`, over asks (1 when there is none);
//! - `asks`: the asks.

use std::collections::BTreeMap;

use super::stopped;
use crate::eval::case::{Case, Expect, Label};
use crate::eval::metric::{Metric, Value as MetricValue};
use crate::eval::run::{Copy, Harness, Measured};
use crate::write::ask::Ask;
use crate::write::clarify::{Preflight, preflight_call};

/// Whether `ask` matches `label`.
#[must_use]
pub fn matches(label: &Label, ask: &Ask) -> bool {
    let ids: Vec<&str> = label
        .matches
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    !ids.is_empty()
        && ids.iter().all(|id| ask.about.iter().any(|a| a == id))
        && label.worded(&ask.question)
}

pub(super) fn run(h: &Harness<'_>, case: &Case, copy: &Copy) -> Measured {
    let env = copy.env(h);
    let loaded = sherpa_brief::load::load(&copy.root, h.material.brief(), h.context);
    let brief = match (loaded.brief, loaded.diagnostics.first()) {
        (Some(b), None) => b,
        (_, Some(d)) => return Err(format!("the brief does not load: {}", d.rule)),
        (None, None) => return Err("there is no brief".to_owned()),
    };
    let asks = match preflight_call(&env, &brief, &[], 1).map_err(|e| stopped(&e))? {
        Preflight::Asks { filtered, .. } => filtered.kept,
        Preflight::Bound { reasons, .. } => {
            return Err(format!(
                "the pre-flight reached its bound: {}",
                reasons.join("; ")
            ));
        }
    };
    let present: Vec<&Label> = case
        .file
        .labels
        .iter()
        .filter(|l| l.expect == Expect::Present)
        .collect();
    let found = present
        .iter()
        .filter(|l| asks.iter().any(|a| matches(l, a)))
        .count();
    let relevant = asks
        .iter()
        .filter(|a| present.iter().any(|l| matches(l, a)))
        .count();
    let n = |x: usize| u64::try_from(x).unwrap_or(u64::MAX);
    Ok(BTreeMap::from([
        (
            Metric::Recall,
            MetricValue::share(n(found), n(present.len())),
        ),
        (
            Metric::Precision,
            MetricValue::share(n(relevant), n(asks.len())),
        ),
        (Metric::Asks, MetricValue::count(n(asks.len()))),
    ]))
}
