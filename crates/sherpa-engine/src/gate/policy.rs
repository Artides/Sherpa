//! The shadow policy (FS-GATE-39): a verdict computed by program from committed records for each
//! IR of a flow, written to `.sherpa/policy/<ir>-<version>.yaml`. It never approves, freezes or
//! proposes anything: each failing condition becomes a question of the flow, asked as an
//! evaluator item is (FS-GATE-38), in the evaluator's findings record.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, Hashed, IdSource, RecordId, hash_of};
use sherpa_brief::Brief;
use sherpa_ir::model::header::RiskLevel;
use sherpa_ir::project::Snapshot;
use sherpa_model::Gate;

use super::GateError;
use super::evaluator::{NO, YES, subject as ev_subject};
use super::finding::{
    Aggregate, Evidence, Finding, FindingKey, Report, Severity, State, aggregate,
};
use super::g2::Limits;
use super::language::LanguageRule;
use super::records::{self, FindingsRecord, mode_key};
use super::result::Status;

/// The folder of policy records, relative to the project.
pub const DIR: &str = ".sherpa/policy";
/// The key of a policy question.
pub const POLICY: &str = "gate.policy";

/// How one condition stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Holds {
    /// It holds.
    Holds,
    /// It fails.
    Fails,
    /// Nothing measures it (P7 only).
    Unmeasured,
}

/// The policy's verdict.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// Every condition holds.
    Confident,
    /// Only P7 is unmeasured.
    Unmeasured,
    /// A condition fails.
    NotConfident,
}

/// A policy record.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyRecord {
    /// The IR.
    pub ir: String,
    /// Its version.
    pub version: String,
    /// Its data hash.
    pub hash: Hash,
    /// P1 to P8.
    pub conditions: BTreeMap<String, Holds>,
    /// The verdict.
    pub verdict: Verdict,
}

/// The words of each condition, for its question.
fn words(p: &str) -> &'static str {
    match p {
        "P1" => "the program checks pass and the draft is the end of its recorded history",
        "P2" => {
            "every scenario was shown to a person or is unchanged since the last frozen version"
        }
        "P3" => {
            "the scenarios notice enough changes to the behaviour, and every change to a changed part"
        }
        "P4" => "no question about coverage or tracing is open and no new assumption entered",
        "P5" => "no blocking finding of a reviewer is open",
        "P6" => {
            "nothing calls for an exception: no major version, no high or lowered risk, no port at the last rung, no new variance"
        }
        "P7" => "every reviewer used is measured and has not fallen",
        _ => "no loop between models reached its bound since the last freeze",
    }
}

fn holds(b: bool) -> Holds {
    if b { Holds::Holds } else { Holds::Fails }
}

