//! What the interview's calls read, as data elements (FS-BRIEF-17, 11 FS-MODEL-18), and the
//! schemas of their structured answers (FS-BRIEF-12, FS-BRIEF-28, FS-BRIEF-32).
//!
//! A link is quoted as its turns' words: who spoke, the kind of turn and its text, a read-back's
//! points and an answer's chosen option. The interviewer's labels (`topic`, `settled`, `flag`) are
//! never quoted (FS-BRIEF-12), nor the author or the time of a turn: they are not the person's
//! words, and an author's address is not the model's business (11 FS-MODEL-17).

use std::fmt::Write as _;
use std::path::Path;

use serde_json::{Value, json};
use sherpa_brief::model::{By, Link, TurnBody};
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::write::{BRIEFS_DIR, brief_path};
use sherpa_brief::{Brief, Phase, Topic};
use sherpa_model::prompts::ENGINE;
use sherpa_model::{Block, DATA_RULE, Label, SystemPart};

use super::InterviewError;

/// The folder of the team's rules, relative to the project.
pub const RULES_DIR: &str = ".sherpa/rules";

/// The system parts of a call: the prompt file `name` and the data rule.
#[must_use]
pub fn system(name: &str) -> Vec<SystemPart> {
    let text = ENGINE.file(name).map_or("", |(f, _)| f.text);
    vec![SystemPart::new(text), SystemPart::new(DATA_RULE)]
}

/// The label `text`, or a record error when the engine built an invalid one.
pub(crate) fn label(text: &str) -> Result<Label, InterviewError> {
    Label::parse(text).map_err(|e| {
        InterviewError::Record(Box::new(
            sherpa_base::Diagnostic::error(sherpa_base::RuleId::new("model/label"))
                .with("label", e.0),
        ))
    })
}

fn who(by: By) -> &'static str {
    match by {
        By::Developer => "the person",
        By::Interviewer => "the interviewer",
        By::IrWriter => "the IR writer",
        By::G1 | By::Harmonise | By::Reviser | By::Judge => "sherpa's review",
        By::Engine => "sherpa",
    }
}

/// The words of `link`'s turns, one paragraph each.
#[must_use]
pub fn link_text(link: &Link) -> String {
    let mut out = String::new();
    for turn in &link.turns {
        let kind = serde_json::to_value(turn.kind())
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let _ = writeln!(out, "turn {} ({}, {kind}):", turn.n, who(turn.by));
        out.push_str(turn.text().trim_end());
        out.push('\n');
        match &turn.body {
            TurnBody::Readback(r) => {
                for p in &r.points {
                    let cites: Vec<String> = p.turns.iter().map(u32::to_string).collect();
                    let _ = writeln!(out, "- {} (turns {})", p.text, cites.join(", "));
                }
            }
            TurnBody::Answer(a) => {
                if let Some(chose) = &a.chose {
                    let _ = writeln!(out, "chose: {chose}");
                }
            }
            TurnBody::Amendment(a) if !a.about.is_empty() => {
                let about: Vec<String> = a.about.iter().map(ToString::to_string).collect();
                let _ = writeln!(out, "about: {}", about.join(", "));
            }
            TurnBody::Question(q) if !q.about.is_empty() => {
                let _ = writeln!(out, "about: {}", q.about.join(", "));
            }
            _ => {}
        }
        out.push('\n');
    }
    out
}

/// `link` as one data element, its source the link file.
#[must_use]
pub fn link_block(link: &Link) -> Block {
    Block::data(
        format!("{BRIEFS_DIR}/{}#turns", link.file_name()),
        link_text(link),
    )
}

/// The brief as one data element, its source the brief file.
///
/// # Errors
///
/// [`InterviewError::Write`] when the brief has no canonical text.
pub fn brief_block(brief: &Brief) -> Result<Block, InterviewError> {
    Ok(Block::data(
        brief_path(&brief.id),
        sherpa_brief::write::to_text(brief)?,
    ))
}

/// The team's rules: each file of `.sherpa/rules/` as a data element, by name.
#[must_use]
pub fn rule_blocks(root: &Path) -> Vec<Block> {
    let Ok(entries) = std::fs::read_dir(root.join(RULES_DIR)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|n| {
            std::fs::read_to_string(root.join(RULES_DIR).join(&n))
                .ok()
                .map(|t| Block::data(format!("{RULES_DIR}/{n}"), t))
        })
        .collect()
}

/// The vocabulary (FS-BRIEF-33) as one data element: per topic, the kinds offered, in order.
#[must_use]
pub fn vocabulary_block(vocabulary: &Vocabulary) -> Block {
    let mut text = String::new();
    for (topic, kinds) in &vocabulary.offered {
        let names: Vec<String> = kinds.iter().map(|k| k.name()).collect();
        let _ = writeln!(text, "{}: {}", topic.name(), names.join(", "));
    }
    Block::data("vocabulary", text)
}

