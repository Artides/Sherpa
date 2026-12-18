//! The interview's acts (FS-BRIEF-10, 14, 15, 23, 25…27, 32, 36, 38; 08 FS-FLOW-11): typed, each
//! allowed only in the wait that names it, each writing its turn before any other effect, and each
//! given again after a stop without writing twice (FS-BRIEF-42).

use std::collections::BTreeSet;

use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, RecordId, RecordKind, RuleId};
use sherpa_brief::model::{
    Accept as AcceptTurn, Amendment, By, Change, Format, Link, LinkKind, LinkRecord,
    Ready as ReadyTurn, Review, Said, Then, Turn, TurnBody,
};
use sherpa_brief::question::{AnswerError, answer_turn};
use sherpa_brief::write::check_append;
use sherpa_brief::{EntryId, LinkId, Phase, ProposalId};
use sherpa_model::redact;
use sherpa_model::{Block, Effort, Message, Prompt, Speaker};

use super::propose::{self, ProposalsPacket};
use super::status::{self, Act, phase_of};
use super::view::{self, PacketKind, View};
use super::{Env, InterviewError, NOT_WAITING, PACKET_UNSEEN, PersonLeak};
use crate::flow::{self, Answered, Entry, FlowRecord, Kind, State};
use crate::gate::GateResult;
use crate::gate::finding::Severity;
use crate::gate::packet::{PACKET_STALE, READY_NOT_PASSING, packets_dir};

/// An empty request, answer, amendment or change (exit 2).
pub const EMPTY: RuleId = RuleId::new("act/empty");
/// Another flow holds the brief (FS-BRIEF-40, exit 5).
pub const BRIEF_BUSY: RuleId = RuleId::new("brief/busy");
/// A functional ready without `then`, or with one the flow does not allow (exit 2).
pub const READY_THEN: RuleId = RuleId::new("ready/then");
/// A ready or review naming another phase than the open one (exit 2).
pub const WRONG_PHASE: RuleId = RuleId::new("act/phase");
/// A review with no turn of the person since the last review (exit 5).
pub const NOTHING_NEW: RuleId = RuleId::new("review/nothing-new");
/// An accept act that leaves a high-risk proposal unnamed (FS-BRIEF-36, exit 5).
pub const HIGH_RISK_UNNAMED: RuleId = RuleId::new("accept/high-risk-unnamed");
/// An accept act naming a proposal or an option the packet does not have (exit 2).
pub const UNKNOWN_PROPOSAL: RuleId = RuleId::new("accept/unknown");
/// An amendment after the IR writer's first call (FS-BRIEF-38, exit 5).
pub const AFTER_WRITE: RuleId = RuleId::new("amend/after-write");

/// What an act did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acted {
    /// Its turn was written.
    Written,
    /// The same act had already been written; nothing changed.
    Repeated,
}

/// The `start` act of a flow (FS-BRIEF-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// The brief the flow writes.
    pub brief: String,
    /// The request, as the person gave it.
    pub request: String,
    /// The person.
    pub author: String,
    /// A new app (`create`, a creation flow with its interview) or a change of an existing one
    /// (`spec`, a new-feature flow).
    pub kind: Kind,
}

/// The `ready` act (FS-BRIEF-25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    /// The phase readied.
    pub phase: Phase,
    /// The packet the person read.
    pub packet: Hash,
    /// What follows a functional ready.
    pub then: Option<Then>,
    /// The person.
    pub author: String,
}

/// One change of the accept act (FS-BRIEF-36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptChange {
    /// Another listed option, by its number from 1.
    Pick {
        /// The proposal.
        id: ProposalId,
        /// The option's number.
        option: usize,
    },
    /// The person's own words: interviewed.
    Words {
        /// The proposal.
        id: ProposalId,
        /// The words.
        text: String,
    },
}

impl AcceptChange {
    const fn id(&self) -> ProposalId {
        match self {
            Self::Pick { id, .. } | Self::Words { id, .. } => *id,
        }
    }
}

/// The `accept` act (FS-BRIEF-36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accept {
    /// The proposals packet read.
    pub packet: Hash,
    /// Accept every proposal that is not high-risk.
    pub all: bool,
    /// The proposals accepted by name, high-risk or not.
    pub named: Vec<ProposalId>,
    /// The changes.
    pub change: Vec<AcceptChange>,
    /// The person.
    pub author: String,
}

