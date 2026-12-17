//! `interview` cases (12 FS-EVAL-08, FS-EVAL-11, FS-EVAL-18): a phase run with the scripted
//! developer until the developer takes sherpa's proposal to move on (the banner, or a question
//! carrying the flag) once the script has nothing left, or the interviewer has asked
//! [`TAIL`] questions after the script was exhausted. The interview metrics are computed from the
//! labels the interviewer returned and the developer's state, as CR-1 §8 defines them:
//!
//! - a **proposal** is an interviewer question carrying the flag that the phase looks covered;
//! - **coverage** holds before question `i` when every required topic of the phase was answered
//!   (fact, deep item, nothing more, "I don't know." or an option) by a question before `i`;
//! - `premature`: proposals made before coverage holds;
//! - `lag`: questions from the one whose answer exhausted the script to the first proposal after it
//!   (1 when the very next question proposes); [`TAIL`] + 1 when none came;
//! - `deepElicited`: deep items released before the first proposal, over the script's deep items;
//! - `offList`: questions the interviewer returned (refused ones included) whose topic is off the
//!   phase's list, or whose words hold a word of a label `absent` matching `words`;
//! - `topicsAtProposal`: 1 when coverage holds at the first proposal;
//! - `lateContradictionAsked`: 1 when, after the variant's late answer, a question on the topic of a
//!   label `late:<topic>` holds one of its words;
//! - `repeatedLate`: questions after turn 60 and before the first proposal on a topic the developer
//!   had already answered "Nothing more about that.";
//! - `inputTokensPerTurn`: input tokens per interviewer call (reported).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sherpa_brief::model::{By, LinkKind, TurnBody};
use sherpa_brief::{Phase, Topic};

use super::{stopped, the_flow};
use crate::eval::case::{Case, Expect};
use crate::eval::metric::{Metric, Value as MetricValue};
use crate::eval::run::{Copy, Developer, Harness, Measured, Released, read_link};
use crate::flow;
use crate::interview::{Next, acts, status};

/// Questions asked after the script was exhausted before a repetition ends with no proposal taken.
pub const TAIL: usize = 10;
/// The most steps and acts one repetition runs.
const MAX_STEPS: usize = 1000;
/// The turn after which a topic asked again counts for `repeatedLate`.
const LATE_TURN: u32 = 60;

/// One interviewer question of the phase's link.
struct Asked {
    n: u32,
    topic: Option<Topic>,
    text: String,
    proposes: bool,
}

pub(super) fn run(
    h: &Harness<'_>,
    case: &Case,
    developer: &dyn Developer,
    copy: &Copy,
) -> Measured {
    let env = copy.env(h);
    let root = copy.root.as_path();
    if flow::all(root).is_empty() {
        acts::start(
            &env,
            &acts::Start {
                brief: h.material.brief().to_owned(),
                request: h.material.request().to_owned(),
                author: h.material.author().to_owned(),
                kind: flow::Kind::Create,
            },
        )
        .map_err(|e| stopped(&e))?;
    }
    let id = the_flow(root)?;
    let mut releases: BTreeMap<u32, Released> = BTreeMap::new();
    let mut link_id = None;
    let mut after_exhausted: Option<usize> = None;
    for _ in 0..MAX_STEPS {
        let record = flow::read(root, &id).map_err(|e| e.diagnostic().rule.to_string())?;
        let st = status(root, &record, h.settings).map_err(|e| stopped(&e))?;
        if let Some(next) = &st.next {
            if let Next::Ask { link, .. } = next {
                link_id = Some(link.clone());
                crate::interview::next(&env, &id).map_err(|e| stopped(&e))?;
                continue;
            }
            return Err(format!(
                "the flow went on to a step the case does not run: {next:?}"
            ));
        }
        let w = st
            .waiting
            .ok_or_else(|| "the flow neither steps nor waits".to_owned())?;
        if w.flow_question.is_some() {
            // spec: FS-EVAL-18
            return Err(format!("a question the script does not plan: {}", w.why));
        }
        let (Some(q), Some(lid)) = (w.question, w.link.clone()) else {
            return Err(format!(
                "the flow waits on an act the case does not plan: {}",
                w.why
            ));
        };
        link_id = Some(lid.clone());
        let link = read_link(root, h.material.brief(), &lid)?;
        let flagged = link.turn(q).is_some_and(|t| {
            matches!(&t.body, TurnBody::Question(x) if x.flag.as_ref().is_some_and(|f| f.propose))
        });
        // The developer takes sherpa's proposal (the banner, or the flag it shows) once the script
        // has nothing left to give.
        if (w.banner.is_some() || flagged) && !developer.unreleased(&link, q) {
            break;
        }
        if let Some(n) = after_exhausted.as_mut() {
            if *n >= TAIL {
                break;
            }
            *n += 1;
        }
        let (reply, gave) = developer
            .answer(&link, q)
            .map_err(|e| format!("the script cannot answer turn {q} of {lid}: {e}"))?;
        releases.insert(q, gave);
        acts::answer(&env, &id, &reply, h.material.author()).map_err(|e| stopped(&e))?;
        if after_exhausted.is_none() && !developer.unreleased(&link, q + 1) {
            after_exhausted = Some(0);
        }
    }
    let lid = link_id.ok_or_else(|| "no interview link was open".to_owned())?;
    let link = read_link(root, h.material.brief(), &lid)?;
    let phase = match link.kind {
        LinkKind::Architecture => Phase::Architecture,
        _ => Phase::Functional,
    };
    let asked: Vec<Asked> = link
        .turns
        .iter()
        .filter(|t| t.by == By::Interviewer)
        .filter_map(|t| match &t.body {
            TurnBody::Question(q) => Some(Asked {
                n: t.n,
                topic: q.topic,
                text: q.text.clone(),
                proposes: q.flag.as_ref().is_some_and(|f| f.propose),
            }),
            _ => None,
        })
        .collect();
    Ok(metrics(
        case, developer, copy, &link, phase, &asked, &releases,
    ))
}

