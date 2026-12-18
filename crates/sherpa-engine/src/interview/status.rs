//! Where an interview stands (08 FS-FLOW-07, FS-FLOW-08): a pure read of the flow record, the links
//! and the staged packets. Exactly one party acts next: either a machine step is `next`, or a
//! person must act and `waiting` names the acts allowed (FS-FLOW-11).

use std::path::Path;

use serde::Serialize;
use sherpa_base::{Hash, RecordId};
use sherpa_brief::interview::{Banner, TopicMap, banners, topic_map};
use sherpa_brief::model::{By, Link, LinkKind, Then, TurnBody};
use sherpa_brief::{LinkId, Topic};

use super::view::{PacketKind, View};
use super::{InterviewError, Settings};
use crate::flow::FlowRecord;

/// The phase of the flow (FS-FLOW-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// The interview: functional, then architecture.
    Interview,
    /// A code flow reads the person's diff (FS-FLOW-40…42).
    Diff,
    /// A code flow's backport: scenarios, revision, checks on the person's code (FS-FLOW-43…45).
    Backport,
    /// The IR phase, which starts with the pre-flight clarification (06).
    Ir,
    /// Verify on the flow's drafts (FS-FLOW-22).
    G2,
    /// The evaluator, the packet's staging and the green light (FS-FLOW-27…31).
    GreenLight,
    /// After the green light: only programs run (FS-FLOW-32).
    Apply,
    /// The apply is done.
    Done,
    /// Closed without applying.
    Closed,
}

/// An act a person may give (FS-FLOW-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    /// `flow.answer`.
    Answer,
    /// `flow.review`.
    Review,
    /// `flow.ready`.
    Ready,
    /// `flow.propose`.
    Propose,
    /// `flow.accept`.
    Accept,
    /// `flow.amend`.
    Amend,
    /// `finding.decide` (07 FS-GATE-14).
    Decide,
    /// `flow.confirm` on a scenarios packet (FS-FLOW-19).
    Confirm,
    /// `flow.acceptScenarios` on a file's proposals packet (FS-FLOW-24).
    AcceptScenarios,
    /// `flow.greenLight` on the green-light packet (FS-FLOW-31).
    GreenLight,
    /// `flow.intent`: a new round's intent (FS-FLOW-18, FS-FLOW-42).
    Intent,
    /// `flow.decide` with `continue`, `park` or `close` on an exception packet (FS-FLOW-48).
    DecideFlow,
    /// `flow.resume` on a parked flow (FS-FLOW-54).
    Resume,
    /// `flow.rebase` on a flow that is behind (FS-FLOW-57).
    Rebase,
    /// Remove the cause the wait names, then `flow.next` (FS-FLOW-22, FS-FLOW-39, FS-FLOW-41).
    Unblock,
}

