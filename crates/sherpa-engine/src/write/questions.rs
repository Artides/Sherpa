//! The reviser's questions on an IR file (FS-WRITE-26): `.sherpa/questions/<ir>.yaml`, answered
//! by a person's act into the decision log, never by time or by default.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, RecordId, RecordKind, RuleId, Timestamp};
use sherpa_brief::model::{Decision, DecisionLog, DecisionSource, Side};
use sherpa_brief::write::decisions_path;

use crate::flow::FlowRecord;
use crate::interview::{Env, InterviewError};

/// The folder of the reviser's questions.
pub const QUESTIONS_DIR: &str = ".sherpa/questions";

/// An answer to a question that is not open (exit 5).
pub const NOT_OPEN: RuleId = RuleId::new("question/not-open");

/// The path of the questions of IR file `ir`.
#[must_use]
pub fn path(ir: &str) -> String {
    format!("{QUESTIONS_DIR}/{ir}.yaml")
}

/// The record kind of a questions file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuestionsRecord {
    /// `questions`.
    #[serde(rename = "questions")]
    Marker,
}

/// The questions of one IR file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuestionsFile {
    /// The format version.
    pub sherpa: sherpa_brief::model::Format,
    /// `questions`.
    pub record: QuestionsRecord,
    /// The IR file.
    pub ir: String,
    /// Its questions, oldest first.
    pub questions: Vec<ReviserQuestion>,
}

/// One reviser question (FS-WRITE-26).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviserQuestion {
    /// `Q-<uuid>`.
    pub id: RecordId,
    /// Its title.
    pub title: String,
    /// The question.
    pub question: String,
    /// Two to four options.
    pub options: Vec<String>,
    /// The one proposed.
    pub proposed: String,
    /// The elements or entries it is about.
    pub about: Vec<String>,
    /// The finding it answers, when it came from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding: Option<String>,
    /// The flow that asked.
    pub flow: RecordId,
    /// When it was opened.
    pub opened: Timestamp,
}

/// The questions file of `ir`, when it exists and reads.
#[must_use]
pub fn read(root: &Path, ir: &str) -> Option<QuestionsFile> {
    let text = std::fs::read_to_string(root.join(path(ir))).ok()?;
    let source = sherpa_text::read(&text, &path(ir));
    let value = source.root.map(|n| n.to_json())?;
    serde_json::from_value(value).ok()
}

/// Appends `question` to the questions file of `ir` (FS-WRITE-26).
///
/// # Errors
///
/// A write error.
pub fn append(root: &Path, ir: &str, question: ReviserQuestion) -> Result<(), InterviewError> {
    let mut file = read(root, ir).unwrap_or_else(|| QuestionsFile {
        sherpa: sherpa_brief::model::Format::V1,
        record: QuestionsRecord::Marker,
        ir: ir.to_owned(),
        questions: Vec::new(),
    });
    if file.questions.iter().any(|q| q.id == question.id) {
        return Ok(());
    }
    file.questions.push(question);
    let text = sherpa_brief::write::to_text(&file)?;
    sherpa_store::write_atomic(&root.join(path(ir)), text.as_bytes())?;
    Ok(())
}

/// The IDs a decision of the log closes.
fn closed(root: &Path, brief: &str) -> Vec<String> {
    let p = decisions_path(brief);
    std::fs::read_to_string(root.join(&p))
        .ok()
        .and_then(|t| sherpa_brief::load::read_decisions(&t, &p).value)
        .map(|log| crate::flow::seal::log_counted(root, log))
        .map_or_else(Vec::new, |log| {
            log.entries.into_iter().filter_map(|d| d.closes).collect()
        })
}

/// The flow's reviser questions no decision closes, in file then question order.
#[must_use]
pub fn open_for(root: &Path, record: &FlowRecord) -> Vec<(String, ReviserQuestion)> {
    let Ok(entries) = std::fs::read_dir(root.join(QUESTIONS_DIR)) else {
        return Vec::new();
    };
    let closed = closed(root, &record.brief);
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".yaml")
                .map(str::to_owned)
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|ir| read(root, &ir))
        .flat_map(|f| {
            let ir = f.ir.clone();
            f.questions.into_iter().map(move |q| (ir.clone(), q))
        })
        .filter(|(_, q)| q.flow == record.id && !closed.contains(&q.id.to_string()))
        .collect()
}

/// A person answers the reviser's question `question` of flow `id` (FS-WRITE-26): the decision log
/// gains an entry closing it, side `spec`, touching the file.
///
/// # Errors
///
/// `question/not-open` (exit 5) when the flow has no such open question; a write error.
pub fn answer(
    env: &Env<'_>,
    id: &RecordId,
    question: &RecordId,
    text: &str,
    author: &str,
) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some((ir, q)) = open_for(env.root, &record)
        .into_iter()
        .find(|(_, q)| &q.id == question)
    else {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_OPEN).with("question", question.to_string()),
        ));
    };
    let p = decisions_path(&record.brief);
    let mut log = std::fs::read_to_string(env.root.join(&p))
        .ok()
        .and_then(|t| sherpa_brief::load::read_decisions(&t, &p).value)
        .unwrap_or_else(|| DecisionLog::new(record.brief.clone()));
    let decision = Decision {
        id: RecordId::draw(RecordKind::Decision, env.ids),
        title: q.title.clone(),
        decision: text.to_owned(),
        source: DecisionSource::Spec,
        side: Side::Spec,
        touches: vec![ir],
        requirements: Vec::new(),
        closes: Some(q.id.to_string()),
        supersedes: None,
        flow: Some(record.id),
        author: author.to_owned(),
        at: env.clock.now(),
    };
    log.append(decision).map_err(|e| {
        InterviewError::refused(Diagnostic::error(NOT_OPEN).with("reason", e.to_string()))
    })?;
    sherpa_brief::write::write_decisions(env.root, &log)?;
    Ok(())
}
