//! Providers: the ways a call reaches a model (FS-MODEL-08…14). Every provider is synchronous; the
//! runner runs each call on its own thread so a cancel never waits for it (FS-MODEL-29).

use std::path::PathBuf;
use std::time::Duration;

use sherpa_base::Cancel;

use crate::answer::Answer;
use crate::prompt::{Label, Prompt};

pub mod anthropic;
pub mod claude_code;
pub mod openai;
pub mod recorded;

pub use recorded::{Recording, StandIn};

/// One request to a provider.
#[derive(Clone, Debug)]
pub struct Request {
    /// The call's label.
    pub label: Label,
    /// The resolved model.
    pub model: String,
    /// The assembled prompt (effort and output token limit included).
    pub prompt: Prompt,
    /// The role's time limit.
    pub timeout: Option<Duration>,
}

/// Why a provider gave no answer.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum ProviderError {
    /// Rate limit, usage limit, overload, server error, no answer: retried (FS-MODEL-28).
    #[error("unavailable: {message}")]
    Unavailable {
        /// The server's retry-after.
        retry_after: Option<Duration>,
        /// What it said.
        message: String,
    },
    /// Any other refusal, with the provider's words.
    #[error("{0}")]
    Failed(String),
    /// The call ran past its time.
    #[error("timeout")]
    Timeout,
    /// A recording has no answer for the label.
    #[error("unrecorded")]
    Unrecorded,
}

/// What a provider kind can do (FS-MODEL-13).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent capabilities"
)]
pub struct Capabilities {
    /// Answers that follow a schema.
    pub structured_output: bool,
    /// Engine tools.
    pub tools: bool,
    /// Prompt caching marks.
    pub prompt_caching: bool,
    /// Effort is sent.
    pub effort: bool,
}

/// A way to reach models.
pub trait Provider: Send + Sync {
    /// The kind's name, for the run log.
    fn kind(&self) -> &'static str;
    /// Its capabilities.
    fn capabilities(&self) -> Capabilities;
    /// Whether it never reaches a real model (scripted, recorded): retry waits are then logged but
    /// not slept, and G0 does not bind it.
    fn is_simulated(&self) -> bool {
        false
    }
    /// Whether its cost is notional (the subscription, FS-MODEL-40).
    fn is_notional(&self) -> bool {
        false
    }
    /// Makes the call.
    ///
    /// # Errors
    ///
    /// [`ProviderError`] when there is no answer.
    fn call(&self, request: &Request, cancel: &Cancel) -> Result<Answer, ProviderError>;
    /// The labels of recorded answers no call used, at the end of a command.
    fn unused(&self) -> Vec<String> {
        Vec::new()
    }
}

/// A provider's connection values on this machine (FS-MODEL-09): never in the project.
#[derive(Clone, Debug, Default)]
pub struct ProviderSettings {
    /// The `claude` command.
    pub command: Option<PathBuf>,
    /// A server's address.
    pub base_url: Option<String>,
    /// A credential reference: `env:<NAME>` or `file:<path>`.
    pub credential: Option<String>,
    /// At most this many calls in flight to this provider.
    pub parallel_calls: Option<usize>,
}

/// Resolves a credential reference.
///
/// # Errors
///
/// The reason, when the reference does not resolve.
pub fn resolve_credential(reference: &str) -> Result<String, String> {
    if let Some(name) = reference.strip_prefix("env:") {
        std::env::var(name).map_err(|_| format!("the variable {name} is not set"))
    } else if let Some(path) = reference.strip_prefix("file:") {
        std::fs::read_to_string(path)
            .map(|s| s.trim().to_string())
            .map_err(|e| format!("cannot read the credential file: {e}"))
    } else {
        Err("a credential reference starts with env: or file:".into())
    }
}

/// The transcript of a prompt's messages as one text, each part marked (FS-MODEL-30).
#[must_use]
pub fn transcript(prompt: &Prompt) -> String {
    let mut out = String::new();
    for m in &prompt.messages {
        let who = match m.speaker {
            crate::prompt::Speaker::User => "[user]",
            crate::prompt::Speaker::Assistant => "[assistant]",
        };
        out.push_str(who);
        out.push('\n');
        for b in &m.blocks {
            out.push_str(&b.render());
            out.push('\n');
        }
        out.push('\n');
    }
    out.trim_end().to_string()
}
