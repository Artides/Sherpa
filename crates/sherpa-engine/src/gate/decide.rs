//! `finding.decide` (FS-GATE-14): a person's recorded answer to a gate's question, bound to the
//! element hash it was given on, and kept for calibration (FS-GATE-16). It never answers a
//! blocking finding: a person answers a finding only once it is a question.

use std::path::Path;

use sherpa_base::{Diagnostic, IdSource, RecordId, RecordKind, RuleId};
use sherpa_model::{Gate, ModelConfig};

use super::GateError;
use super::calibration::{self, Counts};
use super::finding::{KEEP, Severity, State};
use super::records::{self, Given};

/// The finding named is not in the subject's findings record (exit 2).
pub const NO_FINDING: RuleId = RuleId::new("gate/no-finding");
/// The finding is not a question waiting for a person (exit 2).
pub const NOT_ASKED: RuleId = RuleId::new("gate/not-asked");
/// The answer is not one of the question's options (exit 2).
pub const OPTION: RuleId = RuleId::new("gate/option");
/// A `keep` without a reason (exit 2).
pub const REASON: RuleId = RuleId::new("gate/reason");

/// A person's answer to one question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// The finding: its key or its record ID.
    pub finding: String,
    /// The option chosen.
    pub chose: String,
    /// Why, in the person's words or naming a source (FS-GATE-14).
    pub reason: Option<String>,
    /// Who answers.
    pub author: String,
}

/// What a decision recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decided {
    /// The finding's key.
    pub key: String,
    /// The answer's record ID.
    pub id: RecordId,
}

fn usage(rule: RuleId, finding: &str) -> GateError {
    GateError::Usage(Box::new(Diagnostic::error(rule).with("finding", finding)))
}

/// Records `decision` on the findings record of `gate` on `subject` and appends it to the
/// calibration file of its kind (FS-GATE-14, FS-GATE-16).
///
/// # Errors
///
/// `gate/no-finding`, `gate/not-asked`, `gate/option` or `gate/reason` (exit 2); a record that
/// does not read or cannot be written.
pub fn decide(
    root: &Path,
    config: &ModelConfig,
    ids: &dyn IdSource,
    gate: Gate,
    subject: &str,
    decision: &Decision,
) -> Result<Decided, GateError> {
    let Some(mut record) = records::read_findings(root, gate, subject)? else {
        return Err(usage(NO_FINDING, &decision.finding));
    };
    let Some(entry) = record
        .findings
        .iter()
        .find(|e| {
            e.finding.key.as_str() == decision.finding || e.id.to_string() == decision.finding
        })
        .cloned()
    else {
        return Err(usage(NO_FINDING, &decision.finding));
    };
    if entry.finding.severity != Severity::Question
        || !matches!(entry.state, State::Asked | State::Open)
    {
        return Err(usage(NOT_ASKED, &decision.finding));
    }
    if !entry.finding.options.contains(&decision.chose) {
        return Err(GateError::Usage(Box::new(
            Diagnostic::error(OPTION)
                .with("finding", decision.finding.clone())
                .with("chose", decision.chose.clone())
                .with("options", entry.finding.options.join(", ")),
        )));
    }
    let reason = decision.reason.clone().filter(|r| !r.trim().is_empty());
    if decision.chose == KEEP && reason.is_none() {
        return Err(usage(REASON, &decision.finding));
    }
    let id = RecordId::draw(RecordKind::Act, ids);
    let key = entry.finding.key.to_string();
    record.decide(
        &key,
        Given {
            turn: None,
            chose: Some(decision.chose.clone()),
            element_hash: entry.element_hash,
            reason: reason.clone(),
            author: Some(decision.author.clone()),
            id: Some(id),
        },
    );
    records::write_findings(root, &record)?;
    let resolved = entry
        .finding
        .role
        .and_then(|r| config.resolve(r, Some(gate)).ok());
    let check = entry.finding.key.check().to_owned();
    let guess = check == super::g2::GUESS;
    let counts = guess.then(|| {
        let verdicts = records::verdicts(root, gate, subject);
        let entries: Vec<_> = verdicts
            .iter()
            .filter(|v| v.subject_hash == record.subject_hash)
            .flat_map(|v| v.checks.iter().cloned())
            .collect();
        let (calls, raised, blocking) = super::g2::guess_counts(&entries, &key);
        Counts {
            calls,
            raised,
            blocking,
        }
    });
    let cal = calibration::Entry {
        gate: gate.as_str().to_owned(),
        check,
        role: entry.finding.role.map(|r| r.as_str().to_owned()),
        tier: resolved.as_ref().map(|r| r.tier.as_str().to_owned()),
        model: resolved.map(|r| r.model),
        key: key.clone(),
        element_hash: entry.element_hash,
        raised: entry.finding.raised,
        verified: entry.finding.verified,
        proposed: entry.finding.proposed.clone(),
        answer: decision.chose.clone(),
        reason,
        author: decision.author.clone(),
        id,
        counts,
    };
    let path = if guess {
        calibration::GUESSES
    } else {
        calibration::FINDINGS
    };
    calibration::append(root, path, &cal)?;
    Ok(Decided { key, id })
}
