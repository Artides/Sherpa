//! The wire types of the engine's JSON-RPC 2.0 protocol (`docs/protocol.md`, generated from `src/server/rpc.ts`).
//!
//! The method bindings (`methods`) are generated from the committed snapshot `ide/fixtures/rpc-describe.json` by
//! `cargo xtask describe` (plan, section 3.2); a test fails when the snapshot and the live server differ, and another when
//! the bindings and the snapshot differ.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub mod describe;
#[rustfmt::skip]
pub mod methods;

/// A method of the protocol, as a typed request: its parameters are the struct's fields.
pub trait Method: Serialize {
    const NAME: &'static str;
    /// Changes nothing and calls no model: answered at once, also while a write runs.
    const READS: bool;
    /// Calls models or runs tools: it can be cancelled, and it reports progress.
    const LONG: bool;
    /// Signs with the person's key on the server's machine.
    const SIGNS: bool;
    /// Takes `base`, the version of the artifact the client last read.
    const BASE: bool;
}

/// What the client knows of a method by its name, for calls made without a typed request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodInfo {
    pub name: &'static str,
    pub reads: bool,
    pub long: bool,
    pub signs: bool,
    pub base: bool,
}

/// The flags of a bound method, or `None` for a name the IDE does not bind (deprecated, advanced, unknown).
pub fn method_info(name: &str) -> Option<MethodInfo> {
    methods::ALL.iter().find(|m| m.name == name).copied()
}

/// The largest message either side sends (`MAX_FRAME` in `src/server/serve.ts`).
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

/// True when a `key` parameter holds key material rather than a path (plan 3.8): the client refuses to send it.
pub fn looks_like_key_material(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.contains("-----BEGIN")
        || trimmed.contains('\n')
        || ["ssh-ed25519 ", "ssh-rsa ", "ecdsa-sha2-", "sk-ssh-ed25519", "sk-ecdsa-"].iter().any(|p| trimmed.starts_with(p))
        || (trimmed.len() > 200 && !trimmed.contains('/') && !trimmed.contains('\\'))
}

/// The protocol version this client speaks in `rpc.hello` (major must equal the server's, minor at most the server's).
pub const PROTOCOL: &str = "1.1";

/// One request, as the client sends it.
#[derive(Debug, Clone, Serialize)]
pub struct Request<'a> {
    pub jsonrpc: &'static str,
    pub id: u64,
    pub method: &'a str,
    pub params: Value,
}

impl<'a> Request<'a> {
    pub fn new(id: u64, method: &'a str, params: Value) -> Self {
        Self { jsonrpc: "2.0", id, method, params }
    }
}

/// An error object of a response.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(default)]
    pub data: Value,
}

impl RpcError {
    /// What the error means, by its code.
    pub fn kind(&self) -> ErrorKind {
        ErrorKind::from_code(self.code)
    }

    /// The exit code the server gave in `data.exit`, or the one the code implies when it gave none.
    pub fn exit(&self) -> Exit {
        match self.data.get("exit").and_then(Value::as_i64) {
            Some(code) => Exit::from_code(code),
            None => self.kind().default_exit(),
        }
    }
}

/// Every error code of the protocol (`ERRORS` in `src/server/rpc.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Parse,
    Request,
    Method,
    Params,
    Engine,
    Conflict,
    Hello,
    Protocol,
    Remote,
    Cancelled,
    Unknown(i64),
}

impl ErrorKind {
    pub fn from_code(code: i64) -> Self {
        match code {
            -32700 => Self::Parse,
            -32600 => Self::Request,
            -32601 => Self::Method,
            -32602 => Self::Params,
            -32000 => Self::Engine,
            -32001 => Self::Conflict,
            -32002 => Self::Hello,
            -32003 => Self::Protocol,
            -32004 => Self::Remote,
            -32800 => Self::Cancelled,
            other => Self::Unknown(other),
        }
    }

    /// The exit the protocol document gives for the code, used only when `data.exit` is absent.
    fn default_exit(self) -> Exit {
        match self {
            Self::Parse | Self::Request | Self::Method | Self::Params | Self::Hello | Self::Protocol => Exit::Usage,
            Self::Conflict | Self::Remote => Exit::Refused,
            Self::Cancelled => Exit::Paused,
            Self::Engine | Self::Unknown(_) => Exit::Failed,
        }
    }
}

/// The exit meanings, the same for the CLI and `data.exit` (plan, section 3.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Ok,
    Failed,
    Usage,
    WaitsForPerson,
    Paused,
    Refused,
    Other(i64),
}

