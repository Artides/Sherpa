//! Driving a flow (FS-FLOW-07…12): `flow.status` is a pure read of the record and the project;
//! `flow.next` runs exactly one machine step, marked running before its work and listed in the
//! record once it is done (FS-FLOW-64). Exactly one party acts next (FS-FLOW-08).
//!
//! The status is built in layers: a finished or parked flow says so; a flow with a green light
//! whose apply is not done has the apply next; otherwise the specification phases say where the
//! flow stands ([`crate::interview::status::spec_status`]) and, when they reach the packet, the
//! green light's own rules decide (FS-FLOW-26, FS-FLOW-30): the brief's questions due before the
//! release, then the staged packet if it is current, else the staging.

use std::path::Path;

use serde::Serialize;
use sherpa_base::{Hash, RecordId};

use super::{Choice, FlowRecord, Source, State};
use crate::gate::evaluator;
use crate::interview::status::{Act, Next, Phase, Status, Waiting, spec_status};
use crate::interview::{Env, InterviewError, Ran, Settings};

/// One question waiting for a person, as `waiting.questions` lists it (FS-FLOW-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    /// Its ID: a flow question's `Q-<uuid>`, a brief's `Q-n`, a finding's record ID, a turn.
    pub id: String,
    /// Who asks: `interviewer`, `irWriter`, `harmonise`, `brief`, `reviser`, `judge`,
    /// `evaluator`, or one of the flow's own sources.
    pub by: String,
    /// What it is about: a brief, an IR file, a unit, the flow.
    pub subject: String,
    /// The question, in words.
    pub question: String,
    /// The options, in the order the source gives.
    pub options: Vec<Choice>,
    /// The proposed answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    /// The IDs it is about.
    pub about: Vec<String>,
}

/// The name of a flow question's source, as `by` gives it.
#[must_use]
pub const fn source_name(source: Source) -> &'static str {
    match source {
        Source::Cap => "cap",
        Source::Failure => "failure",
        Source::PersonCode => "personCode",
        Source::Version => "version",
        Source::Reader => "reader",
        Source::Divergence => "divergence",
        Source::CrossPlatform => "crossPlatform",
        Source::Edit => "edit",
    }
}

fn empty(phase: Phase) -> Status {
    Status {
        phase,
        interview: None,
        next: None,
        waiting: None,
        topic_map: Vec::new(),
        attempt: 0,
        state: None,
        behind: Vec::new(),
    }
}

fn wait(acts: Vec<Act>, why: impl Into<String>) -> Waiting {
    Waiting {
        acts,
        link: None,
        question: None,
        questions: Vec::new(),
        reviser_question: None,
        flow_question: None,
        finding: None,
        packet: None,
        banner: None,
        list: Vec::new(),
        why: why.into(),
    }
}

/// The open questions of the flow's brief that close before the release (FS-FLOW-30): after the
/// green light only programs run, so a question that G1…G4 would wait for is asked at the packet.
/// A question closing at G5 waits for the release, which is outside flows (FS-FLOW-37).
///
/// # Errors
///
/// [`InterviewError::Record`] when the brief does not read.
pub fn brief_questions(root: &Path, record: &FlowRecord) -> Result<Vec<Asked>, InterviewError> {
    let loaded = sherpa_brief::load::load(
        root,
        &record.brief,
        &sherpa_brief::check::Context::default(),
    );
    let Some(brief) = loaded.brief else {
        return Ok(Vec::new());
    };
    let path = sherpa_brief::write::decisions_path(&brief.id);
    let log = std::fs::read_to_string(root.join(&path))
        .ok()
        .and_then(|t| sherpa_brief::load::read_decisions(&t, &path).value)
        .map(|l| crate::flow::seal::log_counted(root, l));
    Ok(brief
        .open_questions
        .iter()
        .filter(|q| q.closes_at != sherpa_brief::model::Gate::G5)
        .filter(|q| {
            log.as_ref()
                .is_none_or(|l| l.closing(&q.id.to_string()).is_none())
        })
        .map(|q| Asked {
            id: q.id.to_string(),
            by: "brief".to_owned(),
            subject: brief.id.clone(),
            question: q.question.clone(),
            options: Vec::new(),
            proposed: q.proposed.clone(),
            about: q.about.iter().map(ToString::to_string).collect(),
        })
        .collect())
}

