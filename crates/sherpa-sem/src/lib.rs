//! The reference interpreter (`docs/rewrite/spec/04-semantics.md`): scenarios, vectors, walks,
//! mutants, view trees, stored oracles, storyboards, sequence data and the Markdown view. Every output
//! is a pure function of the project snapshot (FS-SEM-01).

pub mod aim;
pub mod journeys;
pub mod markdown;
pub mod mutants;
pub mod oracle;
pub mod par;
pub mod program;
pub mod propose;
pub mod record;
pub mod run;
pub mod samples;
pub mod scenarios;
pub mod values;
pub mod vectors;
pub mod views;
pub mod walks;

pub use program::Program;
pub use record::{Action, Call, Failure, Message, Record, ViewEntry};
pub use run::{Drive, DriveStart, DriveStep, RunResult, ScriptAnswer, ValueSource};
