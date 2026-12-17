//! The diff reader (FS-FLOW-42): one call of the `diffReader` role in isolated context on the
//! person's diff and the feature's vocabulary, labelled `flow.read:<flow>:<n>`. It returns at most
//! five questions in behaviour words, each with two to four options and a proposed answer; a
//! program keeps the first five that pass and refuses the rest, saying why. The person answers
//! them, then gives their intent in their own words (`flow.intent`), refused when it copies eight
//! consecutive words of the reader's texts outside a quoted question. The reads are bounded
//! (`limits.readerReads`); the bound ends in the exception packet, never in a stop.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Diagnostic, RecordId, RecordKind};
use sherpa_model::{Block, Message, Role, Speaker};

use super::{COPIED, files_hash};
use crate::flow::{Choice, FlowRecord, Question, Source, Subject};
use crate::gate::language::LanguageRule;
use crate::interview::{Env, InterviewError};

/// The most questions the reader may ask in one read.
pub const MOST: usize = 5;
/// How many consecutive words of the reader's texts make an intent a copy.
pub const COPY_WORDS: usize = 8;

/// A question of the reader a program refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefusedQuestion {
    /// The question's words.
    pub question: String,
    /// Why it was refused.
    pub reason: String,
}

fn schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["questions"],
        "properties": {"questions": {"type": "array", "items": {
            "type": "object",
            "required": ["question", "options", "proposed"],
            "properties": {
                "question": {"type": "string"},
                "options": {"type": "array", "items": {"type": "string"}},
                "proposed": {"type": "string"}
            }
        }}}
    })
}

static DATA: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\d").ok());
static WHEN: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)\bwhen\b").ok());
static THEN: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)\bthen\b").ok());

/// Why a question of the reader is refused, if it is: its options are not two to four, its
/// proposed answer is not one of them, it gives data (a number, a date), it is a scenario (a
/// `when` with a `then`), or its words are not in the packet language or name a platform.
#[must_use]
pub fn vet(
    question: &str,
    options: &[String],
    proposed: &str,
    platform: &sherpa_brief::question::PlatformWords,
) -> Option<String> {
    if !(2..=4).contains(&options.len()) {
        return Some(format!("it has {} options, not two to four", options.len()));
    }
    if !options.iter().any(|o| o == proposed) {
        return Some("its proposed answer is not one of its options".to_owned());
    }
    let rule = LanguageRule::new();
    for text in std::iter::once(question).chain(options.iter().map(String::as_str)) {
        if DATA.as_ref().is_some_and(|r| r.is_match(text)) {
            return Some("it gives data: a number or a date".to_owned());
        }
        if WHEN.as_ref().is_some_and(|r| r.is_match(text))
            && THEN.as_ref().is_some_and(|r| r.is_match(text))
        {
            return Some("it is a scenario, with a when and a then".to_owned());
        }
        if let Some(d) = rule.check_text(text).first() {
            return Some(format!("it is not in words ({})", d.rule));
        }
        if let Some(w) = platform.find(text) {
            return Some(format!("it names a platform word ({w})"));
        }
    }
    None
}

/// The vocabulary of the IR files `irs` as a model reads it: their working data.
pub(crate) fn vocabulary(env: &Env<'_>, irs: &[String]) -> Vec<Block> {
    let mut out = Vec::new();
    for ir in irs {
        if let Some(d) = crate::write::record::working_data(env.root, ir) {
            out.push(Block::data(
                format!("vocabulary:{ir}"),
                sherpa_text::to_yaml(&d).unwrap_or_default(),
            ));
        }
    }
    out
}

