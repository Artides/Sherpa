//! People's answers kept for calibration (FS-GATE-16): every answer to a judge's question is
//! appended to `.sherpa/calibration/findings.yaml`, every answer to a probe's guess to
//! `.sherpa/calibration/guesses.yaml`. Entries are appended as YAML sequence items, so an earlier
//! entry's bytes never change; nothing that decides whether a question is asked reads them.

use std::io::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, RecordId};

use super::GateError;
use super::finding::Raised;

/// The calibration folder, relative to the project.
pub const DIR: &str = ".sherpa/calibration";
/// The file of answers to judges' questions.
pub const FINDINGS: &str = ".sherpa/calibration/findings.yaml";
/// The file of answers to probes' guesses.
pub const GUESSES: &str = ".sherpa/calibration/guesses.yaml";

/// The probe's counts on a guess, recorded and never used to decide (FS-GATE-32).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    /// Readings made.
    pub calls: u32,
    /// Readings that raised it.
    pub raised: u32,
    /// Readings that marked it blocking.
    pub blocking: u32,
}

/// One calibration entry.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// The gate.
    pub gate: String,
    /// The check.
    pub check: String,
    /// The judge role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The tier it resolved through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    /// The model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The finding key.
    pub key: String,
    /// The element hash the answer was given on.
    pub element_hash: Hash,
    /// Samples that raised it, of the samples made.
    pub raised: Raised,
    /// Whether a program verified the evidence.
    pub verified: bool,
    /// The proposed answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    /// The answer.
    pub answer: String,
    /// Its reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Who answered.
    pub author: String,
    /// The answer's record ID.
    pub id: RecordId,
    /// A guess's counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<Counts>,
}

/// Appends `entry` to the calibration file at `path` (FS-GATE-16).
///
/// # Errors
///
/// [`GateError`] when it has no YAML form or cannot be written.
pub fn append(root: &Path, path: &str, entry: &Entry) -> Result<(), GateError> {
    let text = sherpa_text::to_yaml(&serde_json::to_value(vec![entry])?)?;
    let file = root.join(path);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)?;
    f.write_all(text.as_bytes())?;
    sherpa_store::flush::all(&f)?;
    Ok(())
}

/// The entries of a calibration file, in the order appended.
#[must_use]
pub fn read(root: &Path, path: &str) -> Vec<Entry> {
    let Ok(text) = std::fs::read_to_string(root.join(path)) else {
        return Vec::new();
    };
    let source = sherpa_text::read(&text, path);
    source
        .root
        .map(|r| r.to_json())
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

/// One row of `eval.calibration` (12-eval.md FS-EVAL-35): the answers of one judge role (or the
/// probe, for guesses) on one check, tier and model.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// `findings` or `guesses`.
    pub file: &'static str,
    /// The judge role, or the gate when the entry names none.
    pub role: String,
    /// The check.
    pub check: String,
    /// The tier.
    pub tier: String,
    /// The model.
    pub model: String,
    /// The questions answered.
    pub answered: u64,
    /// Those answered `change` (`no` for the evaluator's and the policy's checks).
    pub against: u64,
    /// Its share's Wilson 95% interval, `[low, high]`, four decimals.
    pub interval: [f64; 2],
    /// Those answered as the engine proposed.
    pub as_proposed: u64,
}

/// The calibration report of the project at `root` (12-eval.md FS-EVAL-35): computed from the
/// calibration records, per file, role, check, tier and model; a read that nothing decides on.
#[must_use]
pub fn report(root: &Path) -> Vec<Row> {
    use std::collections::BTreeMap;
    let mut rows: BTreeMap<(&'static str, String, String, String, String), Row> = BTreeMap::new();
    for (file, path) in [("findings", FINDINGS), ("guesses", GUESSES)] {
        for e in read(root, path) {
            let role = e.role.clone().unwrap_or_else(|| e.gate.clone());
            let tier = e.tier.clone().unwrap_or_default();
            let model = e.model.clone().unwrap_or_default();
            let against_word = if role == "evaluator"
                || matches!(
                    e.check.as_str(),
                    super::evaluator::EVALUATOR | super::policy::POLICY
                ) {
                "no"
            } else {
                "change"
            };
            let row = rows
                .entry((
                    file,
                    role.clone(),
                    e.check.clone(),
                    tier.clone(),
                    model.clone(),
                ))
                .or_insert_with(|| Row {
                    file,
                    role,
                    check: e.check.clone(),
                    tier,
                    model,
                    answered: 0,
                    against: 0,
                    interval: [0.0, 1.0],
                    as_proposed: 0,
                });
            row.answered += 1;
            row.against += u64::from(e.answer == against_word);
            row.as_proposed += u64::from(e.proposed.as_deref() == Some(e.answer.as_str()));
        }
    }
    rows.into_values()
        .map(|mut r| {
            let (low, high) = crate::eval::metric::wilson(r.against, r.answered);
            r.interval = [
                crate::eval::metric::round4(low),
                crate::eval::metric::round4(high),
            ];
            r
        })
        .collect()
}
