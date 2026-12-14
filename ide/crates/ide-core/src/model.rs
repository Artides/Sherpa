//! The engine's answers the project model reads, as `workspace.state`, `drift.check`, `approvers.list` and `flow.status`
//! give them today (verified on the sample, 2026-12-14). Lenient: a field the engine adds is ignored, a field it leaves out
//! takes its default, so a newer engine of the same protocol major still loads.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WorkspaceState {
    pub root: String,
    pub version: String,
    pub briefs: Vec<Brief>,
    pub irs: Vec<Ir>,
    pub gates: Vec<GateRun>,
    pub findings: Vec<FindingFile>,
    pub approvals: Vec<Approval>,
    pub changes: Vec<Change>,
    pub inbox: Vec<InboxEntry>,
    pub hand: Vec<Value>,
    pub targets: BTreeMap<String, Target>,
    pub g4: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Brief {
    pub id: String,
    pub hash: String,
    pub valid: bool,
    pub g1: Option<Value>,
    pub open_questions: Vec<OpenQuestion>,
    pub path: String,
    pub file_version: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OpenQuestion {
    pub id: String,
    pub closes_at: Option<String>,
    pub owner: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ir {
    pub id: String,
    pub kind: String,
    pub version: String,
    pub status: String,
    pub hash: String,
    /// The approval that froze the current version at G2.
    pub g2: Option<String>,
    pub frozen_versions: Vec<String>,
    pub ladder: BTreeMap<String, i64>,
    pub open_findings: i64,
    pub path: String,
    pub file_version: Option<String>,
    pub view: Option<String>,
}

impl Ir {
    pub fn is_draft(&self) -> bool {
        self.status != "frozen"
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GateRun {
    pub gate: String,
    pub artifact: String,
    pub status: String,
    pub at: Option<String>,
    pub run: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FindingFile {
    pub gate: String,
    pub artifact: String,
    pub path: String,
    pub findings: Vec<Finding>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub check: Option<String>,
    pub layer: Option<String>,
    pub severity: String,
    pub element: Option<String>,
    pub message: String,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Approval {
    pub id: String,
    pub gate: String,
    pub artifact: String,
    pub by: String,
    pub at: String,
    pub signed: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    pub id: String,
    pub target: Option<String>,
    pub ir: Option<String>,
    pub status: String,
    pub outcome: Option<String>,
    pub rounds: i64,
    pub open_questions: Vec<String>,
    pub file_version: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InboxEntry {
    pub person: String,
    pub question: String,
    pub subject: String,
    pub text: String,
    pub due: Option<String>,
    pub status: String,
    pub delegated: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Target {
    pub units: BTreeMap<String, i64>,
    pub states: BTreeMap<String, i64>,
    pub drift: i64,
    pub g3: BTreeMap<String, Value>,
}

/// One entry of `drift.check`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DriftEntry {
    pub target: String,
    pub path: String,
    pub unit: Option<String>,
    /// The engine's word: `edited`, `missing`, `stale`, `revalidate`, `stub`, `unknown`, and any it adds.
    pub state: String,
    pub restorable: bool,
    pub message: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DriftCheck {
    pub ok: bool,
    pub entries: Vec<DriftEntry>,
}

/// `approvers.list`: who may approve, and whether the file is there and trusted.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Approvers {
    pub ok: bool,
    pub people: Vec<Value>,
    pub versions: i64,
    pub problems: Vec<String>,
}

/// One approver of `approvers.list`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Approver {
    pub id: String,
    pub name: String,
    /// The public key, `type base64 comment`.
    pub key: String,
    pub roles: Vec<String>,
}

impl Approvers {
    pub fn approvers(&self) -> Vec<Approver> {
        self.people.iter().filter_map(|p| serde_json::from_value(p.clone()).ok()).collect()
    }
}

/// `inbox.list`: the entries (who must answer what) and the questions (their text and default).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Inbox {
    pub entries: Vec<InboxEntry>,
    pub questions: Vec<InboxQuestion>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InboxQuestion {
    pub id: String,
    pub subject: Value,
    pub question: String,
    pub default: Option<String>,
    pub owner: Option<String>,
    pub no_default: bool,
    pub closes_at: Option<String>,
    pub due: Option<String>,
    pub status: String,
}

impl InboxQuestion {
    /// The subject's ID (a brief's, an IR's).
    pub fn subject_id(&self) -> String {
        self.subject.get("id").and_then(Value::as_str).or_else(|| self.subject.as_str()).unwrap_or_default().to_string()
    }

    pub fn subject_kind(&self) -> String {
        self.subject.get("kind").and_then(Value::as_str).unwrap_or_default().to_string()
    }
}

/// `flow.status` (docs/sherpa.md 6.2).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FlowStatus {
    pub id: String,
    pub mode: Option<String>,
    /// `A` or `B`.
    pub flow: Option<String>,
    pub entry: Option<String>,
    pub phase: String,
    pub step: Option<String>,
    pub waiting: Option<Waiting>,
    /// The one machine step `flow.next` would run.
    pub next: Option<String>,
    /// The record underneath (`change.status`).
    pub change: Value,
    pub behind: Option<String>,
    pub count: Value,
}

impl FlowStatus {
    /// What the last packet asked for was staged with (`change.asked`): the Result's fate and reason, to ask for the same
    /// packet again.
    pub fn asked(&self) -> Option<Asked> {
        serde_json::from_value(self.change.get("asked")?.clone()).ok()
    }

    pub fn is_b(&self) -> bool {
        self.flow.as_deref() == Some("B")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Asked {
    pub what: String,
    pub packet: String,
    pub fate: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Waiting {
    /// `person`, `owner`, or a role.
    pub who: String,
    /// answer, intent, approve, resolve, decide, rebase, unblock.
    pub what: String,
    pub act: Option<String>,
    pub subject: Option<String>,
    /// brief, behavior, result.
    pub approve: Option<String>,
    /// The hash of the packet to show and sign.
    pub packet: Option<String>,
    pub questions: Vec<FlowQuestion>,
    pub why: Option<String>,
}

/// A question for a person, from any source (`by`: interviewer, reader, divergence, brief, reviser).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FlowQuestion {
    pub id: String,
    pub by: String,
    pub question: String,
    pub options: Vec<String>,
    pub default: Option<String>,
    pub about: Vec<String>,
}

/// `flow.cost`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FlowCost {
    pub change: String,
    pub cost_usd: f64,
    pub machine_minutes: f64,
    pub people: FlowCount,
}

/// `flow.count`, and `people` of `flow.cost`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FlowCount {
    pub decisions: i64,
    pub interactions: i64,
    pub human_minutes: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_new_field_is_ignored_and_a_missing_one_defaults() {
        let state: WorkspaceState = serde_json::from_value(json!({
            "root": "/p", "version": "sha256:1", "somethingNew": [1],
            "irs": [{"id": "notes.feature", "kind": "feature", "version": "0.2.0", "status": "draft", "ladder": {"L0": 1}}],
        }))
        .unwrap();
        assert_eq!(state.irs[0].open_findings, 0);
        assert!(state.irs[0].is_draft());
        assert!(state.briefs.is_empty());
    }
}