/// The `amend` act (FS-BRIEF-38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amend {
    /// The correction.
    pub text: String,
    /// The entries it is about.
    pub about: Vec<EntryId>,
    /// The packet it was made on, refused when stale.
    pub packet: Option<Hash>,
    /// The person.
    pub author: String,
}

fn refused(rule: RuleId) -> InterviewError {
    InterviewError::refused(Diagnostic::error(rule))
}

/// The leaks of a person's text (FS-BRIEF-15), located in the text as given.
fn leaks(env: &Env<'_>, text: &str) -> Result<(), InterviewError> {
    let prompt = Prompt {
        system: Vec::new(),
        messages: vec![Message {
            speaker: Speaker::User,
            blocks: vec![Block::data("act", text)],
        }],
        tools: Vec::new(),
        schema: None,
        effort: Effort::Low,
        max_tokens: 0,
    };
    let found = redact::leaks(
        &prompt,
        &env.runner.secrets(),
        &env.runner.config().redaction_allow,
    );
    if found.is_empty() {
        Ok(())
    } else {
        Err(InterviewError::Leak(
            found
                .into_iter()
                .map(|l| PersonLeak {
                    kind: l.kind,
                    line: l.location.line,
                    column: l.location.column,
                })
                .collect(),
        ))
    }
}

pub(crate) fn person_text(env: &Env<'_>, text: &str) -> Result<(), InterviewError> {
    if text.trim().is_empty() {
        return Err(InterviewError::usage(EMPTY));
    }
    leaks(env, text)
}

/// Starts a flow on `start.brief` with the person's request (FS-BRIEF-10): the flow record holds
/// the request, then the request is written as the first turn of the flow's functional link.
///
/// # Errors
///
/// `act/empty` (exit 2), `answer/leak` (exit 5), `brief/busy` (exit 5) when another flow holds the
/// brief (FS-BRIEF-40), or a write error.
pub fn start(env: &Env<'_>, start: &Start) -> Result<RecordId, InterviewError> {
    let _held = crate::flow::lock::hold(env, "flow.start")?;
    person_text(env, &start.request)?;
    // spec: FS-BRIEF-40
    if let Some(holder) = flow::all(env.root).into_iter().find(|f| {
        f.brief == start.brief && matches!(f.state, State::Open | State::Parked | State::Elsewhere)
    }) {
        return Err(InterviewError::refused(
            Diagnostic::error(BRIEF_BUSY)
                .with("brief", start.brief.clone())
                .with("flow", holder.id.to_string()),
        ));
    }
    let record = FlowRecord {
        sherpa: flow::Format::V1,
        record: flow::FlowMarker::Flow,
        id: RecordId::draw(RecordKind::Flow, env.ids),
        title: start.request.clone(),
        kind: start.kind,
        entry: match start.kind {
            Kind::Create => Entry::Interview,
            Kind::Spec => Entry::Feature,
            // Code flows start from a diff or a person unit (08 FS-FLOW-38, FS-FLOW-51).
            Kind::Code => return Err(InterviewError::usage(flow::ENTRY)),
        },
        opened: env.clock.now(),
        author: start.author.clone(),
        state: State::Open,
        brief: start.brief.clone(),
        confirmed: None,
        ir_started: false,
        questions: Vec::new(),
        writing: flow::Writing::default(),
        params: flow::Params::default(),
        base: flow::Base::default(),
        irs: Vec::new(),
        dependents: Vec::new(),
        confirmations: Vec::new(),
        staged: Vec::new(),
        attempts: Vec::new(),
        running: None,
        steps: Vec::new(),
        outcome: None,
        intents: Vec::new(),
        parked: None,
        code: None,
        worktree: None,
        decided: Vec::new(),
        acts: Vec::new(),
        uncounted: Vec::new(),
    };
    flow::write(env.root, &record)?;
    env.fail("start.record")?;
    view::settle(env, &record)?;
    Ok(record.id)
}

/// The open link and the status, after completing what a stopped act left.
fn here(env: &Env<'_>, id: &RecordId) -> Result<(View, status::Status), InterviewError> {
    let record = env.record(id)?;
    let view = view::settle(env, &record)?;
    let status = status::of_view(env.root, &view, env.settings)?;
    Ok((view, status))
}

fn not_waiting(act: &str) -> InterviewError {
    InterviewError::refused(Diagnostic::error(NOT_WAITING).with("act", act))
}

