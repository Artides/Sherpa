//! What a call ended with (FS-PROTO-10, FS-PROTO-11): an exit, the rule that decided it, and the
//! value the call produced. Both fronts print it from here, so their outputs are byte-identical.

use serde::Serialize;
use serde_json::{Map, Value, json};
use sherpa_base::{Diagnostic, RuleId};

use crate::catalogue;

/// How one call ended.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    /// The exit: 0 ok, 1 failed, 2 usage, 3 waits, 4 paused, 5 refused.
    pub exit: u8,
    /// The diagnostic rule that decided a non-zero exit.
    pub rule: Option<String>,
    /// The rule's parameters.
    pub params: Map<String, Value>,
    /// The value the call produced, when it produced one.
    pub result: Option<Value>,
}

impl Outcome {
    /// Exit 0 with `result`.
    #[must_use]
    pub fn ok(result: Value) -> Self {
        Self {
            exit: 0,
            rule: None,
            params: Map::new(),
            result: Some(result),
        }
    }

    /// A non-zero exit decided by `rule`, its exit from the catalogue (1 when not listed).
    #[must_use]
    pub fn rule(rule: &RuleId) -> Self {
        let exit = catalogue::exit_of(rule.as_str()).unwrap_or(1);
        Self::failed(exit, rule.as_str())
    }

    /// A non-zero exit with its rule.
    #[must_use]
    pub fn failed(exit: u8, rule: &str) -> Self {
        Self {
            exit,
            rule: Some(rule.to_owned()),
            params: Map::new(),
            result: None,
        }
    }

    /// A diagnostic's rule and parameters with `exit`.
    #[must_use]
    pub fn diagnostic(exit: u8, d: &Diagnostic) -> Self {
        let mut out = Self::failed(exit, d.rule.as_str());
        for (k, v) in &d.params {
            out.params.insert(k.clone(), Value::String(v.clone()));
        }
        if let Some(file) = &d.file {
            out.params
                .insert("file".to_owned(), Value::String(file.clone()));
        }
        out
    }

    /// The same with one more parameter.
    #[must_use]
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.params.insert(key.to_owned(), value.into());
        self
    }

    /// The same, keeping `result` as what the call produced.
    #[must_use]
    pub fn producing(mut self, result: Value) -> Self {
        self.result = Some(result);
        self
    }

    /// The JSON-RPC error's `data` (FS-PROTO-10), and what the CLI prints with `--json` for a
    /// non-zero exit (FS-PROTO-11).
    #[must_use]
    pub fn data(&self) -> Value {
        let mut data = Map::new();
        data.insert("exit".to_owned(), json!(self.exit));
        data.insert("rule".to_owned(), json!(self.rule));
        data.insert("params".to_owned(), Value::Object(self.params.clone()));
        if let Some(r) = &self.result {
            data.insert("result".to_owned(), r.clone());
        }
        Value::Object(data)
    }

    /// What `--json` prints: the result for exit 0, otherwise the error's data.
    #[must_use]
    pub fn json(&self) -> Value {
        if self.exit == 0 {
            self.result.clone().unwrap_or(Value::Null)
        } else {
            self.data()
        }
    }

    /// The JSON-RPC error object of a non-zero exit.
    #[must_use]
    pub fn error(&self) -> Value {
        let rule = self.rule.as_deref().unwrap_or("");
        json!({
            "code": catalogue::code_of(self.exit, rule),
            "message": catalogue::text_of(rule),
            "data": self.data(),
        })
    }

    /// The JSON-RPC answer to a request with `id`.
    #[must_use]
    pub fn answer(&self, id: &Value) -> Value {
        if self.exit == 0 {
            json!({"jsonrpc": "2.0", "id": id, "result": self.result.clone().unwrap_or(Value::Null)})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "error": self.error()})
        }
    }
}
