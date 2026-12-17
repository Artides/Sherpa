//! Questions and answers as text: the interviewer's structured answer made into a turn
//! (FS-BRIEF-12), the program that refuses an off-list or platform question (FS-BRIEF-13), and a
//! person's answer made into a turn, with the option it picked (FS-BRIEF-14).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use regex::Regex;
use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, RuleId, Timestamp};

use crate::model::{Answer, By, Flag, Link, Point, Question, Readback, Turn, TurnBody};
use crate::topic::{Phase, Settled, Topic};

/// A question whose topic is not of the open phase.
pub const OFF_TOPIC: RuleId = RuleId::new("interview/off-topic");
/// A question or option holding a platform word or name of a pack.
pub const PLATFORM_WORD: RuleId = RuleId::new("interview/platform-word");

/// The word a person gives to take the proposed option.
pub const PROPOSED_WORD: &str = "proposed";

/// What the interviewer asks for next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AskKind {
    /// A question.
    Question,
    /// A read-back.
    Readback,
}

/// The interviewer's structured answer (FS-BRIEF-12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterviewerAnswer {
    /// A question or a read-back.
    pub kind: AskKind,
    /// The question's words.
    pub question: String,
    /// Zero to four options.
    #[serde(default)]
    pub options: Vec<String>,
    /// Empty, or one of the options word for word.
    #[serde(default)]
    pub proposed: String,
    /// The topic of the open phase.
    pub topic: Topic,
    /// What the person's last answer added, per topic.
    #[serde(default)]
    pub settled: BTreeMap<Topic, Settled>,
    /// The flag that the phase looks covered.
    #[serde(default)]
    pub flag: Option<Flag>,
    /// A read-back's points.
    #[serde(default)]
    pub points: Vec<Point>,
}

impl InterviewerAnswer {
    /// The turn `n` the engine writes for it: the question's text with its options numbered, the
    /// proposed one marked and the line saying how to answer; a `proposed` that is not one of the
    /// options word for word is dropped.
    #[must_use]
    pub fn to_turn(&self, n: u32) -> Turn {
        let body = match self.kind {
            AskKind::Question => {
                let proposed = Some(self.proposed.clone()).filter(|p| self.options.contains(p));
                TurnBody::Question(Question {
                    text: render(&self.question, &self.options, proposed.as_deref()),
                    topic: Some(self.topic),
                    about: Vec::new(),
                    affects: Vec::new(),
                    options: self.options.clone(),
                    proposed,
                    settled: self.settled.clone(),
                    flag: self.flag.clone(),
                })
            }
            AskKind::Readback => TurnBody::Readback(Readback {
                text: self.question.clone(),
                points: self.points.clone(),
                settled: self.settled.clone(),
            }),
        };
        Turn {
            n,
            by: By::Interviewer,
            body,
        }
    }
}

/// The text of a question for a person (FS-BRIEF-12): the question, its options numbered from 1
/// with the proposed one marked, and a line saying how to answer.
#[must_use]
pub fn render(question: &str, options: &[String], proposed: Option<&str>) -> String {
    let mut out = question.trim_end().to_owned();
    if options.is_empty() {
        return out;
    }
    out.push_str("\n\n");
    for (i, option) in options.iter().enumerate() {
        let mark = if Some(option.as_str()) == proposed {
            " (proposed)"
        } else {
            ""
        };
        let _ = writeln!(out, "{}. {option}{mark}", i + 1);
    }
    out.push('\n');
    if proposed.is_some() {
        out.push_str(
            "Answer in your own words, by an option's number, or with \"proposed\" to take the proposed option.",
        );
    } else {
        out.push_str("Answer in your own words or by an option's number.");
    }
    out
}

/// The platform words and names of the installed packs ([10-packs.md] FS-PACK-05).
#[derive(Debug, Clone, Default)]
pub struct PlatformWords {
    /// Words, matched whole and ignoring case.
    pub words: Vec<String>,
    /// Name patterns.
    pub names: Vec<Regex>,
}

