//! The engine's bytes of a generated file, kept when the person unlocks it (plan 7.6). The engine does not serve the bytes
//! it wrote (the lock has only their hash, F-04), and `HEAD` differs from them after an uncommitted `generate`, so the diff
//! of an edit is against this snapshot. Snapshots live in the IDE's data folder, never in the project.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::key_of;

/// What was known of the file when it was unlocked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// The path relative to the target's root.
    pub path: String,
    /// The path relative to the project's root.
    pub project_path: String,
    /// `file.read`'s version of the bytes kept.
    pub version: String,
    /// The engine's state of the unit when it was unlocked (`generate.plan`): `current` means these are the engine's bytes.
    pub state: String,
    pub text: String,
}

impl Snapshot {
    /// Whether the bytes kept are the engine's: otherwise the file was already drift when it was unlocked, and the diff
    /// is against bytes someone else already changed.
    pub fn is_engines(&self) -> bool {
        self.state == "current"
    }
}

/// The snapshots of one project, under `<data>/snapshots/<project key>/<target>/`.
pub struct Snapshots {
    folder: PathBuf,
}

impl Snapshots {
    pub fn new(data: &Path, project: &Path) -> Self {
        Self { folder: data.join("snapshots").join(key_of(&project.to_string_lossy())) }
    }

    fn file(&self, target: &str, path: &str) -> PathBuf {
        self.folder.join(target).join(format!("{}.json", key_of(path)))
    }

    /// Keeps a snapshot; an older one of the same file is kept instead, since its bytes are the engine's.
    pub fn take(&self, target: &str, snapshot: &Snapshot) -> io::Result<Snapshot> {
        if let Some(old) = self.get(target, &snapshot.path) {
            return Ok(old);
        }
        let file = self.file(target, &snapshot.path);
        fs::create_dir_all(file.parent().expect("a folder"))?;
        fs::write(&file, serde_json::to_vec_pretty(snapshot)?)?;
        Ok(snapshot.clone())
    }

    pub fn get(&self, target: &str, path: &str) -> Option<Snapshot> {
        let text = fs::read(self.file(target, path)).ok()?;
        serde_json::from_slice(&text).ok()
    }

    /// Every snapshot of a target, in path order.
    pub fn list(&self, target: &str) -> Vec<Snapshot> {
        let mut out: Vec<Snapshot> = fs::read_dir(self.folder.join(target))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| fs::read(e.path()).ok())
            .filter_map(|b| serde_json::from_slice(&b).ok())
            .collect();
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    pub fn forget(&self, target: &str, path: &str) -> io::Result<()> {
        match fs::remove_file(self.file(target, path)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    pub fn forget_target(&self, target: &str) -> io::Result<()> {
        match fs::remove_dir_all(self.folder.join(target)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(path: &str, text: &str) -> Snapshot {
        Snapshot {
            path: path.into(),
            project_path: format!("generated/ios/{path}"),
            version: "sha256:1".into(),
            state: "current".into(),
            text: text.into(),
        }
    }

    #[test]
    fn the_first_snapshot_of_a_file_is_kept() {
        let data = tempfile::tempdir().unwrap();
        let s = Snapshots::new(data.path(), Path::new("/p"));
        s.take("ios", &snap("A.swift", "engine")).unwrap();
        let again = s.take("ios", &snap("A.swift", "person")).unwrap();
        assert_eq!(again.text, "engine");
        s.take("ios", &snap("B.swift", "b")).unwrap();
        assert_eq!(s.list("ios").iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), vec!["A.swift", "B.swift"]);
        assert!(s.list("android").is_empty());
        s.forget("ios", "A.swift").unwrap();
        assert!(s.get("ios", "A.swift").is_none());
        s.forget_target("ios").unwrap();
        assert!(s.list("ios").is_empty());
        // Another project has its own.
        assert!(Snapshots::new(data.path(), Path::new("/q")).get("ios", "B.swift").is_none());
    }
}
