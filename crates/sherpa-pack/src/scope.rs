//! The template scope: a typed projection of the project snapshot, the one thing a template reads
//! (FS-PACK-08…10). `docs/pack-scope.md` is generated from these types.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use sherpa_ir::check::compile;
use sherpa_ir::link::Links;
use sherpa_ir::model::IrFile;
use sherpa_ir::model::composition::Scope as WireScope;
use sherpa_ir::model::port::PortDefault;
use sherpa_ir::project::{Entry, Snapshot};

/// What a template sees. A member the unit's `from` does not provide is absent, so a template that
/// reads it fails (FS-PACK-08).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    /// The pack.
    pub pack: PackMember,
    /// The project on this target.
    pub project: ProjectMember,
    /// The IR file the unit is made from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<FileMember>,
    /// The element the unit is made from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<ElementMember>,
    /// The language, icon role or composed feature the unit is made per.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<Item>,
    /// The app facts on this target, for composition units.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<AppMember>,
    /// Per profile the file declares: its ID, version and parsed inputs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profiles: Option<BTreeMap<String, ProfileMember>>,
    /// The resolved `identity` and `project` settings of the target, by name. No machine, person or
    /// secret setting is ever here (FS-PACK-09).
    pub settings: BTreeMap<String, Value>,
    /// What the header prints; present when a unit is written (FS-PACK-13).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<Stamp>,
}

/// The pack, as a template sees it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackMember {
    /// The target it serves.
    pub target: String,
    /// Its version.
    pub version: String,
    /// Its `platform` values, by key, without `words` and `names`.
    pub platform: BTreeMap<String, Value>,
}

/// The project on one target.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMember {
    /// Every target of the project, sorted.
    pub targets: Vec<String>,
    /// Whether view tests are on for this target.
    pub view_tests: bool,
    /// The IR files of the plan, by ID.
    pub files: Vec<FileRef>,
}

/// An IR file of the plan, as the project lists it.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FileRef {
    /// Its ID.
    pub id: String,
    /// Its kind.
    pub kind: String,
    /// Its requirements, resolved.
    pub requires: Vec<Requirement>,
}

/// A requirement with its alias resolved to the provider.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    /// The alias the file uses.
    pub alias: String,
    /// The provider's ID.
    pub ir: String,
    /// The provider's kind.
    pub kind: String,
}

/// The IR file a unit is made from.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FileMember {
    /// Its ID.
    pub id: String,
    /// Its kind.
    pub kind: String,
    /// Its requirements, resolved.
    pub requires: Vec<Requirement>,
    /// Its data in IR 1.0 terms (`docs/ir-reference.md`), with every expression taken out: a
    /// constant an expression fixes is there as its value (FS-PACK-09).
    pub data: Value,
}

/// The element a unit is made from.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ElementMember {
    /// Its ID.
    pub id: String,
    /// Its JSON Pointer in the file.
    pub path: String,
    /// The variant of a tagged element, such as `entity`, `value` or `enum` for a type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// Its data, as in `file.data`, inside its variant when it has one.
    pub data: Value,
}

/// What a unit is made per, besides an element.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Item {
    /// A language of a string catalog or an app.
    Language {
        /// Its BCP 47 tag.
        language: String,
        /// For a feature's catalog language, the catalog's text of each key in that language; a
        /// key with no text there is absent, and the platform shows its source-language text.
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        texts: BTreeMap<String, String>,
    },
    /// An icon role of an app with a bound icon.
    Icon {
        /// The role: `flat`, `foreground` or `monochrome`.
        role: String,
        /// The `png` asset bound to it.
        asset: String,
    },
    /// A feature a composition composes.
    Feature {
        /// The composition's alias for it.
        alias: String,
        /// Its ID.
        ir: String,
        /// The ports wired to it, by alias.
        ports: Vec<String>,
        /// The IDs of its scenarios, in the order it declares them.
        scenarios: Vec<String>,
    },
}

/// The app facts on one target (FS-IR-60).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppMember {
    /// Its name.
    pub name: String,
    /// The languages of its string catalogs, sorted.
    pub languages: Vec<String>,
    /// Its wired ports, by alias.
    pub ports: BTreeMap<String, PortMember>,
    /// Each capability its ports need, lowered by the pack (FS-PACK-39).
    pub capabilities: Vec<Lowered>,
    /// Each data kind its ports use, lowered by the pack.
    pub data: Vec<DataMember>,
    /// What the lowered capabilities and data declare, by kind, sorted and without duplicates.
    pub declares: BTreeMap<String, Vec<String>>,
    /// Its icon's `png` assets, by role.
    pub icon: BTreeMap<String, String>,
    /// Its launch screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch: Option<LaunchMember>,
}

