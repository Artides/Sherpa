//! The header every IR file has (FS-IR-01), and the header's own records.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::common::{Meta, Origin};
use crate::version::{Range, Version};

/// The four kinds of IR file.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Shared business concepts.
    Domain,
    /// A capability from the platform.
    Port,
    /// A vertical piece of the app.
    Feature,
    /// The app shell.
    Composition,
}

impl Kind {
    /// The kind's name as written.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Domain => "domain",
            Self::Port => "port",
            Self::Feature => "feature",
            Self::Composition => "composition",
        }
    }
}

/// Draft or frozen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// Changed only by recorded operations.
    Draft,
    /// Never changes.
    Frozen,
}

/// The header of an IR file, in canonical order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    /// The format version, `"1.0"`.
    pub sherpa: String,
    /// The kind of the body.
    pub kind: Kind,
    /// The IR ID.
    #[schemars(regex(pattern = r"^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$"))]
    pub id: String,
    /// The version.
    pub version: Version,
    /// Draft or frozen.
    pub status: Status,
    /// One line, 1–80 characters.
    #[schemars(regex(pattern = r"^[^\r\n]+$"), length(min = 1, max = 80))]
    pub title: String,
    /// One line, 1–240 characters.
    #[schemars(regex(pattern = r"^[^\r\n]+$"), length(min = 1, max = 240))]
    pub description: String,
    /// Why the file is so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// Where it comes from.
    #[schemars(length(min = 1))]
    pub origin: Vec<Origin>,
    /// The files it requires.
    pub requires: Vec<Requirement>,
    /// The nameable elements other files may name.
    pub provides: Vec<String>,
    /// Profiles used.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<ProfileUse>,
    /// L2 assets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<Asset>,
    /// Why elements sit above L0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ladder: Vec<LadderEntry>,
    /// Declared differences between targets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variances: Vec<Variance>,
    /// How risky the file is.
    pub risk: Risk,
    /// Quoted documentation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<Citation>,
    /// Unverified statements.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<Assumption>,
    /// Written by the freeze.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen: Option<Frozen>,
}

/// A requirement on another file (FS-IR-61).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    /// The provider's IR ID.
    #[schemars(regex(pattern = r"^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$"))]
    pub ir: String,
    /// The alias references use.
    #[serde(rename = "as")]
    #[schemars(regex(pattern = r"^[a-z][A-Za-z0-9]*$"))]
    pub alias: String,
    /// The versions accepted.
    pub version: Range,
    /// The version and interface checked against, written by the engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<Pin>,
}

/// A pin (FS-IR-66).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    /// The provider's version.
    pub version: Version,
    /// The hash of the interfaces used.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub interface: String,
}

/// A profile used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProfileUse {
    /// The profile's ID.
    pub id: String,
    /// The versions accepted.
    pub version: Range,
}

/// An asset (FS-IR-80).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its path in the project.
    pub path: String,
    /// Its format.
    pub format: AssetFormat,
    /// The version of the format.
    pub format_version: String,
    /// The hash of its bytes, written by the engine.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub hash: String,
    /// The path of its manifest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<String>,
}

/// An asset format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum AssetFormat {
    Rive,
    Lottie,
    Dtcg,
    Strings,
    Vector,
    Png,
}

/// A ladder entry (FS-IR-77).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LadderEntry {
    /// The element; absent for a port itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// The rung taken.
    pub rung: Rung,
    /// Why.
    #[schemars(length(min = 1))]
    pub origin: Vec<Origin>,
    /// Why each lower rung was not enough.
    pub rejected: Vec<Rejected>,
}

/// A rung.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[allow(missing_docs)]
pub enum Rung {
    L0,
    L1,
    L2,
    L3,
    L4,
}

/// A lower rung and why it was not enough.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Rejected {
    /// The rung.
    pub rung: Rung,
    /// Why not.
    pub reason: String,
}

/// A declared difference between targets (FS-IR-82).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Variance {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The element that differs.
    pub element: String,
    /// What differs, per target.
    #[schemars(length(min = 1))]
    pub targets: BTreeMap<String, String>,
    /// Why.
    pub reason: String,
}

/// How risky a file is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Risk {
    /// The level.
    pub level: RiskLevel,
    /// Why.
    pub reasons: Vec<String>,
}

/// A risk level.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
}

/// Quoted documentation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Citation {
    /// Its ID in the file.
    pub id: String,
    /// Where it was read.
    pub url: String,
    /// The version of what was read.
    pub version: String,
    /// The words quoted.
    pub excerpt: String,
    /// When it was read.
    pub retrieved: String,
    /// The path of a stored copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<String>,
}

/// An unverified statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Assumption {
    /// Its ID in the file.
    pub id: String,
    /// The statement.
    pub statement: String,
}

/// What a freeze wrote (FS-IR-71).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Frozen {
    /// The content hash.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub hash: String,
    /// The act's record ID.
    pub act: String,
    /// When.
    pub at: String,
}
