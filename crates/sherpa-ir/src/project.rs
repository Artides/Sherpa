//! A project snapshot: every IR file of `.sherpa/ir/`, working and frozen, loaded (FS-IR-02, FS-IR-05).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_text::Node;

use crate::load::load;
use crate::model::IrFile;
use crate::ops::{Log, OPS_DIR};
use crate::version::Version;

/// The folder of IR files, relative to the project root.
pub const IR_DIR: &str = ".sherpa/ir";
/// A file not at the path its ID names.
pub const PATH_RULE: &str = "ir/path";

/// One loaded, valid IR file.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Its path, relative to the project root.
    pub path: String,
    /// Its bytes.
    pub text: String,
    /// Its YAML tree.
    pub tree: Option<Node>,
    /// Its typed data.
    pub ir: IrFile,
    /// Its data as JSON.
    pub data: Value,
}

/// Every IR file of a project at one moment.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Working files by IR ID.
    pub working: BTreeMap<String, Entry>,
    /// Frozen copies by IR ID, then version.
    pub frozen: BTreeMap<String, BTreeMap<Version, Entry>>,
    /// Operation logs by IR ID (FS-IR-74).
    pub logs: BTreeMap<String, Log>,
    /// IR IDs whose working file did not load (FS-IR-05): present, but invalid.
    pub invalid: BTreeSet<String>,
    /// What loading found.
    pub diagnostics: Vec<Diagnostic>,
}

enum Place {
    Working(String),
    Frozen(String, String),
}

fn place(path: &str) -> Option<Place> {
    let rest = path.strip_prefix(IR_DIR)?.strip_prefix('/')?;
    if let Some(frozen) = rest.strip_prefix("frozen/") {
        let (id, file) = frozen.split_once('/')?;
        let version = file.strip_suffix(".yaml")?;
        return (!version.contains('/')).then(|| Place::Frozen(id.to_owned(), version.to_owned()));
    }
    let id = rest.strip_suffix(".yaml")?;
    (!id.contains('/')).then(|| Place::Working(id.to_owned()))
}

impl Snapshot {
    /// The snapshot of the given files (`path` relative to the project root, `text` its bytes). Paths
    /// outside `.sherpa/ir/` or not ending in `.yaml` are ignored.
    #[must_use]
    pub fn from_texts(files: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut snapshot = Self::default();
        for (path, text) in files {
            if let Some(id) = path
                .strip_prefix(OPS_DIR)
                .and_then(|r| r.strip_prefix('/'))
                .and_then(|r| r.strip_suffix(".jsonl"))
                .filter(|id| !id.contains('/'))
            {
                snapshot
                    .logs
                    .insert(id.to_owned(), Log::parse(path.clone(), &text));
                continue;
            }
            let Some(place) = place(&path) else { continue };
            let loaded = load(&text, &path);
            snapshot.diagnostics.extend(loaded.diagnostics);
            let Some(ir) = loaded.file else {
                if let Place::Working(id) = place {
                    snapshot.invalid.insert(id);
                }
                continue;
            };
            let Ok(data) = ir.to_json() else {
                continue;
            };
            let header = ir.header();
            let (expected_id, expected_version) = match &place {
                Place::Working(id) => (id.clone(), None),
                Place::Frozen(id, version) => (id.clone(), Some(version.clone())),
            };
            let span = |pointer: &str| {
                loaded
                    .tree
                    .as_ref()
                    .and_then(|t| t.at_pointer(pointer))
                    .map(|n| n.span)
            };
            if header.id != expected_id {
                snapshot.diagnostics.push(
                    Diagnostic::error(RuleId::new(PATH_RULE))
                        .at(&path, span("/id"))
                        .pointer("/id")
                        .with("expected", expected_id),
                );
                continue;
            }
            if let Some(version) = expected_version
                && header.version.to_string() != version
            {
                snapshot.diagnostics.push(
                    Diagnostic::error(RuleId::new(PATH_RULE))
                        .at(&path, span("/version"))
                        .pointer("/version")
                        .with("expected", version),
                );
                continue;
            }
            let version = header.version;
            let entry = Entry {
                path,
                text,
                tree: loaded.tree,
                ir,
                data,
            };
            match place {
                Place::Working(id) => {
                    snapshot.working.insert(id, entry);
                }
                Place::Frozen(id, _) => {
                    snapshot
                        .frozen
                        .entry(id)
                        .or_default()
                        .insert(version, entry);
                }
            }
        }
        snapshot
    }

    /// Reads every IR file under `root/.sherpa/ir/`, working and frozen.
    ///
    /// # Errors
    ///
    /// When a folder or file cannot be read.
    pub fn read(root: &Path) -> std::io::Result<Self> {
        let mut files = Vec::new();
        let ir = root.join(IR_DIR);
        if ir.is_dir() {
            collect(&ir, IR_DIR, &mut files)?;
        }
        Ok(Self::from_texts(files))
    }

    /// The working file or frozen copy `id` at `version`.
    #[must_use]
    pub fn at(&self, id: &str, version: Version) -> Option<&Entry> {
        self.frozen
            .get(id)
            .and_then(|v| v.get(&version))
            .or_else(|| {
                self.working
                    .get(id)
                    .filter(|e| e.ir.header().version == version)
            })
    }
}

fn collect(dir: &Path, rel: &str, out: &mut Vec<(String, String)>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}/{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            let frozen =
                (rel == IR_DIR && name == "frozen") || rel.starts_with(&format!("{IR_DIR}/frozen"));
            if frozen || path == OPS_DIR {
                collect(&entry.path(), &path, out)?;
            }
        } else if kind.is_file()
            && Path::new(&name)
                .extension()
                .is_some_and(|e| e == "yaml" || (e == "jsonl" && rel == OPS_DIR))
        {
            out.push((path, std::fs::read_to_string(entry.path())?));
        }
    }
    Ok(())
}