/// The topic names of `phase`, comma-separated.
#[must_use]
pub fn topic_names(phase: Phase) -> String {
    phase
        .topics()
        .iter()
        .map(|t| t.name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The schema of the interviewer's answer (FS-BRIEF-12). The topic is any topic of either phase,
/// so that an off-list topic reaches the program check and is sent back with its reason
/// (FS-BRIEF-13).
#[must_use]
pub fn interviewer_schema() -> Value {
    let settled = json!({"enum": ["new", "refined", "restated", "none", "empty", "unknown"]});
    json!({
        "type": "object",
        "required": ["kind", "question", "topic"],
        "properties": {
            "kind": {"enum": ["question", "readback"]},
            "question": {"type": "string", "minLength": 1},
            "options": {"type": "array", "maxItems": 4, "items": {"type": "string"}},
            "proposed": {"type": "string"},
            "topic": {"type": "string"},
            "settled": {"type": "object", "additionalProperties": settled},
            "flag": {
                "type": "object",
                "required": ["propose", "why"],
                "properties": {"propose": {"type": "boolean"}, "why": {"type": "string"}}
            },
            "points": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["text", "turns"],
                    "properties": {
                        "text": {"type": "string"},
                        "turns": {"type": "array", "items": {"type": "integer", "minimum": 1}}
                    }
                }
            }
        }
    })
}

fn entry_schema(required: &[&str]) -> Value {
    let mut req: Vec<&str> = vec!["id", "turns"];
    req.extend_from_slice(required);
    json!({
        "type": "object",
        "required": req,
        "properties": {
            "id": {"type": "string"},
            "turns": {"type": "array", "items": {"type": "integer", "minimum": 1}}
        }
    })
}

/// The schema of a brief writer's or delta writer's answer (FS-BRIEF-28): per section, the
/// entries returned (`id` "new" for a new one), the terms, the withdrawals; the brief writer
/// also gives the title and the summary.
#[must_use]
pub fn writer_schema(first: bool) -> Value {
    let statement = entry_schema(&["statement"]);
    let measured = entry_schema(&["statement", "criterion"]);
    let architecture = entry_schema(&["topic", "statement", "consequence"]);
    let question = entry_schema(&["question", "owner", "closesAt", "highRisk"]);
    let mut required = vec![];
    if first {
        required.extend(["title", "summary"]);
    }
    json!({
        "type": "object",
        "required": required,
        "properties": {
            "title": {"type": "string", "minLength": 1},
            "summary": {"type": "string", "minLength": 1},
            "terms": {"type": "array", "items": {
                "type": "object",
                "required": ["term", "definition", "turns"],
                "properties": {
                    "term": {"type": "string"},
                    "definition": {"type": "string"},
                    "turns": {"type": "array", "items": {"type": "integer", "minimum": 1}}
                }
            }},
            "results": {"type": "array", "items": statement},
            "guardrails": {"type": "array", "items": measured},
            "outOfScope": {"type": "array", "items": statement},
            "nonFunctional": {"type": "array", "items": measured},
            "architecture": {"type": "array", "items": architecture},
            "openQuestions": {"type": "array", "items": question},
            "withdraw": {"type": "array", "items": {
                "type": "object",
                "required": ["id", "turns"],
                "properties": {
                    "id": {"type": "string"},
                    "turns": {"type": "array", "items": {"type": "integer", "minimum": 1}}
                }
            }}
        }
    })
}

/// The schema of the architect's answer (FS-BRIEF-32).
#[must_use]
pub fn architect_schema() -> Value {
    json!({
        "type": "object",
        "required": ["proposals"],
        "properties": {
            "proposals": {"type": "array", "items": {
                "type": "object",
                "required": ["id", "topic", "options", "proposed", "why"],
                "properties": {
                    "id": {"type": "string"},
                    "topic": {"type": "string"},
                    "drivenBy": {"type": "array", "items": {"type": "string"}},
                    "options": {"type": "array", "items": {
                        "type": "object",
                        "required": ["kind", "text", "consequence", "downside"],
                        "properties": {
                            "kind": {"type": "string"},
                            "text": {"type": "string"},
                            "consequence": {"type": "string"},
                            "downside": {"type": "string"},
                            "excludedBy": {"type": "array", "items": {"type": "string"}}
                        }
                    }},
                    "proposed": {"type": "string"},
                    "why": {"type": "string"}
                }
            }}
        }
    })
}

/// The reasons of a refused answer, for the next attempt's message.
#[must_use]
pub fn reasons_text(reasons: &[String]) -> String {
    let mut out = String::from(
        "Your last answer was refused by sherpa's checks, for these reasons; answer again without them:\n",
    );
    for r in reasons {
        let _ = writeln!(out, "- {r}");
    }
    out
}

/// One diagnostic as a reason: its rule and parameters.
#[must_use]
pub fn reason(d: &sherpa_base::Diagnostic) -> String {
    let mut out = d.rule.to_string();
    if let Some(p) = &d.pointer {
        let _ = write!(out, " at {p}");
    }
    for (k, v) in &d.params {
        let _ = write!(out, " {k}={v}");
    }
    out
}

/// The topic `name` of `phase`, if it is one.
#[must_use]
pub fn topic_of(name: &str) -> Option<Topic> {
    serde_json::from_value(Value::String(name.to_owned())).ok()
}