/// The hash of what a green-light packet is staged from (FS-FLOW-11, FS-PRIN-09): each held
/// draft's data hash in freeze order, and the brief's hash. A packet staged from other inputs is
/// stale.
///
/// # Errors
///
/// [`InterviewError`] when the project or the brief does not read.
pub fn inputs(root: &Path, record: &FlowRecord) -> Result<Hash, InterviewError> {
    let snapshot = sherpa_ir::project::Snapshot::read(root)?;
    let mut drafts = Vec::new();
    for ir in super::stage::held(root, record)? {
        let hash = snapshot
            .working
            .get(&ir)
            .map(|e| sherpa_ir::hash::data_hash(&e.data))
            .transpose()?;
        drafts.push((ir, hash));
    }
    let loaded = sherpa_brief::load::load(
        root,
        &record.brief,
        &sherpa_brief::check::Context::default(),
    );
    let brief = loaded.brief.map(|b| b.hash()).transpose()?;
    // A code flow's packet also reads the person's files and the answers on them (FS-FLOW-47).
    let code = match &record.code {
        Some(c) => Some((
            super::code::files_hash(c)?,
            record
                .questions
                .iter()
                .filter(|q| matches!(q.by, Source::PersonCode | Source::Cap))
                .filter(|q| q.answer.is_some())
                .count(),
        )),
        None => None,
    };
    Ok(sherpa_base::hash_of(&Inputs {
        flow: record.id,
        drafts,
        brief,
        code,
    })?)
}

#[derive(Serialize)]
struct Inputs {
    flow: RecordId,
    drafts: Vec<(String, Option<Hash>)>,
    brief: Option<Hash>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<(Hash, usize)>,
}

impl sherpa_base::Hashed for Inputs {
    const PURPOSE: &'static str = "flow-packet-inputs/1";
}

/// The status of `record`'s flow in the project at `root` (FS-FLOW-07): a pure function of the
/// record, the project's files and the clock.
///
/// # Errors
///
/// [`InterviewError::Record`] when a link, a packet or a record does not read.
pub fn status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
) -> Result<Status, InterviewError> {
    let mut st = match record.state {
        State::Done => empty(Phase::Done),
        State::Closed => empty(Phase::Closed),
        State::Parked => {
            // FS-FLOW-53: the wait it was parked at, shown; only `flow.resume` (or a close) acts.
            let mut st = empty(Phase::Ir);
            let why = record.parked.as_deref().map_or_else(
                || "The flow is parked; resume it to go on.".to_owned(),
                |w| format!("The flow is parked; resume it to go on. It waited for: {w}"),
            );
            st.waiting = Some(wait(vec![Act::Resume], why));
            st
        }
        State::Elsewhere => {
            // FS-FLOW-08, FS-FLOW-61: a stub waits for the worktree, where the flow goes on.
            let mut st = empty(Phase::Diff);
            let folder = record.worktree.as_deref().unwrap_or_default();
            st.waiting = Some(wait(
                Vec::new(),
                format!("The flow lives in the worktree {folder}; it goes on there."),
            ));
            st
        }
        State::Open => {
            let behind = super::life::behind(root, record)?;
            if behind.is_empty() {
                open_status(root, record, settings)?
            } else {
                // FS-FLOW-56: reported, never recorded; the flow waits for `flow.rebase`.
                let mut st = open_status(root, record, settings)?;
                st.next = None;
                st.waiting = Some(wait(
                    vec![Act::Rebase],
                    format!(
                        "The flow is behind: {} moved since it started; rebase it to go on.",
                        behind.join(", ")
                    ),
                ));
                st.behind = behind;
                st
            }
        }
    };
    st.attempt = record.attempt_number();
    st.state = Some(record.state);
    if let Some(w) = &mut st.waiting {
        w.list = listed(root, record, w)?;
    }
    Ok(st)
}

