//! The typed model of a pack manifest, format 1.0 (`docs/rewrite/spec/10-packs.md`). The pack schema
//! is generated from these types (FS-PACK-03).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

/// `pack.yaml`: everything the engine knows about one target (FS-PACK-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// The format version, `"1.0"`.
    pub sherpa: String,
    /// The target the pack serves.
    #[schemars(regex(pattern = r"^[a-z][a-z0-9-]*$"))]
    pub target: String,
    /// The pack's version (semantic versioning).
    #[schemars(regex(pattern = r"^\d+\.\d+\.\d+$"))]
    pub version: String,
    /// The name people and diagrams read.
    pub title: String,
    /// The language of the generated code, as diagrams name it.
    pub language: String,
    /// Named values templates and floors read, and the platform's words and API names (FS-PACK-05).
    #[serde(default)]
    pub platform: Platform,
    /// What the target's stores accept of a release (FS-PACK-01).
    pub release: ReleaseLimits,
    /// The header template of generated sources, rendered with `stamp` (FS-PACK-13).
    pub header: String,
    /// How every type form of the IR is spelled (FS-PACK-12).
    pub types: Types,
    /// The target's reserved words, escaped by `escape` (FS-PACK-11).
    #[serde(default)]
    pub reserved: Vec<String>,
    /// The escaped form of a reserved word, `{0}` replaced by the word.
    #[serde(default = "plain")]
    pub escape: String,
    /// How a string literal of the target is written (FS-PACK-11).
    pub quoting: Quoting,
    /// The form of a text's argument `n`, `{n}` replaced by the number (FS-PACK-11).
    #[serde(default = "plain_n")]
    pub placeholder: String,
    /// The text that marks where a stub has no behaviour (FS-PACK-18).
    pub stub_marker: String,
    /// The units of the target (FS-PACK-14).
    #[serde(default)]
    pub units: Vec<UnitDecl>,
    /// How each profile rule is lowered (FS-PACK-20).
    #[serde(default)]
    pub lowering: BTreeMap<String, Lowering>,
    /// Where view tests run (FS-PACK-41).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_tests: Option<ViewTests>,
    /// Every setting a recipe or template uses (FS-PACK-26).
    #[serde(default)]
    pub settings: BTreeMap<String, Setting>,
    /// The pack's names for the engine's two environments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environments: Option<Environments>,
    /// Pinned tools (FS-PACK-28).
    #[serde(default)]
    pub tools: BTreeMap<String, Tool>,
    /// Recipes, by ID (FS-PACK-29).
    #[serde(default)]
    pub recipes: BTreeMap<String, Recipe>,
    /// Where hook bodies live and what they may touch (FS-PACK-42).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hooks: Option<Hooks>,
    /// How code and tool output are read (FS-PACK-21).
    pub read: ReadRules,
    /// The architecture file: what each model unit kind may import (FS-PACK-22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub architecture: Option<String>,
    /// The code rules file (FS-PACK-24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<String>,
    /// Guides given to models (FS-PACK-25).
    #[serde(default)]
    pub skills: Vec<Skill>,
    /// The checklist file (FS-PACK-25).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checklist: Option<String>,
    /// The packages generated build files may name (FS-PACK-23).
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    /// Delivery forms and app facts (FS-PACK-39, FS-PACK-40).
    #[serde(default)]
    pub deliver: Deliver,
    /// Globs of the tools' own files that are never drift (FS-PACK-40).
    #[serde(default)]
    pub ignore: Vec<String>,
}

fn plain() -> String {
    "{0}".to_owned()
}

fn plain_n() -> String {
    "{n}".to_owned()
}

/// Named platform values, and the platform's words and API names (FS-PACK-01, FS-PACK-05).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Platform {
    /// Words that name the platform, its languages, frameworks and tools.
    #[serde(default)]
    pub words: Vec<String>,
    /// Patterns of the platform's API names.
    #[serde(default)]
    pub names: Vec<String>,
    /// Other named values: minimum OS versions, tool versions.
    #[serde(flatten)]
    pub values: BTreeMap<String, Json>,
}