/// The machine step `flow next` runs (FS-FLOW-09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "step")]
pub enum Next {
    /// Ask the next question or read-back, as turn `n` of `link` (FS-BRIEF-11).
    Ask {
        /// The open link.
        link: LinkId,
        /// The turn the question will be.
        n: u32,
    },
    /// Write the brief, run G1 and stage the phase packet (FS-BRIEF-23).
    Review {
        /// The link reviewed.
        link: LinkId,
    },
    /// Let the architect propose (FS-BRIEF-32).
    Propose {
        /// The architecture link.
        link: LinkId,
    },
    /// The IR writer's pre-flight clarification (06 FS-WRITE-03).
    Clarify,
    /// The merge of a clarify link's answers (06 FS-WRITE-07).
    Merge {
        /// The clarify link.
        link: LinkId,
    },
    /// The harmonise pass after a merge (06 FS-WRITE-08).
    Harmonise {
        /// The clarify link.
        link: LinkId,
    },
    /// The writer's turn of one kind (06 FS-WRITE-12).
    Write {
        /// The kind.
        kind: sherpa_ir::Kind,
    },
    /// The scenario writer on one file (06 FS-WRITE-28).
    Scenarios {
        /// The feature or composition.
        ir: String,
    },
    /// G2 on one draft of the flow (07 FS-GATE-29).
    Verify {
        /// The draft.
        ir: String,
    },
    /// The reviser on a draft's blocking findings and the changes people asked for, then G2
    /// again (06 FS-WRITE-23, 07 FS-GATE-11).
    Revise {
        /// The draft.
        ir: String,
    },
    /// The evaluator on the flow's drafts (07 FS-GATE-37).
    Evaluate,
    /// The green-light packet's staging in a copy (08 FS-FLOW-28).
    Stage,
    /// The apply after the green light (08 FS-FLOW-32).
    Apply,
    /// Opens the next version of a held file (08 FS-FLOW-14).
    Open {
        /// The file.
        ir: String,
    },
    /// Adds to the flow, at its next minor version, a file outside it that a person asked to
    /// change (08 FS-FLOW-23): a dependent whose G2 judges asked at the staging (decision 0210).
    Join {
        /// The file.
        ir: String,
    },
    /// The scenario writer on an intent's round (08 FS-FLOW-18, FS-FLOW-43).
    Intent {
        /// The feature.
        ir: String,
        /// The round.
        round: u32,
    },
    /// Stages the scenarios packet of a round for its confirmation (08 FS-FLOW-19).
    ScenariosPacket {
        /// The feature.
        ir: String,
    },
    /// The rename, with no model call (08 FS-FLOW-20).
    Rename,
    /// Records a changed asset's hash in a patch version of every file binding it (FS-FLOW-21).
    Asset,
    /// The diff reader on a code flow's diff (08 FS-FLOW-42).
    Read,
    /// The token rung (08 FS-FLOW-41).
    Token,
    /// The cross-platform proposal (08 FS-FLOW-46).
    CrossPlatform,
    /// The checks on the person's code (08 FS-FLOW-44).
    Check,
    /// The scenario writer on a backport's round: only the scenarios that tell the intent apart
    /// from the last frozen version are kept (08 FS-FLOW-43).
    Backport {
        /// The feature.
        ir: String,
        /// The round.
        round: u32,
    },
    /// Stages the exception packet of a code flow (08 FS-FLOW-48).
    Exception,
    /// Asks whether to take a person's edit that changed since the flow started (08 FS-FLOW-39).
    Edit,
    /// Asks what becomes of the person's files and at which rung each kept one stays (08
    /// FS-FLOW-47, FS-FLOW-50, FS-FLOW-51).
    Fates,
}

