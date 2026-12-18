//! G2's layer 1 (FS-GATE-30): the program checks of the IR and what it requires, the brief, the
//! providers, the scenarios and the mutants; the draft's assumptions, the mutation search's
//! proposals and the survivors no proposal kills are its questions.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};
use sherpa_base::{Diagnostic, RuleId, Severity as DiagSeverity};
use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_sem::journeys::JourneyPrepared;
use sherpa_sem::mutants::{Mutator, Outcome, Report as MutationReport};
use sherpa_sem::scenarios::Prepared;

use super::locate::{Ctx, value_hash};
use super::{Limits, Subject};
use crate::gate::finding::{
    Aggregate, Evidence, Finding, FindingKey, KEEP, Quote, Report, aggregate,
};
use crate::gate::records::{ProgramEvidence, Proposed, Refuted};

/// The brief is not confirmed, or its current hash did not pass harmonise (FS-GATE-30).
pub const BRIEF: RuleId = RuleId::new("gate/brief");
/// A required file that is neither frozen nor a draft of the same flow (FS-GATE-30).
pub const PROVIDER: RuleId = RuleId::new("gate/provider");

/// The check of layer 1's diagnostics.
pub const PROGRAM: &str = "g2.program";
/// The check of an assumption no person answered (FS-GATE-30, 06 FS-WRITE-18).
pub const ASSUMPTION: &str = "g2.assumption";
/// The check of a file's proposed scenarios (FS-GATE-30, 04 FS-SEM-56).
pub const PROPOSALS: &str = "g2.proposals";
/// The check of a survivor no proposal kills (FS-GATE-30, 04 FS-SEM-36).
pub const SURVIVOR: &str = "g2.survivor";

/// The option that adds a group of proposals.
pub const ADD: &str = "add";
/// The option that describes a scenario for a survivor.
pub const DESCRIBE: &str = "describe";
/// The option that declares a survivor equivalent.
pub const EQUIVALENT: &str = "equivalent";

/// What layer 1 gave.
pub(super) struct Layer1 {
    pub findings: Vec<Finding>,
    pub evidence: ProgramEvidence,
}

/// The check context of the IR checks: the brief's entries, the team rules, the targets.
fn check_context(root: &Path, ctx: &Ctx<'_>) -> sherpa_ir::check::Context {
    let rules: BTreeSet<String> = crate::gate::rules::read(root)
        .into_iter()
        .map(|r| r.id)
        .collect();
    sherpa_ir::check::Context {
        root: Some(root.to_owned()),
        brief: Some(
            ctx.brief
                .entries()
                .iter()
                .map(|e| e.id().to_string())
                .collect(),
        ),
        decisions: None,
        rules: (!rules.is_empty()).then_some(rules),
        targets: (!ctx.targets.is_empty()).then(|| ctx.targets.iter().cloned().collect()),
        context_tokens: None,
    }
}

fn place(d: &Diagnostic, ir: &str) -> String {
    d.pointer
        .clone()
        .filter(|p| !p.is_empty())
        .or_else(|| d.file.clone())
        .unwrap_or_else(|| ir.to_owned())
        .replace([':', '#', '\n', '\r'], "_")
}

/// The errors of the checks on the draft and what it requires.
fn diagnostics(
    root: &Path,
    ctx: &Ctx<'_>,
    links: &Links<'_>,
    subject: &Subject<'_>,
) -> Vec<Diagnostic> {
    let context = check_context(root, ctx);
    let mut out = sherpa_sem::scenarios::blocking(ctx.snapshot, links, ctx.ir, &context);
    out.extend(
        sherpa_ir::integrity::check(ctx.snapshot)
            .into_iter()
            .filter(|d| {
                d.severity == DiagSeverity::Error && d.file.as_deref() == Some(&ctx.entry.path)
            }),
    );
    if !subject.brief_confirmed {
        out.push(Diagnostic::error(BRIEF).with("brief", ctx.brief.id.clone()));
    }
    for r in &ctx.entry.ir.header().requires {
        let frozen = ctx.snapshot.frozen.contains_key(&r.ir);
        if !frozen && !subject.drafts.contains(&r.ir) {
            out.push(
                Diagnostic::error(PROVIDER)
                    .at(ctx.entry.path.clone(), None)
                    .with("provider", r.ir.clone()),
            );
        }
    }
    out
}

