//! The inbox and the counts (FS-FLOW-67, FS-FLOW-68, FS-FLOW-70): reads over every flow of the
//! project. The workspace state lists every open or parked flow with what it waits for; the inbox
//! lists every open question, grouped by subject, with its age; the cost of a flow counts its
//! people's decisions and interactions. None of them answers, parks or expires anything, and none
//! writes.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sherpa_base::{RecordId, Timestamp};

use super::drive::Asked;
use super::{Entry, FlowRecord, Kind, State};
use crate::interview::status::Waiting;
use crate::interview::{InterviewError, Settings};

/// One open or parked flow as a client sees it on opening the project (FS-FLOW-67).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowWait {
    /// The flow.
    pub id: RecordId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: Kind,
    /// Its entry.
    pub entry: Entry,
    /// `open`, `parked` or `elsewhere`.
    pub state: State,
    /// What it waits for, when a person must act.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting: Option<Waiting>,
    /// The worktree it lives in, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
}

/// Every flow of the project that is not finished, with its wait (FS-FLOW-67); a read.
///
/// # Errors
///
/// [`InterviewError`] when a flow's status does not read.
pub fn workspace(root: &Path, settings: &Settings) -> Result<Vec<FlowWait>, InterviewError> {
    let mut out = Vec::new();
    for record in super::all(root) {
        if record.finished() {
            continue;
        }
        let st = super::drive::status(root, &record, settings)?;
        out.push(FlowWait {
            id: record.id,
            title: record.title.clone(),
            kind: record.kind,
            entry: record.entry,
            state: record.state,
            waiting: st.waiting,
            worktree: record.worktree.clone(),
        });
    }
    Ok(out)
}

/// One open question in the inbox (FS-FLOW-68).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// The flow that waits on it.
    pub flow: RecordId,
    /// The question, as the flow lists it.
    pub question: Asked,
    /// When it was asked, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<Timestamp>,
    /// Its age in whole days at the read's time, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age_days: Option<i64>,
}

/// The open questions about one subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// The subject: a brief, an IR file, a unit, a flow.
    pub subject: String,
    /// Its questions, in the order their flows list them.
    pub items: Vec<Item>,
}

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

fn asked_at(record: &FlowRecord, id: &str) -> Option<Timestamp> {
    record
        .questions
        .iter()
        .find(|q| q.id.to_string() == id)
        .and_then(|q| q.asked)
}

/// `inbox.list` (FS-FLOW-68): every open question of every open or parked flow, grouped by
/// subject, each with its flow and its age at `now`; a read.
///
/// # Errors
///
/// [`InterviewError`] when a flow's status does not read.
pub fn list(
    root: &Path,
    settings: &Settings,
    now: Timestamp,
) -> Result<Vec<Group>, InterviewError> {
    let mut groups: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    for record in super::all(root) {
        if record.finished() {
            continue;
        }
        let st = super::drive::status(root, &record, settings)?;
        let mut asked: Vec<Asked> = st.waiting.map_or_else(Vec::new, |w| w.list);
        // A parked flow's own questions stay in the inbox.
        for q in record.open_questions() {
            if !asked.iter().any(|a| a.id == q.id.to_string()) {
                asked.push(Asked {
                    id: q.id.to_string(),
                    by: super::drive::source_name(q.by).to_owned(),
                    subject: q.subject.to_string(),
                    question: q.question.clone(),
                    options: q.options.clone(),
                    proposed: q.proposed.clone(),
                    about: q.about.clone(),
                });
            }
        }
        for a in asked {
            let when = asked_at(&record, &a.id);
            groups.entry(a.subject.clone()).or_default().push(Item {
                flow: record.id,
                asked: when,
                age_days: when.map(|t| (now.millis() - t.millis()).max(0) / DAY_MS),
                question: a,
            });
        }
    }
    Ok(groups
        .into_iter()
        .map(|(subject, items)| Group { subject, items })
        .collect())
}

/// What a flow cost (FS-FLOW-70): its people's counts. Machine cost comes from the run log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    /// Green lights, and `park`, `close` and `continue` decisions.
    pub decisions: u32,
    /// Every answer, confirmation, ready, accept, amendment and intent.
    pub interactions: u32,
}