impl Next {
    /// The step's name with its subject, as the flow record lists it (FS-FLOW-09).
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Ask { link, n } => format!("ask:{link}:{n}"),
            Self::Review { link } => format!("review:{link}"),
            Self::Propose { link } => format!("propose:{link}"),
            Self::Clarify => "clarify".to_owned(),
            Self::Merge { link } => format!("merge:{link}"),
            Self::Harmonise { link } => format!("harmonise:{link}"),
            Self::Write { kind } => format!("write:{}", kind.name()),
            Self::Scenarios { ir } => format!("scenarios:{ir}"),
            Self::Verify { ir } => format!("verify:{ir}"),
            Self::Revise { ir } => format!("revise:{ir}"),
            Self::Evaluate => "evaluate".to_owned(),
            Self::Stage => "stage".to_owned(),
            Self::Apply => "apply".to_owned(),
            Self::Open { ir } => format!("open:{ir}"),
            Self::Join { ir } => format!("join:{ir}"),
            Self::Intent { ir, round } => format!("intent:{ir}:{round}"),
            Self::ScenariosPacket { ir } => format!("scenarios-packet:{ir}"),
            Self::Rename => "rename".to_owned(),
            Self::Asset => "asset".to_owned(),
            Self::Read => "read".to_owned(),
            Self::Token => "token".to_owned(),
            Self::CrossPlatform => "cross-platform".to_owned(),
            Self::Check => "check".to_owned(),
            Self::Backport { ir, round } => format!("backport:{ir}:{round}"),
            Self::Exception => "exception".to_owned(),
            Self::Edit => "edit".to_owned(),
            Self::Fates => "fates".to_owned(),
        }
    }

    /// The phase the step belongs to (FS-FLOW-09).
    #[must_use]
    pub const fn phase(&self) -> Phase {
        match self {
            Self::Ask { .. } | Self::Review { .. } | Self::Propose { .. } => Phase::Interview,
            Self::Clarify
            | Self::Merge { .. }
            | Self::Harmonise { .. }
            | Self::Write { .. }
            | Self::Scenarios { .. }
            | Self::Open { .. }
            | Self::Join { .. }
            | Self::Intent { .. }
            | Self::ScenariosPacket { .. }
            | Self::Rename
            | Self::Asset => Phase::Ir,
            Self::Read | Self::Token | Self::CrossPlatform | Self::Exception | Self::Edit => {
                Phase::Diff
            }
            Self::Check | Self::Backport { .. } => Phase::Backport,
            Self::Verify { .. } | Self::Revise { .. } => Phase::G2,
            Self::Fates | Self::Evaluate | Self::Stage => Phase::GreenLight,
            Self::Apply => Phase::Apply,
        }
    }
}

/// What a person must do (FS-FLOW-08).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    /// The acts the wait allows.
    pub acts: Vec<Act>,
    /// The open link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkId>,
    /// The question waiting for an answer, as its turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<u32>,
    /// Every question of the link still waiting for an answer, as its turns, in the order they
    /// are answered (a clarify link, 06 FS-WRITE-06).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<u32>,
    /// A reviser's question on an IR file waiting for an answer (06 FS-WRITE-26).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviser_question: Option<RecordId>,
    /// The flow's own question waiting for an answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_question: Option<RecordId>,
    /// A gate's question waiting for `finding.decide`, the first of its group (07 FS-GATE-17).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finding: Option<RecordId>,
    /// The packet the act is bound to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packet: Option<Hash>,
    /// The banner beside the question: sherpa proposes moving on (FS-BRIEF-20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner: Option<Banner>,
    /// Every question waiting for a person, in the order of FS-FLOW-12.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<crate::flow::drive::Asked>,
    /// What the person is asked, in words.
    pub why: String,
}

/// The status of a flow's interview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The flow's phase.
    pub phase: Phase,
    /// The interview phase of the open link, while the interview runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interview: Option<sherpa_brief::Phase>,
    /// The machine step `flow next` would run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Next>,
    /// What a person must do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting: Option<Waiting>,
    /// The topic map of the open phase (FS-BRIEF-19); shown, never in a prompt.
    pub topic_map: TopicMap,
    /// The attempt (FS-FLOW-34), from 1.
    #[serde(skip_serializing_if = "is_zero")]
    pub attempt: u32,
    /// The flow's state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<crate::flow::State>,
    /// The frozen files of the base that moved (FS-FLOW-56): reported, never recorded.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<String>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if signature"
)]
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Status {
    /// Whether the wait allows `act`.
    #[must_use]
    pub fn allows(&self, act: Act) -> bool {
        self.waiting.as_ref().is_some_and(|w| w.acts.contains(&act))
    }
}

/// The interview phase a link holds; an amendment link is readied as the architecture (FS-BRIEF-26).
#[must_use]
pub fn phase_of(link: &Link) -> sherpa_brief::Phase {
    link.kind
        .phase()
        .unwrap_or(sherpa_brief::Phase::Architecture)
}

/// The status of `record`'s flow in the project at `root` (FS-FLOW-07); a pure read. It is the
/// flow's status ([`crate::flow::drive::status`]).
///
/// # Errors
///
/// [`InterviewError::Record`] when a link or a packet does not read.
pub fn status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
) -> Result<Status, InterviewError> {
    crate::flow::drive::status(root, record, settings)
}

