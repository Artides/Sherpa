//! The call cache and run logs (FS-MODEL-24, 36, 37).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sherpa_base::{Clock, Hash, Timestamp};

use crate::answer::{Answer, Usage};

/// One accepted answer, kept under its call key.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct CacheEntry {
    /// The answer.
    pub answer: Answer,
    /// Its usage, as counted when it was accepted.
    pub usage: Usage,
}

/// The call cache: one machine file per accepted answer.
#[derive(Clone, Debug)]
pub struct CallCache {
    dir: PathBuf,
}

impl CallCache {
    /// The cache in `dir` (`.sherpa/cache/calls/`).
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, key: Hash) -> PathBuf {
        self.dir.join(format!("{key}.json"))
    }

    /// The entry for `key`; an entry that cannot be read is absent (FS-MODEL-24).
    // spec: FS-MODEL-24
    #[must_use]
    pub fn get(&self, key: Hash) -> Option<CacheEntry> {
        let bytes = fs::read(self.path(key)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Keeps `entry` under `key`.
    ///
    /// # Errors
    ///
    /// The store's error when the file cannot be written.
    pub fn put(&self, key: Hash, entry: &CacheEntry) -> Result<(), sherpa_store::StoreError> {
        let bytes = serde_json::to_vec(entry).unwrap_or_default();
        sherpa_store::write_atomic(&self.path(key), &bytes)
    }
}

/// A run's log of typed entries (FS-MODEL-36). Entries hold hashes, never prompt or answer texts.
pub struct RunLog {
    path: PathBuf,
    file: sherpa_store::Appender,
    run: String,
    seq: Mutex<u64>,
    clock: Box<dyn Clock + Send + Sync>,
}

impl std::fmt::Debug for RunLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunLog")
            .field("path", &self.path)
            .field("run", &self.run)
            .finish_non_exhaustive()
    }
}

/// The kinds this area writes; other areas add theirs to the same envelope.
pub const KINDS: [&str; 5] = ["call", "retry", "stop", "tool", "recording-unused"];

impl RunLog {
    /// The log of run `run` at `path`, continuing its `seq` when it exists.
    #[must_use]
    pub fn open(
        path: impl Into<PathBuf>,
        run: impl Into<String>,
        clock: Box<dyn Clock + Send + Sync>,
    ) -> Self {
        let path = path.into();
        let seq = fs::read_to_string(&path).map_or(0, |t| {
            t.lines().filter(|l| !l.trim().is_empty()).count() as u64
        });
        Self {
            file: sherpa_store::Appender::new(&path),
            path,
            run: run.into(),
            seq: Mutex::new(seq),
            clock,
        }
    }

    /// The file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends one entry of `kind` with `fields`.
    ///
    /// # Errors
    ///
    /// The store's error when the line cannot be appended.
    pub fn append(
        &self,
        kind: &str,
        fields: Map<String, Value>,
    ) -> Result<(), sherpa_store::StoreError> {
        let mut seq = self
            .seq
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *seq += 1;
        let mut entry = Map::new();
        entry.insert("at".into(), Value::String(self.clock.now().to_string()));
        entry.insert("run".into(), Value::String(self.run.clone()));
        entry.insert("seq".into(), Value::from(*seq));
        entry.insert("kind".into(), Value::String(kind.into()));
        entry.extend(fields);
        self.file.append(&Value::Object(entry))
    }

    /// Every entry of the log, skipping lines that are not entries.
    #[must_use]
    pub fn entries(path: &Path) -> Vec<Map<String, Value>> {
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter_map(|v| match v {
                Value::Object(m) if m.get("kind").is_some_and(Value::is_string) => Some(m),
                _ => None,
            })
            .collect()
    }
}

/// When an entry was written.
#[must_use]
pub fn at(entry: &Map<String, Value>) -> Option<Timestamp> {
    entry.get("at")?.as_str()?.parse().ok()
}