fn open_link(view: &View) -> Result<Link, InterviewError> {
    view.open()
        .cloned()
        .ok_or_else(|| not_waiting("no open link"))
}

fn append(env: &Env<'_>, link: &Link, body: TurnBody) -> Result<(), InterviewError> {
    let mut link = link.clone();
    let turn = Turn {
        n: link.last() + 1,
        by: By::Developer,
        body,
    };
    sherpa_brief::write::append_turn(env.root, &mut link, turn)?;
    Ok(())
}

/// Answers the question waiting (FS-BRIEF-14), or the flow's own question at a bound ("try
/// again", 11 FS-MODEL-32). The text is checked for leaks first (FS-BRIEF-15).
///
/// # Errors
///
/// `act/empty` (exit 2); `answer/leak` (exit 5); exit 5 when no question waits; a write error.
pub fn answer(
    env: &Env<'_>,
    id: &RecordId,
    text: &str,
    author: &str,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.answer {id}"))?;
    if text.trim().is_empty() {
        return Err(InterviewError::usage(EMPTY));
    }
    let (view, status) = here(env, id)?;
    let link = open_link(&view)?;
    if let Some(last) = link.turns.last()
        && let TurnBody::Answer(a) = &last.body
        && a.text == text
        && a.author == author
        && last.by == By::Developer
        && status
            .waiting
            .as_ref()
            .is_none_or(|w| w.flow_question.is_none())
    {
        return Ok(Acted::Repeated);
    }
    if let Some(q) = status.waiting.as_ref().and_then(|w| w.flow_question) {
        leaks(env, text)?;
        let mut record = view.record.clone();
        if let Some(question) = record.questions.iter_mut().find(|x| x.id == q) {
            question.answer = Some(Answered {
                text: text.to_owned(),
                rung: None,
                author: author.to_owned(),
                at: env.clock.now(),
            });
        }
        flow::write(env.root, &record)?;
        return Ok(Acted::Written);
    }
    if !status.allows(Act::Answer) {
        return Err(not_waiting("answer"));
    }
    leaks(env, text)?;
    // A clarify link holds several questions at once; each answer answers the earliest one still
    // open (06 FS-WRITE-06).
    let asked = if link.kind == LinkKind::Clarify {
        let first = crate::write::clarify::unanswered(&link)
            .first()
            .copied()
            .ok_or_else(|| not_waiting("answer"))?;
        let mut upto = link.clone();
        upto.turns.retain(|t| t.n <= first);
        upto
    } else {
        link.clone()
    };
    let mut turn = answer_turn(&asked, text, author, env.clock.now()).map_err(|e| match e {
        AnswerError::Empty => InterviewError::usage(EMPTY),
        AnswerError::NoQuestion => not_waiting("answer"),
    })?;
    turn.n = link.last() + 1;
    let mut link = link;
    sherpa_brief::write::append_turn(env.root, &mut link, turn)?;
    env.fail("answer.turn")?;
    Ok(Acted::Written)
}

/// The `review` act (FS-BRIEF-23): a turn `kind: review` on the open phase link.
///
/// # Errors
///
/// `act/phase` (exit 2); `review/nothing-new` or `flow/not-waiting` (exit 5); a write error.
pub fn review(
    env: &Env<'_>,
    id: &RecordId,
    phase: Phase,
    author: &str,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.review {id}"))?;
    let (view, status) = here(env, id)?;
    let link = open_link(&view)?;
    if let Some(last) = link.turns.last()
        && let TurnBody::Review(r) = &last.body
        && r.phase == phase
        && r.author == author
    {
        return Ok(Acted::Repeated);
    }
    if phase_of(&link) != phase {
        return Err(InterviewError::usage(WRONG_PHASE));
    }
    if !status.allows(Act::Review) {
        return Err(not_waiting("review"));
    }
    let since = link
        .turns
        .iter()
        .rposition(|t| matches!(t.body, TurnBody::Review(_)))
        .map_or(0, |i| i + 1);
    if !link
        .turns
        .iter()
        .skip(since)
        .any(sherpa_brief::Turn::is_citable_person_turn)
    {
        return Err(refused(NOTHING_NEW));
    }
    let words = match phase {
        Phase::Functional => "Review the functional phase.",
        Phase::Architecture => "Review the architecture phase.",
    };
    append(
        env,
        &link,
        TurnBody::Review(Review {
            text: words.to_owned(),
            phase,
            author: author.to_owned(),
            at: env.clock.now(),
        }),
    )?;
    env.fail("review.turn")?;
    Ok(Acted::Written)
}