/// The step `read`: one read of the diff, or, past the bound, the exception packet.
///
/// # Errors
///
/// [`InterviewError`] from the call or the record.
#[expect(
    clippy::too_many_lines,
    reason = "the bound, the call, and each question kept or refused"
)]
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(c) = record.code.clone() else {
        return Ok(());
    };
    let bound = env.settings.reader_reads;
    if c.reads >= bound {
        return super::exception::raise(
            env,
            id,
            format!(
                "The reader read your change {} times, the most limits.readerReads allows, without settling what it means.",
                c.reads
            ),
        );
    }
    let n = c.reads + 1;
    let mut blocks = vec![
        Block::Text {
            text: "The person's change, as a unified diff of the generated files:".into(),
        },
        Block::data("diff", super::diff_text(env.root, &record)),
    ];
    blocks.extend(vocabulary(env, &c.irs));
    let call = sherpa_model::Ask {
        label: crate::interview::prompt::label(&format!("flow.read:{id}:{n}"))?,
        role: Role::DiffReader,
        system: crate::interview::prompt::system("diff-reader.md"),
        messages: vec![Message {
            speaker: Speaker::User,
            blocks,
        }],
        tools: Vec::new(),
        schema: Some(schema()),
    };
    let output = match env.runner.call(&call, &crate::write::clarify::ir_context()) {
        Ok(a) => a.answer.output.unwrap_or(Value::Null),
        Err(stopped) if stopped.kind.is_attempt_failure() => Value::Null,
        Err(stopped) => return Err(stopped.into()),
    };
    env.fail("read.call")?;
    let mut record = env.record(id)?;
    let subject = super::feature(&record).unwrap_or_else(|| record.id.to_string());
    let mut kept = 0;
    let mut asked = Vec::new();
    let mut refused = Vec::new();
    for q in output
        .get("questions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let text = q
            .get("question")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned();
        let options: Vec<String> = q
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let proposed = q
            .get("proposed")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let reason = if kept >= MOST {
            Some(format!("the reader may ask at most {MOST} questions"))
        } else {
            vet(&text, &options, &proposed, env.platform)
        };
        if let Some(reason) = reason {
            refused.push(RefusedQuestion {
                question: text,
                reason,
            });
            continue;
        }
        kept += 1;
        asked.push(Question {
            id: RecordId::draw(RecordKind::Question, env.ids),
            by: Source::Reader,
            subject: Subject::Ir(subject.clone()),
            step: format!("read:{n}"),
            limit: String::new(),
            bound: 0,
            question: text,
            options: options
                .into_iter()
                .map(|o| Choice {
                    text: o,
                    consequence: None,
                })
                .collect(),
            proposed: Some(proposed),
            about: vec![subject.clone()],
            attempt: None,
            answer: None,
            asked: Some(env.clock.now()),
        });
    }
    if let Some(c) = record.code.as_mut() {
        c.reads = n;
        c.read = Some(files_hash(c)?);
        c.refused.extend(refused);
    }
    record.questions.extend(asked);
    crate::flow::write(env.root, &record)?;
    Ok(())
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The parts of `text` outside double quotes.
fn unquoted(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for ch in text.chars() {
        if matches!(ch, '"' | '“' | '”') {
            inside = !inside;
            out.push(' ');
        } else if !inside {
            out.push(ch);
        }
    }
    out
}

/// Refuses an intent of a code flow that repeats [`COPY_WORDS`] consecutive words of the reader's
/// texts outside a quoted question (FS-FLOW-42, `intent/copied`, exit 5).
///
/// # Errors
///
/// `intent/copied`.
pub fn not_copied(record: &FlowRecord, intent: &str) -> Result<(), InterviewError> {
    let mut windows: BTreeSet<Vec<String>> = BTreeSet::new();
    for q in record.questions.iter().filter(|q| q.by == Source::Reader) {
        for text in std::iter::once(&q.question).chain(q.options.iter().map(|o| &o.text)) {
            let w = words(text);
            for win in w.windows(COPY_WORDS) {
                windows.insert(win.to_vec());
            }
        }
    }
    let mine = words(&unquoted(intent));
    if mine.windows(COPY_WORDS).any(|w| windows.contains(w)) {
        return Err(InterviewError::refused(Diagnostic::error(COPIED)));
    }
    Ok(())
}