/// A wired port.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PortMember {
    /// Its ID.
    pub ir: String,
    /// `app` or `feature`.
    pub scope: String,
    /// The composed features that get it, by alias.
    pub consumers: Vec<String>,
    /// Its module on this target; absent when it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// Whether it is optional.
    pub optional: bool,
}

/// A capability or data kind with what the pack lowers it to.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Lowered {
    /// The neutral name.
    pub name: String,
    /// What it declares, by kind.
    pub declares: BTreeMap<String, Vec<String>>,
    /// The text the person is shown, by language.
    pub purpose: BTreeMap<String, String>,
}

/// A data kind a port uses, with what the pack lowers it to.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DataMember {
    /// The neutral kind.
    pub name: String,
    /// What it declares, by kind.
    pub declares: BTreeMap<String, Vec<String>>,
    /// Whether it leaves the device.
    pub leaves: bool,
    /// Whether it is linked to the person.
    pub linked: bool,
    /// Whether it is used for tracking.
    pub tracking: bool,
}

/// The launch screen.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LaunchMember {
    /// The path of its colour token.
    pub background: String,
    /// Its mark's `png` asset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
}

/// A profile a file declares.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMember {
    /// Its ID.
    pub id: String,
    /// Its version.
    pub version: String,
    /// Each input, as parsed data.
    pub inputs: BTreeMap<String, Value>,
}

/// What the header prints (FS-PACK-13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Stamp {
    /// The IR's ID, or `project`.
    pub ir: String,
    /// The IR's version; absent for a project unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The unit's ID.
    pub unit: String,
    /// The first 12 hexadecimal digits of the unit key.
    pub key: String,
    /// `<target>@<version>` of the pack.
    pub pack: String,
}

/// The record a unit's `when` reads (FS-PACK-15).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the condition record's fields are independent facts (FS-PACK-15)"
)]
pub struct UnitRecord {
    /// The file, or a file it requires directly or not, declares a `bytes`, `timestamp` or
    /// `duration`; for a project unit, any file of the plan.
    pub uses_wire: bool,
    /// View tests are on for this target and the file is a feature.
    pub view_tests: bool,
    /// The feature declares hooks.
    pub has_hooks: bool,
    /// The port is optional.
    pub optional: bool,
    /// The type has invariants.
    pub has_invariants: bool,
    /// `app`, `library` or `none` for the composition on this target.
    pub delivery: String,
    /// The app has a bound icon.
    pub has_icon: bool,
    /// The app's launch screen has a mark.
    pub has_launch_mark: bool,
    /// The app has data uses or required-reason uses on this target.
    pub has_privacy: bool,
    /// Each kind the app's lowered capabilities and data declare, with its sorted values.
    pub declares: BTreeMap<String, Vec<String>>,
}

/// The reference of the scope and the condition record, in Markdown (FS-PACK-08).
#[must_use]
pub fn reference() -> String {
    sherpa_ir::schema::reference_of(
        "# Pack template scope\n\nWhat a pack's templates read, and the record a unit's `when` reads. Generated from the engine's types by `SHERPA_BLESS=1 cargo test -p sherpa-pack --test units`. Do not edit.\n\n`file.data` and `element.data` hold IR 1.0 data as `docs/ir-reference.md` describes it, with every expression taken out.\n",
        &[
            ("Scope".to_owned(), sherpa_ir::schema::schema_of::<Scope>()),
            (
                "Unit record (`unit`)".to_owned(),
                sherpa_ir::schema::schema_of::<UnitRecord>(),
            ),
        ],
    )
}

/// The requirements of `entry`, resolved through `links`.
#[must_use]
pub fn requirements(entry: &Entry, links: &Links<'_>) -> Vec<Requirement> {
    let header = entry.ir.header();
    header
        .requires
        .iter()
        .filter_map(|r| {
            let provider = links.get(&header.id, &r.alias)?.provider;
            let h = provider.ir.header();
            Some(Requirement {
                alias: r.alias.clone(),
                ir: h.id.clone(),
                kind: h.kind.name().to_owned(),
            })
        })
        .collect()
}

