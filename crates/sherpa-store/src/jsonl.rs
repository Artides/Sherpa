//! Append-only logs, one canonical JSON value (RFC 8785) per line. A line torn by a crash is cut before the next append and
//! ignored by readers.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::Path;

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
    let mut line =
        sherpa_base::to_canonical_bytes(value).map_err(|source| StoreError::NotCanonical {
            path: path.to_owned(),
            source,
        })?;
    line.push(b'\n');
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
    file.write_all(&line)
        .map_err(StoreError::io("append to", path))?;
    file.sync_data().map_err(StoreError::io("flush", path))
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
    let bytes = fs::read(path).map_err(StoreError::io("read", path))?;
    if bytes.last().is_none_or(|&b| b == b'\n') {
        return Ok(());
    }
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
