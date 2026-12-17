//! Programs over an open phase's link: the topic map (FS-BRIEF-19), the shallow-question rule and
//! its cool-down (FS-BRIEF-20, FS-BRIEF-21), and the meter's counts (FS-BRIEF-22). Their results
//! are shown to a person and never enter a prompt.

use std::collections::BTreeMap;

use serde::Serialize;
use sherpa_base::Timestamp;
use sherpa_model::meter::PhaseMeter;

use crate::model::{By, Link, TurnBody, TurnKind};
use crate::topic::{Phase, Settled, Topic};

/// The default low-novelty window, `interview.window` (FS-BRIEF-20).
pub const DEFAULT_WINDOW: usize = 3;

/// A topic's state in the topic map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TopicState {
    /// Some answer was labelled `new`, `refined` or `empty` for it.
    Settled,
    /// Otherwise, an answer was labelled `unknown`: an "I don't know" was recorded.
    Open,
    /// Neither.
    Untouched,
}

/// The topic map: per topic of the phase's list, in the list's order.
pub type TopicMap = Vec<(Topic, TopicState)>;

/// The labels the interviewer returned in the link, in turn order.
fn labels(link: &Link) -> impl Iterator<Item = (u32, &BTreeMap<Topic, Settled>)> {
    link.turns.iter().filter_map(|t| match &t.body {
        TurnBody::Question(q) if t.by == By::Interviewer => Some((t.n, &q.settled)),
        TurnBody::Readback(r) => Some((t.n, &r.settled)),
        _ => None,
    })
}

fn fold(phase: Phase, labels: &[&BTreeMap<Topic, Settled>]) -> TopicMap {
    phase
        .topics()
        .iter()
        .map(|topic| {
            let seen: Vec<Settled> = labels
                .iter()
                .filter_map(|m| m.get(topic).copied())
                .collect();
            let state = if seen
                .iter()
                .any(|s| matches!(s, Settled::New | Settled::Refined | Settled::Empty))
            {
                TopicState::Settled
            } else if seen.contains(&Settled::Unknown) {
                TopicState::Open
            } else {
                TopicState::Untouched
            };
            (*topic, state)
        })
        .collect()
}

/// The topic map of `link` for `phase` (FS-BRIEF-19).
#[must_use]
pub fn topic_map(link: &Link, phase: Phase) -> TopicMap {
    let all: Vec<&BTreeMap<Topic, Settled>> = labels(link).map(|(_, m)| m).collect();
    fold(phase, &all)
}

/// Which condition made sherpa propose moving on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    /// At most one of the last `w` answers added something new.
    LowNovelty,
    /// The last two questions were on settled topics.
    Redundancy,
    /// The last question carried the model's flag.
    Flag,
}

/// The banner beside a question: sherpa proposes moving on (FS-BRIEF-20). A proposal, never an end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Banner {
    /// The phase it proposes to move on from.
    pub phase: Phase,
    /// Which conditions held, besides coverage.
    pub why: Vec<Why>,
}

/// The cool-down after a declined banner (FS-BRIEF-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoolDown {
    None,
    /// A banner was declined: no banner until an answer is labelled `new` or `refined`.
    AwaitNovel,
    /// That answer came, as answer number `k`: no banner until `w` answers have passed since it.
    Since(usize),
}

