//! Scripted and recorded providers: answers by label, never a real model (FS-MODEL-14).

use std::sync::Mutex;

use serde::Deserialize;
use serde_json::Value;
use sherpa_base::Cancel;

use super::{Capabilities, Provider, ProviderError, Request};
use crate::answer::{Answer, StopReason, ToolRequest, Usage};

/// A computed answer for a call no recorded answer matches (in-process tests only).
pub type StandIn = Box<dyn Fn(&Request) -> Option<Answer> + Send + Sync>;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ToolCallSpec {
    name: String,
    #[serde(default)]
    input: Value,
}

/// One recorded answer.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Recorded {
    label: String,
    #[serde(default)]
    output: Option<Value>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    tool_calls: Vec<ToolCallSpec>,
    #[serde(default)]
    stop: Option<String>,
    #[serde(default)]
    usage: Option<Usage>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    unavailable: u32,
    #[serde(default)]
    repeat: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    answers: Vec<Recorded>,
}

impl Recorded {
    fn matches(&self, label: &str) -> bool {
        self.label
            .strip_suffix('*')
            .map_or(self.label == label, |prefix| label.starts_with(prefix))
    }

    fn answer(&self) -> Answer {
        let stop = match self.stop.as_deref() {
            Some("tool_use") => StopReason::ToolUse,
            Some("max_tokens") => StopReason::MaxTokens,
            Some("refusal") => StopReason::Refusal,
            _ if !self.tool_calls.is_empty() => StopReason::ToolUse,
            _ => StopReason::End,
        };
        Answer {
            text: self.text.clone().unwrap_or_default(),
            output: self.output.clone(),
            tool_calls: self
                .tool_calls
                .iter()
                .enumerate()
                .map(|(i, t)| ToolRequest {
                    id: format!("t{}", i + 1),
                    name: t.name.clone(),
                    input: t.input.clone(),
                })
                .collect(),
            stop,
            usage: self.usage,
            model: self.model.clone(),
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct State {
    used: bool,
    unavailable_left: u32,
}

/// A recording: answers in order, each used once unless it repeats, plus an optional stand-in.
pub struct Recording {
    answers: Vec<Recorded>,
    state: Mutex<Vec<State>>,
    stand_in: Option<StandIn>,
}

impl std::fmt::Debug for Recording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recording")
            .field("answers", &self.answers.len())
            .finish_non_exhaustive()
    }
}

/// A recording file that cannot be read.
#[derive(Debug, thiserror::Error)]
#[error("the recording {file} cannot be read: {reason}")]
pub struct RecordingError {
    /// The file.
    pub file: String,
    /// Why.
    pub reason: String,
}

impl Recording {
    /// The recording in YAML `text` (`answers: [...]`).
    ///
    /// # Errors
    ///
    /// [`RecordingError`] when the text is not a recording.
    pub fn parse(text: &str, file: &str) -> Result<Self, RecordingError> {
        let source = sherpa_text::read(text, file);
        let err = |reason: String| RecordingError {
            file: file.to_string(),
            reason,
        };
        if let Some(d) = source.diagnostics.first() {
            return Err(err(d.rule.to_string()));
        }
        let value = source.root.map_or(Value::Null, |n| n.to_json());
        let parsed: File = serde_json::from_value(value).map_err(|e| err(e.to_string()))?;
        Ok(Self::new(parsed.answers))
    }

    /// The recording in the file at `path` (`SHERPA_RECORDING`).
    ///
    /// # Errors
    ///
    /// [`RecordingError`] when it cannot be read.
    pub fn load(path: &std::path::Path) -> Result<Self, RecordingError> {
        let file = path.display().to_string();
        let text = std::fs::read_to_string(path).map_err(|e| RecordingError {
            file: file.clone(),
            reason: e.to_string(),
        })?;
        Self::parse(&text, &file)
    }

    /// A scripted provider: these answers, in memory.
    #[must_use]
    pub fn new(answers: Vec<Recorded>) -> Self {
        let state = answers
            .iter()
            .map(|a| State {
                used: false,
                unavailable_left: a.unavailable,
            })
            .collect();
        Self {
            answers,
            state: Mutex::new(state),
            stand_in: None,
        }
    }

    /// The same, with a stand-in that answers what no recorded answer matches.
    #[must_use]
    pub fn with_stand_in(mut self, stand_in: StandIn) -> Self {
        self.stand_in = Some(stand_in);
        self
    }
}

impl Provider for Recording {
    fn kind(&self) -> &'static str {
        "recorded"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            structured_output: true,
            tools: true,
            prompt_caching: false,
            effort: true,
        }
    }

    fn is_simulated(&self) -> bool {
        true
    }

    // spec: FS-MODEL-14
    fn call(&self, request: &Request, _cancel: &Cancel) -> Result<Answer, ProviderError> {
        let label = request.label.as_str();
        let found = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut found = None;
            for (i, a) in self.answers.iter().enumerate() {
                if !a.matches(label) || (state[i].used && !a.repeat) {
                    continue;
                }
                if state[i].unavailable_left > 0 {
                    state[i].unavailable_left -= 1;
                    return Err(ProviderError::Unavailable {
                        retry_after: None,
                        message: "recorded unavailability".into(),
                    });
                }
                state[i].used = true;
                found = Some(a.answer());
                break;
            }
            found
        };
        found
            .or_else(|| self.stand_in.as_ref().and_then(|s| s(request)))
            .ok_or(ProviderError::Unrecorded)
    }

    fn unused(&self) -> Vec<String> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.answers
            .iter()
            .zip(state.iter())
            .filter(|(_, s)| !s.used)
            .map(|(a, _)| a.label.clone())
            .collect()
    }
}
