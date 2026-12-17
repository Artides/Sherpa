//! What every element and every file share: element keys, origins, annotations, fields, conditions.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The keys every element has, in canonical order (FS-IR-11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// The element's ID, unique in its collection.
    #[schemars(regex(pattern = r"^[A-Za-z][A-Za-z0-9]*$"))]
    pub id: String,
    /// One line a person reads.
    #[schemars(regex(pattern = r"^[^\r\n]+$"))]
    pub title: String,
    /// One line, at most 240 characters.
    #[schemars(regex(pattern = r"^[^\r\n]+$"), length(max = 240))]
    pub description: String,
    /// Why the element is so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// Where it comes from; nested elements inherit their container's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub origin: Vec<Origin>,
    /// L1 profile annotations, L2 asset bindings and L3 marks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotations: Option<Annotations>,
}

/// One item of an origin (FS-IR-13): an externally tagged reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// A statement of the brief: a requirement (`R-n`), goal (`G-n`), exclusion (`X-n`),
    /// non-functional entry (`N-n`) or architecture entry (`A-n`) (SP-C, Q-WRITE-1).
    Brief(#[schemars(regex(pattern = r"^[RGXNA]-[1-9][0-9]*$"))] String),
    /// A decision record.
    Decision(#[schemars(regex(pattern = r"^D-[0-9a-f-]+$"))] String),
    /// A team rule.
    Rule(#[schemars(regex(pattern = r"^TR-[1-9][0-9]*$"))] String),
    /// A citation of this file.
    Citation(String),
    /// An assumption of this file.
    Assumption(String),
    /// Elements it is derived from.
    Inference(#[schemars(length(min = 1))] Vec<String>),
}

/// Annotations: aspects that change no behaviour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Annotations {
    /// Profile annotations by profile ID; their schemas are the profiles' own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, serde_json::Value>,
    /// Asset bindings (L2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<AssetBinding>,
    /// Marks by target (L3); their schemas are the packs' own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: BTreeMap<String, serde_json::Value>,
}

/// An element's binding to an asset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssetBinding {
    /// The asset's ID.
    pub asset: String,
    /// What the element takes from it; the asset's format says the form.
    pub bindings: serde_json::Value,
}

/// A typed field: a record field, an input, a param.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// A type expression (03).
    #[serde(rename = "type")]
    pub ty: String,
}

/// A named boolean expression: an invariant, a precondition, a postcondition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// A CEL expression of type `bool`.
    pub expr: String,
}

/// A domain or port error, or a domain or port event: an element with optional fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Fielded {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Field>,
}

/// Named arguments: argument name to CEL expression, sorted by name.
pub type Args = BTreeMap<String, String>;
