//! A model's answer, its usage and its cost (FS-MODEL-39, 40, 42).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::estimate_tokens;

use crate::config::Prices;

/// Why the model stopped.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// It finished.
    #[default]
    End,
    /// It asks for tools.
    ToolUse,
    /// It reached the output token limit.
    MaxTokens,
    /// It refused.
    Refusal,
}

/// Token counts of one call.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Input tokens not read from a provider's cache.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Input tokens read from a provider's cache.
    #[serde(default)]
    pub cache_read: u64,
    /// Input tokens written to a provider's cache.
    #[serde(default)]
    pub cache_write: u64,
    /// Whether the counts were estimated (FS-MODEL-42).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub estimated: bool,
}

/// One tool the model asked for.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ToolRequest {
    /// The call's ID.
    pub id: String,
    /// The tool's name.
    pub name: String,
    /// Its input.
    pub input: Value,
}

/// What a provider gave back.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// Free text.
    #[serde(default)]
    pub text: String,
    /// The structured answer, when the call asked for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    /// Tools asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolRequest>,
    /// Why it stopped.
    #[serde(default)]
    pub stop: StopReason,
    /// Token counts, when the provider gave them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// The model the provider says answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

impl Answer {
    /// The usage, estimated from the prompt's and the answer's texts when the provider gave none.
    // spec: FS-MODEL-42
    #[must_use]
    pub fn usage_or_estimate(&self, prompt_tokens: u64) -> Usage {
        self.usage.unwrap_or_else(|| {
            let mut out = self.text.clone();
            if let Some(o) = &self.output {
                out.push_str(&o.to_string());
            }
            for t in &self.tool_calls {
                out.push_str(&t.input.to_string());
            }
            Usage {
                input: prompt_tokens,
                output: estimate_tokens(&out),
                cache_read: 0,
                cache_write: 0,
                estimated: true,
            }
        })
    }
}

/// The cost in US dollars of `usage` at `prices` (FS-MODEL-39).
// spec: FS-MODEL-39
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "token counts are far below 2^52"
)]
pub fn cost(usage: &Usage, prices: &Prices) -> f64 {
    let prompt = usage.input + usage.cache_read + usage.cache_write;
    let (input, output) = match prices.long_prompt {
        Some(l) if prompt > l.above_tokens => (l.input, l.output),
        _ => (prices.input, prices.output),
    };
    let m = 1_000_000.0;
    (usage.input as f64 * input
        + usage.output as f64 * output
        + usage.cache_read as f64 * prices.cache_read
        + usage.cache_write as f64 * prices.cache_write)
        / m
}