/// The status of the specification phases only: the interview, the IR phase and Verify, up to
/// the green-light packet's staging.
///
/// # Errors
///
/// [`InterviewError::Record`] when a link or a packet does not read.
pub fn spec_status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
) -> Result<Status, InterviewError> {
    let view = View::load(root, record)?;
    of_view(root, &view, settings)
}

/// The status of a view.
///
/// # Errors
///
/// [`InterviewError::Record`] when a staged proposals packet does not read.
#[expect(
    clippy::too_many_lines,
    reason = "one rule per last turn of the open link, read in order"
)]
pub fn of_view(root: &Path, view: &View, settings: &Settings) -> Result<Status, InterviewError> {
    if view.confirmation().is_some() {
        return crate::write::status::of(root, view, settings);
    }
    let Some(link) = view.open() else {
        return Ok(Status {
            phase: Phase::Interview,
            interview: None,
            next: None,
            waiting: None,
            topic_map: Vec::new(),
            attempt: 0,
            state: None,
            behind: Vec::new(),
        });
    };
    let phase = phase_of(link);
    let map = if link.kind.phase().is_some() {
        topic_map(link, phase)
    } else {
        Vec::new()
    };
    let mut status = Status {
        phase: Phase::Interview,
        interview: Some(phase),
        next: None,
        waiting: None,
        topic_map: map,
        attempt: 0,
        state: None,
        behind: Vec::new(),
    };
    if let Some(q) = view.record.open_questions().next() {
        status.waiting = Some(Waiting {
            acts: vec![Act::Answer],
            link: Some(link.id.clone()),
            question: None,
            questions: Vec::new(),
            reviser_question: None,
            flow_question: Some(q.id),
            finding: None,
            packet: None,
            banner: None,
            list: Vec::new(),
            why: q.question.clone(),
        });
        return Ok(status);
    }
    let ask = Next::Ask {
        link: link.id.clone(),
        n: link.last() + 1,
    };
    let review = Next::Review {
        link: link.id.clone(),
    };
    let ready = |status: &mut Status| match view.current(link, PacketKind::Phase) {
        Some(p) => {
            status.waiting = Some(wait(
                link,
                vec![Act::Ready, Act::Amend],
                "Read the packet; give ready on it, or amend.",
            ));
            if let Some(w) = &mut status.waiting {
                w.packet = Some(p.hash);
            }
        }
        None => status.next = Some(review.clone()),
    };
    let Some(last) = link.turns.last() else {
        if let Some(p) = view.current(link, PacketKind::Proposals) {
            // The architect's packet, staged after a functional ready with `then: propose`.
            let mut w = wait(
                link,
                vec![Act::Accept, Act::Amend],
                "Accept the proposals, naming each high-risk one, or change them.",
            );
            w.packet = Some(p.hash);
            status.waiting = Some(w);
        } else if opened_by(view, link) == Some(Then::Propose) {
            status.next = Some(Next::Propose {
                link: link.id.clone(),
            });
        } else {
            status.next = Some(ask);
        }
        return Ok(status);
    };
    match &last.body {
        TurnBody::Question(_) | TurnBody::Readback(_) if last.by == By::Interviewer => {
            let mut acts = vec![Act::Answer, Act::Review, Act::Amend];
            if link.kind == LinkKind::Architecture {
                acts.push(Act::Propose);
            }
            acts.sort();
            let mut w = wait(link, acts, "Answer the question, or review the phase.");
            w.question = Some(last.n);
            w.banner = banners(link, phase, settings.window).remove(&last.n);
            status.waiting = Some(w);
        }
        TurnBody::Question(_) => {
            if view.current(link, PacketKind::Phase).is_some() {
                let mut w = wait(
                    link,
                    vec![Act::Answer, Act::Amend],
                    "Answer the review's question.",
                );
                w.question = Some(last.n);
                status.waiting = Some(w);
            } else {
                status.next = Some(review);
            }
        }
        TurnBody::Answer(_) => {
            let after_gate = link.turn(last.n.saturating_sub(1)).is_some_and(|t| {
                t.by != By::Interviewer && t.kind() == sherpa_brief::model::TurnKind::Question
            });
            if after_gate {
                status.waiting = Some(wait(
                    link,
                    vec![Act::Review, Act::Amend],
                    "The review's questions are answered; review the phase again.",
                ));
            } else {
                status.next = Some(ask);
            }
        }
        TurnBody::Review(_) => ready(&mut status),
        TurnBody::Amendment(_) if link.kind == LinkKind::Amendment => ready(&mut status),
        TurnBody::Request(_) | TurnBody::Amendment(_) => status.next = Some(ask),
        TurnBody::Propose(_) => match view.current(link, PacketKind::Proposals) {
            Some(p) => {
                let mut w = wait(
                    link,
                    vec![Act::Accept, Act::Amend],
                    "Accept the proposals, naming each high-risk one, or change them.",
                );
                w.packet = Some(p.hash);
                status.waiting = Some(w);
            }
            None => {
                status.next = Some(Next::Propose {
                    link: link.id.clone(),
                });
            }
        },
        TurnBody::Accept(_) | TurnBody::Change(_) => {
            if to_interview(root, view, link)?.is_empty() {
                ready(&mut status);
            } else {
                status.next = Some(ask);
            }
        }
        TurnBody::Ready(_) | TurnBody::Readback(_) => {}
    }
    Ok(status)
}

