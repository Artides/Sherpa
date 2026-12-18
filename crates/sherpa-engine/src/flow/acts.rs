//! The flow's own answers (FS-FLOW-13, FS-FLOW-34, FS-FLOW-36): `flow.answer {id, question?,
//! text}` on a question of the flow (`failure`, `personCode`, `version`, `cap`), or on an open
//! question of the flow's brief (`Q-n`), which a decision closes (05 FS-BRIEF-07, FS-BRIEF-44).
//! An answer is checked against the question's options; a person's words that name no option are
//! kept as the answer of the option the question proposes only when the source accepts free
//! words (a `failure` answered in words is `spec` with those words).

use sherpa_base::{Diagnostic, RecordId, RecordKind};
use sherpa_brief::model::{Decision, DecisionLog, DecisionSource, Side};
use sherpa_brief::write::decisions_path;

use super::{Answered, OPTION, Question, Source, Subject};
use crate::gate::Gate;
use crate::gate::finding::State;
use crate::gate::records::{self, Entry, FindingsRecord, Given};
use crate::interview::acts::Acted;
use crate::interview::{Env, InterviewError, NOT_WAITING};

/// The `failure` answer that changes the specification.
pub const SPEC: &str = "spec";
/// The `failure` answer that waits for a person's code.
pub const HAND: &str = "hand";
/// The `failure` answer that waits for the pack.
pub const PACK: &str = "pack";

/// A record would hold a secret's value (13 FS-REL-14, exit 5).
pub const SECRET_IN_RECORD: sherpa_base::RuleId = sherpa_base::RuleId::new("secret/in-record");

/// A `flow.answer` act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The question: a flow question's ID or a brief's `Q-n`; the first waiting when omitted.
    pub question: Option<String>,
    /// The words: an option, or the person's words.
    pub text: String,
    /// The person.
    pub author: String,
}

