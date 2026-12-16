//! Recorded outcomes: a shadow run records what real tools did; tests and CI replay it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sherpa_base::Cancel;

use crate::{ToolCall, ToolError, ToolOutcome, ToolRunner};

/// One recorded run: the call and what it did.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Recording {
    /// The call, compared whole when replaying.
    pub call: ToolCall,
    /// What it did.
    pub outcome: ToolOutcome,
}

/// Answers calls from a recording. Equal calls are answered in the order they were recorded; a call
/// that was never recorded is an error, never a real run.
#[derive(Debug)]
pub struct Replay {
    entries: Mutex<Vec<(Recording, bool)>>,
}

impl Replay {
    /// A replay of `recordings`.
    #[must_use]
    pub fn new(recordings: Vec<Recording>) -> Self {
        Self {
            entries: Mutex::new(recordings.into_iter().map(|r| (r, false)).collect()),
        }
    }

    /// A replay of the JSONL recording at `path`.
    ///
    /// # Errors
    ///
    /// [`ToolError::Store`] when the recording cannot be read.
    pub fn from_file(path: &Path) -> Result<Self, ToolError> {
        Ok(Self::new(sherpa_store::read_lines(path)?))
    }
}

impl ToolRunner for Replay {
    fn run(&self, call: &ToolCall, _: &Cancel) -> Result<ToolOutcome, ToolError> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = entries
            .iter_mut()
            .find(|(r, used)| !used && r.call == *call)
            .ok_or_else(|| ToolError::Unrecorded(call.to_string()))?;
        entry.1 = true;
        Ok(entry.0.outcome.clone())
    }
}

/// Runs calls on another runner and appends each call and outcome to a JSONL recording.
pub struct Recorder<R> {
    inner: R,
    path: PathBuf,
}

impl<R: ToolRunner> Recorder<R> {
    /// Records the calls `inner` runs into `path`.
    pub fn new(inner: R, path: impl Into<PathBuf>) -> Self {
        Self {
            inner,
            path: path.into(),
        }
    }
}

impl<R: ToolRunner> ToolRunner for Recorder<R> {
    fn run(&self, call: &ToolCall, cancel: &Cancel) -> Result<ToolOutcome, ToolError> {
        let outcome = self.inner.run(call, cancel)?;
        sherpa_store::append_line(
            &self.path,
            &Recording {
                call: call.clone(),
                outcome: outcome.clone(),
            },
        )?;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{Exit, ProcessRunner};

    #[cfg(unix)]
    #[test]
    fn a_recorded_run_replays_without_the_program() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("tools.jsonl");
        let call = ToolCall::new("sh", ["-c", "echo built"], Duration::from_secs(10)).in_folder("");
        let recorder = Recorder::new(ProcessRunner::new(dir.path()), &log);
        let real = recorder.run(&call, &Cancel::new()).unwrap();
        assert_eq!(real.exit, Exit::Code(0));

        let replay = Replay::from_file(&log).unwrap();
        assert_eq!(replay.run(&call, &Cancel::new()).unwrap(), real);
        // Each recorded run answers once.
        assert!(matches!(
            replay.run(&call, &Cancel::new()),
            Err(ToolError::Unrecorded(_))
        ));
        let other = ToolCall::new("sh", ["-c", "echo other"], Duration::from_secs(10));
        assert!(matches!(
            replay.run(&other, &Cancel::new()),
            Err(ToolError::Unrecorded(_))
        ));
    }
}
