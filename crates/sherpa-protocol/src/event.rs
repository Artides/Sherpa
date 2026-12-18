//! The server's events (FS-PROTO-25): notifications of method `event`, numbered by `seq` within an
//! epoch.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The event types, in FS-PROTO-25's order.
pub const TYPES: &[&str] = &[
    "flow",
    "stage",
    "progress",
    "finding",
    "approval",
    "waiting",
    "workspace",
    "inbox",
    "release",
    "log",
];

/// The members of each event type.
const MEMBERS: &[(&str, &[&str])] = &[
    (
        "flow",
        &[
            "flow",
            "title",
            "kind",
            "entry",
            "state",
            "phase",
            "step",
            "waiting",
            "worktree?",
        ],
    ),
    (
        "stage",
        &["call", "method", "phase", "exit?", "flow?", "request?"],
    ),
    (
        "progress",
        &["call", "method", "flow?", "step", "done?", "of?"],
    ),
    (
        "finding",
        &["gate", "subject", "id", "key", "severity", "status"],
    ),
    ("approval", &["kind", "id", "flow?", "artifact?", "by"]),
    (
        "waiting",
        &["call", "method", "flow?", "act", "subject", "questions"],
    ),
    ("workspace", &["changed", "by"]),
    ("inbox", &["born", "closed"]),
    (
        "release",
        &["call?", "method?", "target?", "app?", "exit?", "warnings?"],
    ),
    ("log", &["entry", "merged?"]),
];

/// The event types as data, for `rpc.describe`.
#[must_use]
pub fn describe() -> Value {
    Value::Array(
        MEMBERS
            .iter()
            .map(|(t, members)| json!({"type": t, "members": members}))
            .collect(),
    )
}

/// One event: its type and members, before the server numbers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// The type, one of [`TYPES`].
    #[serde(rename = "type")]
    pub kind: String,
    /// The type's members.
    #[serde(flatten)]
    pub members: Map<String, Value>,
}

impl Event {
    /// An event of `kind` with `members` (an object).
    #[must_use]
    pub fn new(kind: &str, members: Value) -> Self {
        Self {
            kind: kind.to_owned(),
            members: match members {
                Value::Object(m) => m,
                _ => Map::new(),
            },
        }
    }

    /// The member `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.members.get(name)
    }
}

/// An event numbered by the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Numbered {
    /// Its seq, from 1.
    pub seq: u64,
    /// The server's epoch.
    pub epoch: String,
    /// The event.
    #[serde(flatten)]
    pub event: Event,
}

impl Numbered {
    /// The JSON-RPC notification that carries it.
    #[must_use]
    pub fn notification(&self) -> Value {
        json!({"jsonrpc": "2.0", "method": "event", "params": self})
    }
}