/// Computes the policy for draft `ir` from committed records (FS-GATE-39).
///
/// # Errors
///
/// [`GateError`] when the project or a record does not read.
pub fn compute(root: &Path, ir: &str, limits: &Limits) -> Result<Option<PolicyRecord>, GateError> {
    let snapshot = Snapshot::read(root)?;
    let Some(entry) = snapshot.working.get(ir) else {
        return Ok(None);
    };
    let header = entry.ir.header();
    let hash = sherpa_ir::hash::data_hash(&entry.data)?;
    let frozen = snapshot.frozen.get(ir).and_then(|v| v.values().next_back());
    let verdict = records::read_verdict(root, Gate::G2, ir, &hash)?;
    let result = verdict
        .as_ref()
        .and_then(|v| v.results.get(&mode_key(None)));
    let findings = records::read_findings(root, Gate::G2, ir)?;
    let entries = findings.as_ref().map_or(&[][..], |r| r.findings.as_slice());
    let open =
        |e: &&records::Entry| matches!(e.state, State::Open | State::Asked | State::ToChange);
    let chain_ok = !sherpa_ir::integrity::check(&snapshot).iter().any(|d| {
        d.severity == sherpa_base::Severity::Error && d.file.as_deref() == Some(&entry.path)
    });
    let p1 = result
        .and_then(|r| r.layer("program"))
        .is_some_and(|l| l.status == Status::Pass)
        && chain_ok;
    let scenarios = |d: &serde_json::Value| d.get("scenarios").cloned();
    let p2 = scenarios(&entry.data).is_none_or(|s| s.as_array().is_none_or(Vec::is_empty))
        || frozen.is_some_and(|f| scenarios(&f.data) == scenarios(&entry.data));
    let p3 = verdict
        .as_ref()
        .and_then(|v| v.program.as_ref())
        .is_none_or(|p| {
            p.changed.is_empty()
                && (p.countable == 0
                    || u64::from(p.killed) * 1000
                        >= u64::from(p.countable) * u64::from(limits.mutation_score))
        });
    let new_assumption = header.assumptions.iter().any(|a| {
        frozen.is_none_or(|f| {
            !f.ir
                .header()
                .assumptions
                .iter()
                .any(|b| b.statement == a.statement)
        })
    });
    let p4 = !entries
        .iter()
        .filter(open)
        .any(|e| matches!(e.finding.key.check(), "g2.uncovered" | "g2.untraced"))
        && !new_assumption;
    let p5 = !entries
        .iter()
        .filter(open)
        .any(|e| e.finding.severity == Severity::Blocking && e.finding.role.is_some());
    let lowered = frozen.is_some_and(|f| header.risk.level < f.ir.header().risk.level);
    let major = frozen.is_some_and(|f| header.version.major > f.ir.header().version.major);
    let new_variance = !header.variances.is_empty()
        && frozen.is_none_or(|f| {
            serde_json::to_value(&f.ir.header().variances).ok()
                != serde_json::to_value(&header.variances).ok()
        });
    let p6 = header.risk.level != RiskLevel::High
        && !lowered
        && !major
        && !header.risk.reasons.iter().any(|r| r == "l4-port")
        && !new_variance;
    let p8 = !entries
        .iter()
        .any(|e| e.escalated || e.rounds >= limits.finding_rounds)
        && findings
            .as_ref()
            .is_none_or(|r| r.reviews_of(&header.version.to_string()) < limits.g2_reviews);
    let mut conditions = BTreeMap::new();
    conditions.insert("P1".to_owned(), holds(p1));
    conditions.insert("P2".to_owned(), holds(p2));
    conditions.insert("P3".to_owned(), holds(p3));
    conditions.insert("P4".to_owned(), holds(p4));
    conditions.insert("P5".to_owned(), holds(p5));
    conditions.insert("P6".to_owned(), holds(p6));
    // No accepted G0 baseline measures a judge yet (12-eval).
    conditions.insert("P7".to_owned(), Holds::Unmeasured);
    conditions.insert("P8".to_owned(), holds(p8));
    let failing = conditions.values().filter(|h| **h == Holds::Fails).count();
    let verdict = if failing > 0 {
        Verdict::NotConfident
    } else if conditions.values().any(|h| *h == Holds::Unmeasured) {
        Verdict::Unmeasured
    } else {
        Verdict::Confident
    };
    Ok(Some(PolicyRecord {
        ir: ir.to_owned(),
        version: header.version.to_string(),
        hash,
        conditions,
        verdict,
    }))
}

/// The path of the policy record of `ir` at `version`.
#[must_use]
pub fn path(ir: &str, version: &str) -> String {
    format!("{DIR}/{ir}-{version}.yaml")
}

#[derive(Serialize)]
struct ItemKey<'a> {
    ir: &'a str,
    hash: &'a Hash,
    condition: &'a str,
}

impl Hashed for ItemKey<'_> {
    const PURPOSE: &'static str = "policy-item/1";
}

