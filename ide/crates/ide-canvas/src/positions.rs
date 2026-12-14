//! Where a person moved screens at the feature level, kept **outside the project** (plan 7.7): the IDE's data folder,
//! keyed by project root and IR id, because the IDE writes no project file. A project-level sidecar is a follow-up (F-24).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Pt;

fn key(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))[..24].to_string()
}

pub struct Positions {
    dir: PathBuf,
}

impl Positions {
    pub fn new(data: &Path, project: &Path) -> Self {
        Self { dir: data.join("storyboard").join(key(&project.to_string_lossy())) }
    }

    fn file(&self, ir: &str) -> PathBuf {
        self.dir.join(format!("{}.json", key(ir)))
    }

    /// The moved screens of one feature, by screen ID; empty when none was moved or the file cannot be read.
    pub fn get(&self, ir: &str) -> BTreeMap<String, Pt> {
        let Ok(text) = std::fs::read_to_string(self.file(ir)) else { return BTreeMap::new() };
        let raw: BTreeMap<String, [f32; 2]> = serde_json::from_str(&text).unwrap_or_default();
        raw.into_iter().map(|(k, [x, y])| (k, Pt::new(x, y))).collect()
    }

    /// Keeps one screen's new top-left corner; written to a new file, then renamed.
    pub fn set(&self, ir: &str, screen: &str, at: Pt) -> std::io::Result<()> {
        let mut all = self.get(ir);
        all.insert(screen.to_string(), at);
        self.write(ir, &all)
    }

    /// Forgets every move of one feature (Reset layout).
    pub fn reset(&self, ir: &str) -> std::io::Result<()> {
        match std::fs::remove_file(self.file(ir)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn write(&self, ir: &str, all: &BTreeMap<String, Pt>) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let raw: BTreeMap<&String, [f32; 2]> = all.iter().map(|(k, p)| (k, [p.x, p.y])).collect();
        let file = self.file(ir);
        let partial = file.with_extension("partial");
        std::fs::write(&partial, serde_json::to_string(&raw).map_err(std::io::Error::other)?)?;
        std::fs::rename(partial, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_are_kept_per_project_and_ir_outside_the_project() {
        let data = tempfile::tempdir().unwrap();
        let p = Positions::new(data.path(), Path::new("/projects/a"));
        p.set("notes.feature", "NoteList", Pt::new(10.0, 20.0)).unwrap();
        assert_eq!(p.get("notes.feature")["NoteList"], Pt::new(10.0, 20.0));
        assert!(Positions::new(data.path(), Path::new("/projects/b")).get("notes.feature").is_empty());
        assert!(p.get("other.feature").is_empty());
        p.reset("notes.feature").unwrap();
        assert!(p.get("notes.feature").is_empty());
    }
}
