//! The OpenAI-compatible provider: the chat-completions protocol (FS-MODEL-12).

use serde_json::{Value, json};
use sherpa_base::Cancel;

use super::anthropic::{post, status_error};
use super::{Capabilities, Provider, ProviderError, Request};
use crate::answer::{Answer, StopReason, ToolRequest, Usage};
use crate::config::StructuredOutput;
use crate::prompt::{Block, Speaker};

/// The `openai-compatible` provider.
#[derive(Clone, Debug)]
pub struct OpenAiCompatible {
    base: String,
    key: Option<String>,
    structured: StructuredOutput,
}

impl OpenAiCompatible {
    /// The provider at `base`, with an optional resolved `key`.
    #[must_use]
    pub fn new(base: String, key: Option<String>, structured: StructuredOutput) -> Self {
        Self {
            base,
            key,
            structured,
        }
    }

    /// The request body. Effort is not sent (FS-MODEL-07).
    #[must_use]
    pub fn body(&self, request: &Request) -> Value {
        let p = &request.prompt;
        let mut messages: Vec<Value> = p
            .system
            .iter()
            .map(|s| json!({"role": "system", "content": s.text}))
            .collect();
        if let (Some(schema), StructuredOutput::JsonObject) = (&p.schema, self.structured) {
            messages.push(json!({
                "role": "system",
                "content": format!("Answer with one JSON object that follows this JSON Schema:\n{schema}"),
            }));
        }
        for m in &p.messages {
            let mut text = String::new();
            let mut calls = Vec::new();
            for b in &m.blocks {
                match b {
                    Block::ToolCall { id, name, input } => calls.push(json!({
                        "id": id, "type": "function",
                        "function": {"name": name, "arguments": input.to_string()},
                    })),
                    Block::ToolResult { id, content, .. } => {
                        messages
                            .push(json!({"role": "tool", "tool_call_id": id, "content": content}));
                    }
                    other => {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        text.push_str(&other.render());
                    }
                }
            }
            let role = match m.speaker {
                Speaker::User => "user",
                Speaker::Assistant => "assistant",
            };
            if !calls.is_empty() {
                messages.push(json!({"role": role, "content": text, "tool_calls": calls}));
            } else if !text.is_empty() {
                messages.push(json!({"role": role, "content": text}));
            }
        }
        let mut body =
            json!({"model": request.model, "max_tokens": p.max_tokens, "messages": messages});
        match (&p.schema, self.structured) {
            (Some(schema), StructuredOutput::JsonSchema) => {
                body["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "answer", "schema": schema}});
            }
            (Some(_), StructuredOutput::JsonObject) => {
                body["response_format"] = json!({"type": "json_object"});
            }
            _ => {}
        }
        if !p.tools.is_empty() {
            body["tools"] = p
                .tools
                .iter()
                .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.input_schema}}))
                .collect();
        }
        body
    }

    fn read(request: &Request, v: &Value) -> Answer {
        let choice = v.pointer("/choices/0");
        let msg = choice.and_then(|c| c.get("message"));
        let mut answer = Answer {
            text: msg
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            ..Answer::default()
        };
        for c in msg
            .and_then(|m| m.get("tool_calls"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let args = c
                .pointer("/function/arguments")
                .and_then(Value::as_str)
                .unwrap_or("{}");
            answer.tool_calls.push(ToolRequest {
                id: c
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
                name: c
                    .pointer("/function/name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
                input: serde_json::from_str(args).unwrap_or(Value::String(args.into())),
            });
        }
        answer.stop = match choice
            .and_then(|c| c.get("finish_reason"))
            .and_then(Value::as_str)
        {
            Some("length") => StopReason::MaxTokens,
            Some("tool_calls") => StopReason::ToolUse,
            Some("content_filter") => StopReason::Refusal,
            _ if !answer.tool_calls.is_empty() => StopReason::ToolUse,
            _ => StopReason::End,
        };
        if request.prompt.schema.is_some() && answer.tool_calls.is_empty() {
            answer.output = serde_json::from_str(&answer.text).ok();
        }
        answer.usage = v.get("usage").map(|u| Usage {
            input: u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
            output: u
                .get("completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            ..Usage::default()
        });
        answer.model = v.get("model").and_then(Value::as_str).map(String::from);
        answer
    }
}

impl Provider for OpenAiCompatible {
    fn kind(&self) -> &'static str {
        "openai-compatible"
    }

    // spec: FS-MODEL-13
    fn capabilities(&self) -> Capabilities {
        let structured = self.structured != StructuredOutput::None;
        Capabilities {
            structured_output: structured,
            tools: structured,
            prompt_caching: false,
            effort: false,
        }
    }

    // spec: FS-MODEL-12
    fn call(&self, request: &Request, _cancel: &Cancel) -> Result<Answer, ProviderError> {
        let url = format!("{}/chat/completions", self.base.trim_end_matches('/'));
        let auth = self.key.as_ref().map(|k| format!("Bearer {k}"));
        let mut headers = vec![("content-type", "application/json")];
        if let Some(a) = &auth {
            headers.push(("authorization", a.as_str()));
        }
        let (status, retry_after, value) =
            post(&url, &headers, &self.body(request), request.timeout)?;
        if status != 200 {
            return Err(status_error(status, retry_after, &value));
        }
        Ok(Self::read(request, &value))
    }
}
