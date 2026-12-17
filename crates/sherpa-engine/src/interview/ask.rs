//! The interviewer's step (FS-BRIEF-11…18): one call, then the question or read-back is written
//! as the next turn of the open link and the flow waits for the person. A question whose topic is
//! off the phase's list or whose words hold a platform word is not written: the call is made again
//! with the reasons, bounded by `limits.questionRetries`, and past the bound a person is asked
//! (FS-BRIEF-13, 11 FS-MODEL-32). A read-back whose points cite no turn of the person is asked again
//! once (`limits.readBackRetries`), then written with the points that cite one (FS-BRIEF-16).

use std::collections::BTreeSet;

use serde_json::Value;
use sherpa_base::{Diagnostic, RecordId, RuleId};
use sherpa_brief::model::{By, Link, LinkKind, Point, TurnBody};
use sherpa_brief::question::{AskKind, InterviewerAnswer, OFF_TOPIC, vet};
use sherpa_brief::{Phase, load};
use sherpa_model::{Ask, Block, Context, Message, Role, Speaker};

use super::status::phase_of;
use super::view::{self, View};
use super::{Env, InterviewError, prompt};

/// The interviewer returned a read-back when a question was asked, or the reverse.
pub const WRONG_KIND: RuleId = RuleId::new("interview/kind");
/// A read-back point cites no turn of the person (FS-BRIEF-16).
pub const UNCITED: RuleId = RuleId::new("interview/readback-uncited");

/// The answers to interviewer questions since the last read-back of `link` (FS-BRIEF-16).
#[must_use]
pub fn answers_since_read_back(link: &Link) -> u32 {
    let start = link
        .turns
        .iter()
        .rposition(|t| matches!(t.body, TurnBody::Readback(_)))
        .map_or(0, |i| i + 1);
    let turns = link.turns.get(start..).unwrap_or_default();
    let mut count = 0;
    for pair in turns.windows(2) {
        if let [q, a] = pair
            && q.by == By::Interviewer
            && matches!(q.body, TurnBody::Question(_))
            && matches!(a.body, TurnBody::Answer(_))
        {
            count += 1;
        }
    }
    count
}

/// Runs the interviewer's step on the open link of flow `id`.
///
/// # Errors
///
/// [`InterviewError`] when a record does not read, a call stops, or a write fails. Reaching the
/// bound is not an error: the flow then waits on a question to a person.
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let view = view::settle(env, &record)?;
    let Some(link) = view.open().cloned() else {
        return Ok(());
    };
    let phase = phase_of(&link);
    let n = link.last() + 1;
    let read_back = env
        .settings
        .read_back
        .is_some_and(|every| answers_since_read_back(&link) >= every);
    let kind = if read_back {
        AskKind::Readback
    } else {
        AskKind::Question
    };
    let base = if read_back {
        format!("interview.readback:{}:{n}", link.id)
    } else {
        format!("interview.turn:{}:{n}", link.id)
    };
    let blocks = inputs(env, &view, &link, phase)?;
    let bound = 1 + if read_back {
        env.settings.read_back_retries
    } else {
        env.settings.question_retries
    };
    let first = super::rounds_answered(&view.record, &base) * bound + 1;
    let mut reasons: Vec<String> = Vec::new();
    let mut last_answer: Option<InterviewerAnswer> = None;
    for k in first..first + bound {
        let label = if read_back || k > 1 {
            format!("{base}:{k}")
        } else {
            base.clone()
        };
        let mut message = blocks.clone();
        message.push(Block::Text {
            text: instruction(kind, phase, n),
        });
        if !reasons.is_empty() {
            message.push(Block::Text {
                text: prompt::reasons_text(&reasons),
            });
        }
        let file = if read_back {
            "read-back.md"
        } else if phase == Phase::Functional {
            "interviewer-functional.md"
        } else {
            "interviewer-architecture.md"
        };
        let ask = Ask {
            label: prompt::label(&label)?,
            role: Role::Interviewer,
            system: prompt::system(file),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks: message,
            }],
            tools: Vec::new(),
            schema: Some(prompt::interviewer_schema()),
        };
        let ctx = Context {
            gate: None,
            phase: Some(phase_name(phase)),
            cold: false,
        };
        let answered = match env.runner.call(&ask, &ctx) {
            Ok(a) => a,
            Err(stop) if stop.kind.is_attempt_failure() => {
                reasons = vec![stop.diagnostic.rule.to_string()];
                continue;
            }
            Err(stop) => return Err(stop.into()),
        };
        let output = answered.answer.output.unwrap_or(Value::Null);
        match vetted(&output, kind, phase, env, &link) {
            Ok(answer) => return write(env, &link, &answer, n),
            Err(refused) => {
                let (found, partial) = *refused;
                reasons = found.iter().map(prompt::reason).collect();
                if partial.is_some() {
                    last_answer = partial;
                }
            }
        }
    }
    if read_back && let Some(mut answer) = last_answer {
        // After the last retry, the points that still cite no turn of the person are left out.
        answer.points.retain(|p| cites_person(p, &link));
        return write(env, &link, &answer, n);
    }
    let limit = if read_back {
        "readBackRetries"
    } else {
        "questionRetries"
    };
    super::ask_person(env, &view.record, &link, &base, limit, bound, &reasons)
}