/// The G1 result a staged phase packet holds.
fn packet_g1(env: &Env<'_>, flow: &RecordId, hash: &Hash) -> Result<GateResult, InterviewError> {
    let path = format!("{}/{}.json", packets_dir(flow), hash.short(64));
    let bad = |reason: String| {
        InterviewError::Record(Box::new(
            Diagnostic::error(sherpa_brief::load::UNREADABLE)
                .at(path.clone(), None)
                .with("reason", reason),
        ))
    };
    let text = std::fs::read_to_string(env.root.join(&path)).map_err(|e| bad(e.to_string()))?;
    let value: Value = serde_json::from_str(&text).map_err(|e| bad(e.to_string()))?;
    serde_json::from_value(value.get("g1").cloned().unwrap_or(Value::Null))
        .map_err(|e| bad(e.to_string()))
}

/// Whether the packet `hash` of `kind` is the staged one of `link` as it stands (FS-PRIN-09).
fn check_packet(
    view: &View,
    link: &Link,
    hash: &Hash,
    kind: PacketKind,
) -> Result<(), InterviewError> {
    let Some(staged) = view.packet(hash).filter(|p| p.kind == kind) else {
        return Err(InterviewError::refused(
            Diagnostic::error(PACKET_UNSEEN).with("packet", hash.to_string()),
        ));
    };
    if staged.link != link.id || staged.through != link.last() {
        return Err(InterviewError::refused(
            Diagnostic::error(PACKET_STALE)
                .with("link", link.id.to_string())
                .with("through", staged.through.to_string()),
        ));
    }
    Ok(())
}

/// The `ready` act (FS-BRIEF-25…27): on the staged phase packet, with a passing G1 and no
/// unanswered question, it writes a turn `kind: ready`; then the architecture link opens, or the
/// brief is confirmed (FS-BRIEF-26).
///
/// # Errors
///
/// `ready/then` or `act/phase` (exit 2); `packet/unseen`, `packet/stale`, `ready/not-passing` or
/// `flow/not-waiting` (exit 5); a write error.
pub fn ready(env: &Env<'_>, id: &RecordId, act: &Ready) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.ready {id}"))?;
    let record = env.record(id)?;
    let before = View::load(env.root, &record)?;
    let repeated = before.flow_links().flat_map(|l| &l.turns).any(|t| {
        matches!(&t.body, TurnBody::Ready(r) if r.packet == act.packet && r.phase == act.phase && r.then == act.then)
    });
    if repeated {
        view::settle(env, &record)?;
        return Ok(Acted::Repeated);
    }
    let (view, status) = here(env, id)?;
    let link = open_link(&view)?;
    if phase_of(&link) != act.phase {
        return Err(InterviewError::usage(WRONG_PHASE));
    }
    // spec: FS-BRIEF-25
    let then_ok = match (link.kind, act.then) {
        (LinkKind::Functional, Some(Then::Interview | Then::Propose)) => true,
        (LinkKind::Functional, Some(Then::Unchanged)) => view.record.entry == Entry::Feature,
        (LinkKind::Functional, None) => false,
        (_, then) => then.is_none(),
    };
    if !then_ok {
        return Err(InterviewError::usage(READY_THEN));
    }
    check_packet(&view, &link, &act.packet, PacketKind::Phase)?;
    // spec: FS-BRIEF-27
    let g1 = packet_g1(env, &view.record.id, &act.packet)?;
    let holding: Vec<String> = g1
        .findings()
        .filter(|f| f.severity == Severity::Blocking || f.is_open_question())
        .map(|f| f.key.to_string())
        .collect();
    if !holding.is_empty() {
        return Err(InterviewError::refused(
            Diagnostic::error(READY_NOT_PASSING).with("findings", holding.join(", ")),
        ));
    }
    if !status.allows(Act::Ready) {
        return Err(not_waiting("ready"));
    }
    let words = match (act.phase, act.then) {
        (Phase::Functional, Some(Then::Propose)) => {
            "The functional phase is ready; the architect proposes next."
        }
        (Phase::Functional, Some(Then::Interview)) => {
            "The functional phase is ready; the architecture is interviewed next."
        }
        (Phase::Functional, _) => "The functional phase is ready; the architecture is unchanged.",
        (Phase::Architecture, _) => "The architecture phase is ready.",
    };
    append(
        env,
        &link,
        TurnBody::Ready(ReadyTurn {
            text: words.to_owned(),
            phase: act.phase,
            packet: act.packet,
            then: act.then,
            author: act.author.clone(),
            at: env.clock.now(),
        }),
    )?;
    env.fail("ready.turn")?;
    view::settle(env, &env.record(id)?)?;
    Ok(Acted::Written)
}