fn open_status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
) -> Result<Status, InterviewError> {
    if let Some(q) = record
        .open_questions()
        .find(|q| q.by != Source::Cap || !q.options.is_empty())
    {
        // A failure, a person's code, a version, a code flow's own: the flow's questions.
        let mut st = empty(Phase::GreenLight);
        match q.by {
            Source::Version => st.phase = Phase::G2,
            Source::Reader | Source::Edit | Source::CrossPlatform => st.phase = Phase::Diff,
            Source::Divergence => st.phase = Phase::Backport,
            _ => {}
        }
        let mut w = wait(vec![Act::Answer], q.question.clone());
        w.flow_question = Some(q.id);
        st.waiting = Some(w);
        return Ok(st);
    }
    if record.applying() {
        let mut st = empty(Phase::Apply);
        st.next = Some(Next::Apply);
        return Ok(st);
    }
    let mut st = match record.entry {
        super::Entry::Interview | super::Entry::Feature => spec_status(root, record, settings)?,
        super::Entry::Intent | super::Entry::Refactor | super::Entry::Asset => {
            super::spec::status(root, record, settings)?
        }
        super::Entry::Diff | super::Entry::Unit => super::code::status(root, record, settings)?,
    };
    if let Some(next) = &st.next
        && st.phase != Phase::Interview
    {
        st.phase = next.phase();
    }
    if let Some(w) = &st.waiting {
        st.phase = waiting_phase(root, record, w, st.phase)?;
    }
    if st.next != Some(Next::Stage) {
        return Ok(st);
    }
    // 07 FS-GATE-40: a question G3's judges asked at the staging waits before a new staging.
    if let Some((_, e)) = crate::gate::g3::open_of_flow(root, &record.id)?.first() {
        st.next = None;
        st.phase = Phase::GreenLight;
        st.waiting = Some(crate::write::verify::decide_wait(e));
        return Ok(st);
    }
    // Ready for the packet: the brief's questions due before the release first (FS-FLOW-30).
    let asked = brief_questions(root, record)?;
    if let Some(first) = asked.first() {
        st.next = None;
        let mut w = wait(
            vec![Act::Answer],
            format!(
                "The green light is not proposed yet: the brief's question {} is open. {}",
                first.id, first.question
            ),
        );
        w.list.clone_from(&asked);
        st.waiting = Some(w);
        return Ok(st);
    }
    if let Some(a) = record.attempt()
        && a.outcome.is_none()
        && a.green_light.is_none()
        && let (Some(packet), Some(staged_from)) = (a.packet, a.inputs)
        && inputs(root, record)? == staged_from
    {
        st.next = None;
        let mut w = wait(
            vec![Act::GreenLight],
            "Read the green-light packet; give the green light on it.",
        );
        w.packet = Some(packet);
        st.waiting = Some(w);
    }
    Ok(st)
}