/// Whether `q` names an open question of a brief (`Q-n`), not a question record.
#[must_use]
pub fn is_brief_question(q: &str) -> bool {
    q.strip_prefix("Q-")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

fn option_of(q: &Question, text: &str) -> Option<String> {
    // FS-FLOW-13: an option by its number, from 1.
    if let Ok(n) = text.trim().parse::<usize>()
        && let Some(o) = n.checked_sub(1).and_then(|i| q.options.get(i))
    {
        return Some(o.text.clone());
    }
    let first = text.split_whitespace().next().unwrap_or_default();
    q.options
        .iter()
        .find(|o| o.text == text.trim() || o.text == first.trim_end_matches([':', ',', '.']))
        .map(|o| o.text.clone())
}

/// Answers a question of flow `id` (FS-FLOW-13).
///
/// # Errors
///
/// `act/empty` (exit 2); `flow/option` (exit 2) for an answer no option allows;
/// `failure/no-draft` (exit 5); `flow/not-waiting` (exit 5) when the question is not open; a
/// write error.
pub fn answer(env: &Env<'_>, id: &RecordId, act: &Answer) -> Result<Acted, InterviewError> {
    // 08 FS-FLOW-63: the act holds the writer lock for its whole write.
    let _held = crate::flow::lock::hold(env, format!("flow.answer {id}"))?;
    answer_held(env, id, act)
}

fn answer_held(env: &Env<'_>, id: &RecordId, act: &Answer) -> Result<Acted, InterviewError> {
    if act.text.trim().is_empty() {
        return Err(InterviewError::usage(crate::interview::acts::EMPTY));
    }
    // 13 FS-REL-16: every act names its person; FS-REL-14: no secret in a record.
    if sherpa_sign::Author::parse(&act.author).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(
            sherpa_sign::NO_AUTHOR,
        )));
    }
    if sherpa_store::secrets::holds_secret(act.text.as_bytes()) {
        return Err(InterviewError::refused(Diagnostic::error(SECRET_IN_RECORD)));
    }
    let record = env.record(id)?;
    if record.finished() {
        return Err(InterviewError::refused(Diagnostic::error(super::FINISHED)));
    }
    if let Some(q) = act.question.as_deref()
        && is_brief_question(q)
    {
        return answer_brief(env, id, q, act);
    }
    let named = act.question.as_deref();
    // A repeated answer changes nothing.
    if let Some(n) = named
        && let Some(q) = record.questions.iter().find(|q| q.id.to_string() == n)
        && let Some(a) = &q.answer
    {
        if a.text == act.text && a.author == act.author {
            return Ok(Acted::Repeated);
        }
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("question", n.to_owned()),
        ));
    }
    let Some(q) = record
        .open_questions()
        .find(|q| named.is_none_or(|n| q.id.to_string() == n))
        .cloned()
    else {
        // FS-FLOW-19: an answer in words on a scenarios packet is a correction.
        if named.is_none()
            && super::drive::status(env.root, &record, env.settings)?
                .waiting
                .is_some_and(|w| w.acts.contains(&crate::interview::status::Act::Confirm))
        {
            return super::spec::correct(env, id, &act.text, &act.author);
        }
        return Err(InterviewError::refused(Diagnostic::error(NOT_WAITING)));
    };
    if q.by == Source::Cap && q.options.is_empty() {
        // A bound's "try again" (11 FS-MODEL-32) takes the person's words as they are.
        return crate::interview::acts::answer(env, id, &act.text, &act.author);
    }
    let chose = match (q.by, option_of(&q, &act.text)) {
        (_, Some(o)) => o,
        // FS-FLOW-34: a failure answered in words is a change of the specification.
        (Source::Failure, None) => SPEC.to_owned(),
        // FS-FLOW-14: words on a `version` question return the draft to the reviser.
        (Source::Version, None) => super::spec::NO.to_owned(),
        // FS-FLOW-13: the reader's questions take the person's own words, kept as written.
        (Source::Reader, None) => act.text.trim().to_owned(),
        (_, None) => {
            return Err(InterviewError::Usage(Box::new(
                Diagnostic::error(OPTION)
                    .with("question", q.id.to_string())
                    .with(
                        "options",
                        q.options
                            .iter()
                            .map(|o| o.text.clone())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
            )));
        }
    };
    if q.by == Source::Failure && chose == SPEC {
        failure_spec(env, id, &record, &q, act)?;
    }
    if q.by == Source::Version {
        super::spec::version_answered(
            env,
            id,
            &q,
            chose == super::spec::YES,
            &act.text,
            &act.author,
        )?;
    }
    // The code flow's own answers (FS-FLOW-36, FS-FLOW-39, FS-FLOW-45, FS-FLOW-46, FS-FLOW-50).
    let rung = super::code::before_answer(env, id, &q, &chose, &act.text, &act.author)?;
    let mut record = env.record(id)?;
    super::code::on_answer(env.root, &mut record, &q, &chose);
    if let Some(x) = record.questions.iter_mut().find(|x| x.id == q.id) {
        x.answer = Some(Answered {
            text: if chose == act.text.trim() {
                chose.clone()
            } else {
                act.text.clone()
            },
            rung,
            author: act.author.clone(),
            at: env.clock.now(),
        });
    }
    super::write(env.root, &record)?;
    env.fail("answer.flow")?;
    Ok(Acted::Written)
}

/// A `failure` answered `spec` (FS-FLOW-34): a finding a person upheld on the draft the failure
/// names, else on every draft of the flow.
fn failure_spec(
    env: &Env<'_>,
    id: &RecordId,
    record: &super::FlowRecord,
    q: &Question,
    act: &Answer,
) -> Result<(), InterviewError> {
    let drafts = super::stage::held(env.root, record)?;
    let snapshot = sherpa_ir::project::Snapshot::read(env.root)?;
    let is_draft = |d: &String| {
        snapshot
            .working
            .get(d)
            .is_some_and(|e| e.ir.header().status != sherpa_ir::model::Status::Frozen)
    };
    // The draft the failure names, else every draft of the flow (FS-FLOW-34).
    let named: Vec<&String> = drafts
        .iter()
        .filter(|d| is_draft(d))
        .filter(|d| {
            q.about
                .iter()
                .any(|a| a == *d || a.split('@').next() == Some(d.as_str()))
        })
        .collect();
    let chosen: Vec<&String> = if named.is_empty() {
        drafts.iter().filter(|d| is_draft(d)).collect()
    } else {
        named
    };
    if chosen.is_empty() {
        return Err(InterviewError::refused(Diagnostic::error(super::NO_DRAFT)));
    }
    for draft in chosen {
        upheld_on(env, id, draft, &q.question, &act.text, &act.author)?;
    }
    Ok(())
}

