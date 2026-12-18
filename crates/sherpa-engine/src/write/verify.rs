//! Verify: the flow's steps after its drafts are written, up to the green light (07 FS-GATE-11…17,
//! FS-GATE-29…38; 06 FS-WRITE-23…27, FS-WRITE-30). Where it stands is a pure read ([`status`]):
//!
//! 1. G2 on each draft, in kind order, whose current data hash or brief hash it has not run on
//!    (`verify`);
//! 2. the reviser on a draft with a blocking finding or a change a person asked for, then G2 again
//!    (`revise`); a program finding still raised at `limits.findingRounds` asks the flow;
//! 3. the gates' open questions, grouped, waiting for `finding.decide` ([`decide`]);
//! 4. the evaluator on the flow's drafts, once every G2 is clear (`evaluate`), and its questions;
//! 5. the green-light packet's staging (`stage`, 08, a later milestone).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde_json::Value;
use sherpa_base::RecordId;
use sherpa_brief::model::By as BriefBy;
use sherpa_ir::project::Snapshot;

use super::revise::{self, Exit, Handed, Intent};
use super::status::{KIND_ORDER, last_clarify};
use super::{clarify, current_brief, scenarios};
use crate::flow::{FlowRecord, Subject as FlowSubject};
use crate::gate::decide::{self, Decided, Decision};
use crate::gate::evaluator::{self, Evaluator};
use crate::gate::finding::{Severity, State};
use crate::gate::g2::{self, G2, Limits, Subject};
use crate::gate::records::{self, ReviserSide};
use crate::gate::{Gate, GateError};
use crate::interview::status::{Act, Next, Status, Waiting};
use crate::interview::view::View;
use crate::interview::{Env, InterviewError, Settings, ask_about};

