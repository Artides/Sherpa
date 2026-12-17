//! The API provider: the vendor's messages endpoint (FS-MODEL-11).

use std::time::Duration;

use serde_json::{Map, Value, json};
use sherpa_base::Cancel;

use super::{Capabilities, Provider, ProviderError, Request};
use crate::answer::{Answer, StopReason, ToolRequest, Usage};
use crate::prompt::{Block, Speaker};

const API_VERSION: &str = "2026-10-21";
const DEFAULT_BASE: &str = "https://api.anthropic.com";

/// Posts `body` to `url`; gives the status, the retry-after and the JSON answer. A connection that
/// fails is unavailability; a time-out is a time-out.
pub(crate) fn post(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    timeout: Option<Duration>,
) -> Result<(u16, Option<Duration>, Value), ProviderError> {
    // The operating system's TLS and trust store: a machine whose TLS is inspected by a proxy
    // trusts the proxy's root there, and no certificate list ships with the engine.
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(timeout)
        .http_status_as_error(false)
        .build()
        .into();
    let mut req = agent.post(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut resp = req.send_json(body).map_err(|e| match e {
        ureq::Error::Timeout(_) => ProviderError::Timeout,
        other => ProviderError::Unavailable {
            retry_after: None,
            message: other.to_string(),
        },
    })?;
    let status = resp.status().as_u16();
    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let value = serde_json::from_str(&text).unwrap_or(Value::String(text));
    Ok((status, retry_after, value))
}

/// The error a status gives: 429, 529 and 5xx are unavailability, anything else a failure.
pub(crate) fn status_error(
    status: u16,
    retry_after: Option<Duration>,
    body: &Value,
) -> ProviderError {
    let message = body
        .pointer("/error/message")
        .and_then(Value::as_str)
        .map_or_else(
            || format!("status {status}"),
            |m| format!("status {status}: {m}"),
        );
    if status == 429 || status >= 500 {
        ProviderError::Unavailable {
            retry_after,
            message,
        }
    } else {
        ProviderError::Failed(message)
    }
}

/// The `anthropic` provider.
#[derive(Clone, Debug)]
pub struct Anthropic {
    base: String,
    key: String,
}

impl Anthropic {
    /// The provider at `base` (default the vendor's), with the resolved `key`.
    #[must_use]
    pub fn new(base: Option<String>, key: String) -> Self {
        Self {
            base: base.unwrap_or_else(|| DEFAULT_BASE.into()),
            key,
        }
    }

    /// The request body; the cache marks never change the prompt hash (FS-MODEL-11).
    #[must_use]
    pub fn body(request: &Request) -> Value {
        let p = &request.prompt;
        let system: Vec<Value> = p
            .system
            .iter()
            .map(|s| {
                let mut part = json!({"type": "text", "text": s.text});
                if s.cache_mark {
                    part["cache_control"] = json!({"type": "ephemeral"});
                }
                part
            })
            .collect();
        let messages: Vec<Value> = p
            .messages
            .iter()
            .map(|m| {
                let content: Vec<Value> = m
                    .blocks
                    .iter()
                    .map(|b| match b {
                        Block::ToolCall { id, name, input } => {
                            json!({"type": "tool_use", "id": id, "name": name, "input": input})
                        }
                        Block::ToolResult {
                            id, content, failed, ..
                        } => json!({"type": "tool_result", "tool_use_id": id, "content": content, "is_error": failed}),
                        other => json!({"type": "text", "text": other.render()}),
                    })
                    .collect();
                let role = match m.speaker {
                    Speaker::User => "user",
                    Speaker::Assistant => "assistant",
                };
                json!({"role": role, "content": content})
            })
            .collect();
        let mut output_config = Map::new();
        output_config.insert("effort".into(), json!(p.effort.as_str()));
        if let Some(schema) = &p.schema {
            output_config.insert(
                "format".into(),
                json!({"type": "json_schema", "schema": schema}),
            );
        }
        // spec: FS-MODEL-04
        let mut body = json!({
            "model": request.model,
            "max_tokens": p.max_tokens,
            "system": system,
            "messages": messages,
            "output_config": output_config,
        });
        if !p.tools.is_empty() {
            body["tools"] = p
                .tools
                .iter()
                .map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.input_schema}))
                .collect();
        }
        body
    }

    fn read(request: &Request, v: &Value) -> Answer {
        let mut answer = Answer::default();
        for block in v
            .get("content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => answer.text.push_str(
                    block
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                ),
                Some("tool_use") => answer.tool_calls.push(ToolRequest {
                    id: block
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .into(),
                    name: block
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .into(),
                    input: block.get("input").cloned().unwrap_or(Value::Null),
                }),
                _ => {}
            }
        }
        answer.stop = match v.get("stop_reason").and_then(Value::as_str) {
            Some("tool_use") => StopReason::ToolUse,
            Some("max_tokens") => StopReason::MaxTokens,
            Some("refusal") => StopReason::Refusal,
            _ => StopReason::End,
        };
        if request.prompt.schema.is_some() && answer.tool_calls.is_empty() {
            answer.output = serde_json::from_str(&answer.text).ok();
        }
        answer.usage = v.get("usage").map(|u| {
            let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
            Usage {
                input: n("input_tokens"),
                output: n("output_tokens"),
                cache_read: n("cache_read_input_tokens"),
                cache_write: n("cache_creation_input_tokens"),
                estimated: false,
            }
        });
        answer.model = v.get("model").and_then(Value::as_str).map(String::from);
        answer
    }
}

impl Provider for Anthropic {
    fn kind(&self) -> &'static str {
        "anthropic"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            structured_output: true,
            tools: true,
            prompt_caching: true,
            effort: true,
        }
    }

    // spec: FS-MODEL-11
    fn call(&self, request: &Request, _cancel: &Cancel) -> Result<Answer, ProviderError> {
        let url = format!("{}/v1/messages", self.base.trim_end_matches('/'));
        let headers = [
            ("x-api-key", self.key.as_str()),
            ("anthropic-version", API_VERSION),
            ("content-type", "application/json"),
        ];
        let (status, retry_after, value) =
            post(&url, &headers, &Self::body(request), request.timeout)?;
        if status != 200 {
            return Err(status_error(status, retry_after, &value));
        }
        Ok(Self::read(request, &value))
    }
}