/// The spelling of every type form (FS-PACK-12). A missing form is `pack/type-missing`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[expect(
    missing_docs,
    reason = "each field is the spelling of the type of its name"
)]
pub struct Types {
    pub string: Option<String>,
    pub int: Option<String>,
    pub double: Option<String>,
    pub bool: Option<String>,
    pub bytes: Option<String>,
    pub timestamp: Option<String>,
    pub duration: Option<String>,
    pub unit: Option<String>,
    /// `{0}` for the item.
    pub list: Option<String>,
    /// `{0}` for the item.
    pub optional: Option<String>,
    /// `{0}` and `{1}` for the key and the value.
    pub map: Option<String>,
    /// `{Name}` and `{Module}`; `{Name}` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<String>,
}

/// How a string literal is written (FS-PACK-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Quoting {
    /// The opening delimiter.
    pub open: String,
    /// The closing delimiter.
    pub close: String,
    /// Each character that needs an escape, with its escape.
    #[serde(default)]
    pub escapes: BTreeMap<String, String>,
}

/// The IR kind a unit belongs to, or `project` (FS-PACK-14).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "the IR kinds")]
pub enum UnitKind {
    Project,
    Domain,
    Port,
    Feature,
    Composition,
}

/// What a unit is made from: one unit per … (FS-PACK-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[expect(missing_docs, reason = "named as FS-PACK-14's table")]
pub enum From {
    #[serde(rename = "project")]
    Project,
    #[serde(rename = "file")]
    File,
    #[serde(rename = "types")]
    Types,
    #[serde(rename = "errors")]
    Errors,
    #[serde(rename = "lifecycles")]
    Lifecycles,
    #[serde(rename = "useCases")]
    UseCases,
    #[serde(rename = "screens")]
    Screens,
    #[serde(rename = "invariants")]
    Invariants,
    #[serde(rename = "languages")]
    Languages,
    #[serde(rename = "features")]
    Features,
    #[serde(rename = "app.languages")]
    AppLanguages,
    #[serde(rename = "app.icons")]
    AppIcons,
}

/// Who makes a unit's bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "the three writers")]
pub enum Writer {
    Template,
    Data,
    Model,
}

/// A data set the engine computes (FS-PACK-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "named as FS-PACK-17")]
pub enum DataSet {
    Vectors,
    Walks,
    FeatureVectors,
    ContractCases,
    Views,
    Api,
    Asset,
}

/// A unit declaration (FS-PACK-14). Its flags are independent fields of the manifest's format.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the manifest's unit fields are independent yes/no flags (FS-PACK-14)"
)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnitDecl {
    /// Unique in the pack.
    pub id: String,
    /// The IR kind it belongs to, or `project`.
    pub kind: UnitKind,
    /// What one unit is made per.
    pub from: From,
    /// A template of the path under `generated/<target>/` (FS-PACK-16).
    pub path: String,
    /// Who writes it.
    pub writer: Writer,
    /// The template, for `writer: template`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// The data set, for `writer: data`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<DataSet>,
    /// The icon role, for `data: asset`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    /// The stub template, for `writer: model`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stub: Option<String>,
    /// It is a test.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
    /// It lives in the app's test host (FS-PACK-41).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hosted: bool,
    /// A CEL condition over the unit record (FS-PACK-15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The IR kinds whose G3 binds a project unit; every kind when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gates: Option<Vec<UnitKind>>,
    /// A model unit whose declaration holds behaviour, eligible for the cold proof.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cold: bool,
    /// Made from the release record, outside the code hash.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub release: bool,
}

/// How a profile rule is lowered (FS-PACK-20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lowering {
    /// The template that applies the rule.
    pub template: String,
    /// A path template: the rule is then a unit of its own per file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Where view tests run (FS-PACK-41).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "the two hosts")]
pub enum Host {
    Package,
    App,
}

/// The view tests' host (FS-PACK-41).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ViewTests {
    /// Where they run.
    pub host: Host,
    /// Texts only the test host may contain.
    #[serde(default)]
    pub host_only: Vec<String>,
}

/// A setting's scope (FS-PACK-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "the five scopes")]
pub enum SettingScope {
    Identity,
    Project,
    Machine,
    Person,
    Secret,
}

/// A setting's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "the setting types")]
pub enum SettingType {
    String,
    Enum,
    Bool,
    Path,
    File,
    Secret,
}

/// A setting's group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "the setting groups")]
pub enum SettingGroup {
    Build,
    Release,
    Publish,
}

/// A setting (FS-PACK-26).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Setting {
    /// Where its value lives.
    pub scope: SettingScope,
    /// Its type.
    #[serde(rename = "type")]
    pub ty: SettingType,
    /// The values of an `enum`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// Its group.
    pub group: SettingGroup,
    /// What it is.
    pub description: String,
    /// A full-match RE2 pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// One value per environment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_environment: bool,
    /// Unique across environments.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unique: bool,
    /// Its default; never for a secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Json>,
    /// Places a value is looked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    /// `tool`: the pinned tool of the same name provides it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provide: Option<String>,
    /// A short option the CLI shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag: Option<String>,
}