/// The mutation evidence of a report.
fn mutation_evidence(report: &MutationReport, evidence: &mut ProgramEvidence) {
    let n = |x: usize| u32::try_from(x).unwrap_or(u32::MAX);
    let killed = report
        .mutants
        .iter()
        .filter(|m| m.outcome == Outcome::Killed)
        .count();
    let countable = report
        .mutants
        .iter()
        .filter(|m| matches!(m.outcome, Outcome::Killed | Outcome::Survived { .. }))
        .count();
    evidence.killed = n(killed);
    evidence.countable = n(countable);
    for m in &report.mutants {
        if let Outcome::Survived {
            counterexample: Some(walk),
        } = &m.outcome
        {
            evidence.refuted.push(Refuted {
                mutant: m.id.clone(),
                walk: walk.clone(),
            });
        }
        if matches!(m.outcome, Outcome::Survived { .. }) {
            evidence.survivors.push(m.id.clone());
            if m.changed {
                evidence.changed.push(m.id.clone());
            }
        }
    }
}

/// Runs the scenarios and the mutants of a feature; returns their errors.
fn feature_runs(
    root: &Path,
    ctx: &Ctx<'_>,
    links: &Links<'_>,
    limits: &Limits,
    evidence: &mut ProgramEvidence,
) -> Vec<Diagnostic> {
    let prepared = Prepared::new(ctx.snapshot, links, ctx.entry, Some(root));
    let prog = prepared.program();
    let mut out: Vec<Diagnostic> = Vec::new();
    let names: Vec<String> = ctx
        .entry
        .data
        .get("scenarios")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    for (name, r) in sherpa_sem::scenarios::run_all(&prog) {
        if let Some(failure) = r.failure {
            let i = names.iter().position(|n| *n == name).unwrap_or(0);
            out.push(
                Diagnostic::error(RuleId::new("ir/scenario/fails"))
                    .at(ctx.entry.path.clone(), None)
                    .pointer(format!("/scenarios/{i}"))
                    .with("scenario", name)
                    .with("kind", failure.kind),
            );
        }
    }
    if !out.is_empty() {
        return out;
    }
    let mutator = Mutator::new(
        ctx.snapshot,
        links,
        ctx.entry,
        &prepared.files,
        prepared.catalogue.as_ref(),
    );
    let previous = ctx
        .snapshot
        .frozen
        .get(ctx.ir)
        .and_then(|v| v.values().next_back());
    // A declarations record that does not read declares nothing; its mutants stay survivors.
    let declared = super::super::mutants::read(root, ctx.ir).unwrap_or_default();
    let declarations = super::super::mutants::for_report(&declared);
    let (report, found) = mutator.report(&prog, previous, &declarations, limits.threshold());
    mutation_evidence(&report, evidence);
    out.extend(
        found
            .into_iter()
            .filter(|d| d.severity == DiagSeverity::Error),
    );
    if !evidence.survivors.is_empty() {
        let proposals = mutator.propose(&prog, &report, limits.search);
        evidence.proposals = proposals
            .proposals
            .iter()
            .filter_map(|p| {
                Some(Proposed {
                    scenario: serde_json::to_value(&p.scenario).ok()?,
                    kills: p.kills.clone(),
                })
            })
            .collect();
        evidence.unkilled = proposals.unkilled;
    }
    out
}

/// Runs the journeys and the mutants of a composition; returns their errors.
fn composition_runs(
    root: &Path,
    ctx: &Ctx<'_>,
    links: &Links<'_>,
    limits: &Limits,
    evidence: &mut ProgramEvidence,
) -> Vec<Diagnostic> {
    let Some(prepared) = JourneyPrepared::new(ctx.snapshot, links, ctx.entry, Some(root)) else {
        return Vec::new();
    };
    let jp = prepared.program();
    let out = sherpa_sem::journeys::failing(&jp);
    if !out.is_empty() {
        return out;
    }
    let previous = ctx
        .snapshot
        .frozen
        .get(ctx.ir)
        .and_then(|v| v.values().next_back())
        .and_then(|e| match &e.ir {
            IrFile::Composition(c) => Some(c.body.clone()),
            _ => None,
        });
    let (report, found) =
        sherpa_sem::journeys::report(&jp, previous.as_ref(), &[], limits.threshold());
    mutation_evidence(&report, evidence);
    found
        .into_iter()
        .filter(|d| d.severity == DiagSeverity::Error)
        .collect()
}

fn question(key: FindingKey, elements: Vec<String>, evidence: Evidence) -> Report {
    Report {
        key,
        elements,
        evidence,
        may_block: false,
    }
}

