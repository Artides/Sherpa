//! Running external programs: Xcode, Gradle, git, `ssh-keygen`.
//!
//! A program runs with no shell, in its own process group, with a time limit; a timeout or a person's
//! cancel stops the whole group (`SIGTERM`, then `SIGKILL`). The engine sees only the [`ToolRunner`]
//! trait, so tests replay recorded outcomes and a shadow run records real ones.

mod call;
mod places;
mod process;
mod recorded;

pub use call::{Exit, SECRET, Secrets, ToolCall, ToolOutcome};
pub use places::{Placed, Places};
pub use process::ProcessRunner;
pub use recorded::{Recorder, Recording, Replay};

use sherpa_base::Cancel;

/// Why a program could not be run. A program that ran and failed is not an error: its [`ToolOutcome`]
/// says how it ended.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// The program could not be started (not installed, not executable).
    #[error("could not start {program}: {source}")]
    Start {
        /// The program.
        program: String,
        /// The system's error.
        #[source]
        source: std::io::Error,
    },
    /// Waiting for, reading from or stopping the program failed.
    #[error("while running {program}: {source}")]
    Io {
        /// The program.
        program: String,
        /// The system's error.
        #[source]
        source: std::io::Error,
    },
    /// A replay has no recorded outcome for this call.
    #[error("no recorded outcome for `{0}`")]
    Unrecorded(String),
    /// The recording or the exec log could not be read or written.
    #[error(transparent)]
    Store(#[from] sherpa_store::StoreError),
}

/// Runs programs. Implementations: [`ProcessRunner`] (real programs), [`Replay`] (recorded outcomes),
/// [`Recorder`] (runs another runner and records what it returns).
pub trait ToolRunner: Send + Sync {
    /// Runs `call` to the end, to its time limit, or until `cancel` is set.
    ///
    /// # Errors
    ///
    /// [`ToolError`] when the program cannot be run at all.
    fn run(&self, call: &ToolCall, cancel: &Cancel) -> Result<ToolOutcome, ToolError>;
}
