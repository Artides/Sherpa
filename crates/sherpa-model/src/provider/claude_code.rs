//! The subscription provider: the person's `claude` command, run headless as a pure function from a
//! prompt to an answer (FS-MODEL-10).

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sherpa_base::Cancel;

use super::{Capabilities, Provider, ProviderError, Request, transcript};
use crate::answer::{Answer, StopReason, ToolRequest, Usage};

/// Words of the command's error that mean the subscription is unavailable for now.
const UNAVAILABLE: [&str; 7] = [
    "rate limit",
    "usage limit",
    "limit reached",
    "overloaded",
    "529",
    "500 ",
    "503",
];

/// The `claude-code` provider.
#[derive(Clone, Debug)]
pub struct ClaudeCode {
    command: PathBuf,
}

impl ClaudeCode {
    /// The provider running `command` (the settings' path, or `claude` on the `PATH`).
    #[must_use]
    pub fn new(command: Option<PathBuf>) -> Self {
        Self {
            command: command.unwrap_or_else(|| PathBuf::from("claude")),
        }
    }

    fn schema(request: &Request) -> Option<Value> {
        let prompt = &request.prompt;
        if prompt.tools.is_empty() {
            return prompt.schema.clone();
        }
        // One structured action per call: one tool call or the final answer (FS-MODEL-30).
        let names: Vec<&str> = prompt.tools.iter().map(|t| t.name.as_str()).collect();
        Some(json!({
            "type": "object",
            "properties": {
                "action": {"enum": ["tool", "final"]},
                "tool": {"enum": names},
                "input": {"type": "object"},
                "final": prompt.schema.clone().unwrap_or(json!({"type": "string"})),
            },
            "required": ["action"],
        }))
    }

    fn command(&self, request: &Request) -> Command {
        let prompt = &request.prompt;
        let system: Vec<&str> = prompt.system.iter().map(|s| s.text.as_str()).collect();
        let mut tools_note = String::new();
        for t in &prompt.tools {
            let _ = write!(
                tools_note,
                "\n- {}: {} Input schema: {}",
                t.name, t.description, t.input_schema
            );
        }
        let mut system = system.join("\n\n");
        if !tools_note.is_empty() {
            system.push_str("\n\nEngine tools you may ask for, one per answer:");
            system.push_str(&tools_note);
        }
        let mut cmd = Command::new(&self.command);
        cmd.args(["-p", "--output-format", "json", "--tools", ""])
            .args([
                "--strict-mcp-config",
                "--mcp-config",
                r#"{"mcpServers":{}}"#,
            ])
            .args([
                "--setting-sources",
                "",
                "--disable-slash-commands",
                "--no-session-persistence",
            ])
            .args([
                "--model",
                &request.model,
                "--effort",
                prompt.effort.as_str(),
            ])
            .args(["--system-prompt", &system]);
        if let Some(schema) = Self::schema(request) {
            cmd.args(["--json-schema", &schema.to_string()]);
        }
        // spec: FS-MODEL-10
        for (name, _) in std::env::vars() {
            if name == "ANTHROPIC_API_KEY"
                || name == "ANTHROPIC_AUTH_TOKEN"
                || name == "CLAUDECODE"
                || name.starts_with("CLAUDE_CODE_")
            {
                cmd.env_remove(name);
            }
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    fn read(request: &Request, out: &Value) -> Result<Answer, ProviderError> {
        if out.get("is_error").and_then(Value::as_bool) == Some(true)
            || out
                .get("subtype")
                .and_then(Value::as_str)
                .is_some_and(|s| s != "success")
        {
            let message = out
                .get("result")
                .and_then(Value::as_str)
                .unwrap_or("the command failed");
            return Err(classify(message));
        }
        let usage = out.get("usage").map(|u| {
            let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
            Usage {
                input: n("input_tokens"),
                output: n("output_tokens"),
                cache_read: n("cache_read_input_tokens"),
                cache_write: n("cache_creation_input_tokens"),
                estimated: false,
            }
        });
        let models: Vec<String> = out
            .get("modelUsage")
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |m| m.keys().cloned().collect());
        let model = if models.iter().any(|m| m == &request.model) {
            Some(request.model.clone())
        } else {
            models.first().cloned()
        };
        let text = out
            .get("result")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let structured = out.get("structured_output").cloned();
        let mut answer = Answer {
            text,
            output: None,
            tool_calls: Vec::new(),
            stop: StopReason::End,
            usage,
            model,
        };
        if request.prompt.tools.is_empty() {
            answer.output = structured;
        } else if let Some(action) = structured {
            if action.get("action").and_then(Value::as_str) == Some("tool") {
                answer.tool_calls.push(ToolRequest {
                    id: "t1".into(),
                    name: action
                        .get("tool")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .into(),
                    input: action.get("input").cloned().unwrap_or(Value::Null),
                });
                answer.stop = StopReason::ToolUse;
            } else {
                answer.output = action.get("final").cloned();
            }
        }
        Ok(answer)
    }
}

fn classify(message: &str) -> ProviderError {
    let lower = message.to_lowercase();
    if UNAVAILABLE.iter().any(|w| lower.contains(w)) {
        ProviderError::Unavailable {
            retry_after: None,
            message: message.to_string(),
        }
    } else {
        ProviderError::Failed(message.to_string())
    }
}

impl Provider for ClaudeCode {
    fn kind(&self) -> &'static str {
        "claude-code"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            structured_output: true,
            tools: true,
            prompt_caching: false,
            effort: true,
        }
    }

    fn is_notional(&self) -> bool {
        true
    }

    fn call(&self, request: &Request, cancel: &Cancel) -> Result<Answer, ProviderError> {
        let mut child = self.command(request).spawn().map_err(|e| {
            ProviderError::Failed(format!("cannot start {}: {e}", self.command.display()))
        })?;
        if let Some(mut stdin) = child.stdin.take() {
            // A command that exits before reading its input is reported by its own output.
            let _ = stdin.write_all(transcript(&request.prompt).as_bytes());
        }
        let mut stdout = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut buf = String::new();
            if let Some(s) = stdout.as_mut() {
                let _ = s.read_to_string(&mut buf);
            }
            buf
        });
        let deadline = request.timeout.map(|t| Instant::now() + t);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {}
                Err(e) => return Err(ProviderError::Failed(e.to_string())),
            }
            if cancel.is_cancelled() || deadline.is_some_and(|d| Instant::now() >= d) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ProviderError::Timeout);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let text = reader.join().unwrap_or_default();
        let value: Value = serde_json::from_str(text.trim()).map_err(|_| {
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = e.read_to_string(&mut err);
            }
            classify(if err.trim().is_empty() {
                "the command gave no answer"
            } else {
                err.trim()
            })
        })?;
        Self::read(request, &value)
    }
}
