//! The shape of `rpc.describe` (`describe()` in `src/server/rpc.ts`): what the bindings are generated from, and what the
//! snapshot test compares with the live server.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Describe {
    pub protocol: String,
    pub methods: Vec<MethodDoc>,
    pub events: Vec<EventDoc>,
    pub errors: Vec<ErrorDoc>,
    pub reserved: Value,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodDoc {
    pub name: String,
    pub doc: String,
    pub cli: Option<String>,
    pub params: Vec<ParamDoc>,
    pub result: String,
    pub reads: bool,
    pub long: bool,
    pub signs: bool,
    pub exit: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deprecated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ParamDoc {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    pub doc: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct EventDoc {
    #[serde(rename = "type")]
    pub kind: String,
    pub when: String,
    pub carries: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ErrorDoc {
    pub code: i64,
    pub name: String,
    pub when: String,
    pub exit: String,
    pub data: String,
}

/// The "advanced" `flow.<step>` methods an IDE never calls (plan 3.2): the engine orders the steps through `flow.next`.
/// `flow.packet` and `flow.resultPacket` are not among them: the IDE uses them only to show a packet.
pub const ADVANCED: &[&str] =
    &["flow.open", "flow.read", "flow.scenarios", "flow.behavior", "flow.revise", "flow.check", "flow.verify", "flow.result", "flow.ready"];

/// Whether the IDE may bind a method: not deprecated (the `change.*` aliases), not an advanced flow step.
pub fn bindable(method: &MethodDoc) -> bool {
    !method.deprecated && !ADVANCED.contains(&method.name.as_str())
}
