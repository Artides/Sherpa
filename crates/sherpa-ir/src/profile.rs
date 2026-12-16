//! IR profiles: aspects such as motion that an element may carry as an annotation without changing
//! behaviour (FS-IR-78, FS-IR-79). A profile is found in `.sherpa/profiles/<id>/profile.yaml` before
//! the engine's own; the engine ships `motion`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value;

use crate::model::header::AssetFormat;
use crate::version::{Range, Version};

/// The folder of a project's profiles, relative to the project root.
pub const PROFILES_DIR: &str = ".sherpa/profiles";

/// A file a profile reads: the asset of `format` that the annotated file declares.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// The name constraints read it by.
    pub id: String,
    /// The asset format.
    pub format: AssetFormat,
}

/// A rule an annotation must satisfy: a CEL expression over `annotation` and the inputs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constraint {
    /// Its ID.
    pub id: String,
    /// What it means.
    pub description: String,
    /// The expression, of type `bool`.
    pub expr: String,
}

/// A rule every target's pack lowers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lowering {
    /// Its ID.
    pub id: String,
    /// What it does.
    pub description: String,
}

/// A profile.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Profile {
    /// Its ID.
    pub id: String,
    /// Its version.
    pub version: Version,
    /// One line a person reads.
    pub title: String,
    /// What it binds.
    pub description: String,
    /// The element kinds it applies to (`route`, `transition`).
    pub applies_to: Vec<String>,
    /// The JSON Schema of the annotation.
    pub annotation: Value,
    /// The files it reads.
    #[serde(default)]
    pub inputs: Vec<Input>,
    /// What an annotation must satisfy.
    #[serde(default)]
    pub constraints: Vec<Constraint>,
    /// What packs lower.
    #[serde(default)]
    pub lowering: Vec<Lowering>,
}

/// Where a resolved profile comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The project's `.sherpa/profiles/`.
    Project,
    /// The engine.
    Engine,
}

fn parse(text: &str, file: &str) -> Option<Profile> {
    let source = sherpa_text::read(text, file);
    let tree = source.root.as_ref().filter(|_| source.is_clean())?;
    serde_json::from_value(tree.to_json()).ok()
}

/// The engine's profiles.
#[must_use]
pub fn engine() -> &'static [Profile] {
    static PROFILES: OnceLock<Vec<Profile>> = OnceLock::new();
    PROFILES.get_or_init(|| {
        [("motion.yaml", include_str!("../profiles/motion.yaml"))]
            .into_iter()
            .filter_map(|(file, text)| parse(text, file))
            .collect()
    })
}

/// The profile `id` in `range`: the project's when it has one in range, else the engine's.
#[must_use]
pub fn resolve(root: Option<&Path>, id: &str, range: Range) -> Option<(Profile, Source)> {
    if let Some(root) = root {
        let file = format!("{PROFILES_DIR}/{id}/profile.yaml");
        let project = std::fs::read_to_string(root.join(&file))
            .ok()
            .and_then(|text| parse(&text, &file))
            .filter(|p| p.id == id && range.contains(p.version));
        if let Some(p) = project {
            return Some((p, Source::Project));
        }
    }
    engine()
        .iter()
        .find(|p| p.id == id && range.contains(p.version))
        .map(|p| (p.clone(), Source::Engine))
}

/// The tokens of a DTCG file by type: for each `$type`, the dotted paths of its tokens, sorted. A
/// token's type is its own `$type` or the nearest group's.
#[must_use]
pub fn dtcg_tokens(file: &Value) -> BTreeMap<String, Vec<String>> {
    fn walk(v: &Value, path: &str, ty: Option<&str>, out: &mut BTreeMap<String, Vec<String>>) {
        let Value::Object(map) = v else { return };
        let ty = map.get("$type").and_then(Value::as_str).or(ty);
        if map.contains_key("$value") {
            if let Some(t) = ty {
                out.entry(t.to_owned()).or_default().push(path.to_owned());
            }
            return;
        }
        for (k, child) in map.iter().filter(|(k, _)| !k.starts_with('$')) {
            let next = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}.{k}")
            };
            walk(child, &next, ty, out);
        }
    }
    let mut out = BTreeMap::new();
    walk(file, "", None, &mut out);
    for paths in out.values_mut() {
        paths.sort();
    }
    out
}
