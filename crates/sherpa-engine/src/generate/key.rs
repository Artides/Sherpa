//! Unit keys (FS-GEN-09…11): the value hash of everything a unit's bytes depend on.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use sherpa_base::{CanonicalError, Hash, Hashed, hash_of};
use sherpa_ir::IrFile;
use sherpa_ir::hash::interface_of;
use sherpa_ir::link::Links;
use sherpa_ir::names::nameables;
use sherpa_ir::project::Entry;
use sherpa_pack::load::Pack;
use sherpa_pack::template::references;
use sherpa_pack::units::Unit;

/// What a unit's key is made of, by writer.
#[derive(Serialize)]
#[serde(tag = "writer", rename_all = "camelCase")]
enum KeyInput<'a> {
    /// A template unit: its templates' texts, the projection it sees, the pack and the path.
    Template {
        templates: Vec<(String, String)>,
        projection: &'a Value,
        pack: String,
        path: &'a str,
    },
    /// A data unit: its kind and the hash of its bytes.
    Data { kind: &'a str, bytes: Hash },
    /// A model unit: its two halves.
    Model { inputs: Hash, process: Hash },
}

impl Hashed for KeyInput<'_> {
    const PURPOSE: &'static str = "unit-key/1";
}

#[derive(Serialize)]
struct Inputs<'a> {
    slice: &'a Value,
    stub: &'a str,
    path: &'a str,
    guides: Vec<(String, String)>,
}

impl Hashed for Inputs<'_> {
    const PURPOSE: &'static str = "unit-inputs/1";
}

#[derive(Serialize)]
struct ProcessInput<'a> {
    model: &'a str,
    prompts: &'a BTreeMap<String, String>,
    guide: Vec<String>,
    rules: Option<String>,
    team: Option<Hash>,
    pack: String,
}

impl Hashed for ProcessInput<'_> {
    const PURPOSE: &'static str = "unit-process/1";
}

/// What the implementer is, for the process half (FS-GEN-10): its resolved model ID, its prompt
/// files' versions and the team's code-side rules. Effort, provider and timeout are not here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Process {
    /// The implementer's resolved model ID.
    pub model: String,
    /// Each prompt file's version, by name.
    pub prompts: BTreeMap<String, String>,
    /// The hash of the team's code-side rules, when the project has some.
    pub team: Option<Hash>,
}

/// The texts of `name` and every template it includes, by path.
fn template_texts(pack: &Pack, name: &str) -> Vec<(String, String)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![name.to_owned()];
    while let Some(n) = stack.pop() {
        if out.contains_key(&n) {
            continue;
        }
        let text = pack.templates.source(&n).unwrap_or_default().to_owned();
        stack.extend(references(&text));
        out.insert(n, text);
    }
    out.into_iter().collect()
}

fn pack_name(pack: &Pack) -> String {
    format!("{}@{}", pack.manifest.target, pack.manifest.version)
}

/// The key of a template unit, whose projection is `projection` (its scope without the stamp).
///
/// # Errors
///
/// When the projection has no canonical form.
pub fn template_key(pack: &Pack, unit: &Unit, projection: &Value) -> Result<Hash, CanonicalError> {
    let name = unit.decl.template.as_deref().unwrap_or_default();
    hash_of(&KeyInput::Template {
        templates: template_texts(pack, name),
        projection,
        pack: pack_name(pack),
        path: &unit.path,
    })
}

/// The key of a data unit of `kind` whose bytes are `bytes`.
///
/// # Errors
///
/// Never in practice.
pub fn data_key(kind: &str, bytes: &[u8]) -> Result<Hash, CanonicalError> {
    hash_of(&KeyInput::Data {
        kind,
        bytes: Hash::of_bytes(bytes),
    })
}

/// The two halves of a model unit and its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Halves {
    /// The inputs half.
    pub inputs: Hash,
    /// The process half.
    pub process: Hash,
    /// The key.
    pub key: Hash,
}