fn waiting_phase(
    root: &Path,
    record: &FlowRecord,
    w: &Waiting,
    phase: Phase,
) -> Result<Phase, InterviewError> {
    if phase == Phase::Interview {
        return Ok(phase);
    }
    if w.acts.contains(&Act::GreenLight) {
        return Ok(Phase::GreenLight);
    }
    if let Some(f) = w.finding {
        let evaluator = evaluator::open(root, &record.id)?.iter().any(|e| e.id == f)
            || crate::gate::g3::open_of_flow(root, &record.id)?
                .iter()
                .any(|(_, e)| e.id == f);
        return Ok(if evaluator {
            Phase::GreenLight
        } else {
            Phase::G2
        });
    }
    if w.reviser_question.is_some() || w.acts.contains(&Act::AcceptScenarios) {
        return Ok(Phase::G2);
    }
    if w.acts.contains(&Act::Confirm) && record.entry != super::Entry::Interview {
        return Ok(Phase::Ir);
    }
    if w.acts.contains(&Act::Rebase) || w.acts.contains(&Act::Resume) {
        return Ok(phase);
    }
    if let Some(q) = w.flow_question
        && record
            .questions
            .iter()
            .any(|x| x.id == q && x.subject.to_string().contains('.'))
        && record.writing.started()
    {
        return Ok(Phase::G2);
    }
    Ok(phase)
}

/// Every question waiting for a person (FS-FLOW-12), in the order: the brief's, the
/// clarification's and harmonise's, the reviser's, the judges' and the evaluator's, then the
/// flow's own, each in the order asked.
fn listed(root: &Path, record: &FlowRecord, w: &Waiting) -> Result<Vec<Asked>, InterviewError> {
    let mut out: Vec<Asked> = w.list.iter().filter(|a| a.by == "brief").cloned().collect();
    if let Some(link) = &w.link
        && (w.question.is_some() || !w.questions.is_empty())
    {
        let turns: Vec<u32> = if w.questions.is_empty() {
            w.question.into_iter().collect()
        } else {
            w.questions.clone()
        };
        let view = crate::interview::view::View::load(root, record)?;
        let found = view.links.iter().find(|l| &l.id == link);
        let clarify = found.is_some_and(|l| l.kind == sherpa_brief::model::LinkKind::Clarify);
        for n in turns {
            // A question harmonise asked in a clarify link is harmonise's (FS-FLOW-12).
            let harmonise = found.is_some_and(|l| {
                l.turns
                    .iter()
                    .any(|t| t.n == n && t.by == sherpa_brief::model::By::Harmonise)
            });
            let by = if harmonise {
                "harmonise"
            } else if clarify {
                "irWriter"
            } else {
                "interviewer"
            };
            out.push(Asked {
                id: format!("{link}:{n}"),
                by: by.to_owned(),
                subject: record.brief.clone(),
                question: w.why.clone(),
                options: Vec::new(),
                proposed: None,
                about: Vec::new(),
            });
        }
    }
    for (ir, q) in crate::write::questions::open_for(root, record) {
        out.push(Asked {
            id: q.id.to_string(),
            by: "reviser".to_owned(),
            subject: ir.clone(),
            question: q.question.clone(),
            options: Vec::new(),
            proposed: None,
            about: vec![ir],
        });
    }
    let mut drafts = crate::write::verify::drafts(record);
    drafts.extend(crate::write::verify::dependents(record));
    for (subject, entries) in crate::gate::g2::open_questions(root, &drafts)? {
        for e in entries {
            out.push(asked_finding(&subject, "judge", &e));
        }
    }
    for (subject, e) in crate::gate::g3::open_of_flow(root, &record.id)? {
        out.push(asked_finding(&subject, "judge", &e));
    }
    for e in evaluator::open(root, &record.id)? {
        let subject = e.finding.about.first().cloned().unwrap_or_default();
        out.push(asked_finding(&subject, "evaluator", &e));
    }
    for q in record.open_questions() {
        out.push(Asked {
            id: q.id.to_string(),
            by: source_name(q.by).to_owned(),
            subject: q.subject.to_string(),
            question: q.question.clone(),
            options: q.options.clone(),
            proposed: q.proposed.clone(),
            about: q.about.clone(),
        });
    }
    Ok(out)
}