/// The flow's drafts, in kind order then name: every file a kind's turn of the flow wrote.
#[must_use]
pub fn drafts(record: &FlowRecord) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for kind in KIND_ORDER {
        let mut files: Vec<String> = record
            .writing
            .kinds
            .iter()
            .filter(|k| k.kind == kind)
            .flat_map(|k| k.files.iter().cloned())
            .collect();
        files.sort();
        files.dedup();
        for f in files {
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    // A flow on frozen files holds the versions it opened, in the order they will freeze
    // (08 FS-FLOW-03).
    for h in &record.irs {
        if !out.contains(&h.ir) {
            out.push(h.ir.clone());
        }
    }
    out
}

/// The dependents outside the flow whose G2 judges asked at the staging and that the flow does
/// not hold (decision 0210).
#[must_use]
pub fn dependents(record: &FlowRecord) -> Vec<String> {
    let held = drafts(record);
    record
        .dependents
        .iter()
        .filter(|d| !held.contains(d))
        .cloned()
        .collect()
}

/// Whether G2 must run on `ir`: no result for its current data hash, or one on another brief
/// hash.
fn needs_g2(
    root: &std::path::Path,
    snapshot: &Snapshot,
    ir: &str,
    brief: &sherpa_base::Hash,
) -> Result<bool, InterviewError> {
    let Some(entry) = snapshot.working.get(ir) else {
        return Ok(false);
    };
    let hash = sherpa_ir::hash::data_hash(&entry.data)?;
    let Some(on) = g2::ran_on(root, ir, &hash) else {
        return Ok(true);
    };
    Ok(on != *brief)
}

/// The findings of `ir` the reviser is handed: blocking ones still raised, and changes a person
/// asked for (FS-GATE-11, FS-GATE-14).
fn handed_entries(root: &std::path::Path, ir: &str) -> Result<Vec<records::Entry>, GateError> {
    Ok(
        records::read_findings(root, Gate::G2, ir)?.map_or_else(Vec::new, |r| {
            // While the file's proposals packet waits for a person, its mutation findings wait
            // with it: the person's act settles them, not the reviser (08 FS-FLOW-24).
            let packet_waits = r.findings.iter().any(|e| {
                matches!(
                    e.finding.key.check(),
                    g2::program::PROPOSALS | g2::program::SURVIVOR
                ) && matches!(e.state, State::Open | State::Asked)
            });
            r.findings
                .into_iter()
                .filter(|e| {
                    (e.finding.severity == Severity::Blocking
                        && matches!(e.state, State::Open | State::Asked)
                        && !(packet_waits && is_mutation(e)))
                        || e.state == State::ToChange
                })
                .collect()
        }),
    )
}

/// Whether `e` is a mutation finding of the program layer (04 FS-SEM-34, FS-SEM-35).
fn is_mutation(e: &records::Entry) -> bool {
    e.finding
        .evidence
        .program
        .as_deref()
        .is_some_and(|p| p.starts_with("ir/scenario/mutation"))
}

pub(crate) fn decide_wait(e: &records::Entry) -> Waiting {
    Waiting {
        acts: vec![Act::Decide],
        link: None,
        question: None,
        questions: Vec::new(),
        reviser_question: None,
        flow_question: None,
        finding: Some(e.id),
        packet: None,
        banner: None,
        list: Vec::new(),
        why: e.question.clone().unwrap_or_else(|| e.title.clone()),
    }
}

/// Where Verify stands, once every draft is written: the step or the wait it sets on `st`.
///
/// # Errors
///
/// [`InterviewError`] when the brief or a record does not read.
pub fn status(
    root: &std::path::Path,
    view: &View,
    _settings: &Settings,
    st: &mut Status,
) -> Result<(), InterviewError> {
    let record = &view.record;
    let loaded = sherpa_brief::load::load(
        root,
        &record.brief,
        &sherpa_brief::check::Context::default(),
    );
    let Some(brief) = loaded.brief else {
        return Err(InterviewError::Record(Box::new(
            loaded
                .diagnostics
                .into_iter()
                .next()
                .unwrap_or_else(|| sherpa_base::Diagnostic::error(sherpa_brief::load::UNREADABLE)),
        )));
    };
    let irs = drafts(record);
    // One read of the project and one hash of the brief for every draft (a read answers in
    // under 200 ms, 14 FS-PROTO-06).
    let snapshot = Snapshot::read(root)?;
    let brief_hash = brief.hash()?;
    for ir in &irs {
        if needs_g2(root, &snapshot, ir, &brief_hash)? {
            st.next = Some(Next::Verify { ir: ir.clone() });
            return Ok(());
        }
    }
    for ir in &irs {
        if !handed_entries(root, ir)?.is_empty() {
            st.next = Some(Next::Revise { ir: ir.clone() });
            return Ok(());
        }
    }
    // Decision 0210, 08 FS-FLOW-23: a dependent whose judges asked at the staging; a change a
    // person asked on it adds it to the flow.
    let judged = dependents(record);
    for ir in &judged {
        if !handed_entries(root, ir)?.is_empty() {
            st.next = Some(Next::Join { ir: ir.clone() });
            return Ok(());
        }
    }
    let mut asking = irs.clone();
    asking.extend(judged);
    let groups = g2::open_questions(root, &asking)?;
    if let Some((ir, e)) = groups
        .iter()
        .flat_map(|(ir, es)| es.iter().map(move |e| (ir, e)))
        .find(|(_, e)| e.routed.is_none())
    {
        let mut w = decide_wait(e);
        // A file's proposals packet waits for `flow.acceptScenarios` (08 FS-FLOW-24).
        if matches!(
            e.finding.key.check(),
            g2::program::PROPOSALS | g2::program::SURVIVOR
        ) && let Some(p) = crate::flow::survivors::packet(root, ir)?
        {
            w.acts.insert(0, Act::AcceptScenarios);
            w.packet = Some(p.hash);
        }
        st.waiting = Some(w);
        return Ok(());
    }
    let pending_change = records::read_findings(root, Gate::G2, &evaluator::subject(&record.id))?
        .is_some_and(|r| r.findings.iter().any(|e| e.state == State::ToChange));
    // A rename asks no model (08 FS-FLOW-20): no evaluator.
    let evaluates = record.entry != crate::flow::Entry::Refactor;
    if evaluates && (pending_change || !evaluator::ran(root, &snapshot, &record.id, &brief, &irs)?)
    {
        st.next = Some(Next::Evaluate);
        return Ok(());
    }
    if let Some(e) = evaluator::open(root, &record.id)?.first() {
        st.waiting = Some(decide_wait(e));
        return Ok(());
    }
    st.next = Some(Next::Stage);
    Ok(())
}

/// Runs Verify's step `step` on flow `id`.
///
/// # Errors
///
/// [`InterviewError`] from the step.
pub fn run(env: &Env<'_>, id: &RecordId, step: &Next) -> Result<(), InterviewError> {
    match step {
        Next::Verify { ir } => verify(env, id, ir),
        Next::Revise { ir } => revise_step(env, id, ir),
        Next::Evaluate => evaluate(env, id),
        _ => Ok(()),
    }
}

/// The G2 of `env` on the flow's draft `ir`.
fn gate<'a>(env: &'a Env<'a>, judges: bool) -> G2<'a> {
    G2 {
        root: env.root,
        runner: env.runner,
        ids: env.ids,
        limits: Limits::from_settings(env.settings),
        targets: env
            .context
            .targets
            .as_ref()
            .map_or_else(Vec::new, |t| t.iter().cloned().collect()),
        keep: BTreeSet::new(),
        judges,
    }
}

/// G2 on draft `ir` (FS-GATE-29); a question about the brief only is routed to a clarify link
/// (FS-GATE-15).
///
/// # Errors
///
/// [`InterviewError`] from G2, or a record that cannot be written.
pub fn verify(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let brief = current_brief(env, &record)?;
    let confirmed = clarify::is_confirmed(env.root, &record, &brief)?;
    let drafts: BTreeSet<String> = drafts(&record).into_iter().collect();
    let judges = record.entry != crate::flow::Entry::Refactor;
    let outcome = gate(env, judges).run(&Subject {
        ir,
        brief: &brief,
        brief_confirmed: confirmed,
        drafts: &drafts,
        flow: Some(*id),
    })?;
    if outcome.to_route.is_empty() {
        return Ok(());
    }
    let mut findings = records::read_findings(env.root, Gate::G2, ir)?.ok_or_else(|| {
        InterviewError::Record(Box::new(sherpa_base::Diagnostic::error(
            records::RECORD_UNREADABLE,
        )))
    })?;
    for f in &outcome.to_route {
        let Some(e) = findings.get(f.key.as_str()) else {
            continue;
        };
        let words = crate::gate::language::body(e.question.as_deref().unwrap_or_default())
            .trim()
            .to_owned();
        let intent = Intent {
            title: e.title.clone(),
            question: words,
            options: f.options.clone(),
            proposed: f.proposed.clone().unwrap_or_default(),
            about: f.about.clone(),
        };
        let record = env.record(id)?;
        if revise::route(env, &record, &intent, BriefBy::Judge)? {
            let view = View::load(env.root, &env.record(id)?)?;
            let link = last_clarify(&view).map(|l| l.id.clone());
            if let Some(entry) = findings.get_mut(f.key.as_str()) {
                entry.routed = link;
            }
        }
    }
    records::write_findings(env.root, &findings)?;
    Ok(())
}

/// The reviser on draft `ir`'s blocking findings and asked changes, then G2 again (FS-GATE-11,
/// FS-WRITE-23…27). A program finding still raised after `limits.findingRounds` rounds asks the
/// flow, naming the draft, the bound and what still blocks.
///
/// # Errors
///
/// [`InterviewError`] from the reviser or G2.
pub fn revise_step(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<(), InterviewError> {
    let bound = env.settings.finding_rounds;
    let Some(mut findings) = records::read_findings(env.root, Gate::G2, ir)? else {
        return Ok(());
    };
    let handed = handed_entries(env.root, ir)?;
    let spent: Vec<&records::Entry> = handed
        .iter()
        .filter(|e| e.finding.key.check() == g2::program::PROGRAM && e.rounds >= bound)
        .collect();
    if !spent.is_empty() {
        if spent.iter().all(|e| e.escalated) {
            // The flow's question about the bound was answered: a new bound of rounds.
            for e in &mut findings.findings {
                if e.escalated && e.finding.key.check() == g2::program::PROGRAM {
                    e.rounds = 0;
                    e.escalated = false;
                }
            }
            records::write_findings(env.root, &findings)?;
        } else {
            let reasons: Vec<String> = spent
                .iter()
                .map(|e| format!("{}: {}", e.finding.key, e.finding.evidence.why))
                .collect();
            for e in &mut findings.findings {
                if spent.iter().any(|s| s.id == e.id) {
                    e.escalated = true;
                }
            }
            records::write_findings(env.root, &findings)?;
            let record = env.record(id)?;
            ask_about(
                env,
                &record,
                FlowSubject::Ir(ir.to_owned()),
                &format!("ir.revise:{ir}"),
                "findingRounds",
                bound,
                &reasons,
            )?;
            return Ok(());
        }
    }
    let handed = handed_entries(env.root, ir)?;
    if handed.is_empty() {
        return verify(env, id, ir);
    }
    // 08 FS-FLOW-14: a change that needs a higher level is the person's to allow.
    if handed
        .iter()
        .any(|e| crate::flow::spec::level_finding(&e.finding.key.to_string()))
        && crate::flow::spec::ask_version(env, id, ir)?
    {
        return Ok(());
    }
    let round = handed.iter().map(|e| e.rounds).max().unwrap_or(0) + 1;
    let given: Vec<Handed> = handed.iter().map(to_handed).collect();
    let revised = revise::round(env, id, ir, &given, round)?;
    let Some(mut findings) = records::read_findings(env.root, Gate::G2, ir)? else {
        return Ok(());
    };
    for h in &handed {
        let key = h.finding.key.to_string();
        let answer = revised.answers.iter().find(|a| a.finding == key);
        if let Some(e) = findings.get_mut(&key) {
            e.rounds += 1;
            e.reviser = Some(ReviserSide {
                answer: match answer.map(|a| a.answer) {
                    Some(Exit::Patch) => "patch".to_owned(),
                    Some(Exit::Reject) => "reject".to_owned(),
                    Some(Exit::NeedsIntent) => "needs-intent".to_owned(),
                    None => "none".to_owned(),
                },
                quote: answer.and_then(|a| a.quote.clone()),
            });
        }
    }
    records::write_findings(env.root, &findings)?;
    verify(env, id, ir)
}

/// A finding as the reviser is handed it (FS-WRITE-23): its key, what it says, what it is about,
/// its evidence, and the person's words when a person asked for the change.
fn to_handed(e: &records::Entry) -> Handed {
    let f = &e.finding;
    let mut evidence = f.evidence.why.clone();
    for q in &f.evidence.quotes {
        let _ = write!(evidence, "\nquote of {}: {}", q.source, q.text);
    }
    if let Some(p) = &f.evidence.program {
        let _ = write!(evidence, "\nprogram: {p}");
    }
    let answer = (e.state == State::ToChange)
        .then(|| e.answers.last())
        .flatten()
        .map(|g| g.reason.clone().unwrap_or_else(|| "change".to_owned()));
    let mut about = f.elements.clone();
    if about.is_empty() {
        about.clone_from(&f.about);
    }
    Handed {
        id: f.key.to_string(),
        title: e.title.clone(),
        about,
        evidence,
        answer,
    }
}

/// The evaluator on the flow's drafts (FS-GATE-37), or the hand-over of its `no` answers to the
/// drafts once every evaluator question is answered (FS-GATE-38).
///
/// # Errors
///
/// `model/evaluator-same-model` (exit 5), a stopped call, a record that does not read.
pub fn evaluate(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let handed = evaluator::hand_over(env.root, id, env.ids)?;
    if !handed.is_empty() {
        return Ok(());
    }
    let brief = current_brief(env, &record)?;
    let irs = drafts(&record);
    Evaluator {
        root: env.root,
        runner: env.runner,
        ids: env.ids,
    }
    .run(id, &brief, &irs)?;
    Ok(())
}

/// `finding.decide` on a question of the flow (FS-GATE-14): the answer is recorded and kept for
/// calibration; accepting a group of proposed scenarios adds them in one act, with no model call
/// (06 FS-WRITE-30).
///
/// # Errors
///
/// `gate/no-finding`, `gate/not-asked`, `gate/option`, `gate/reason` (exit 2); a refused
/// addition (exit 5); a record that cannot be written.
pub fn decide(
    env: &Env<'_>,
    id: &RecordId,
    decision: &Decision,
) -> Result<Decided, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("finding.decide {id}"))?;
    let record = env.record(id)?;
    let mut subjects = drafts(&record);
    subjects.extend(dependents(&record));
    subjects.push(evaluator::subject(id));
    let found = subjects.iter().find_map(|s| {
        records::read_findings(env.root, Gate::G2, s)
            .ok()
            .flatten()
            .and_then(|r| {
                r.findings.into_iter().find(|e| {
                    e.finding.key.as_str() == decision.finding
                        || e.id.to_string() == decision.finding
                })
            })
            .map(|e| (s.clone(), e))
    });
    if found.is_none()
        && let Some((subject, entry)) = crate::gate::g3::open_of_flow(env.root, id)?
            .into_iter()
            .find(|(_, e)| {
                e.finding.key.as_str() == decision.finding || e.id.to_string() == decision.finding
            })
    {
        return decide_g3(env, id, &record, &subject, &entry, decision);
    }
    let Some((subject, entry)) = found else {
        return Err(GateError::Usage(Box::new(
            sherpa_base::Diagnostic::error(decide::NO_FINDING)
                .with("finding", decision.finding.clone()),
        ))
        .into());
    };
    if entry.finding.key.check() == g2::program::PROPOSALS
        && decision.chose == g2::program::ADD
        && matches!(entry.state, State::Asked | State::Open)
    {
        let snapshot = Snapshot::read(env.root)?;
        if let Some(e) = snapshot.working.get(&subject) {
            let hash = sherpa_ir::hash::data_hash(&e.data)?;
            let proposals: Vec<(Value, Option<(String, String)>)> =
                records::read_verdict(env.root, Gate::G2, &subject, &hash)?
                    .and_then(|v| v.program)
                    .map_or_else(Vec::new, |p| {
                        p.proposals
                            .into_iter()
                            .map(|x| (x.scenario, None))
                            .collect()
                    });
            scenarios::accept(env, id, &subject, &proposals)?;
        }
    }
    let decided = decide::decide(
        env.root,
        env.runner.config(),
        env.ids,
        Gate::G2,
        &subject,
        decision,
    )?;
    Ok(decided)
}