/// The halves and key of a model unit whose slice is `slice` and rendered stub is `stub`.
///
/// # Errors
///
/// When a part has no canonical form.
pub fn model_key(
    pack: &Pack,
    unit: &Unit,
    slice: &Value,
    stub: &str,
    process: &Process,
) -> Result<Halves, CanonicalError> {
    let guides = pack
        .manifest
        .skills
        .iter()
        .filter(|s| {
            s.when
                .as_deref()
                .is_none_or(|w| sherpa_pack::units::holds(w, &unit.record))
        })
        .map(|s| {
            (
                s.file.clone(),
                pack.text(&s.file).unwrap_or_default().to_owned(),
            )
        })
        .collect();
    let inputs = hash_of(&Inputs {
        slice,
        stub,
        path: &unit.path,
        guides,
    })?;
    let guide = pack
        .text(pack.manifest.architecture.as_deref().unwrap_or_default())
        .map_or_else(Vec::new, |t| guide_of(t, &unit.decl.id));
    let rules = pack
        .manifest
        .rules
        .as_deref()
        .and_then(|p| pack.text(p))
        .map(str::to_owned);
    let process = hash_of(&ProcessInput {
        model: &process.model,
        prompts: &process.prompts,
        guide,
        rules,
        team: process.team,
        pack: pack_name(pack),
    })?;
    let key = hash_of(&KeyInput::Model { inputs, process })?;
    Ok(Halves {
        inputs,
        process,
        key,
    })
}

/// The architecture guide's statements for the unit declaration `id`.
fn guide_of(text: &str, id: &str) -> Vec<String> {
    let source = sherpa_text::read(text, "architecture");
    source
        .root
        .map(|r| r.to_json())
        .and_then(|v| v.get(id).cloned())
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

/// The identifier-like words of every string in `value`, dotted names kept whole.
fn words(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => {
            for w in s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_')) {
                let w = w.trim_matches('.');
                if !w.is_empty() {
                    out.push(w.to_owned());
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| words(v, out)),
        Value::Object(m) => m.values().for_each(|v| words(v, out)),
        _ => {}
    }
}

/// The interfaces of the nameable elements of `entry`, by ID.
fn interfaces(entry: &Entry) -> BTreeMap<String, Value> {
    let data = entry.ir.to_json().unwrap_or(Value::Null);
    nameables(&entry.ir)
        .into_iter()
        .filter_map(|n| {
            data.pointer(&n.pointer)
                .map(|v| (n.id.clone(), interface_of(v)))
        })
        .collect()
}

/// The slice of a model unit (FS-GEN-11): the element as the frozen file writes it, the interfaces
/// of the elements it names in its own file and in the files it requires, and the hooks attached
/// to it.
#[must_use]
pub fn slice(entry: &Entry, links: &Links<'_>, element_path: &str, element_id: &str) -> Value {
    let data = entry.ir.to_json().unwrap_or(Value::Null);
    let element = data.pointer(element_path).cloned().unwrap_or(Value::Null);
    let mut named = Vec::new();
    words(&element, &mut named);
    let own = interfaces(entry);
    let header = entry.ir.header();
    let mut referenced: BTreeMap<String, Value> = BTreeMap::new();
    for w in &named {
        if w != element_id
            && let Some(i) = own.get(w)
        {
            referenced.insert(format!("{}#{w}", header.id), i.clone());
        }
        if let Some((alias, name)) = w.split_once('.')
            && let Some(r) = links.get(&header.id, alias)
        {
            let provider = r.provider;
            let name = name.split('.').next().unwrap_or(name);
            if let Some(i) = interfaces(provider).get(name) {
                referenced.insert(format!("{}#{name}", provider.ir.header().id), i.clone());
            }
        }
    }
    let hooks: Vec<Value> = match &entry.ir {
        IrFile::Feature(f) => f
            .body
            .hooks
            .iter()
            .filter_map(|h| serde_json::to_value(h).ok())
            .filter(|h| {
                let mut w = Vec::new();
                words(h, &mut w);
                w.iter().any(|x| x == element_id)
            })
            .collect(),
        _ => Vec::new(),
    };
    serde_json::json!({
        "element": element,
        "references": referenced,
        "hooks": hooks,
    })
}