impl PlatformWords {
    /// The first word or name of the packs that `text` holds.
    #[must_use]
    pub fn find(&self, text: &str) -> Option<String> {
        let lower = text.to_lowercase();
        let tokens: Vec<&str> = lower
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
            .filter(|t| !t.is_empty())
            .collect();
        self.words
            .iter()
            .find(|w| {
                let w = w.to_lowercase();
                if w.contains(char::is_whitespace) {
                    lower.contains(&w)
                } else {
                    tokens.contains(&w.as_str())
                }
            })
            .cloned()
            .or_else(|| {
                self.names
                    .iter()
                    .find_map(|r| r.find(text).map(|m| m.as_str().to_owned()))
            })
    }
}

/// The checks before a question is written (FS-BRIEF-13): its topic is of the open `phase`
/// (`interview/off-topic`), and neither its words nor an option hold a platform word or name
/// (`interview/platform-word`). A refused question is not written.
#[must_use]
pub fn vet(answer: &InterviewerAnswer, phase: Phase, platform: &PlatformWords) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if answer.topic.phase() != phase {
        out.push(
            Diagnostic::error(OFF_TOPIC)
                .pointer("/topic")
                .with("topic", answer.topic.name()),
        );
    }
    let texts = std::iter::once(("/question".to_owned(), &answer.question)).chain(
        answer
            .options
            .iter()
            .enumerate()
            .map(|(i, o)| (format!("/options/{i}"), o)),
    );
    for (pointer, text) in texts {
        if let Some(word) = platform.find(text) {
            out.push(
                Diagnostic::error(PLATFORM_WORD)
                    .pointer(pointer)
                    .with("word", word),
            );
        }
    }
    out
}

/// Why an answer is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AnswerError {
    /// The answer is empty (exit 2).
    #[error("the answer is empty")]
    Empty,
    /// The link's last turn is not a question or a read-back (exit 5).
    #[error("no question is waiting for an answer")]
    NoQuestion,
}

impl AnswerError {
    /// The exit code of the act refused.
    #[must_use]
    pub const fn exit(self) -> u8 {
        match self {
            Self::Empty => 2,
            Self::NoQuestion => 5,
        }
    }
}

/// The option an answer picks (FS-BRIEF-14): when the text is exactly an option's number, that
/// option; when it names the proposed option (`proposed`), that one; otherwise none.
#[must_use]
pub fn chose(text: &str, question: &Question) -> Option<String> {
    let text = text.trim();
    if text.eq_ignore_ascii_case(PROPOSED_WORD) {
        return question.proposed.clone();
    }
    if text.is_empty() || text.starts_with('0') || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let index = text.parse::<usize>().ok()?.checked_sub(1)?;
    question.options.get(index).cloned()
}

/// The turn a person's answer `text` becomes in `link` (FS-BRIEF-14): the next number, the text as
/// given, and `chose` when it picked an option.
///
/// # Errors
///
/// [`AnswerError::Empty`] for an empty text; [`AnswerError::NoQuestion`] when the link's last turn
/// is not a question or a read-back.
pub fn answer_turn(
    link: &Link,
    text: &str,
    author: &str,
    at: Timestamp,
) -> Result<Turn, AnswerError> {
    if text.trim().is_empty() {
        return Err(AnswerError::Empty);
    }
    let last = link.turns.last().ok_or(AnswerError::NoQuestion)?;
    let chosen = match &last.body {
        TurnBody::Question(q) => chose(text, q),
        TurnBody::Readback(_) => None,
        _ => return Err(AnswerError::NoQuestion),
    };
    Ok(Turn {
        n: link.last() + 1,
        by: By::Developer,
        body: TurnBody::Answer(Answer {
            text: text.to_owned(),
            chose: chosen,
            author: author.to_owned(),
            at,
        }),
    })
}
