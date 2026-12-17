//! Loading a pack: its files, its pack hash, its manifest read strictly and validated, then the
//! whole-pack checks (FS-PACK-01, FS-PACK-03, FS-PACK-04).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, Hashed, RuleId, Severity, hash_of};

use crate::check;
use crate::model::Manifest;
use crate::spell::Spellings;
use crate::template::Templates;

/// The manifest's path in a pack.
pub const MANIFEST: &str = "pack.yaml";
/// The one format this engine reads.
pub const FORMAT: &str = "1.0";

/// A pack's files: pack-relative path (`/`-separated) → bytes.
pub type Files = BTreeMap<String, Vec<u8>>;

/// A pack that loaded with no error.
#[derive(Debug)]
pub struct Pack {
    /// Its manifest.
    pub manifest: Manifest,
    /// Its files.
    pub files: Files,
    /// Its pack hash (FS-PACK-04).
    pub hash: Hash,
    /// Its templates, ready to render.
    pub templates: Templates,
    /// Its spellings.
    pub spellings: Spellings,
}

impl Pack {
    /// The text of the pack file `path`, when it is UTF-8.
    #[must_use]
    pub fn text(&self, path: &str) -> Option<&str> {
        self.files
            .get(path)
            .and_then(|b| std::str::from_utf8(b).ok())
    }

    /// The folder of the hook bodies of the feature `file_id`, under `native/<target>/`
    /// (FS-PACK-42): `None` when the pack declares no hooks or the folder does not render inside.
    #[must_use]
    pub fn hooks_dir(&self, file_id: &str) -> Option<String> {
        let h = self.manifest.hooks.as_ref()?;
        let scope = serde_json::json!({
            "pack": {"target": self.manifest.target, "version": self.manifest.version},
            "file": {"id": file_id},
        });
        let dir = self
            .templates
            .render_inline(&format!("{MANIFEST}#/hooks/dir"), &h.dir, &scope)
            .ok()?;
        let dir = dir.trim_end_matches('/').to_owned();
        let inside = dir.starts_with(&format!("native/{}/", self.manifest.target))
            && !dir.split('/').any(|p| p == ".." || p.is_empty());
        inside.then_some(dir)
    }
}

/// What loading a pack gives.
#[derive(Debug)]
pub struct Loaded {
    /// The pack, when it has no error.
    pub pack: Option<Pack>,
    /// Its pack hash, whenever the files were read.
    pub hash: Option<Hash>,
    /// Every diagnostic, errors and warnings.
    pub diagnostics: Vec<Diagnostic>,
}

impl Loaded {
    /// The first error, which names why the pack is not used (`pack/invalid`).
    #[must_use]
    pub fn first_error(&self) -> Option<&Diagnostic> {
        self.diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
    }
}

#[derive(Serialize)]
struct HashInput<'a>(Vec<(&'a str, String)>);

impl Hashed for HashInput<'_> {
    const PURPOSE: &'static str = "pack/1";
}

/// The pack hash: the value hash of the sorted list of every file with its path and the SHA-256 of
/// its bytes (FS-PACK-04).
#[must_use]
pub fn pack_hash(files: &Files) -> Option<Hash> {
    let items = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), Hash::of_bytes(bytes).short(64)))
        .collect();
    hash_of(&HashInput(items)).ok()
}

/// Reads the pack folder `dir`: every file under it, by pack path. A file or folder whose name
/// starts with `.` (an operating system's metadata, such as `.DS_Store`) is not part of the pack:
/// it is not read, hashed or reported. A symbolic link that leaves the folder is
/// `pack/path-outside`, and its target is not read.
///
/// # Errors
///
/// An I/O error reading the folder.
pub fn read_folder(dir: &Path) -> std::io::Result<(Files, Vec<Diagnostic>)> {
    let root = dir.canonicalize()?;
    let mut files = Files::new();
    let mut diagnostics = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            let rel = path.strip_prefix(&root).map_or_else(
                |_| String::new(),
                |p| p.to_string_lossy().replace('\\', "/"),
            );
            let meta = std::fs::symlink_metadata(&path)?;
            let resolved = if meta.file_type().is_symlink() {
                match path.canonicalize() {
                    Ok(target) if target.starts_with(&root) => target,
                    _ => {
                        diagnostics.push(
                            Diagnostic::error(RuleId::new("pack/path-outside"))
                                .at(rel.clone(), None)
                                .with("path", rel),
                        );
                        continue;
                    }
                }
            } else {
                path.clone()
            };
            if resolved.is_dir() {
                stack.push(resolved);
            } else {
                files.insert(rel, std::fs::read(&resolved)?);
            }
        }
    }
    Ok((files, diagnostics))
}

