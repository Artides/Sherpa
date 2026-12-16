//! What a run writes down: a record per step (FS-SEM-20), the view tree (FS-SEM-21), the failure
//! (FS-SEM-03) and the messages of sequence data (FS-SEM-48).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use sherpa_base::Span;

/// A run's one failure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    /// The step it happened at: 0 for the start, `i + 1` for the scenario's `i`-th step.
    pub step: usize,
    /// A `sem/…` rule of `04-semantics.md` or an `expr/eval-…` rule of `03-expressions.md`.
    pub kind: String,
    /// The IR element where it happened: `<irId>#<JSON Pointer>`.
    pub element: String,
    /// The expression's span, when an expression produced it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
}

/// What a step did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// The start: a screen opened with its parameter values.
    Start {
        /// The screen.
        screen: String,
        /// Its parameter values, by name, in wire form.
        with: Map<String, Json>,
    },
    /// An event sent to the screen on top.
    Send {
        /// The event.
        event: String,
        /// Its argument values, by name, in wire form.
        with: Map<String, Json>,
    },
    /// An expectation checked.
    Expect,
    /// The person's system back, in a journey (FS-SEM-59).
    Back,
}

/// An exit taken during a step (FS-SEM-20).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitTaken {
    /// The exit's ID.
    pub exit: String,
    /// Its argument values, by name, in wire form.
    pub with: Map<String, Json>,
}

/// How a port call ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// The value returned, in wire form (`null` for `unit`).
    Returns(Json),
    /// The port error.
    Fails(String),
}

/// One port call made during a step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Call {
    /// `alias.operation`.
    pub operation: String,
    /// The argument values, by input, in wire form.
    pub with: Map<String, Json>,
    /// How it ended.
    #[serde(flatten)]
    pub outcome: Outcome,
}

/// One visible node of the view tree of the screen on top (FS-SEM-21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewEntry {
    /// The node's ID.
    pub id: String,
    /// The key of the list item it belongs to, as text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The node's kind.
    pub kind: String,
    /// An action's role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The text read aloud.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Whether an action or an input can be used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// The entries of its visible children; for a list, those of each item in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ViewEntry>,
}

impl ViewEntry {
    /// Whether a node with `id` is this entry or below it.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.id == id || self.children.iter().any(|c| c.contains(id))
    }
}

/// What the interpreter writes down after one step, from the state at the end of the step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// The step's number (0 for the start).
    pub step: usize,
    /// What the step did.
    pub action: Action,
    /// The screens of the stack, bottom first.
    pub stack: Vec<String>,
    /// The screen on top.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    /// Its state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Its view-state field values, by field, in the order written.
    pub view_state: Map<String, Json>,
    /// Its derived values, by name, in the order written.
    pub derived: Map<String, Json>,
    /// Its view tree.
    pub view: Vec<ViewEntry>,
    /// The port calls of the step, in order.
    pub calls: Vec<Call>,
    /// The exits taken during the step, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exits: Vec<ExitTaken>,
}

impl Record {
    /// Whether the view tree holds a node with `id`.
    #[must_use]
    pub fn shows(&self, id: &str) -> bool {
        self.view.iter().any(|e| e.contains(id))
    }
}

/// The kind of a message of sequence data (FS-SEM-48).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageKind {
    /// A screen opens.
    Open,
    /// The person sends an event.
    Send,
    /// A screen takes a transition.
    Transition,
    /// A screen runs a use case.
    Run,
    /// A use case checks.
    Check,
    /// A use case applies a lifecycle event.
    Apply,
    /// A use case calls a port.
    Call,
    /// A port answers.
    Reply,
    /// A use case ends.
    Return,
    /// A screen closes.
    Back,
}

/// One message of a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// `<scenario>#<n>`.
    pub id: String,
    /// The number, from 1, in the order messages happen.
    pub n: usize,
    /// The sender's lifeline.
    pub from: String,
    /// The receiver's lifeline.
    pub to: String,
    /// What happened.
    pub kind: MessageKind,
    /// The label's parts, by name.
    pub label: Map<String, Json>,
    /// The scenario step it belongs to.
    pub step: usize,
    /// The IR element it comes from: `<irId>#<JSON Pointer>`.
    pub element: String,
}