/// Runs layer 1 on the draft.
#[expect(
    clippy::too_many_lines,
    reason = "the checks, then the assumptions, proposals and survivors as questions"
)]
pub(super) fn run(
    root: &Path,
    ctx: &Ctx<'_>,
    links: &Links<'_>,
    subject: &Subject<'_>,
    limits: &Limits,
) -> Layer1 {
    let mut evidence = ProgramEvidence::default();
    let mut errors = diagnostics(root, ctx, links, subject);
    if errors.is_empty() {
        errors.extend(match &ctx.entry.ir {
            IrFile::Feature(_) => feature_runs(root, ctx, links, limits, &mut evidence),
            IrFile::Composition(_) => composition_runs(root, ctx, links, limits, &mut evidence),
            _ => Vec::new(),
        });
    }
    let mut reports: Vec<Report> = errors
        .iter()
        .filter_map(|d| {
            let key = FindingKey::new(PROGRAM, &[d.rule.as_str(), &place(d, ctx.ir)]).ok()?;
            let mut detail: Vec<String> =
                d.params.iter().map(|(k, v)| format!("{k} {v}")).collect();
            detail.sort();
            Some(Report {
                key,
                elements: Vec::new(),
                evidence: Evidence {
                    program: Some(d.rule.to_string()),
                    why: detail.join("; "),
                    ..Evidence::default()
                },
                may_block: true,
            })
        })
        .collect();
    for (i, a) in ctx.entry.ir.header().assumptions.iter().enumerate() {
        let Ok(key) = FindingKey::new(ASSUMPTION, &[ctx.ir, &(i + 1).to_string()]) else {
            continue;
        };
        reports.push(question(
            key,
            Vec::new(),
            Evidence {
                quotes: vec![Quote {
                    source: ctx.ir.to_owned(),
                    text: a.statement.clone(),
                    found: true,
                }],
                program: Some("assumption".into()),
                why: a.statement.clone(),
                ..Evidence::default()
            },
        ));
    }
    // The file's packet: its proposals, and the declarations a walk refuted (08 FS-FLOW-24/25).
    if (!evidence.proposals.is_empty() || !evidence.refuted.is_empty())
        && let Ok(key) = FindingKey::new(PROPOSALS, &[ctx.ir])
    {
        let ids: Vec<String> = evidence
            .proposals
            .iter()
            .filter_map(|p| {
                p.scenario
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .collect();
        reports.push(question(
            key,
            Vec::new(),
            Evidence {
                program: Some("proposals".into()),
                why: ids.join(", "),
                ..Evidence::default()
            },
        ));
    }
    for m in &evidence.unkilled {
        let (op, rest) = m.split_once(':').unwrap_or((m.as_str(), ctx.ir));
        let Ok(key) = FindingKey::new(SURVIVOR, &[op, rest]) else {
            continue;
        };
        reports.push(question(
            key,
            Vec::new(),
            Evidence {
                program: Some(format!("survivor {m}")),
                ..Evidence::default()
            },
        ));
    }
    let (mut findings, _) = aggregate(&[reports], Aggregate::Any, None);
    for f in &mut findings {
        let check = f.key.check().to_owned();
        match check.as_str() {
            PROGRAM => {
                f.options.clear();
                f.proposed = None;
            }
            ASSUMPTION => {
                f.proposed = Some(KEEP.into());
            }
            PROPOSALS => {
                f.options = vec![ADD.into(), KEEP.into()];
                f.proposed = Some(ADD.into());
            }
            SURVIVOR => {
                f.options = vec![DESCRIBE.into(), EQUIVALENT.into()];
                f.proposed = Some(DESCRIBE.into());
            }
            _ => {}
        }
    }
    Layer1 { findings, evidence }
}

/// The hash of a file's proposals packet: its proposals, and the refuted declarations when there
/// are some (08 FS-FLOW-24).
#[must_use]
pub fn packet_hash(evidence: &ProgramEvidence) -> sherpa_base::Hash {
    let proposals = serde_json::to_value(&evidence.proposals).unwrap_or(Value::Null);
    if evidence.refuted.is_empty() {
        value_hash(&proposals)
    } else {
        let refuted = serde_json::to_value(&evidence.refuted).unwrap_or(Value::Null);
        value_hash(&json!([proposals, refuted]))
    }
}

/// The element hash of a layer 1 finding: the assumption's statement, the proposals, or the draft.
pub(super) fn element_hash(
    ctx: &Ctx<'_>,
    f: &Finding,
    evidence: &ProgramEvidence,
) -> sherpa_base::Hash {
    match f.key.check() {
        ASSUMPTION => value_hash(&json!(f.evidence.why)),
        PROPOSALS => packet_hash(evidence),
        _ => ctx.hash,
    }
}