fn validator() -> Option<&'static jsonschema::Validator> {
    static VALIDATOR: OnceLock<Option<jsonschema::Validator>> = OnceLock::new();
    VALIDATOR
        .get_or_init(|| jsonschema::validator_for(&schema()).ok())
        .as_ref()
}

/// The pack schema, generated from [`Manifest`] (FS-PACK-03).
#[must_use]
pub fn schema() -> Value {
    let mut value = sherpa_ir::schema::closed_schema::<Manifest>();
    if let Value::Object(root) = &mut value {
        root.insert(
            "$id".into(),
            Value::String("sherpa://schemas/pack/1.0/pack.schema.json".into()),
        );
        root.insert("title".into(), Value::String("Pack 1.0 manifest".into()));
    }
    value
}

/// Reads and validates the manifest, giving it when it has no error.
fn manifest(files: &Files, diagnostics: &mut Vec<Diagnostic>) -> Option<Manifest> {
    let Some(bytes) = files.get(MANIFEST) else {
        diagnostics.push(
            Diagnostic::error(RuleId::new("pack/missing-file"))
                .at(MANIFEST, None)
                .with("path", MANIFEST),
        );
        return None;
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        diagnostics.push(Diagnostic::error(RuleId::new("ir/yaml/syntax")).at(MANIFEST, None));
        return None;
    };
    let source = sherpa_text::read(text, MANIFEST);
    let before = diagnostics.len();
    diagnostics.extend(
        source
            .diagnostics
            .into_iter()
            .map(sherpa_ir::load::yaml_rule),
    );
    let tree = source.root?;
    if diagnostics.len() > before {
        return None;
    }
    let data = tree.to_json();
    let locate = |pointer: &str| tree.at_pointer(pointer).map(|n| n.span);
    if data.get("sherpa").and_then(Value::as_str) != Some(FORMAT) {
        diagnostics.push(
            Diagnostic::error(RuleId::new("pack/format"))
                .at(MANIFEST, locate("/sherpa"))
                .pointer("/sherpa"),
        );
        return None;
    }
    let failures = validator().map_or_else(
        || {
            vec![(
                String::new(),
                "schema".to_owned(),
                vec![(
                    "reason".to_owned(),
                    "the schema does not compile".to_owned(),
                )],
            )]
        },
        |v| sherpa_ir::load::validate_with(v, &data),
    );
    for (pointer, keyword, params) in failures {
        let span = locate(&pointer).or_else(|| tree.key_at_pointer(&pointer).map(|k| k.span));
        let mut d = Diagnostic::error(RuleId::owned(format!("schema/{keyword}")))
            .at(MANIFEST, span)
            .pointer(pointer);
        for (k, v) in params {
            d = d.with(k, v);
        }
        diagnostics.push(d);
    }
    if diagnostics.len() > before {
        return None;
    }
    match serde_json::from_value::<Manifest>(data) {
        Ok(m) => Some(m),
        Err(e) => {
            diagnostics.push(
                Diagnostic::error(RuleId::new("pack/deserialize"))
                    .at(MANIFEST, Some(tree.span))
                    .with("reason", e.to_string()),
            );
            None
        }
    }
}

/// Loads the pack whose files are `files`, installed in the folder named `folder` when given
/// (FS-PACK-03). A pack with any error is not used.
#[must_use]
pub fn load(files: Files, folder: Option<&str>) -> Loaded {
    let hash = pack_hash(&files);
    let mut diagnostics = Vec::new();
    let Some(manifest) = manifest(&files, &mut diagnostics) else {
        return Loaded {
            pack: None,
            hash,
            diagnostics,
        };
    };
    let spellings = Spellings::new(&manifest);
    let sources: BTreeMap<String, String> = files
        .iter()
        .filter(|(p, _)| p.as_str() != MANIFEST)
        .filter_map(|(p, b)| String::from_utf8(b.clone()).ok().map(|t| (p.clone(), t)))
        .collect();
    let templates = match Templates::new(sources, spellings.clone()) {
        Ok(t) => t,
        Err(e) => {
            diagnostics.push(
                Diagnostic::error(RuleId::new("pack/template-syntax"))
                    .at(MANIFEST, None)
                    .with("reason", e.to_string()),
            );
            return Loaded {
                pack: None,
                hash,
                diagnostics,
            };
        }
    };
    diagnostics.extend(check::check(&manifest, &files, &templates, folder));
    let failed = diagnostics.iter().any(|d| d.severity == Severity::Error);
    let pack = match (&hash, failed) {
        (Some(h), false) => Some(Pack {
            manifest,
            files,
            hash: *h,
            templates,
            spellings,
        }),
        _ => None,
    };
    Loaded {
        pack,
        hash,
        diagnostics,
    }
}