pub(crate) fn wait(link: &Link, acts: Vec<Act>, why: &str) -> Waiting {
    Waiting {
        acts,
        link: Some(link.id.clone()),
        question: None,
        questions: Vec::new(),
        reviser_question: None,
        flow_question: None,
        finding: None,
        packet: None,
        banner: None,
        list: Vec::new(),
        why: why.to_owned(),
    }
}

/// The `then` of the functional ready that opened the architecture link `link`.
#[must_use]
pub fn opened_by(view: &View, link: &Link) -> Option<Then> {
    if link.kind != LinkKind::Architecture {
        return None;
    }
    view.flow_links()
        .filter(|l| l.id.n < link.id.n && l.kind == LinkKind::Functional)
        .last()
        .and_then(|l| l.turns.last())
        .and_then(|t| match &t.body {
            TurnBody::Ready(r) => r.then,
            _ => None,
        })
}

/// The architecture topics of the last accept act of `link` that are left to interview
/// (FS-BRIEF-36): changed in words or to an excluded option, or neither accepted nor changed.
///
/// # Errors
///
/// [`InterviewError::Record`] when the proposals packet does not read.
pub fn to_interview(root: &Path, view: &View, link: &Link) -> Result<Vec<Topic>, InterviewError> {
    let Some(staged) = view
        .packets
        .iter()
        .rev()
        .find(|p| p.kind == PacketKind::Proposals && p.link == link.id)
    else {
        return Ok(Vec::new());
    };
    let packet = super::propose::read_packet(root, &view.record.id, &staged.hash)?;
    let start = link
        .turns
        .iter()
        .rposition(|t| matches!(t.body, TurnBody::Propose(_)))
        .map_or(0, |i| i + 1);
    let mut settled = std::collections::BTreeSet::new();
    for turn in link.turns.iter().skip(start) {
        match &turn.body {
            TurnBody::Accept(a) => settled.extend(a.accepts.iter().copied()),
            TurnBody::Change(c) if c.option.is_some() => {
                settled.insert(c.proposal);
            }
            _ => {}
        }
    }
    Ok(packet
        .proposals
        .iter()
        .filter(|p| !settled.contains(&p.proposal.id))
        .map(|p| p.proposal.topic)
        .collect())
}
