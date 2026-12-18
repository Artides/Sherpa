//! One writer at a time: an advisory lock on a file, held for as long as the writer lives. The kernel
//! releases it when the holder exits or is killed, so a dead writer never blocks the next one.

use std::fmt;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sherpa_base::Timestamp;

use crate::StoreError;

/// Who holds the lock, written inside the lock file so a refused writer can say who is writing.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Holder {
    /// The holder's process ID.
    pub pid: u32,
    /// What the holder is doing, for example `flow next CH-…`.
    pub doing: String,
    /// When it took the lock.
    pub since: Timestamp,
}

impl fmt::Display for Holder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "process {} is doing `{}` since {}",
            self.pid, self.doing, self.since
        )
    }
}

/// The writer's lock on a project. Dropping it releases the lock.
#[derive(Debug)]
pub struct WriterLock {
    file: File,
    path: PathBuf,
}

impl WriterLock {
    /// Takes the lock at `path` for `holder`, without waiting.
    ///
    /// # Errors
    ///
    /// [`StoreError::Locked`] with the current holder when another process holds the lock;
    /// [`StoreError::Io`] when the lock file cannot be opened or written.
    pub fn acquire(path: &Path, holder: &Holder) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(StoreError::io("create folder", parent))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .map_err(StoreError::io("open", path))?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(StoreError::Locked(Self::read_holder(path, holder.since)));
            }
            Err(TryLockError::Error(e)) => return Err(StoreError::io("lock", path)(e)),
        }
        let record = serde_json::to_vec(holder).map_err(|source| StoreError::Json {
            path: path.to_owned(),
            line: 0,
            source,
        })?;
        file.set_len(0).map_err(StoreError::io("clear", path))?;
        file.seek(SeekFrom::Start(0))
            .map_err(StoreError::io("seek", path))?;
        file.write_all(&record)
            .map_err(StoreError::io("write", path))?;
        crate::flush::data(&file).map_err(StoreError::io("flush", path))?;
        Ok(Self {
            file,
            path: path.to_owned(),
        })
    }

    /// The path of the lock file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The holder recorded in the lock file. When the record cannot be read (the holder is writing it
    /// at this very moment), an unknown holder is reported.
    fn read_holder(path: &Path, now: Timestamp) -> Holder {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| Holder {
                pid: 0,
                doing: "unknown".to_owned(),
                since: now,
            })
    }
}

impl Drop for WriterLock {
    fn drop(&mut self) {
        let _ = self.file.set_len(0);
        let _ = self.file.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holder(doing: &str) -> Holder {
        Holder {
            pid: std::process::id(),
            doing: doing.to_owned(),
            since: "2026-12-16T10:00:00Z".parse().unwrap(),
        }
    }

    // spec: FS-REC-16, FS-PRIN-15
    #[test]
    fn a_second_writer_is_refused_with_the_holder_named() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".sherpa/lock");
        let first = WriterLock::acquire(&path, &holder("flow next CH-1")).unwrap();
        match WriterLock::acquire(&path, &holder("ir check")) {
            Err(StoreError::Locked(h)) => assert_eq!(h.doing, "flow next CH-1"),
            other => panic!("expected Locked, got {other:?}"),
        }
        drop(first);
        let again = WriterLock::acquire(&path, &holder("ir check")).unwrap();
        assert_eq!(again.path(), path);
    }

    #[cfg(unix)]
    // spec: FS-REC-16
    #[test]
    fn a_killed_holder_never_blocks() {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lock");
        std::fs::write(&path, b"").unwrap();
        // Another process takes the same advisory lock, then is killed.
        let Ok(mut child) = Command::new("python3")
            .args(["-c", "import fcntl,sys,time; f=open(sys.argv[1],'a'); fcntl.flock(f, fcntl.LOCK_EX); print('held', flush=True); time.sleep(60)"])
            .arg(&path)
            .stdout(Stdio::piped())
            .spawn()
        else {
            eprintln!("python3 is not available; skipped");
            return;
        };
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert!(matches!(
            WriterLock::acquire(&path, &holder("x")),
            Err(StoreError::Locked(_))
        ));
        child.kill().unwrap();
        child.wait().unwrap();
        WriterLock::acquire(&path, &holder("x")).unwrap();
    }
}