fn phase_name(phase: Phase) -> String {
    match phase {
        Phase::Functional => "functional".into(),
        Phase::Architecture => "architecture".into(),
    }
}

fn instruction(kind: AskKind, phase: Phase, n: u32) -> String {
    match kind {
        AskKind::Question => format!(
            "Ask the next question of the {} phase; it will be turn {n}. Its topic is one of: {}.",
            phase_name(phase),
            prompt::topic_names(phase)
        ),
        AskKind::Readback => format!(
            "Give a read-back of the answers since the last one; it will be turn {n}. Label it with the topic it is mostly about, one of: {}.",
            prompt::topic_names(phase)
        ),
    }
}

/// What the interviewer reads (FS-BRIEF-17): the functional interviewer its whole open link and
/// the team rules, and in a new-feature flow the brief; the architecture interviewer the brief,
/// its open link, the team rules and the vocabulary. Never an earlier link.
fn inputs(
    env: &Env<'_>,
    view: &View,
    link: &Link,
    phase: Phase,
) -> Result<Vec<Block>, InterviewError> {
    let mut blocks = Vec::new();
    let reads_brief = phase == Phase::Architecture
        || link.kind == LinkKind::Amendment
        || view.record.entry == crate::flow::Entry::Feature;
    if reads_brief {
        let loaded = load::load(env.root, &view.record.brief, env.context);
        if let Some(d) = loaded.diagnostics.first() {
            return Err(InterviewError::Record(Box::new(d.clone())));
        }
        if let Some(brief) = &loaded.brief {
            blocks.push(Block::Text {
                text: "The brief:".into(),
            });
            blocks.push(prompt::brief_block(brief)?);
        }
    }
    blocks.push(Block::Text {
        text: "The conversation of this phase:".into(),
    });
    blocks.push(prompt::link_block(link));
    let rules = prompt::rule_blocks(env.root);
    if !rules.is_empty() {
        blocks.push(Block::Text {
            text: "The team's rules:".into(),
        });
        blocks.extend(rules);
    }
    if phase == Phase::Architecture {
        blocks.push(Block::Text {
            text: "The option kinds the installed packs offer, per topic, in order:".into(),
        });
        blocks.push(prompt::vocabulary_block(env.vocabulary));
    }
    Ok(blocks)
}

/// Why an answer was refused, with the answer as far as it held.
type Refusal = (Vec<Diagnostic>, Option<InterviewerAnswer>);

/// The answer, when it passes the program checks; otherwise the diagnostics, and the answer when
/// it parsed (a read-back's last answer is written with its good points).
fn vetted(
    output: &Value,
    kind: AskKind,
    phase: Phase,
    env: &Env<'_>,
    link: &Link,
) -> Result<InterviewerAnswer, Box<Refusal>> {
    let topic = output.get("topic").and_then(Value::as_str).unwrap_or("");
    if prompt::topic_of(topic).is_none() {
        // A topic of neither list (FS-BRIEF-13).
        return Err(Box::new((
            vec![
                Diagnostic::error(OFF_TOPIC)
                    .pointer("/topic")
                    .with("topic", topic),
            ],
            None,
        )));
    }
    let answer: InterviewerAnswer = serde_json::from_value(output.clone()).map_err(|e| {
        (
            vec![
                Diagnostic::error(RuleId::new("model/output-invalid"))
                    .with("reason", e.to_string()),
            ],
            None,
        )
    })?;
    if answer.kind != kind {
        return Err(Box::new((vec![Diagnostic::error(WRONG_KIND)], None)));
    }
    let mut found = Vec::new();
    if kind == AskKind::Question {
        found = vet(&answer, phase, env.platform);
    } else {
        if answer.topic.phase() != phase {
            found.push(
                Diagnostic::error(OFF_TOPIC)
                    .pointer("/topic")
                    .with("topic", answer.topic.name()),
            );
        }
        for (i, p) in answer.points.iter().enumerate() {
            if !cites_person(p, link) {
                found.push(Diagnostic::error(UNCITED).pointer(format!("/points/{i}")));
            }
        }
        if let Some(word) = env.platform.find(&answer.question) {
            found.push(
                Diagnostic::error(sherpa_brief::question::PLATFORM_WORD)
                    .pointer("/question")
                    .with("word", word),
            );
        }
    }
    if found.is_empty() {
        Ok(answer)
    } else {
        let keep = (kind == AskKind::Readback && found.iter().all(|d| d.rule == UNCITED))
            .then_some(answer);
        Err(Box::new((found, keep)))
    }
}

/// Whether a read-back point cites turns, each a turn of the person in `link`.
fn cites_person(point: &Point, link: &Link) -> bool {
    let persons: BTreeSet<u32> = link
        .turns
        .iter()
        .filter(|t| t.is_citable_person_turn())
        .map(|t| t.n)
        .collect();
    !point.turns.is_empty() && point.turns.iter().all(|n| persons.contains(n))
}

fn write(
    env: &Env<'_>,
    link: &Link,
    answer: &InterviewerAnswer,
    n: u32,
) -> Result<(), InterviewError> {
    env.fail("ask.answered")?;
    let mut link = link.clone();
    sherpa_brief::write::append_turn(env.root, &mut link, answer.to_turn(n))?;
    env.fail("ask.turn")?;
    Ok(())
}