#[expect(
    clippy::too_many_lines,
    reason = "the records, the questions, then their merge into the evaluator's record"
)]
/// Computes and writes the policy of each draft `irs` of flow `flow`, and asks each failing
/// condition as a question of the flow (FS-GATE-39). Returns the records.
///
/// # Errors
///
/// [`GateError`] when a record does not read or cannot be written, or a question fails the
/// language rule.
pub fn run(
    root: &Path,
    flow: &RecordId,
    brief: &Brief,
    irs: &[String],
    limits: &Limits,
    ids: &dyn IdSource,
) -> Result<Vec<PolicyRecord>, GateError> {
    let subject = ev_subject(flow);
    let snapshot = Snapshot::read(root)?;
    let mut record = records::read_findings(root, Gate::G2, &subject)?.unwrap_or_else(|| {
        FindingsRecord::new(
            Gate::G2,
            &subject,
            sherpa_base::Hash::of_bytes(subject.as_bytes()),
        )
    });
    let rule = LanguageRule::for_brief(brief);
    let mut out = Vec::new();
    let mut reports = Vec::new();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for ir in irs {
        let Some(p) = compute(root, ir, limits)? else {
            continue;
        };
        let text = sherpa_text::to_yaml(&serde_json::to_value(&p)?)?;
        sherpa_store::write_atomic(&root.join(path(ir, &p.version)), text.as_bytes())?;
        let title = snapshot
            .working
            .get(ir)
            .map_or_else(String::new, |e| e.ir.header().title.clone());
        for (c, h) in &p.conditions {
            if *h != Holds::Fails {
                continue;
            }
            let Ok(key) = FindingKey::new(POLICY, &[ir, c]) else {
                continue;
            };
            texts.insert(
                key.to_string(),
                format!(
                    "The shadow policy could not confirm that {} for the specification of \"{title}\". Is it intended?\n\nReferences\n- finding: {key}\n- about: {ir}\n- condition: {c}\n- options: yes, no; proposed: yes\n",
                    words(c)
                ),
            );
            reports.push(Report {
                key,
                elements: vec![c.clone()],
                evidence: Evidence {
                    program: Some(format!("policy {c} fails")),
                    ..Evidence::default()
                },
                may_block: false,
            });
        }
        out.push(p);
    }
    let problems: Vec<_> = texts.values().flat_map(|t| rule.check_text(t)).collect();
    if !problems.is_empty() {
        return Err(GateError::Language(problems));
    }
    let (mut findings, _) = aggregate(&[reports], Aggregate::Any, None);
    for f in &mut findings {
        let ir = f
            .key
            .as_str()
            .split(':')
            .nth(1)
            .unwrap_or_default()
            .to_owned();
        f.about = vec![ir];
        f.severity = Severity::Question;
        f.options = vec![YES.into(), NO.into()];
        f.proposed = Some(YES.into());
    }
    let hashes: BTreeMap<String, Hash> = out.iter().map(|p| (p.ir.clone(), p.hash)).collect();
    let item_hash = |f: &Finding| {
        let ir = f.about.first().cloned().unwrap_or_default();
        let h = hashes.get(&ir).copied().unwrap_or(record_hash(&ir));
        hash_of(&ItemKey {
            ir: &ir,
            hash: &h,
            condition: f.elements.first().map_or("", String::as_str),
        })
        .unwrap_or(h)
    };
    // The policy's questions are merged into the evaluator's record without touching its items.
    let mut kept: Vec<records::Entry> = Vec::new();
    let mut policy = FindingsRecord::new(Gate::G2, &subject, record.subject_hash);
    policy.findings = record
        .findings
        .iter()
        .filter(|e| e.finding.key.check() == POLICY)
        .cloned()
        .collect();
    kept.extend(
        record
            .findings
            .iter()
            .filter(|e| e.finding.key.check() != POLICY)
            .cloned(),
    );
    {
        let mut all: Vec<&mut Finding> = findings.iter_mut().collect();
        policy.reconcile(
            record.subject_hash,
            &mut all,
            &item_hash,
            &|_| "A condition the shadow policy could not confirm".to_owned(),
            ids,
        );
    }
    for e in &mut policy.findings {
        if e.state == State::Open
            && let Some(t) = texts.get(e.finding.key.as_str())
        {
            e.state = State::Asked;
            e.flow = Some(*flow);
            e.question = Some(t.clone());
        }
    }
    kept.extend(policy.findings);
    record.findings = kept;
    records::write_findings(root, &record)?;
    Ok(out)
}

fn record_hash(ir: &str) -> Hash {
    Hash::of_bytes(ir.as_bytes())
}
