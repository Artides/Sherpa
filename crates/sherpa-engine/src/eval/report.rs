//! A run of the suite and its result record, `.sherpa/reports/eval.yaml` (12 FS-EVAL-19,
//! FS-EVAL-23): the fingerprint it ran under, every case's result, the regressions, the cost. It
//! holds no time, so a run that changes nothing leaves it as it is.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sherpa_base::Hash;

use super::group::{Baseline, Fingerprint, Regression, regressions};
use super::run::{CaseError, Harness, check_material, run_case};
use super::score::{CaseResult, Cost, Outcome};
use super::suite::Suite;

/// The result record's project-relative path.
pub const REPORT: &str = ".sherpa/reports/eval.yaml";

/// The result of one run of the suite for one fingerprint.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Every role's group hash.
    pub fingerprint: BTreeMap<String, Hash>,
    /// Every role's resolved model.
    pub models: BTreeMap<String, String>,
    /// A run of some cases only, or with a case `not-run` (FS-EVAL-23).
    pub partial: bool,
    /// Every case's result, in suite order.
    pub cases: Vec<CaseResult>,
    /// The regressions against the baseline (FS-EVAL-20).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regressions: Vec<Regression>,
    /// The run's cost, reported and never compared.
    pub cost: Cost,
}

impl Report {
    /// The result of case `id`.
    #[must_use]
    pub fn case(&self, id: &str) -> Option<&CaseResult> {
        self.cases.iter().find(|c| c.id == id)
    }
}

/// Runs the cases of `suite` (those of `only` when given) under `fingerprint`, after checking every
/// case's material: an invalid case stops the run before any case runs (FS-EVAL-07).
///
/// # Errors
///
/// [`CaseError`] from the material checks or a case.
// spec: FS-EVAL-19
pub fn run_suite(
    h: &Harness<'_>,
    suite: &Suite,
    only: Option<&[&str]>,
    fingerprint: &Fingerprint,
    baseline: Option<&Baseline>,
) -> Result<Report, CaseError> {
    let chosen: Vec<_> = suite
        .cases
        .iter()
        .filter(|c| only.is_none_or(|ids| ids.contains(&c.id())))
        .collect();
    for case in &chosen {
        check_material(h, case)?;
    }
    let mut cases = Vec::new();
    for case in &chosen {
        cases.push(run_case(h, case)?);
    }
    let partial = only.is_some() || cases.iter().any(|c| c.outcome == Outcome::NotRun);
    let regressions = baseline.map_or_else(Vec::new, |b| regressions(&cases, b));
    let cost = cases.iter().fold(Cost::default(), |c, r| c.plus(r.cost));
    Ok(Report {
        fingerprint: fingerprint.hashes(),
        models: fingerprint.models(),
        partial,
        cases,
        regressions,
        cost,
    })
}

/// The record's text.
///
/// # Errors
///
/// A message when it has no YAML form.
pub fn report_text(report: &Report) -> Result<String, String> {
    let value = serde_json::to_value(report).map_err(|e| e.to_string())?;
    sherpa_text::to_yaml(&value).map_err(|e| e.to_string())
}

/// Writes the record into the project at `root`, unless its bytes are already those. It is the
/// one committed file a suite run writes (FS-EVAL-15, FS-EVAL-39).
///
/// # Errors
///
/// A message when it cannot be written.
pub fn write_report(root: &Path, report: &Report) -> Result<(), String> {
    let text = report_text(report)?;
    let path = root.join(REPORT);
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    sherpa_store::write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())
}