/// The people counts of flow `record` (FS-FLOW-70), from its record; a read.
#[must_use]
pub fn counts(record: &FlowRecord) -> Counts {
    let green_lights = record
        .attempts
        .iter()
        .filter(|a| a.green_light.is_some())
        .count();
    let decided = record.decided.len();
    let answers = record
        .questions
        .iter()
        .filter(|q| q.answer.is_some())
        .count();
    let confirmations = record.confirmations.len();
    let intents = record.intents.len();
    Counts {
        decisions: u32::try_from(green_lights + decided).unwrap_or(u32::MAX),
        interactions: u32::try_from(answers + confirmations + intents).unwrap_or(u32::MAX),
    }
}

/// When a person is reminded of a question still open, when their settings say nothing (days).
pub const NOTIFY_AFTER_DAYS: i64 = 3;

/// What `inbox.notify` did (FS-FLOW-69).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notified {
    /// The command's runs, as `(event, question)`, in the order run.
    pub events: Vec<(String, String)>,
    /// The runs that failed, by question.
    pub failed: Vec<String>,
}

/// The file of the settings folder that keeps what was notified for the project at `root`.
fn notified_file(root: &Path) -> String {
    format!("notified/{}.yaml", crate::release::home::project_key(root))
}

fn ids_at(doc: &serde_json::Value, key: &str) -> std::collections::BTreeSet<String> {
    doc[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// `inbox.notify` (FS-FLOW-69): runs the person's notify command, from their settings folder
/// `home` and never from a project file, once for each question born since the last notification
/// (event `born`) and once for each question open longer than `notify.afterDays` (event
/// `waiting`), with the event, the subject, the question's ID and its words in its environment
/// (`SHERPA_EVENT`, `SHERPA_SUBJECT`, `SHERPA_QUESTION`, `SHERPA_TEXT`). What was notified is
/// kept in the settings folder, so each happens once per person and machine. A question already
/// past the days when first seen is notified once, as `waiting`. With no command set, nothing
/// runs.
///
/// # Errors
///
/// [`InterviewError`] when a flow's status does not read or the settings folder cannot be
/// written.
pub fn notify(
    root: &Path,
    settings: &Settings,
    home: &crate::release::home::Home,
    tools: &dyn sherpa_tools::ToolRunner,
    now: Timestamp,
) -> Result<Notified, InterviewError> {
    let config = home.read("settings.yaml");
    let command: Vec<String> = match &config["notify"]["command"] {
        serde_json::Value::String(s) if !s.trim().is_empty() => vec![s.clone()],
        serde_json::Value::Array(a) => a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let mut out = Notified::default();
    let Some((program, args)) = command.split_first() else {
        return Ok(out);
    };
    let after = config["notify"]["afterDays"]
        .as_i64()
        .unwrap_or(NOTIFY_AFTER_DAYS);
    let file = notified_file(root);
    let kept = home.read(&file);
    let mut born = ids_at(&kept, "born");
    let mut waiting = ids_at(&kept, "waiting");
    for group in list(root, settings, now)? {
        for item in group.items {
            let id = item.question.id.clone();
            let overdue = item.age_days.is_some_and(|d| d > after);
            let event = if overdue && !waiting.contains(&id) {
                "waiting"
            } else if !overdue && !born.contains(&id) {
                "born"
            } else {
                continue;
            };
            let mut call = sherpa_tools::ToolCall::new(
                program.clone(),
                args.iter().cloned(),
                std::time::Duration::from_secs(60),
            );
            call.env = BTreeMap::from([
                ("SHERPA_EVENT".to_owned(), event.to_owned()),
                ("SHERPA_SUBJECT".to_owned(), group.subject.clone()),
                ("SHERPA_QUESTION".to_owned(), id.clone()),
                ("SHERPA_TEXT".to_owned(), item.question.question.clone()),
            ]);
            let ran = tools.run(&call, &sherpa_base::Cancel::new());
            if !ran.is_ok_and(|o| o.exit == sherpa_tools::Exit::Code(0)) {
                out.failed.push(id.clone());
            }
            out.events.push((event.to_owned(), id.clone()));
            born.insert(id.clone());
            if event == "waiting" {
                waiting.insert(id);
            }
        }
    }
    let list = |s: &std::collections::BTreeSet<String>| {
        serde_json::Value::Array(s.iter().cloned().map(serde_json::Value::String).collect())
    };
    home.set(&file, &["born"], Some(list(&born)))
        .and_then(|()| home.set(&file, &["waiting"], Some(list(&waiting))))
        .map_err(|e| {
            InterviewError::Record(Box::new(
                sherpa_base::Diagnostic::error(super::UNREADABLE).with("reason", e.to_string()),
            ))
        })?;
    Ok(out)
}
