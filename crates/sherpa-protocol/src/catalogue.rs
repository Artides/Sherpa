//! The message catalogue of the protocol's own rules (FS-PROTO-12): each rule has exactly one
//! exit and one text. Rules the engine decides carry their exit from the engine's error.

use serde_json::{Value, json};
use sherpa_base::RuleId;

/// A message that is not JSON (JSON-RPC −32700).
pub const PARSE: RuleId = RuleId::new("rpc/parse");
/// A message that is not a JSON-RPC 2.0 request, or one over 64 MiB (−32600).
pub const REQUEST: RuleId = RuleId::new("rpc/request");
/// No such method (−32601).
pub const METHOD: RuleId = RuleId::new("rpc/method");
/// Bad parameters (−32602).
pub const PARAMS: RuleId = RuleId::new("rpc/params");
/// A call before `rpc.hello`.
pub const NO_HELLO: RuleId = RuleId::new("rpc/no-hello");
/// A protocol version the server does not speak.
pub const VERSION: RuleId = RuleId::new("rpc/version");
/// A parameter holding key material.
pub const KEY_MATERIAL: RuleId = RuleId::new("rpc/key-material");
/// A path that leaves the project's root.
pub const OUTSIDE_ROOT: RuleId = RuleId::new("path/outside-root");
/// A file `file.read` does not serve.
pub const FORBIDDEN: RuleId = RuleId::new("file/forbidden");
/// A file over 8 MiB.
pub const TOO_LARGE: RuleId = RuleId::new("file/too-large");
/// A call cancelled before or while it ran.
pub const CANCELLED: RuleId = RuleId::new("call/cancelled");
/// A server already serving the project.
pub const RUNNING: RuleId = RuleId::new("server/running");
/// A write whose `base` is not the file's live version.
pub const BASE_STALE: RuleId = RuleId::new("base/stale");
/// A message that would carry a secret or key material.
pub const SECRET: RuleId = RuleId::new("rpc/secret");
/// The socket's folder is wider than 0700 or belongs to someone else.
pub const FOLDER: RuleId = RuleId::new("server/folder");
/// No project above the current folder.
pub const NO_PROJECT: RuleId = RuleId::new("project/none");
/// A method of the table whose binding to the engine is not built yet (exit 1).
pub const UNBOUND: RuleId = RuleId::new("method/unbound");
/// A write that found the writer lock held (FS-PRIN-15).
pub const LOCKED: RuleId = RuleId::new("write/locked");

/// The protocol's rules, their exits and texts.
pub const RULES: &[(RuleId, u8, &str)] = &[
    (PARSE, 2, "The message is not JSON."),
    (REQUEST, 2, "The message is not a JSON-RPC 2.0 request."),
    (METHOD, 2, "There is no such method."),
    (
        PARAMS,
        2,
        "A parameter is missing, unknown or of the wrong type.",
    ),
    (
        NO_HELLO,
        2,
        "The first call on a connection must be rpc.hello.",
    ),
    (
        VERSION,
        2,
        "The server does not speak this protocol version.",
    ),
    (
        KEY_MATERIAL,
        2,
        "A parameter holds key material; give a key's path.",
    ),
    (OUTSIDE_ROOT, 2, "The path leaves the project's root."),
    (FORBIDDEN, 2, "This file is not served."),
    (TOO_LARGE, 2, "The file is larger than 8 MiB."),
    (NO_PROJECT, 2, "There is no project here or above."),
    (UNBOUND, 1, "This method is declared but not built yet."),
    (CANCELLED, 4, "The call was cancelled."),
    (RUNNING, 4, "A server already serves this project."),
    (LOCKED, 4, "Another writer holds the project."),
    (BASE_STALE, 5, "The file changed since the client read it."),
    (
        SECRET,
        5,
        "The answer would carry a secret; it was withheld.",
    ),
    (
        FOLDER,
        5,
        "The server's folder is not the person's own, or is open to others.",
    ),
];

/// The exit of a protocol rule.
#[must_use]
pub fn exit_of(rule: &str) -> Option<u8> {
    RULES
        .iter()
        .find(|(r, _, _)| r.as_str() == rule)
        .map(|(_, exit, _)| *exit)
}

/// The text of a rule: the catalogue's for the protocol's rules, the rule's ID otherwise.
#[must_use]
pub fn text_of(rule: &str) -> String {
    RULES
        .iter()
        .find(|(r, _, _)| r.as_str() == rule)
        .map_or_else(|| rule.to_owned(), |(_, _, text)| (*text).to_owned())
}

/// The JSON-RPC error code of an exit and rule (FS-PROTO-10): the four standard errors keep
/// their codes; every other error is −32000 minus its exit.
#[must_use]
pub fn code_of(exit: u8, rule: &str) -> i64 {
    match rule {
        "rpc/parse" => -32700,
        "rpc/request" => -32600,
        "rpc/method" => -32601,
        "rpc/params" => -32602,
        _ => -32000 - i64::from(exit),
    }
}

/// The errors as data, for `rpc.describe` and the reference.
#[must_use]
pub fn describe() -> Value {
    json!({
        "codes": {
            "-32700": "rpc/parse",
            "-32600": "rpc/request",
            "-32601": "rpc/method",
            "-32602": "rpc/params",
            "-32001": "exit 1, failed",
            "-32002": "exit 2, usage",
            "-32003": "exit 3, waits for a person",
            "-32004": "exit 4, paused, locked or cancelled",
            "-32005": "exit 5, refused",
        },
        "rules": RULES.iter().map(|(r, exit, text)| json!({
            "rule": r.as_str(), "exit": exit, "text": text,
        })).collect::<Vec<_>>(),
    })
}