/// The `propose` act (FS-BRIEF-32): in an open architecture link, a turn `kind: propose`; the
/// next step is the architect's.
///
/// # Errors
///
/// `flow/not-waiting` (exit 5) or a write error.
pub fn propose(env: &Env<'_>, id: &RecordId, author: &str) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.propose {id}"))?;
    let (view, status) = here(env, id)?;
    let link = open_link(&view)?;
    if link
        .turns
        .last()
        .is_some_and(|t| matches!(&t.body, TurnBody::Propose(s) if s.author == author))
    {
        return Ok(Acted::Repeated);
    }
    if !status.allows(Act::Propose) {
        return Err(not_waiting("propose"));
    }
    append(
        env,
        &link,
        TurnBody::Propose(Said {
            text: "Propose for the architecture topics still open.".to_owned(),
            author: author.to_owned(),
            at: env.clock.now(),
        }),
    )?;
    env.fail("propose.turn")?;
    Ok(Acted::Written)
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().chain(chars).collect::<String>()
    })
}

/// How an accepted option is quoted: its proposal, topic, text and consequence.
fn quote(
    p: &sherpa_brief::proposal::Proposal,
    option: &sherpa_brief::proposal::ProposalOption,
) -> String {
    format!(
        "{} ({}): {}. {}.",
        p.id,
        p.topic.name(),
        option.text.trim_end_matches('.'),
        capitalised(option.consequence.trim_end_matches('.'))
    )
}

/// The `accept` act (FS-BRIEF-36): one turn `kind: accept` quoting each accepted proposal, then
/// one turn `kind: change` per change, written together.
///
/// # Errors
///
/// `accept/unknown` (exit 2); `packet/unseen`, `packet/stale`, `accept/high-risk-unnamed`,
/// `answer/leak` or `flow/not-waiting` (exit 5); a write error.
#[expect(
    clippy::too_many_lines,
    reason = "the accept act: its checks, its turns and its write, in order"
)]
pub fn accept(env: &Env<'_>, id: &RecordId, act: &Accept) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.accept {id}"))?;
    let (view, status) = here(env, id)?;
    let repeated = view
        .flow_links()
        .flat_map(|l| &l.turns)
        .any(|t| matches!(&t.body, TurnBody::Accept(a) if a.packet == act.packet && a.author == act.author));
    if repeated {
        return Ok(Acted::Repeated);
    }
    let link = open_link(&view)?;
    check_packet(&view, &link, &act.packet, PacketKind::Proposals)?;
    if !status.allows(Act::Accept) {
        return Err(not_waiting("accept"));
    }
    let packet: ProposalsPacket = propose::read_packet(env.root, &view.record.id, &act.packet)?;
    let unknown: Vec<String> = act
        .named
        .iter()
        .copied()
        .chain(act.change.iter().map(AcceptChange::id))
        .filter(|p| packet.get(*p).is_none())
        .map(|p| p.to_string())
        .collect();
    if !unknown.is_empty() {
        return Err(InterviewError::Usage(Box::new(
            Diagnostic::error(UNKNOWN_PROPOSAL).with("proposals", unknown.join(", ")),
        )));
    }
    let changed: BTreeSet<ProposalId> = act.change.iter().map(AcceptChange::id).collect();
    // spec: FS-BRIEF-36
    let missing: Vec<String> = packet
        .high_risk()
        .filter(|p| !act.named.contains(&p.id) && !changed.contains(&p.id))
        .map(|p| p.id.to_string())
        .collect();
    if !missing.is_empty() {
        return Err(InterviewError::refused(
            Diagnostic::error(HIGH_RISK_UNNAMED).with("proposals", missing.join(", ")),
        ));
    }
    for c in &act.change {
        if let AcceptChange::Words { text, .. } = c {
            person_text(env, text)?;
        }
    }
    let now = env.clock.now();
    let accepted: Vec<&sherpa_brief::proposal::Proposal> = packet
        .proposals
        .iter()
        .filter(|m| {
            !changed.contains(&m.proposal.id)
                && (act.named.contains(&m.proposal.id) || (act.all && !m.high_risk))
        })
        .map(|m| &m.proposal)
        .collect();
    let mut text = String::from("Accepted as proposed:\n");
    for p in &accepted {
        if let Some(o) = p.options.iter().find(|o| o.kind == p.proposed) {
            text.push_str(&quote(p, o));
            text.push('\n');
        }
    }
    let mut turns = vec![TurnBody::Accept(AcceptTurn {
        text,
        packet: act.packet,
        accepts: accepted.iter().map(|p| p.id).collect(),
        author: act.author.clone(),
        at: now,
    })];
    for c in &act.change {
        let Some(p) = packet.get(c.id()) else {
            continue;
        };
        let (text, option) = match c {
            AcceptChange::Pick { option, .. } => {
                let Some(o) = option.checked_sub(1).and_then(|i| p.options.get(i)) else {
                    return Err(InterviewError::Usage(Box::new(
                        Diagnostic::error(UNKNOWN_PROPOSAL)
                            .with("proposal", p.id.to_string())
                            .with("option", option.to_string()),
                    )));
                };
                // An excluded option is interviewed like words (FS-BRIEF-36).
                (quote(p, o), o.excluded_by.is_empty().then_some(o.kind))
            }
            AcceptChange::Words { text, .. } => (text.clone(), None),
        };
        turns.push(TurnBody::Change(Change {
            text,
            proposal: p.id,
            option,
            author: act.author.clone(),
            at: now,
        }));
    }
    let mut next = link.clone();
    for body in turns {
        let turn = Turn {
            n: next.last() + 1,
            by: By::Developer,
            body,
        };
        check_append(&next, &turn).map_err(InterviewError::Refused)?;
        next.turns.push(turn);
    }
    sherpa_brief::write::write_link(env.root, &next)?;
    env.fail("accept.turn")?;
    Ok(Acted::Written)
}

