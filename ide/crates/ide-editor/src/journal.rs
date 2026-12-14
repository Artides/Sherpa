//! Crash safety (I5): the text of a buffer not yet saved, kept in the IDE's data folder as the person types, so that after
//! a kill or a crash the next window offers it back. The journal never writes the project: only an explicit Save does.
//! A buffer that was saved, discarded or recovered leaves the journal.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{key_of, version_of};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unsaved {
    /// The path relative to the project's root.
    pub path: String,
    /// The version of the file on disk when the person started typing.
    pub based_on: String,
    pub text: String,
    /// Seconds since the epoch.
    pub at: u64,
}

/// What the next window can do with an unsaved buffer it finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recovery {
    /// The file on disk is still what the person started from: the buffer can come back as it was.
    Clean(Unsaved),
    /// The file changed on disk since: the buffer comes back, and the person is told that Save would overwrite it.
    DiskMoved(Unsaved),
}

impl Recovery {
    pub fn unsaved(&self) -> &Unsaved {
        match self {
            Recovery::Clean(u) | Recovery::DiskMoved(u) => u,
        }
    }
}

/// The journal of one project, under `<data>/unsaved/<project key>/`.
pub struct Journal {
    folder: PathBuf,
}

impl Journal {
    pub fn new(data: &Path, project: &Path) -> Self {
        Self { folder: data.join("unsaved").join(key_of(&project.to_string_lossy())) }
    }

    fn file(&self, path: &str) -> PathBuf {
        self.folder.join(format!("{}.json", key_of(path)))
    }

    /// Keeps the buffer's text. Written whole to a new file, then renamed, so a kill mid-write leaves the last copy.
    pub fn keep(&self, path: &str, based_on: &str, text: &str) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let entry = Unsaved { path: path.into(), based_on: based_on.into(), text: text.into(), at };
        let file = self.file(path);
        let partial = file.with_extension("partial");
        fs::write(&partial, serde_json::to_vec(&entry)?)?;
        fs::rename(partial, file)
    }

    pub fn forget(&self, path: &str) -> io::Result<()> {
        match fs::remove_file(self.file(path)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    pub fn get(&self, path: &str) -> Option<Unsaved> {
        serde_json::from_slice(&fs::read(self.file(path)).ok()?).ok()
    }

    /// What can come back for a file whose bytes on disk are `disk`; nothing when the buffer equals the disk.
    pub fn recover(&self, path: &str, disk: &[u8]) -> Option<Recovery> {
        let unsaved = self.get(path)?;
        if unsaved.text.as_bytes() == disk {
            return None;
        }
        Some(if version_of(disk) == unsaved.based_on { Recovery::Clean(unsaved) } else { Recovery::DiskMoved(unsaved) })
    }

    /// Every unsaved buffer of the project, oldest first.
    pub fn all(&self) -> Vec<Unsaved> {
        let mut out: Vec<Unsaved> = fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| fs::read(e.path()).ok())
            .filter_map(|b| serde_json::from_slice(&b).ok())
            .collect();
        out.sort_by_key(|u| u.at);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_comes_back_after_the_process_is_gone() {
        let data = tempfile::tempdir().unwrap();
        let disk = b"let a = 1\n";
        {
            let journal = Journal::new(data.path(), Path::new("/p"));
            journal.keep("generated/ios/A.swift", &version_of(disk), "let a = 2\n").unwrap();
        }
        // A new process: a new journal over the same folder.
        let journal = Journal::new(data.path(), Path::new("/p"));
        assert_eq!(journal.all().len(), 1);
        match journal.recover("generated/ios/A.swift", disk) {
            Some(Recovery::Clean(u)) => assert_eq!(u.text, "let a = 2\n"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(journal.recover("generated/ios/A.swift", b"moved\n"), Some(Recovery::DiskMoved(_))));
        assert_eq!(journal.recover("generated/ios/A.swift", b"let a = 2\n"), None, "nothing to recover when saved");
        journal.forget("generated/ios/A.swift").unwrap();
        assert!(journal.all().is_empty());
    }
}
