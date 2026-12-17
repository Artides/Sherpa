//! The person's settings folder (13 FS-REL-03, FS-REL-09, FS-REL-21): outside every project,
//! `$SHERPA_HOME` or `~/.config/sherpa/`, holding the person's values, secret references, the
//! signing key's path and the trusted roots (`settings.yaml`), this machine's values for every
//! project (`machine.yaml`) and for one project (`projects/<project key>.yaml`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use sherpa_base::Hash;
use sherpa_pack::settings::Values;

use super::ReleaseError;
use super::config::values_at;

/// The person's settings, under the folder.
pub const PERSON: &str = "settings.yaml";
/// This machine's values for every project.
pub const MACHINE: &str = "machine.yaml";

/// The settings folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    /// Its path.
    pub dir: PathBuf,
    /// Whether `$SHERPA_HOME` named it explicitly (FS-REL-22).
    pub explicit: bool,
}

/// The project key of the project at `root` (FS-REL-09): the first 12 hex digits of the SHA-256
/// of the absolute path of its main working tree, so every worktree shares it.
#[must_use]
pub fn project_key(root: &Path) -> String {
    let main = main_tree(root);
    Hash::of_bytes(main.to_string_lossy().as_bytes()).short(12)
}

/// The main working tree of the git repository holding `root`, or `root` outside git. A worktree's
/// `.git` file names `<main>/.git/worktrees/<name>`.
#[must_use]
pub fn main_tree(root: &Path) -> PathBuf {
    let abs = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
    let mut dir = Some(abs.as_path());
    while let Some(d) = dir {
        let git = d.join(".git");
        if git.is_dir() {
            return d.to_owned();
        }
        if git.is_file() {
            let target = std::fs::read_to_string(&git).ok().and_then(|t| {
                let path = PathBuf::from(t.trim().strip_prefix("gitdir:")?.trim());
                let path = if path.is_absolute() {
                    path
                } else {
                    d.join(path)
                };
                // <main>/.git/worktrees/<name>
                let dot_git = path.parent()?.parent()?;
                (dot_git.file_name()? == ".git").then(|| dot_git.parent().map(Path::to_owned))?
            });
            return target.map_or_else(|| d.to_owned(), |m| std::fs::canonicalize(&m).unwrap_or(m));
        }
        dir = d.parent();
    }
    abs
}

impl Home {
    /// The folder `$SHERPA_HOME` names, else `$HOME/.config/sherpa`.
    #[must_use]
    pub fn from_env(env: &BTreeMap<String, String>) -> Option<Self> {
        if let Some(h) = env.get("SHERPA_HOME").filter(|h| !h.is_empty()) {
            return Some(Self {
                dir: PathBuf::from(h),
                explicit: true,
            });
        }
        env.get("HOME").map(|h| Self {
            dir: PathBuf::from(h).join(".config/sherpa"),
            explicit: false,
        })
    }

    /// The folder at `dir`, named explicitly.
    #[must_use]
    pub fn at(dir: &Path) -> Self {
        Self {
            dir: dir.to_owned(),
            explicit: true,
        }
    }

    /// The project machine file of the project at `root`, relative to the folder.
    #[must_use]
    pub fn project_file(root: &Path) -> String {
        format!("projects/{}.yaml", project_key(root))
    }

    /// The YAML file `rel` of the folder, as JSON.
    #[must_use]
    pub fn read(&self, rel: &str) -> Value {
        super::config::read_value(&self.dir, rel)
    }

    /// `targets.<target>` of the file `rel`.
    #[must_use]
    pub fn targets(&self, rel: &str, target: &str) -> Values {
        values_at(&self.read(rel), "targets", target)
    }

    /// `secrets.<target>` of the person's settings.
    #[must_use]
    pub fn secrets(&self, target: &str) -> Values {
        values_at(&self.read(PERSON), "secrets", target)
    }

    /// The person's trusted roots (FS-REL-21): `trustedRoots`, and `SHERPA_TRUSTED_ROOTS`
    /// (comma-separated).
    #[must_use]
    pub fn trusted_roots(&self, env: &BTreeMap<String, String>) -> Vec<String> {
        let mut out: Vec<String> = self
            .read(PERSON)
            .get("trustedRoots")
            .and_then(Value::as_array)
            .map_or_default(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            });
        if let Some(e) = env.get("SHERPA_TRUSTED_ROOTS") {
            out.extend(
                e.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
            );
        }
        out
    }

    /// `signing.key` of the person's settings.
    #[must_use]
    pub fn signing_key(&self) -> Option<PathBuf> {
        self.read(PERSON)
            .get("signing")
            .and_then(|s| s.get("key"))
            .and_then(Value::as_str)
            .map(PathBuf::from)
    }

    /// Sets `value` at `path` (keys from the top) in the file `rel`, or removes it when `value`
    /// is `None`; the file is written whole. Only a person's command writes here.
    ///
    /// # Errors
    ///
    /// [`ReleaseError`] when the file cannot be encoded or written.
    pub fn set(&self, rel: &str, path: &[&str], value: Option<Value>) -> Result<(), ReleaseError> {
        let mut doc = self.read(rel);
        set_in(&mut doc, path, value);
        let text = sherpa_text::to_yaml(&doc)?;
        sherpa_store::write_atomic(&self.dir.join(rel), text.as_bytes())?;
        Ok(())
    }
}

/// Sets `value` at `path` in `doc`, making objects along the way; removes it when `None`.
pub fn set_in(doc: &mut Value, path: &[&str], value: Option<Value>) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    if !doc.is_object() {
        *doc = Value::Object(Map::new());
    }
    let mut at = doc;
    for p in parents {
        let Value::Object(m) = at else { return };
        let next = m
            .entry((*p).to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !next.is_object() {
            *next = Value::Object(Map::new());
        }
        at = next;
    }
    if let Value::Object(m) = at {
        match value {
            Some(v) => {
                m.insert((*last).to_owned(), v);
            }
            None => {
                m.remove(*last);
            }
        }
    }
}
