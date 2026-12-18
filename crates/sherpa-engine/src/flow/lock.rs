//! One writer at a time (FS-FLOW-63, 01 FS-REC-16): every machine step and every act holds the
//! project's writer lock `.sherpa/lock` for its whole write, taken without waiting. A write that
//! finds another process holding it stops with exit 4 (`write/locked`) naming the holder. A
//! write running inside another write of the same thread (an act a step calls) is already
//! covered by the outer one's lock. Reads never take it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use sherpa_base::{Diagnostic, RuleId};
use sherpa_store::{Holder, StoreError, WriterLock};

use crate::interview::{Env, InterviewError};

/// The lock file, from the project's root.
pub const LOCK: &str = ".sherpa/lock";
/// Another process holds the writer lock (exit 4).
pub const LOCKED: RuleId = RuleId::new("write/locked");

thread_local! {
    /// The projects whose lock this thread holds.
    static HELD: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// The writer lock held for one write; dropping it releases the lock.
#[derive(Debug)]
pub struct Held {
    lock: Option<WriterLock>,
    root: PathBuf,
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(lock) = self.lock.take() {
            drop(lock);
            HELD.with(|h| h.borrow_mut().retain(|p| p != &self.root));
        }
    }
}

/// Takes the writer lock of `env`'s project for the write `doing` (for example
/// `flow.next CH-…`), unless this thread already holds it.
///
/// # Errors
///
/// `write/locked` (exit 4) naming the holder when another process writes; an I/O error.
pub fn hold(env: &Env<'_>, doing: impl Into<String>) -> Result<Held, InterviewError> {
    take(env.root, doing.into(), env.clock.now())
}

fn take(root: &Path, doing: String, since: sherpa_base::Timestamp) -> Result<Held, InterviewError> {
    let root = root.to_path_buf();
    if HELD.with(|h| h.borrow().contains(&root)) {
        return Ok(Held { lock: None, root });
    }
    let holder = Holder {
        pid: std::process::id(),
        doing,
        since,
    };
    match WriterLock::acquire(&root.join(LOCK), &holder) {
        Ok(lock) => {
            HELD.with(|h| h.borrow_mut().push(root.clone()));
            Ok(Held {
                lock: Some(lock),
                root,
            })
        }
        Err(StoreError::Locked(by)) => Err(InterviewError::Locked(Box::new(
            Diagnostic::error(LOCKED)
                .with("holder", by.to_string())
                .with("doing", by.doing),
        ))),
        Err(e) => Err(e.into()),
    }
}