/// A `failure` answered `spec`: a finding a person upheld on the flow's draft (FS-FLOW-34), which
/// the reviser makes before Verify runs again.
pub(crate) fn upheld_on(
    env: &Env<'_>,
    id: &RecordId,
    draft: &str,
    question: &str,
    words: &str,
    author: &str,
) -> Result<(), InterviewError> {
    let why = format!("{question} The person asked: {}", words.trim());
    let finding = crate::gate::g3::program_finding("failure/spec", &[draft], draft, why);
    let mut g2 = records::read_findings(env.root, Gate::G2, draft)?
        .unwrap_or_else(|| FindingsRecord::new(Gate::G2, draft, sherpa_base::Hash::of_bytes(b"")));
    let element_hash = g2.subject_hash;
    let given = Given {
        turn: None,
        chose: Some("change".to_owned()),
        element_hash,
        reason: Some(words.trim().to_owned()),
        author: Some(author.to_owned()),
        id: Some(RecordId::draw(RecordKind::Act, env.ids)),
    };
    g2.findings.push(Entry {
        id: RecordId::draw(RecordKind::Finding, env.ids),
        title: "A change asked after a program failed".into(),
        finding,
        state: State::ToChange,
        element_hash,
        asked: None,
        answers: vec![given],
        flow: Some(*id),
        routed: None,
        question: Some(question.to_owned()),
        rounds: 0,
        reviser: None,
        escalated: false,
    });
    records::write_findings(env.root, &g2)?;
    Ok(())
}

/// Answers the brief's open question `q` (`Q-n`) in flow `id`: one decision that closes it, in
/// the brief's decision log (05 FS-BRIEF-07, FS-BRIEF-44); earlier entries never change.
fn answer_brief(
    env: &Env<'_>,
    id: &RecordId,
    q: &str,
    act: &Answer,
) -> Result<Acted, InterviewError> {
    let record = env.record(id)?;
    let loaded = sherpa_brief::load::load(
        env.root,
        &record.brief,
        &sherpa_brief::check::Context::default(),
    );
    let Some(brief) = loaded.brief else {
        return Err(InterviewError::refused(Diagnostic::error(NOT_WAITING)));
    };
    let Some(open) = brief.open_questions.iter().find(|x| x.id.to_string() == q) else {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("question", q.to_owned()),
        ));
    };
    let path = decisions_path(&brief.id);
    let mut log = std::fs::read_to_string(env.root.join(&path))
        .ok()
        .and_then(|t| sherpa_brief::load::read_decisions(&t, &path).value)
        .unwrap_or_else(|| DecisionLog::new(brief.id.clone()));
    if let Some(d) = log.closing(q) {
        if d.decision == act.text && d.author == act.author {
            return Ok(Acted::Repeated);
        }
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("question", q.to_owned()),
        ));
    }
    crate::interview::acts::person_text(env, &act.text)?;
    let decision = Decision {
        id: RecordId::draw(RecordKind::Decision, env.ids),
        title: open.question.clone(),
        decision: act.text.clone(),
        source: DecisionSource::Brief,
        side: Side::Spec,
        touches: Vec::new(),
        requirements: open.about.clone(),
        closes: Some(q.to_owned()),
        supersedes: None,
        flow: Some(record.id),
        author: act.author.clone(),
        at: env.clock.now(),
    };
    log.append(decision).map_err(|e| {
        InterviewError::refused(Diagnostic::error(NOT_WAITING).with("reason", e.to_string()))
    })?;
    sherpa_brief::write::write_decisions(env.root, &log)?;
    env.fail("answer.brief")?;
    Ok(Acted::Written)
}

/// The subject of a flow question, for a reader.
#[must_use]
pub fn subject_of(q: &Question) -> String {
    match &q.subject {
        Subject::Link(l) => l.to_string(),
        Subject::Ir(n) => n.clone(),
    }
}

/// `brief/busy`: an open flow holds the brief; its `flow.answer` answers the question.
pub const BRIEF_BUSY: sherpa_base::RuleId = sherpa_base::RuleId::new("brief/busy");
/// `question/closed`: the brief has no such open question, or a decision closed it.
pub const QUESTION_CLOSED: sherpa_base::RuleId = sherpa_base::RuleId::new("question/closed");
/// `question/high-risk-proposed`: a high-risk question is closed only in the person's own words.
pub const HIGH_RISK_PROPOSED: sherpa_base::RuleId =
    sherpa_base::RuleId::new("question/high-risk-proposed");