/// The banners of an interview phase's link: for each interviewer question, by turn number, the
/// banner shown beside it, if any (FS-BRIEF-20, FS-BRIEF-21). `window` is `interview.window`.
/// Read-backs and their answers are not questions or answers for the rule; their labels still
/// count for the topic map.
#[must_use]
pub fn banners(link: &Link, phase: Phase, window: usize) -> BTreeMap<u32, Banner> {
    let window = window.max(1);
    let mut out = BTreeMap::new();
    // Labels seen so far (for coverage and redundancy), and the novelty of each answer to a question.
    let mut seen: Vec<&BTreeMap<Topic, Settled>> = Vec::new();
    let mut answers: Vec<Option<bool>> = Vec::new();
    let mut pending: Option<usize> = None;
    let mut asked: Vec<(u32, Option<Topic>)> = Vec::new();
    let mut cool = CoolDown::None;
    let mut after_question = false;
    let mut last_banner = false;
    for turn in &link.turns {
        match &turn.body {
            TurnBody::Question(q) if turn.by == By::Interviewer => {
                label(&mut answers, &mut pending, &q.settled, &mut cool);
                seen.push(&q.settled);
                let map = fold(phase, &seen);
                let settled_now = |t: Option<Topic>| {
                    t.is_some_and(|t| {
                        map.iter()
                            .any(|(topic, s)| *topic == t && *s == TopicState::Settled)
                    })
                };
                asked.push((turn.n, q.topic));
                let coverage = phase.required().all(|t| {
                    map.iter()
                        .any(|(topic, s)| *topic == t && *s != TopicState::Untouched)
                });
                let mut why = Vec::new();
                let labelled: Vec<bool> = answers.iter().flatten().copied().collect();
                if labelled.len() >= window
                    && labelled
                        .iter()
                        .rev()
                        .take(window)
                        .filter(|novel| **novel)
                        .count()
                        <= 1
                {
                    why.push(Why::LowNovelty);
                }
                if asked.len() >= 2 && asked.iter().rev().take(2).all(|(_, t)| settled_now(*t)) {
                    why.push(Why::Redundancy);
                }
                if q.flag.as_ref().is_some_and(|f| f.propose) {
                    why.push(Why::Flag);
                }
                if let CoolDown::Since(k) = cool
                    && answers.len().saturating_sub(k + 1) >= window
                {
                    cool = CoolDown::None;
                }
                last_banner = coverage && !why.is_empty() && cool == CoolDown::None;
                if last_banner {
                    out.insert(turn.n, Banner { phase, why });
                }
            }
            TurnBody::Readback(r) => {
                label(&mut answers, &mut pending, &r.settled, &mut cool);
                seen.push(&r.settled);
                last_banner = false;
            }
            TurnBody::Answer(_) => {
                if after_question {
                    answers.push(None);
                    pending = Some(answers.len() - 1);
                    if last_banner {
                        cool = CoolDown::AwaitNovel;
                    }
                }
                last_banner = false;
            }
            _ => last_banner = false,
        }
        after_question = matches!(turn.body, TurnBody::Question(_)) && turn.by == By::Interviewer;
    }
    out
}

/// Gives the pending answer the labels of the interviewer turn that followed it.
fn label(
    answers: &mut [Option<bool>],
    pending: &mut Option<usize>,
    settled: &BTreeMap<Topic, Settled>,
    cool: &mut CoolDown,
) {
    let Some(k) = pending.take() else {
        return;
    };
    let novel = settled.values().any(|s| s.is_novel());
    if let Some(slot) = answers.get_mut(k) {
        *slot = Some(novel);
    }
    if novel && *cool == CoolDown::AwaitNovel {
        *cool = CoolDown::Since(k);
    }
}

/// The meter of one phase (FS-BRIEF-22): counts from its link, figures from the run log.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meter {
    /// Questions in the link.
    pub questions: usize,
    /// Answers in the link.
    pub answers: usize,
    /// Read-backs in the link.
    pub read_backs: usize,
    /// Turns in the link.
    pub turns: usize,
    /// Whole minutes from the link's first timed turn to its last, or to `now` while it is open.
    pub minutes: i64,
    /// Input tokens of the last call.
    pub input_tokens_last: u64,
    /// Input tokens of uncached calls.
    pub input_tokens: u64,
    /// Output tokens of uncached calls.
    pub output_tokens: u64,
    /// Cost of uncached calls, in US dollars.
    pub cost_usd: f64,
    /// Whether a summed cost is notional.
    pub notional: bool,
}

/// The meter of `link`. `calls` are the run log's figures for its phase (FS-MODEL-38); `now`,
/// when given, ends the minutes of a link still open. Only turns of a person carry a time.
#[must_use]
pub fn meter(link: &Link, calls: &PhaseMeter, now: Option<Timestamp>) -> Meter {
    let count = |kind: TurnKind| link.turns.iter().filter(|t| t.kind() == kind).count();
    let times: Vec<Timestamp> = link.turns.iter().filter_map(|t| t.body.at()).collect();
    let minutes = match (times.first(), now.or_else(|| times.last().copied())) {
        (Some(first), Some(last)) => (last.millis() - first.millis()).max(0) / 60_000,
        _ => 0,
    };
    Meter {
        questions: count(TurnKind::Question),
        answers: count(TurnKind::Answer),
        read_backs: count(TurnKind::Readback),
        turns: link.turns.len(),
        minutes,
        input_tokens_last: calls.last_input,
        input_tokens: calls.input,
        output_tokens: calls.output,
        cost_usd: calls.cost_usd,
        notional: calls.notional,
    }
}
