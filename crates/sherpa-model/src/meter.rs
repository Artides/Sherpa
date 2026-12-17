//! The meter's token and cost parts, computed from a run log's `call` entries by phase
//! (FS-MODEL-38, 40). Gates never read it.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::store::RunLog;

/// One phase's figures.
#[derive(Clone, PartialEq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseMeter {
    /// Input tokens of the last call.
    pub last_input: u64,
    /// Input tokens, uncached calls only.
    pub input: u64,
    /// Output tokens, uncached calls only.
    pub output: u64,
    /// Cost in US dollars; cached calls count zero.
    pub cost_usd: f64,
    /// Whether any summed cost is notional.
    pub notional: bool,
}

/// The meter of the run log at `path`, by phase (`""` for calls outside a phase).
// spec: FS-MODEL-38
#[must_use]
pub fn meter(path: &Path) -> BTreeMap<String, PhaseMeter> {
    let mut out: BTreeMap<String, PhaseMeter> = BTreeMap::new();
    for e in RunLog::entries(path) {
        if e.get("kind").and_then(Value::as_str) != Some("call") {
            continue;
        }
        let phase = e
            .get("phase")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let m = out.entry(phase).or_default();
        let n = |k: &str| {
            e.get("usage")
                .and_then(|u| u.get(k))
                .and_then(Value::as_u64)
                .unwrap_or(0)
        };
        m.last_input = n("input");
        if e.get("cached").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        m.input += n("input");
        m.output += n("output");
        m.cost_usd += e.get("costUsd").and_then(Value::as_f64).unwrap_or(0.0);
        // spec: FS-MODEL-40
        m.notional |= e.get("notional").and_then(Value::as_bool) == Some(true);
    }
    out
}