impl Exit {
    pub fn from_code(code: i64) -> Self {
        match code {
            0 => Self::Ok,
            1 => Self::Failed,
            2 => Self::Usage,
            3 => Self::WaitsForPerson,
            4 => Self::Paused,
            5 => Self::Refused,
            other => Self::Other(other),
        }
    }
}

/// A message from the server: a response to a request, or an event (`{method: "event", params}`).
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Response { id: Value, outcome: Result<Value, RpcError> },
    Event(Value),
}

impl Incoming {
    /// Reads one line of the server's output. `None` for a message that is neither a response nor an event.
    pub fn parse(line: &str) -> Result<Option<Self>, serde_json::Error> {
        let message: Value = serde_json::from_str(line)?;
        if message.get("method").and_then(Value::as_str) == Some("event") {
            return Ok(Some(Self::Event(message.get("params").cloned().unwrap_or(Value::Null))));
        }
        let Some(id) = message.get("id").cloned() else {
            return Ok(None);
        };
        if let Some(error) = message.get("error") {
            return Ok(Some(Self::Response { id, outcome: Err(serde_json::from_value(error.clone())?) }));
        }
        Ok(Some(Self::Response { id, outcome: Ok(message.get("result").cloned().unwrap_or(Value::Null)) }))
    }
}

/// What `rpc.hello` answers. Unknown fields are ignored (plan, section 3.1).
#[derive(Debug, Clone, Deserialize)]
pub struct Hello {
    pub protocol: String,
    pub engine: EngineInfo,
    pub root: String,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub events: Vec<String>,
    pub capabilities: Capabilities,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EngineInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    #[serde(default)]
    pub cancel: bool,
    #[serde(default)]
    pub progress: bool,
    #[serde(default)]
    pub versions: bool,
    pub signing: Signing,
    #[serde(default)]
    pub watch_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Signing {
    Local,
    None,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_error_carries_its_exit() {
        let line = r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32800,"message":"cancelled","data":{"exit":4,"cancelled":true}}}"#;
        let Some(Incoming::Response { id, outcome: Err(error) }) = Incoming::parse(line).unwrap() else { panic!("not an error") };
        assert_eq!(id, json!(3));
        assert_eq!(error.kind(), ErrorKind::Cancelled);
        assert_eq!(error.exit(), Exit::Paused);
    }

    #[test]
    fn an_exit_absent_from_data_follows_the_code() {
        let error = RpcError { code: -32001, message: "changed".into(), data: Value::Null };
        assert_eq!(error.exit(), Exit::Refused);
    }

    #[test]
    fn events_are_told_apart_from_responses() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"type":"workspace","by":"outside"}}"#;
        assert_eq!(Incoming::parse(line).unwrap(), Some(Incoming::Event(json!({"type": "workspace", "by": "outside"}))));
    }

    #[test]
    fn key_material_is_told_from_a_path() {
        assert!(looks_like_key_material(
            "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\n-----END OPENSSH PRIVATE KEY-----"
        ));
        assert!(looks_like_key_material("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIK0 someone@host"));
        assert!(!looks_like_key_material("/Users/someone/.ssh/id_ed25519"));
        assert!(!looks_like_key_material("C:\\Users\\someone\\.ssh\\id_ed25519.pub"));
        assert!(!looks_like_key_material("~/.config/sherpa/simulated/0123/key"));
    }

    #[test]
    fn deprecated_and_advanced_methods_are_not_bound() {
        assert!(method_info("flow.next").is_some());
        assert!(method_info("flow.packet").is_some_and(|m| m.reads));
        assert!(method_info("flow.resultPacket").is_some_and(|m| m.long && !m.reads));
        assert!(method_info("change.start").is_none(), "a deprecated alias");
        assert!(method_info("flow.verify").is_none(), "an advanced step");
        assert!(method_info("policy.show").is_some_and(|m| !m.reads), "follow-up F-07: a write today");
    }

    #[test]
    fn hello_ignores_fields_it_does_not_know() {
        let hello: Hello = serde_json::from_value(json!({
            "protocol": "1.1.0", "engine": {"name": "sherpa", "version": "0.1.0"}, "root": "/p", "methods": [], "events": [],
            "reserved": {}, "capabilities": {"cancel": true, "progress": true, "versions": true, "signing": "none", "watchSeconds": 0, "later": 1},
            "somethingNew": true
        }))
        .unwrap();
        assert_eq!(hello.capabilities.signing, Signing::None);
    }
}