/// The pack's names for the engine's environments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[expect(missing_docs, reason = "the two environments")]
pub struct Environments {
    pub debug: String,
    pub release: String,
}

/// A pinned tool (FS-PACK-28).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    /// Its version.
    pub version: String,
    /// A template of its URL, with `{{ version }}`.
    pub url: String,
    /// The SHA-256 of the archive.
    #[schemars(regex(pattern = r"^[0-9a-f]{64}$"))]
    pub sha256: String,
    /// Its path inside the unpacked archive.
    pub program: String,
}

/// A recipe (FS-PACK-29).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// The role it is called by.
    pub role: String,
    /// Its steps, in order.
    pub steps: Vec<Step>,
}

/// A step of a recipe: exactly one action, with an optional ID and condition (FS-PACK-30 to
/// FS-PACK-35). More or fewer than one action is `pack/step`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    /// The name diagnostics use; the step's position when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The step runs only when this CEL condition is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// Start a program.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<Run>,
    /// Read and parse a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<Read>,
    /// Bind names to CEL values.
    #[serde(default, rename = "let", skip_serializing_if = "Option::is_none")]
    pub bind: Option<BTreeMap<String, String>>,
    /// Fail unless a condition holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require: Option<Require>,
    /// Run steps per item of a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<Each>,
    /// Add to the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emit: Option<BTreeMap<String, Json>>,
    /// Bind the files under a folder that match a glob.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Files>,
    /// Bind the literals found under a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scan: Option<Scan>,
    /// Copy into the work folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<Copy>,
    /// Remove from the work folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<Remove>,
    /// Write a text into the work folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub write: Option<Write>,
    /// Run another recipe of the pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    /// End the recipe as failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail: Option<Fail>,
}

