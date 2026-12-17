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
