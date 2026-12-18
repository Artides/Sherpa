//! Tailing the run log while a write runs (14-protocol.md FS-PROTO-25, FS-PROTO-26; 11-models.md
//! FS-MODEL-38): every entry appended becomes a `log` event, and a `progress` event that carries
//! the meter's figures as the entries so far give them (uncached calls only count for cost).

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::PathBuf;

use serde_json::{Map, Value, json};

/// The figures of the entries appended so far during one call.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Meter {
    /// Entries appended.
    pub done: u64,
    /// `call` entries among them.
    pub calls: u64,
    /// Input tokens of the uncached calls.
    pub input: u64,
    /// Output tokens of the uncached calls.
    pub output: u64,
    /// Cost of the uncached calls, in dollars.
    pub cost: f64,
}

impl Meter {
    /// Counts `entry`.
    pub fn count(&mut self, entry: &Map<String, Value>) {
        self.done += 1;
        if entry.get("kind").and_then(Value::as_str) != Some("call") {
            return;
        }
        self.calls += 1;
        if entry.get("cached").and_then(Value::as_bool) == Some(true) {
            return;
        }
        let usage = entry.get("usage");
        let n = |k: &str| {
            usage
                .and_then(|u| u.get(k))
                .and_then(Value::as_u64)
                .unwrap_or(0)
        };
        self.input += n("input");
        self.output += n("output");
        self.cost += entry.get("costUsd").and_then(Value::as_f64).unwrap_or(0.0);
    }

    /// The figures as `progress` members.
    #[must_use]
    pub fn members(&self) -> Value {
        json!({
            "done": self.done,
            "calls": self.calls,
            "inputTokens": self.input,
            "outputTokens": self.output,
            "costUsd": self.cost,
        })
    }
}

/// A run log read from where it ended when the call started.
#[derive(Debug)]
pub struct Tail {
    path: PathBuf,
    offset: u64,
    partial: String,
}

impl Tail {
    /// The log at `path`, from its current end (its start when it does not exist yet).
    #[must_use]
    pub fn at_end(path: PathBuf) -> Self {
        let offset = std::fs::metadata(&path).map_or(0, |m| m.len());
        Self {
            path,
            offset,
            partial: String::new(),
        }
    }

    /// The entries appended since the last read: every complete line that is a JSON object.
    pub fn drain(&mut self) -> Vec<Map<String, Value>> {
        let Ok(mut f) = std::fs::File::open(&self.path) else {
            return Vec::new();
        };
        let len = f.metadata().map_or(0, |m| m.len());
        if len < self.offset {
            // The log was replaced: read it again from its start.
            self.offset = 0;
            self.partial.clear();
        }
        if len == self.offset || f.seek(SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let mut bytes = Vec::new();
        if f.read_to_end(&mut bytes).is_err() {
            return Vec::new();
        }
        self.offset += bytes.len() as u64;
        self.partial.push_str(&String::from_utf8_lossy(&bytes));
        let mut out = Vec::new();
        while let Some(end) = self.partial.find('\n') {
            let line: String = self.partial.drain(..=end).collect();
            if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(line.trim()) {
                out.push(m);
            }
        }
        out
    }
}
