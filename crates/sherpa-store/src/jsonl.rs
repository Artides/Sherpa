//! Append-only logs, one canonical JSON value (RFC 8785) per line. A line torn by a crash is cut before the next append and
//! ignored by readers.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::StoreError;

/// Appends `value` as one line to the log at `path`, creating the log and its folders if needed.
/// If the log ends with a torn line (no final newline), the torn part is cut first. The line is flushed
/// to disk before this returns.
///
/// # Errors
///
/// [`StoreError::NotCanonical`] when the value has no canonical JSON form; [`StoreError::Io`] when the file cannot be
/// opened, cut, written or flushed.
pub fn append_line<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    let line = line_of(path, value)?;
    let mut file = open_for_append(path)?;
    write_line(&mut file, path, &line)
}

/// One log kept open between appends: what [`append_line`] does, without opening the file again
/// for every line. Each append still goes to the file the path names now: when the file was
/// replaced or removed since the last append, the new one is opened (and its torn tail cut).
#[derive(Debug)]
pub struct Appender {
    path: PathBuf,
    open: Mutex<Option<(File, Option<Identity>)>>,
}

/// What tells one file from another at the same path.
type Identity = (u64, u64);

#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as on platforms where a file has no identity"
)]
fn identity(meta: &fs::Metadata) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    Some((meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
fn identity(_: &fs::Metadata) -> Option<Identity> {
    None
}

impl Appender {
    /// The log at `path`; nothing is opened until the first append.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            open: Mutex::new(None),
        }
    }

    /// The file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends `value` as one line, as [`append_line`] does.
    ///
    /// # Errors
    ///
    /// As [`append_line`].
    pub fn append<T: Serialize>(&self, value: &T) -> Result<(), StoreError> {
        let line = line_of(&self.path, value)?;
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let now = fs::metadata(&self.path).ok().and_then(|m| identity(&m));
        let same = matches!(&*open, Some((_, Some(id))) if now == Some(*id));
        if !same {
            let file = open_for_append(&self.path)?;
            let id = file.metadata().ok().and_then(|m| identity(&m));
            *open = Some((file, id));
        }
        match open.as_mut() {
            Some((file, _)) => write_line(file, &self.path, &line),
            None => Ok(()),
        }
    }
}

fn line_of<T: Serialize>(path: &Path, value: &T) -> Result<Vec<u8>, StoreError> {
    let mut line =
        sherpa_base::to_canonical_bytes(value).map_err(|source| StoreError::NotCanonical {
            path: path.to_owned(),
            source,
        })?;
    line.push(b'\n');
    Ok(line)
}

fn open_for_append(path: &Path) -> Result<File, StoreError> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(StoreError::io("create folder", parent))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)
        .map_err(StoreError::io("open", path))?;
    cut_torn_tail(&mut file, path)?;
    Ok(file)
}

fn write_line(file: &mut File, path: &Path, line: &[u8]) -> Result<(), StoreError> {
    file.write_all(line)
        .map_err(StoreError::io("append to", path))?;
    crate::flush::data(file).map_err(StoreError::io("flush", path))
}

/// Every complete line of the log at `path`, decoded. A missing log has no lines; a torn last line is
/// ignored.
///
/// # Errors
///
/// [`StoreError::Io`] when the file cannot be read; [`StoreError::Json`] when a complete line is not a
/// valid value, with its line number.
pub fn read_lines<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, StoreError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(StoreError::io("read", path)(e)),
    };
    let complete = bytes
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(&bytes[..0], |end| &bytes[..=end]);
    complete
        .split(|&b| b == b'\n')
        .enumerate()
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| {
            serde_json::from_slice(line).map_err(|source| StoreError::Json {
                path: path.to_owned(),
                line: index + 1,
                source,
            })
        })
        .collect()
}

fn cut_torn_tail(file: &mut File, path: &Path) -> Result<(), StoreError> {
    // Only the last byte says whether the tail is torn; the whole log is read only when it is.
    let len = file.metadata().map_err(StoreError::io("read", path))?.len();
    if len == 0 {
        return Ok(());
    }
    let mut last = [0_u8; 1];
    file.seek(SeekFrom::Start(len - 1))
        .and_then(|_| file.read_exact(&mut last))
        .map_err(StoreError::io("read", path))?;
    if last[0] == b'\n' {
        return Ok(());
    }
    let bytes = fs::read(path).map_err(StoreError::io("read", path))?;
    let keep = bytes
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |end| end + 1);
    file.set_len(keep as u64)
        .map_err(StoreError::io("cut torn line of", path))?;
    file.seek(SeekFrom::End(0))
        .map_err(StoreError::io("seek", path))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Entry {
        n: u32,
    }

    // spec: FS-REC-09
    #[test]
    fn appends_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("runs/log.jsonl");
        assert_eq!(read_lines::<Entry>(&log).unwrap(), Vec::<Entry>::new());
        for n in 1..=3 {
            append_line(&log, &Entry { n }).unwrap();
        }
        assert_eq!(
            read_lines::<Entry>(&log).unwrap(),
            vec![Entry { n: 1 }, Entry { n: 2 }, Entry { n: 3 }]
        );
    }

    // spec: FS-REC-09
    #[test]
    fn a_torn_line_is_ignored_then_cut() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.jsonl");
        append_line(&log, &Entry { n: 1 }).unwrap();
        let mut f = OpenOptions::new().append(true).open(&log).unwrap();
        f.write_all(b"{\"n\": 2").unwrap();
        drop(f);
        assert_eq!(read_lines::<Entry>(&log).unwrap(), vec![Entry { n: 1 }]);
        append_line(&log, &Entry { n: 3 }).unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "{\"n\":1}\n{\"n\":3}\n");
    }

    // spec: FS-REC-09
    #[test]
    fn an_appender_follows_the_file_the_path_names() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("runs/log.jsonl");
        let appender = Appender::new(&log);
        appender.append(&Entry { n: 1 }).unwrap();
        appender.append(&Entry { n: 2 }).unwrap();
        // Replaced by another file, then removed: each append goes to the file there now.
        fs::write(dir.path().join("other"), "{\"n\":9}\n{\"n\": 10").unwrap();
        fs::rename(dir.path().join("other"), &log).unwrap();
        appender.append(&Entry { n: 3 }).unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "{\"n\":9}\n{\"n\":3}\n");
        fs::remove_file(&log).unwrap();
        appender.append(&Entry { n: 4 }).unwrap();
        assert_eq!(read_lines::<Entry>(&log).unwrap(), vec![Entry { n: 4 }]);
    }

    #[test]
    fn a_bad_complete_line_names_its_line() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log.jsonl");
        fs::write(&log, "{\"n\":1}\nnot json\n").unwrap();
        match read_lines::<Entry>(&log) {
            Err(StoreError::Json { line, .. }) => assert_eq!(line, 2),
            other => panic!("expected a JSON error, got {other:?}"),
        }
    }
}