/// `brief.answer` (14-protocol.md FS-PROTO-38): answers the open question `q` of `brief` outside
/// any flow, as one decision of the brief's log that closes it (`source: gate`, no flow;
/// 05 FS-BRIEF-44); no brief entry changes. Given again with the same words by the same person,
/// it changes nothing.
///
/// # Errors
///
/// `brief/busy` (exit 5) when a flow that is not done or closed holds the brief;
/// `question/closed` (exit 5) for an unknown or closed question;
/// `question/high-risk-proposed` (exit 5) when a high-risk question is given its proposed answer
/// (05 FS-BRIEF-07); the person's text refusals; `write/locked`.
// spec: FS-PROTO-38
pub fn answer_outside(
    env: &Env<'_>,
    brief: &str,
    q: &str,
    text: &str,
    author: &str,
) -> Result<(Acted, RecordId), InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("brief.answer {brief} {q}"))?;
    if text.trim().is_empty() {
        return Err(InterviewError::usage(crate::interview::acts::EMPTY));
    }
    if sherpa_sign::Author::parse(author).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(
            sherpa_sign::NO_AUTHOR,
        )));
    }
    if sherpa_store::secrets::holds_secret(text.as_bytes()) {
        return Err(InterviewError::refused(Diagnostic::error(SECRET_IN_RECORD)));
    }
    if let Some(holder) = crate::flow::all(env.root).into_iter().find(|f| {
        f.brief == brief
            && !matches!(
                f.state,
                crate::flow::State::Done | crate::flow::State::Closed
            )
    }) {
        return Err(InterviewError::refused(
            Diagnostic::error(BRIEF_BUSY)
                .with("brief", brief)
                .with("flow", holder.id.to_string()),
        ));
    }
    let loaded =
        sherpa_brief::load::load(env.root, brief, &sherpa_brief::check::Context::default());
    let closed = || {
        InterviewError::refused(
            Diagnostic::error(QUESTION_CLOSED)
                .with("brief", brief)
                .with("question", q),
        )
    };
    let found = loaded.brief.ok_or_else(closed)?;
    let open = found
        .open_questions
        .iter()
        .find(|x| x.id.to_string() == q)
        .ok_or_else(closed)?;
    let path = decisions_path(&found.id);
    let mut log = std::fs::read_to_string(env.root.join(&path))
        .ok()
        .and_then(|t| sherpa_brief::load::read_decisions(&t, &path).value)
        .unwrap_or_else(|| DecisionLog::new(found.id.clone()));
    if let Some(d) = log.closing(q) {
        // 13 FS-REL-19: the log is append-only, so a decision that does not count is not
        // replaced; the question stops on it.
        if crate::flow::seal::uncounted_decisions(env.root, &log).contains(&d.id) {
            return Err(crate::flow::seal::invalid(&format!(
                "{}#decision:{}",
                log.brief, d.id
            )));
        }
        if d.decision == text && d.author == author && d.flow.is_none() {
            return Ok((Acted::Repeated, d.id));
        }
        return Err(closed());
    }
    // A project that signs refuses an act it could not sign before anything is written.
    let acts = env.acts.filter(|a| a.signed());
    if let Some(acts) = acts {
        acts.ready()?;
    }
    if open.high_risk
        && open
            .proposed
            .as_deref()
            .is_some_and(|p| p.trim().eq_ignore_ascii_case(text.trim()))
    {
        return Err(InterviewError::refused(
            Diagnostic::error(HIGH_RISK_PROPOSED).with("question", q),
        ));
    }
    crate::interview::acts::person_text(env, text)?;
    let id = RecordId::draw(RecordKind::Decision, env.ids);
    log.append(Decision {
        id,
        title: open.question.clone(),
        decision: text.to_owned(),
        source: DecisionSource::Gate,
        side: Side::Spec,
        touches: Vec::new(),
        requirements: open.about.clone(),
        closes: Some(q.to_owned()),
        supersedes: None,
        flow: None,
        author: author.to_owned(),
        at: env.clock.now(),
    })
    .map_err(|e| {
        InterviewError::refused(Diagnostic::error(QUESTION_CLOSED).with("reason", e.to_string()))
    })?;
    if let Some(acts) = acts {
        seal_last(acts, &mut log, author)?;
    }
    sherpa_brief::write::write_decisions(env.root, &log)?;
    Ok((Acted::Written, id))
}

/// Seals the last decision of `log` in the log itself, before it is written (13 FS-REL-17;
/// 05 FS-BRIEF-44's reading of 2026-12-18 (M10)).
fn seal_last(
    acts: &dyn crate::flow::seal::Acts,
    log: &mut DecisionLog,
    author: &str,
) -> Result<(), InterviewError> {
    if let Some(e) = log
        .entries
        .last()
        .and_then(|d| crate::flow::seal::log_entry(&log.brief, d))
    {
        let act = acts.give(sherpa_sign::ActKind::Answer, &e.about, e.hash, author)?;
        log.acts.push(act);
    }
    Ok(())
}