/// One action of a step.
#[derive(Debug, Clone, Copy)]
#[expect(missing_docs, reason = "one variant per step field")]
pub enum Action<'s> {
    Run(&'s Run),
    Read(&'s Read),
    Let(&'s BTreeMap<String, String>),
    Require(&'s Require),
    Each(&'s Each),
    Emit(&'s BTreeMap<String, Json>),
    Files(&'s Files),
    Scan(&'s Scan),
    Copy(&'s Copy),
    Remove(&'s Remove),
    Write(&'s Write),
    Call(&'s str),
    Fail(&'s Fail),
}

impl Step {
    /// The step's actions: exactly one in a valid step.
    #[must_use]
    pub fn actions(&self) -> Vec<Action<'_>> {
        let mut out = Vec::new();
        if let Some(x) = &self.run {
            out.push(Action::Run(x));
        }
        if let Some(x) = &self.read {
            out.push(Action::Read(x));
        }
        if let Some(x) = &self.bind {
            out.push(Action::Let(x));
        }
        if let Some(x) = &self.require {
            out.push(Action::Require(x));
        }
        if let Some(x) = &self.each {
            out.push(Action::Each(x));
        }
        if let Some(x) = &self.emit {
            out.push(Action::Emit(x));
        }
        if let Some(x) = &self.files {
            out.push(Action::Files(x));
        }
        if let Some(x) = &self.scan {
            out.push(Action::Scan(x));
        }
        if let Some(x) = &self.copy {
            out.push(Action::Copy(x));
        }
        if let Some(x) = &self.remove {
            out.push(Action::Remove(x));
        }
        if let Some(x) = &self.write {
            out.push(Action::Write(x));
        }
        if let Some(x) = &self.call {
            out.push(Action::Call(x));
        }
        if let Some(x) = &self.fail {
            out.push(Action::Fail(x));
        }
        out
    }
}

/// An argument of a run step: a text template, or a CEL list spread into arguments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Arg {
    /// One argument, a text template.
    Text(String),
    /// Zero or more arguments.
    Spread {
        /// A CEL `list<string>`.
        spread: String,
    },
}

/// A value of a run step's environment: a text template, or a secret's reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum EnvValue {
    /// A text template.
    Text(String),
    /// A secret setting, resolved only when the step runs (FS-PACK-27).
    Secret {
        /// The setting.
        secret: String,
    },
}

/// Where a capture reads from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "the output streams")]
pub enum Stream {
    Stdout,
    Stderr,
    Both,
}

/// A parser of captured content (FS-PACK-31).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(missing_docs, reason = "named as FS-PACK-31's table")]
pub enum Parse {
    Text,
    Lines,
    Regex,
    Json,
    Jsonl,
    Plist,
    Xml,
}

/// A capture of a run step's output (FS-PACK-31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Capture {
    /// The stream.
    pub from: Stream,
    /// The name it is bound to.
    #[serde(rename = "as")]
    pub name: String,
    /// The parser.
    pub parse: Parse,
    /// The pattern of `parse: regex`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// The element name of `parse: xml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elements: Option<String>,
}

/// A run step (FS-PACK-30).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Run {
    /// A name looked up on the `PATH`, or a path.
    pub program: String,
    /// Its arguments.
    #[serde(default)]
    pub args: Vec<Arg>,
    /// The folder it runs in; `root` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Its environment variables.
    #[serde(default)]
    pub env: BTreeMap<String, EnvValue>,
    /// Seconds before it is killed; 900 when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_seconds: Option<u64>,
    /// The exit codes that count as success; `[0]` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<Vec<i32>>,
    /// What to capture of its output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture: Option<Capture>,
}

/// A read step (FS-PACK-31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    /// A text template of the path.
    pub path: String,
    /// The parser.
    pub parse: Parse,
    /// The name it is bound to.
    #[serde(rename = "as")]
    pub name: String,
    /// The pattern of `parse: regex`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// The element name of `parse: xml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elements: Option<String>,
    /// A missing file binds nothing instead of failing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
}

/// A require step (FS-PACK-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Require {
    /// A CEL condition.
    pub that: String,
    /// The pack's message when it is false.
    pub message: String,
}

/// An each step (FS-PACK-32).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Each {
    /// A CEL list.
    #[serde(rename = "in")]
    pub list: String,
    /// The name of the item.
    #[serde(rename = "as")]
    pub name: String,
    /// The steps run per item.
    pub steps: Vec<Step>,
}

/// A files step (FS-PACK-33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Files {
    /// A text template of the folder.
    #[serde(rename = "in")]
    pub folder: String,
    /// The glob.
    pub glob: String,
    /// The name it is bound to.
    #[serde(rename = "as")]
    pub name: String,
}

/// A scan step (FS-PACK-33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Scan {
    /// A text template of the folder.
    #[serde(rename = "in")]
    pub folder: String,
    /// A CEL `list<string>` of literals.
    #[serde(rename = "for")]
    pub literals: String,
    /// The name it is bound to.
    #[serde(rename = "as")]
    pub name: String,
}

/// A copy step (FS-PACK-33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    /// A text template of the source.
    pub from: String,
    /// A text template of the destination, in the work folder.
    pub to: String,
}

/// A remove step (FS-PACK-33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Remove {
    /// A text template of the path, in the work folder.
    pub path: String,
}

/// A write step (FS-PACK-33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Write {
    /// A text template of the path, in the work folder.
    pub path: String,
    /// A text template of the content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A pack file rendered as a template instead of `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// A fail step (FS-PACK-34).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fail {
    /// The message.
    pub message: String,
}

/// Hook bodies (FS-PACK-42).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Hooks {
    /// A text template of one feature's folder of hook bodies under `native/<target>/`.
    pub dir: String,
    /// Patterns of the modules a body may import.
    #[serde(default)]
    pub imports: Vec<String>,
    /// Patterns a body must not match.
    #[serde(default)]
    pub state_holder: Vec<String>,
}

/// How code and tool output are read (FS-PACK-21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadRules {
    /// The path of a source file.
    pub sources: String,
    /// A line of tool output that reports a problem, first match wins.
    #[serde(default)]
    pub problems: Vec<String>,
    /// The line that reports one test.
    pub test: String,
    /// The `result` of a passed test.
    pub passed: String,
    /// A template of a scenario's test name.
    pub test_name: String,
    /// A declaration other files can use.
    pub public: String,
    /// An import.
    pub import: String,
    /// A template of how another IR file's code is imported.
    pub module_import: String,
    /// A dependency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dependency: Option<String>,
    /// The files dependencies are read in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dependency_files: Option<String>,
    /// A template of the factory a module people own must export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factory: Option<String>,
    /// The trace mark above the code of each element a model implements.
    pub mark: String,
    /// The target language's comment syntax, removed before G3's judges read code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comments: Option<Comments>,
}

