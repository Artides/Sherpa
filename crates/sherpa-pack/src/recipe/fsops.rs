//! The file operations of recipe steps (FS-PACK-33): paths resolved lexically, folders walked in
//! a fixed order, symbolic links never followed.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// `text` as an absolute path: relative to `base` when it is not absolute, with `.` and `..`
/// resolved without reading the disk.
pub(super) fn normalize(base: &Path, text: &str) -> PathBuf {
    let joined = base.join(text);
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Every file under `path` (or `path` itself when it is a file), in ascending path order; nothing
/// when it does not exist. Symbolic links are skipped.
pub(super) fn walk(path: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => out.push(path.to_path_buf()),
        Ok(m) if m.is_dir() => walk_into(path, &mut out)?,
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    out.sort();
    Ok(out)
}

fn walk_into(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk_into(&entry.path(), out)?;
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
    Ok(())
}

/// Whether `needle` occurs in `hay`.
pub(super) fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// Copies a file or a folder whole to `to`, replacing what is there.
pub(super) fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    remove(to)?;
    if meta.is_dir() {
        fs::create_dir_all(to)?;
        for file in walk(from)? {
            let rel = file.strip_prefix(from).map_err(io::Error::other)?;
            let dest = to.join(rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&file, &dest)?;
        }
    } else {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(from, to)?;
    }
    Ok(())
}

/// Removes a file or a folder; nothing when it does not exist.
pub(super) fn remove(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Writes `bytes` to `path`, creating its folders.
pub(super) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)
}