/// `finding.decide` on a question G3's judges asked at the staging (07 FS-GATE-40, FS-GATE-14):
/// `keep` holds while the code is unchanged, so the next staging passes it; `change` is a change
/// of the specification a person asked for, made by the reviser on the IR's draft, else on every
/// draft of the flow (as a `failure` answered `spec`, 08 FS-FLOW-34).
fn decide_g3(
    env: &Env<'_>,
    id: &RecordId,
    record: &crate::flow::FlowRecord,
    subject: &str,
    entry: &records::Entry,
    decision: &Decision,
) -> Result<Decided, InterviewError> {
    let mut chosen = Vec::new();
    if decision.chose == crate::gate::finding::CHANGE {
        let snapshot = Snapshot::read(env.root)?;
        let drafts: Vec<String> = crate::flow::stage::held(env.root, record)?
            .into_iter()
            .filter(|d| {
                snapshot
                    .working
                    .get(d)
                    .is_some_and(|e| e.ir.header().status != sherpa_ir::model::Status::Frozen)
            })
            .collect();
        let ir = subject.split('@').next().unwrap_or_default();
        chosen = if drafts.iter().any(|d| d == ir) {
            vec![ir.to_owned()]
        } else {
            drafts
        };
        if chosen.is_empty() {
            return Err(InterviewError::refused(sherpa_base::Diagnostic::error(
                crate::flow::NO_DRAFT,
            )));
        }
    }
    let decided = decide::decide(
        env.root,
        env.runner.config(),
        env.ids,
        Gate::G3,
        subject,
        decision,
    )?;
    let question = entry
        .question
        .clone()
        .unwrap_or_else(|| entry.finding.evidence.why.clone());
    let words = decision.reason.clone().unwrap_or_default();
    for draft in chosen {
        crate::flow::acts::upheld_on(env, id, &draft, &question, &words, &decision.author)?;
    }
    Ok(decided)
}
