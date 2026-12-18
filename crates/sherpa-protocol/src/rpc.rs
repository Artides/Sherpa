//! JSON-RPC 2.0 messages, one per line (FS-PROTO-18): requests, notifications and batches.

use serde_json::{Value, json};

use crate::catalogue;
use crate::outcome::Outcome;

/// The largest message the server reads (FS-PROTO-18).
pub const MAX_MESSAGE: usize = 64 * 1024 * 1024;

/// One request of a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// A well-formed request; a notification when `id` is `None`.
    Call {
        /// The request's ID.
        id: Option<Value>,
        /// The method's name.
        method: String,
        /// Its parameters as given.
        params: Option<Value>,
    },
    /// A message that is not a request, answered with this outcome under this ID (null when
    /// it had none).
    Invalid {
        /// The ID to answer under.
        id: Value,
        /// Why.
        outcome: Outcome,
    },
}

/// One line read from a connection.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// A single request or notification.
    One(Box<Incoming>),
    /// A batch, answered by an array of its requests' answers.
    Batch(Vec<Incoming>),
}

fn invalid(id: Value, rule: &sherpa_base::RuleId) -> Incoming {
    Incoming::Invalid {
        id,
        outcome: Outcome::rule(rule),
    }
}

fn incoming(value: Value) -> Incoming {
    let Value::Object(map) = value else {
        return invalid(Value::Null, &catalogue::REQUEST);
    };
    let id = map.get("id").cloned();
    let id_ok = id
        .as_ref()
        .is_none_or(|i| i.is_string() || i.is_number() || i.is_null());
    if map.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || !id_ok {
        return invalid(id.unwrap_or(Value::Null), &catalogue::REQUEST);
    }
    let Some(method) = map.get("method").and_then(Value::as_str) else {
        return invalid(id.unwrap_or(Value::Null), &catalogue::REQUEST);
    };
    Incoming::Call {
        id,
        method: method.to_owned(),
        params: map.get("params").cloned(),
    }
}

/// Reads one line (FS-PROTO-18).
#[must_use]
pub fn parse(line: &str) -> Message {
    if line.len() > MAX_MESSAGE {
        return Message::One(Box::new(invalid(Value::Null, &catalogue::REQUEST)));
    }
    match serde_json::from_str::<Value>(line) {
        Err(_) => Message::One(Box::new(invalid(Value::Null, &catalogue::PARSE))),
        Ok(Value::Array(items)) if items.is_empty() => {
            Message::One(Box::new(invalid(Value::Null, &catalogue::REQUEST)))
        }
        Ok(Value::Array(items)) => Message::Batch(items.into_iter().map(incoming).collect()),
        Ok(v) => Message::One(Box::new(incoming(v))),
    }
}

/// A request line, as a client writes it.
#[must_use]
pub fn request(id: &Value, method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// A notification line (a request with no ID).
#[must_use]
pub fn notification(method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "method": method, "params": params})
}

/// The canonical bytes of a message, as written on the wire and by the CLI with `--json`
/// (FS-PROTO-11): RFC 8785, no line break inside.
#[must_use]
pub fn line_of(value: &Value) -> String {
    sherpa_base::to_canonical_bytes(value)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_else(|| value.to_string())
}
