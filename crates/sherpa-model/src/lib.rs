//! Models: roles, tiers, providers, the runner, the call cache, run logs, redaction and cost
//! (spec 11). There is no budget of money or tokens anywhere (FS-MODEL-41).

pub mod answer;
pub mod config;
pub mod meter;
pub mod prompt;
pub mod prompts;
pub mod provider;
pub mod redact;
pub mod role;
pub mod runner;
pub mod stop;
pub mod store;

pub use answer::{Answer, StopReason, Usage, cost};
pub use config::{ModelConfig, ProviderKind, Resolved, same_model};
pub use prompt::{
    Block, DATA_RULE, Label, Message, Prompt, Speaker, SystemPart, ToolDecl, call_key,
};
pub use provider::{Provider, ProviderError, ProviderSettings, Recording, Request};
pub use role::{Effort, Gate, Role, Tier};
pub use runner::{
    Answered, Ask, Context, G0Bind, Providers, Runner, ToolHost, ToolOutput, Unbound, Unmeasured,
    attempts,
};
pub use stop::{Stop, StopKind};
pub use store::{CallCache, RunLog};