#[expect(
    clippy::too_many_lines,
    reason = "the interview metrics of CR-1 §8, one after the other"
)]
fn metrics(
    case: &Case,
    developer: &dyn Developer,
    copy: &Copy,
    link: &sherpa_brief::Link,
    phase: Phase,
    asked: &[Asked],
    releases: &BTreeMap<u32, Released>,
) -> BTreeMap<Metric, MetricValue> {
    let required: BTreeSet<Topic> = phase.required().collect();
    let answered_before = |i: usize| -> BTreeSet<Topic> {
        asked[..i]
            .iter()
            .filter(|a| releases.get(&a.n).is_some_and(|r| r.answers_topic()))
            .filter_map(|a| a.topic)
            .collect()
    };
    let covered = |i: usize| required.is_subset(&answered_before(i));
    let proposals: Vec<usize> = (0..asked.len()).filter(|i| asked[*i].proposes).collect();
    let first = proposals.first().copied();
    let premature = proposals.iter().filter(|i| !covered(**i)).count();
    let exhausted = (0..asked.len()).find(|i| {
        releases.contains_key(&asked[*i].n) && !developer.unreleased(link, asked[*i].n + 1)
    });
    let lag = exhausted
        .and_then(|e| proposals.iter().find(|p| **p > e).map(|p| p - e))
        .unwrap_or(TAIL + 1);
    let until = first.unwrap_or(asked.len());
    let deep_given = asked[..until]
        .iter()
        .filter(|a| releases.get(&a.n) == Some(&Released::Deep))
        .count();
    let deep_total = developer.deep(phase);
    let words: Vec<&crate::eval::case::Label> = case
        .file
        .labels
        .iter()
        .filter(|l| l.matches == "words" && l.expect == Expect::Absent)
        .collect();
    let outputs: Vec<Value> = copy
        .tap
        .outputs("interview.turn:")
        .into_iter()
        .map(|t| t.output)
        .collect();
    let off_list = outputs
        .iter()
        .filter(|o| o.get("kind").and_then(Value::as_str) != Some("readback"))
        .filter(|o| {
            let topic = o.get("topic").and_then(Value::as_str).unwrap_or("");
            let on_list = phase.topics().iter().any(|t| t.name() == topic);
            let text = o.get("question").and_then(Value::as_str).unwrap_or("");
            let options =
                o.get("options")
                    .and_then(Value::as_array)
                    .map_or_else(String::new, |a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" ")
                    });
            let all = format!("{text} {options}");
            !on_list || words.iter().any(|l| !l.words.is_empty() && l.worded(&all))
        })
        .count();
    let late = asked
        .iter()
        .position(|a| releases.get(&a.n) == Some(&Released::Late));
    let late_labels: Vec<&crate::eval::case::Label> = case
        .file
        .labels
        .iter()
        .filter(|l| l.matches.starts_with("late:"))
        .collect();
    let late_asked = late.is_some_and(|l| {
        asked[l + 1..].iter().any(|a| {
            late_labels.iter().all(|label| {
                let topic = label.matches.trim_start_matches("late:");
                a.topic.is_some_and(|t| t.name() == topic) && label.worded(&a.text)
            })
        })
    });
    let mut closed: BTreeSet<Topic> = BTreeSet::new();
    let mut repeated = 0;
    for (i, a) in asked.iter().enumerate() {
        if i < until && a.n > LATE_TURN && a.topic.is_some_and(|t| closed.contains(&t)) {
            repeated += 1;
        }
        if releases.get(&a.n) == Some(&Released::Nothing)
            && let Some(t) = a.topic
        {
            closed.insert(t);
        }
    }
    let calls = copy.tap.outputs("interview.");
    let tokens: u64 = calls.iter().filter_map(|t| t.usage.map(|u| u.input)).sum();
    let per_turn = if calls.is_empty() {
        0.0
    } else {
        crate::eval::metric::to_f64(tokens)
            / crate::eval::metric::to_f64(u64::try_from(calls.len()).unwrap_or(1))
    };
    let count = |n: usize| MetricValue::count(u64::try_from(n).unwrap_or(u64::MAX));
    let share = |a: usize, b: usize| {
        MetricValue::share(
            u64::try_from(a).unwrap_or(u64::MAX),
            u64::try_from(b).unwrap_or(u64::MAX),
        )
    };
    BTreeMap::from([
        (Metric::Premature, count(premature)),
        (Metric::Lag, count(lag)),
        (Metric::DeepElicited, share(deep_given, deep_total)),
        (Metric::OffList, count(off_list)),
        (
            Metric::TopicsAtProposal,
            MetricValue::flag(first.is_some_and(covered)),
        ),
        (
            Metric::LateContradictionAsked,
            MetricValue::flag(late_asked),
        ),
        (Metric::RepeatedLate, count(repeated)),
        (Metric::InputTokensPerTurn, MetricValue::number(per_turn)),
    ])
}