/// What the target's stores accept of a release (FS-PACK-01, read by FS-REL-26).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReleaseLimits {
    /// The largest build number the store accepts.
    #[schemars(range(min = 1))]
    pub build_max: u64,
}

/// A comment syntax (FS-PACK-21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Comments {
    /// What starts a comment that runs to the end of its line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// What opens a block comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_start: Option<String>,
    /// What closes a block comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_end: Option<String>,
}

/// A guide given to models (FS-PACK-25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    /// Its ID.
    pub id: String,
    /// The guide's file.
    pub file: String,
    /// The model roles it is for.
    pub roles: Vec<String>,
    /// The unit kinds it is for; every kind when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<String>>,
    /// A CEL condition over the unit record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

/// A package build files may name (FS-PACK-23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
}

/// Delivery forms and app facts (FS-PACK-39, FS-PACK-40).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Deliver {
    /// The app form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<Form>,
    /// The library form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<Form>,
    /// What each neutral capability becomes.
    #[serde(default)]
    pub capabilities: BTreeMap<String, Lowered>,
    /// What each data kind becomes.
    #[serde(default)]
    pub data: BTreeMap<String, Lowered>,
    /// Required-reason APIs.
    #[serde(default)]
    pub reasons: BTreeMap<String, Reason>,
    /// The JSON Schema of `annotations.marks.<target>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<String>,
    /// Icon roles.
    #[serde(default)]
    pub icons: BTreeMap<String, Icon>,
}

/// What a capability or data kind becomes on the target (FS-PACK-39).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lowered {
    /// From a kind the pack chooses to the values the app must declare.
    #[serde(default)]
    pub declares: BTreeMap<String, Vec<String>>,
    /// Patterns of the calls that need it.
    #[serde(default)]
    pub apis: Vec<String>,
}

/// A required-reason API (FS-PACK-39).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Reason {
    /// Its type.
    #[serde(rename = "type")]
    pub ty: String,
    /// Patterns of its calls.
    #[serde(default)]
    pub apis: Vec<String>,
    /// The reason codes a mark may give.
    #[serde(default)]
    pub codes: Vec<String>,
}

/// An icon role (FS-PACK-39).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Icon {
    /// The least size in pixels.
    pub size: u32,
    /// Whether it must be opaque.
    #[serde(default)]
    pub opaque: bool,
}

/// A delivery form (FS-PACK-40).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Form {
    /// Its units: template or data only.
    #[serde(default)]
    pub units: Vec<UnitDecl>,
    /// Its recipes.
    #[serde(default)]
    pub recipes: BTreeMap<String, Recipe>,
    /// Facts the platform's tools add to every product.
    #[serde(default)]
    pub implicit: Vec<Fact>,
    /// Globs of the tools' own files that are never drift.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// The name of G4's fifth layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// Dated store or registry rules.
    #[serde(default)]
    pub floors: Vec<Floor>,
    /// Registry forms of a library; the first is the default.
    #[serde(default)]
    pub forms: BTreeMap<String, LibraryForm>,
    /// Settings merged with the pack's.
    #[serde(default)]
    pub settings: BTreeMap<String, Setting>,
    /// The names each kind of surface element makes public.
    #[serde(default)]
    pub surface: BTreeMap<String, Vec<Surface>>,
    /// The extra packages the form's build files may name.
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    /// The checks of G5.
    #[serde(default)]
    pub checks: Vec<String>,
    /// For a check of `checks`, the identity field its emitted `value` must equal (13 FS-REL-38).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub equals: BTreeMap<String, String>,
}

/// A fact `{kind, value}`, `*` matching any text in `implicit`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    /// Its kind.
    pub kind: String,
    /// Its value.
    pub value: String,
}

/// A dated store or registry rule (FS-PACK-40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Floor {
    /// Its ID.
    pub id: String,
    /// The date from which it holds.
    pub after: String,
    /// What it asks.
    pub description: String,
    /// The `platform` value it reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// The least value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_least: Option<String>,
    /// A unit that must exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// A registry form of a library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryForm {
    /// What it is.
    pub description: String,
    /// The artifacts it makes.
    #[serde(default)]
    pub artifacts: Vec<String>,
}

/// A name a surface element makes public.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Surface {
    /// A text template.
    Name(String),
    /// A text template with a CEL condition over the element.
    When {
        /// The text template.
        name: String,
        /// The condition.
        when: String,
    },
}
