//! Recorded outcomes: a shadow run records what real tools did; tests and CI replay it.
//!
//! A recording may be made on one machine and replayed on another (10-packs.md FS-PACK-37's
//! reading of 2026-12-18): the [`Recorder`] writes every machine value it is given (the home and
//! settings folders, the project's root, this machine's settings, SDK and tool paths) as its
//! placeholder, in the call and in what the program printed; the [`Replay`] given the replaying
//! machine's values writes the placeholders back before comparing, so a call that named a
//! simulator by its name on one machine matches the same call naming another machine's simulator.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sherpa_base::Cancel;

use crate::{Places, ToolCall, ToolError, ToolOutcome, ToolRunner};

/// One recorded run: the call and what it did.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Recording {
    /// The call, compared whole when replaying.
    pub call: ToolCall,
    /// What it did.
    pub outcome: ToolOutcome,
    /// The files it wrote that were too large to keep, by placeholder path: a replay cannot put
    /// them back (FS-PACK-37's reading of 2026-12-18).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
}

/// Answers calls from a recording. Equal calls are answered in the order they were recorded; a call
/// that was never recorded is an error, never a real run.
#[derive(Debug)]
pub struct Replay {
    entries: Mutex<Vec<(Recording, bool)>>,
    machine: Places,
}

impl Replay {
    /// A replay of `recordings`.
    #[must_use]
    pub fn new(recordings: Vec<Recording>) -> Self {
        Self {
            entries: Mutex::new(recordings.into_iter().map(|r| (r, false)).collect()),
            machine: Places::default(),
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

    /// The same replay on a machine whose values are `machine`: a recorded call's placeholders are
    /// written as this machine's values before it is compared, and so are those of the output it
    /// answers with.
    #[must_use]
    pub fn on_machine(mut self, machine: Places) -> Self {
        self.machine = machine;
        self
    }
}

impl ToolRunner for Replay {
    fn run(&self, call: &ToolCall, _: &Cancel) -> Result<ToolOutcome, ToolError> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Both sides with every placeholder written out: the call's own places (root, work
        // folder, cache) and this machine's values.
        let places = self.machine.merged(Places::of_call(call));
        let wanted = places.expand_call(call);
        let entry = entries
            .iter_mut()
            .find(|(r, used)| !used && places.expand_call(&r.call) == wanted)
            .ok_or_else(|| ToolError::Unrecorded(call.to_string()))?;
        entry.1 = true;
        let mut outcome = entry.0.outcome.clone();
        if !self.machine.is_empty() {
            outcome.stdout = self.machine.expand(&outcome.stdout);
            outcome.stderr = self.machine.expand(&outcome.stderr);
        }
        Ok(outcome)
    }
}

/// The largest file a recording keeps (FS-PACK-37's reading of 2026-12-18).
pub const KEPT_FILE: u64 = 1024 * 1024;

/// Runs calls on another runner and appends each call and outcome to a JSONL recording. Given the
/// machine's values, it writes them as placeholders (see the module's text) and keeps the files
/// the program wrote under the call's work folder and cache, up to [`KEPT_FILE`] each.
pub struct Recorder<R> {
    inner: R,
    path: PathBuf,
    machine: Places,
    lock: Mutex<()>,
}

impl<R: ToolRunner> Recorder<R> {
    /// Records the calls `inner` runs into `path`.
    pub fn new(inner: R, path: impl Into<PathBuf>) -> Self {
        Self {
            inner,
            path: path.into(),
            machine: Places::default(),
            lock: Mutex::new(()),
        }
    }

    /// The same recorder, which writes `machine`'s values as their placeholders.
    #[must_use]
    pub fn on_machine(mut self, machine: Places) -> Self {
        self.machine = machine;
        self
    }
}

/// Every file under `dir`, with its length and modification time.
fn listing(dir: &Path) -> BTreeMap<PathBuf, (u64, Option<std::time::SystemTime>)> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, (u64, Option<std::time::SystemTime>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.filter_map(Result::ok) {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                walk(&e.path(), out);
            } else {
                out.insert(e.path(), (meta.len(), meta.modified().ok()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, &mut out);
    out
}

/// The folders whose files a run may write and a replay puts back: the call's work folder and
/// cache (FS-PACK-37).
fn written_folders(call: &ToolCall) -> Vec<(String, PathBuf)> {
    Places::of_call(call)
        .iter()
        .filter(|(name, _)| [Places::WORK, Places::CACHE].contains(name))
        .map(|(name, path)| (name.to_owned(), PathBuf::from(path)))
        .collect()
}

impl<R: ToolRunner> ToolRunner for Recorder<R> {
    fn run(&self, call: &ToolCall, cancel: &Cancel) -> Result<ToolOutcome, ToolError> {
        let _one = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let folders = written_folders(call);
        let before: Vec<_> = folders.iter().map(|(_, dir)| listing(dir)).collect();
        let outcome = self.inner.run(call, cancel)?;
        let places = Places::of_call(call).merged(&self.machine);
        let mut kept = outcome.clone();
        let mut skipped = Vec::new();
        for ((name, dir), before) in folders.iter().zip(&before) {
            for (path, seen) in listing(dir) {
                if before.get(&path) == Some(&seen) {
                    continue;
                }
                let Ok(rel) = path.strip_prefix(dir) else {
                    continue;
                };
                let key = format!("{name}/{}", rel.to_string_lossy().replace('\\', "/"));
                if seen.0 > KEPT_FILE {
                    skipped.push(key);
                } else if let Ok(bytes) = std::fs::read(&path) {
                    kept.files.insert(key, bytes);
                }
            }
        }
        kept.stdout = places.portable(&outcome.stdout);
        kept.stderr = places.portable(&outcome.stderr);
        sherpa_store::append_line(
            &self.path,
            &Recording {
                call: self.machine.portable_call(call),
                outcome: kept,
                skipped,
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