/// The `amend` act (FS-BRIEF-38): appended to the open phase link; after the brief confirmation
/// and before the IR writer's first call, it opens an amendment link and the flow returns to
/// review; after that call it is refused.
///
/// # Errors
///
/// `act/empty` (exit 2); `answer/leak`, `amend/after-write`, `packet/unseen`, `packet/stale` or
/// `flow/not-waiting` (exit 5); a write error.
pub fn amend(env: &Env<'_>, id: &RecordId, act: &Amend) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.amend {id}"))?;
    person_text(env, &act.text)?;
    let (view, status) = here(env, id)?;
    let link = open_link(&view)?;
    if link.turns.last().is_some_and(|t| {
        matches!(&t.body, TurnBody::Amendment(a) if a.text == act.text && a.about == act.about && a.author == act.author)
    }) {
        return Ok(Acted::Repeated);
    }
    // spec: FS-BRIEF-38
    if view.record.ir_started {
        return Err(refused(AFTER_WRITE));
    }
    if let Some(hash) = &act.packet {
        let kind = view.packet(hash).map_or(PacketKind::Phase, |p| p.kind);
        check_packet(&view, &link, hash, kind)?;
    }
    let body = TurnBody::Amendment(Amendment {
        text: act.text.clone(),
        about: act.about.clone(),
        author: act.author.clone(),
        at: env.clock.now(),
    });
    if status.phase != status::Phase::Interview {
        let opened = Link {
            sherpa: Format::V1,
            record: LinkRecord::Marker,
            id: LinkId::new(link.brief.clone(), link.id.n + 1),
            brief: link.brief.clone(),
            kind: LinkKind::Amendment,
            flow: view.record.id,
            from: link.last() + 1,
            turns: vec![Turn {
                n: link.last() + 1,
                by: By::Developer,
                body,
            }],
        };
        sherpa_brief::write::write_link(env.root, &opened)?;
        env.fail("amend.link")?;
        view::settle(env, &env.record(id)?)?;
        return Ok(Acted::Written);
    }
    if view.record.open_questions().next().is_some() || status.interview.is_none() {
        return Err(not_waiting("amend"));
    }
    append(env, &link, body)?;
    env.fail("amend.turn")?;
    Ok(Acted::Written)
}
