//! Whole-file writes that a crash cannot tear.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::StoreError;

/// Replaces `path` with `bytes` atomically: the bytes go to a temporary file beside the target, are
/// flushed to disk, and the temporary file is renamed over the target; then the folder is flushed so the
/// rename itself survives a power loss. A reader sees the old content or the new, never a mix.
///
/// Missing parent folders are created.
///
/// # Errors
///
/// [`StoreError::Io`] when a folder cannot be created or a file cannot be written, flushed or renamed;
/// [`StoreError::SecretInRecord`] when the bytes hold a known secret (13 FS-REL-14). On error the target is unchanged and the temporary file is removed.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    if crate::secrets::holds_secret(bytes) {
        return Err(StoreError::SecretInRecord(path.to_owned()));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(StoreError::io("create folder", parent))?;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let temp = parent.join(format!(".{name}.{}.sherpa-tmp", std::process::id()));
    let written = (|| {
        let mut file = File::create(&temp).map_err(StoreError::io("create", &temp))?;
        file.write_all(bytes)
            .map_err(StoreError::io("write", &temp))?;
        crate::flush::all(&file).map_err(StoreError::io("flush", &temp))?;
        fs::rename(&temp, path).map_err(StoreError::io("rename onto", path))
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
        return written;
    }
    sync_folder(parent)
}

#[cfg(unix)]
fn sync_folder(folder: &Path) -> Result<(), StoreError> {
    File::open(folder)
        .and_then(|f| crate::flush::all(&f))
        .map_err(StoreError::io("flush folder", folder))
}

#[cfg(not(unix))]
fn sync_folder(_: &Path) -> Result<(), StoreError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: FS-REC-15
    #[test]
    fn replaces_whole_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a/b/record.yaml");
        write_atomic(&target, b"first\n").unwrap();
        write_atomic(&target, b"second\n").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second\n");
        let names: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("record.yaml")]);
    }

    // spec: FS-REC-15
    #[test]
    fn a_failed_write_leaves_the_target_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("record.yaml");
        write_atomic(&target, b"kept\n").unwrap();
        // A folder where the target's parent should be a file makes the rename fail.
        let blocked = dir.path().join("record.yaml/inner");
        assert!(write_atomic(&blocked, b"x").is_err());
        assert_eq!(fs::read(&target).unwrap(), b"kept\n");
    }
}