fn asked_finding(subject: &str, by: &str, e: &crate::gate::records::Entry) -> Asked {
    Asked {
        id: e.id.to_string(),
        by: by.to_owned(),
        subject: subject.to_owned(),
        question: e.question.as_deref().map_or_else(
            || e.title.clone(),
            |q| crate::gate::language::body(q).trim().to_owned(),
        ),
        options: e
            .finding
            .options
            .iter()
            .map(|o| Choice {
                text: o.clone(),
                consequence: None,
            })
            .collect(),
        proposed: e.finding.proposed.clone(),
        about: e.finding.about.clone(),
    }
}

/// Lists a step marked running whose work a stopped process completed (FS-FLOW-64): when the
/// status no longer names it, it is done.
fn settle_running(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(running) = record.running.clone() else {
        return Ok(());
    };
    let st = status(env.root, &record, env.settings)?;
    if st.next.as_ref().map(Next::name).as_deref() == Some(running.step.as_str()) {
        return Ok(());
    }
    let mut record = record;
    record.running = None;
    record.steps.push(running);
    super::write(env.root, &record)?;
    Ok(())
}

fn mark(env: &Env<'_>, id: &RecordId, step: &Next) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    record.running = Some(super::Step {
        phase: step.phase(),
        step: step.name(),
    });
    super::write(env.root, &record)?;
    Ok(())
}

fn done(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    if let Some(running) = record.running.take() {
        record.steps.push(running);
        super::write(env.root, &record)?;
    }
    Ok(())
}

/// `flow.next {id}` (FS-FLOW-09): runs the one machine step the flow's status names, after
/// completing what a stopped act or step left (FS-BRIEF-42, FS-FLOW-64). Returns what ran and the
/// status after it. When a person must act it runs nothing.
///
/// # Errors
///
/// [`InterviewError`] from the step; a step that ends in a wait for a person returns normally.
pub fn next(env: &Env<'_>, id: &RecordId) -> Result<(Ran, Status), InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.next {id}"))?;
    let record = env.record(id)?;
    if record.finished() {
        return Ok((Ran::Waits, status(env.root, &record, env.settings)?));
    }
    if record.has_links() {
        crate::interview::view::settle(env, &record)?;
    }
    super::spec::settle(env, id)?;
    crate::write::settle(env, &env.record(id)?)?;
    super::apply::settle(env, id)?;
    settle_running(env, id)?;
    let before = status(env.root, &env.record(id)?, env.settings)?;
    let Some(step) = before.next.clone() else {
        return Ok((Ran::Waits, before));
    };
    if matches!(step, Next::Stage | Next::Apply | Next::Check | Next::Token) && env.code.is_none() {
        return Ok((Ran::Elsewhere(step), before));
    }
    mark(env, id, &step)?;
    env.fail("step.running")?;
    run(env, id, &step)?;
    done(env, id)?;
    let after = status(env.root, &env.record(id)?, env.settings)?;
    Ok((Ran::Step(step), after))
}

fn run(env: &Env<'_>, id: &RecordId, step: &Next) -> Result<(), InterviewError> {
    let code_flow = matches!(
        env.record(id)?.entry,
        super::Entry::Diff | super::Entry::Unit
    );
    match step {
        Next::Read
        | Next::Token
        | Next::CrossPlatform
        | Next::Check
        | Next::Exception
        | Next::Edit
        | Next::Fates
        | Next::Backport { .. } => super::code::run(env, id, step),
        Next::Open { .. } if code_flow => super::code::run(env, id, step),
        Next::Stage => super::stage::run(env, id),
        Next::Apply => super::apply::run(env, id),
        Next::Join { ir } => super::spec::join(env, id, ir),
        Next::Open { .. }
        | Next::Intent { .. }
        | Next::ScenariosPacket { .. }
        | Next::Rename
        | Next::Asset => super::spec::run(env, id, step),
        _ => crate::interview::run_spec_step(env, id, step),
    }
}

/// The exit of a status (FS-FLOW-07): 3 when a person must act, 0 otherwise.
#[must_use]
pub fn exit_of(status: &Status) -> u8 {
    if status.waiting.is_some() { 3 } else { 0 }
}
