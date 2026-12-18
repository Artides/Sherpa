//! The project folder `.sherpa/`: whole-file atomic writes, append-only JSONL logs, and the lock that
//! lets one writer at a time change a project.
//!
//! Readers never take the lock and never write. A process killed at any point leaves every file either
//! as it was or as it was meant to become, never half written.

pub mod apply;
mod atomic;
pub mod flush;
mod jsonl;
mod lock;
pub mod secrets;

use std::io;
use std::path::PathBuf;

pub use apply::{Change, apply};
pub use atomic::write_atomic;
pub use jsonl::{Appender, append_line, read_lines};
pub use lock::{Holder, WriterLock};

/// Why a store operation failed.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The file system refused.
    #[error("{action} {path}: {source}")]
    Io {
        /// What the store was doing.
        action: &'static str,
        /// The file or folder concerned.
        path: PathBuf,
        /// The system's error.
        #[source]
        source: io::Error,
    },
    /// A record could not be encoded or decoded.
    #[error("{path}, line {line}: {source}")]
    Json {
        /// The file concerned.
        path: PathBuf,
        /// The 1-based line of a JSONL file, or 0 for a whole file.
        line: usize,
        /// The decoder's error.
        #[source]
        source: serde_json::Error,
    },
    /// A value has no canonical JSON form (RFC 8785), so it cannot be logged.
    #[error("cannot log a value to {path}: {source}")]
    NotCanonical {
        /// The log concerned.
        path: PathBuf,
        /// Why.
        #[source]
        source: sherpa_base::CanonicalError,
    },
    /// Another process is writing to the project.
    #[error("the project is being changed by another process ({0})")]
    Locked(Holder),
    /// The bytes hold a known secret's value or a private key's armour (`secret/in-record`, 13
    /// FS-REL-14): nothing was written.
    #[error("{0} would hold a secret; nothing was written")]
    SecretInRecord(PathBuf),
}

impl StoreError {
    pub(crate) fn io(
        action: &'static str,
        path: impl Into<PathBuf>,
    ) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io {
            action,
            path,
            source,
        }
    }
}