/// Splits a JSON Pointer into its unescaped tokens.
fn tokens(pointer: &str) -> Vec<String> {
    pointer
        .split('/')
        .skip(1)
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// Removes the value at `pointer`: a key is taken out of its object, an item of a list is replaced
/// by `null` so the other items keep their places.
fn take_out(data: &mut Value, pointer: &str) {
    let parts = tokens(pointer);
    let Some((last, parents)) = parts.split_last() else {
        return;
    };
    let mut at = data;
    for p in parents {
        at = match at {
            Value::Object(m) => match m.get_mut(p) {
                Some(v) => v,
                None => return,
            },
            Value::Array(a) => match p.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                Some(v) => v,
                None => return,
            },
            _ => return,
        };
    }
    match at {
        Value::Object(m) => {
            m.remove(last);
        }
        Value::Array(a) => {
            if let Some(v) = last.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                *v = Value::Null;
            }
        }
        _ => {}
    }
}

/// The value at `pointer`, to change.
fn at_mut<'v>(data: &'v mut Value, pointer: &str) -> Option<&'v mut Value> {
    data.pointer_mut(pointer)
}

/// The file's data with every expression taken out, and each port default's constant evaluated
/// into its wire form with its canonical JSON spelling (FS-PACK-09). What a new freeze changes
/// without changing behaviour is taken out too: the version, the status, the `frozen` block and
/// each requirement's pin, which only the header line shows (FS-GEN-09).
#[must_use]
pub fn file_data(snapshot: &Snapshot, links: &Links<'_>, entry: &Entry) -> Value {
    let mut data = entry.ir.to_json().unwrap_or(Value::Null);
    if let Value::Object(m) = &mut data {
        for k in ["version", "status", "frozen"] {
            m.remove(k);
        }
        if let Some(Value::Array(reqs)) = m.get_mut("requires") {
            for r in reqs {
                if let Value::Object(r) = r {
                    r.remove("pinned");
                }
            }
        }
    }
    let compiled = compile(snapshot, links, entry);
    let mut defaults: BTreeMap<String, Value> = BTreeMap::new();
    if let IrFile::Port(p) = &entry.ir {
        for (i, op) in p.body.operations.iter().enumerate() {
            if let Some(PortDefault::Returns(_)) = &op.default {
                let pointer = format!("/operations/{i}/default/returns");
                let wire = compiled.exprs.get(&pointer).and_then(|checked| {
                    let value = compiled.env.eval(checked, []).ok()?;
                    sherpa_expr::wire::to_wire(&value, &checked.ty, compiled.env.schema()).ok()
                });
                if let Some(w) = wire {
                    defaults.insert(pointer, w);
                }
            }
        }
    }
    for pointer in compiled.exprs.keys() {
        take_out(&mut data, pointer);
    }
    for (pointer, wire) in defaults {
        let json = sherpa_base::to_canonical_bytes(&wire)
            .ok()
            .and_then(|b| String::from_utf8(b).ok());
        if let Some((parent, _)) = pointer.rsplit_once('/')
            && let Some(Value::Object(m)) = at_mut(&mut data, parent)
        {
            m.insert("returns".to_owned(), wire);
            if let Some(j) = json {
                m.insert("returnsJson".to_owned(), Value::String(j));
            }
        }
    }
    data
}

/// The file member of `entry`.
#[must_use]
pub fn file_member(snapshot: &Snapshot, links: &Links<'_>, entry: &Entry) -> FileMember {
    let h = entry.ir.header();
    FileMember {
        id: h.id.clone(),
        kind: h.kind.name().to_owned(),
        requires: requirements(entry, links),
        data: file_data(snapshot, links, entry),
    }
}

/// Whether the type text `text` names a wire type.
fn names_wire(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| matches!(w, "bytes" | "timestamp" | "duration"))
}

/// Whether the data of a file declares a wire type in a type place (`type` or `output`).
fn declares_wire(value: &Value) -> bool {
    match value {
        Value::Object(m) => m.iter().any(|(k, v)| {
            (matches!(k.as_str(), "type" | "output") && v.as_str().is_some_and(names_wire))
                || declares_wire(v)
        }),
        Value::Array(a) => a.iter().any(declares_wire),
        _ => false,
    }
}

/// Whether `entry`, or a file it requires directly or not, declares a wire type (FS-PACK-15).
#[must_use]
pub fn uses_wire(entry: &Entry, links: &Links<'_>) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack = vec![entry];
    while let Some(e) = stack.pop() {
        let id = &e.ir.header().id;
        if !seen.insert(id.clone()) {
            continue;
        }
        if e.ir.to_json().is_ok_and(|d| declares_wire(&d)) {
            return true;
        }
        if let Some(all) = links.of(id) {
            stack.extend(all.values().map(|r| r.provider));
        }
    }
    false
}

/// `app` or `feature`.
#[must_use]
pub const fn wire_scope(scope: WireScope) -> &'static str {
    match scope {
        WireScope::App => "app",
        WireScope::Feature => "feature",
    }
}
