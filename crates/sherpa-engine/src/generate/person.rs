//! Code people keep (FS-GEN-36…38): the units record `.sherpa/units/<target>.yaml` beside the
//! lock, the canonical copy of each person unit under `.sherpa/units/<target>/files/`, and the
//! proposals generation writes under `.sherpa/units/<target>/proposals/` when a person unit no
//! longer passes its IR's check.
//!
//! The record is written only by an apply: a flow's green light adopts a unit (08 FS-FLOW-50), a
//! generation renews or retires one (FS-GEN-37). Nothing here reads a person's bytes into a model's
//! context; that is refused where contexts are assembled (FS-GEN-38).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId};

use super::lock::Rung;

/// A record that does not read (exit 1).
pub const UNREADABLE: RuleId = RuleId::new("units/unreadable");

/// The units record of `target`, relative to the project's root.
#[must_use]
pub fn record_path(target: &str) -> String {
    format!(".sherpa/units/{target}.yaml")
}

/// The canonical copy of the person unit at `path` of `target`.
#[must_use]
pub fn canonical_path(target: &str, path: &str) -> String {
    format!(".sherpa/units/{target}/files/{path}")
}

/// The proposal generation wrote for the person unit at `path` of `target` (FS-GEN-37).
#[must_use]
pub fn proposal_path(target: &str, path: &str) -> String {
    format!(".sherpa/units/{target}/proposals/{path}")
}

/// The format of the record, written `sherpa: "1.0"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Format {
    /// Format 1.0.
    #[default]
    #[serde(rename = "1.0")]
    V1,
}

/// The person units of one target (FS-GEN-36).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitsRecord {
    /// `"1.0"`.
    pub sherpa: Format,
    /// The target.
    pub target: String,
    /// Each person unit, by its path in the target's tree.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub units: BTreeMap<String, PersonUnit>,
    /// The raised caps on person units, by IR file (08 FS-FLOW-52).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub caps: BTreeMap<String, Cap>,
    /// The person units that gave way to the engine's code, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retired: Vec<Retired>,
}

/// One person unit (FS-GEN-36).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonUnit {
    /// The unit's ID.
    pub unit: String,
    /// The IR it is made from.
    pub ir: String,
    /// That IR's version.
    pub version: String,
    /// Its rung.
    pub rung: Rung,
    /// For a `unit`: `pack-gap`, `model-capability`, `platform-quirk` or `neutral`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The owner a person named.
    pub owner: String,
    /// The hash of its body.
    pub hash: Hash,
    /// The act that adopted it: a green light.
    pub act: RecordId,
    /// The key it was last checked under.
    pub key: Hash,
    /// `current`, `stale` or `escalated`.
    pub status: String,
    /// The count of `keep` decisions.
    #[serde(default)]
    pub keeps: u32,
    /// The keys it was renewed under, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renewed: Vec<Hash>,
}

/// A raised cap (08 FS-FLOW-52).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cap {
    /// The number of person units allowed for the file on the target.
    pub n: u32,
    /// The act that raised it: a green light.
    pub act: RecordId,
}

/// A person unit that gave way (FS-GEN-37, 08 FS-FLOW-36).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Retired {
    /// Its path.
    pub path: String,
    /// Its unit.
    pub unit: String,
    /// Why: `accept` (a person's answer), `seed` (a seed a regeneration passed on).
    pub why: String,
    /// The act it was retired under: a green light, when a flow retired it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<RecordId>,
}

impl UnitsRecord {
    /// An empty record of `target`.
    #[must_use]
    pub fn new(target: &str) -> Self {
        Self {
            target: target.to_owned(),
            ..Self::default()
        }
    }

    /// The caps, as G4's person-unit condition reads them: by `<ir>@<target>`.
    #[must_use]
    pub fn caps_by_subject(&self) -> BTreeMap<String, u32> {
        self.caps
            .iter()
            .map(|(ir, c)| (format!("{ir}@{}", self.target), c.n))
            .collect()
    }
}

/// The units record of `target` in the project at `root`; `None` when there is none.
///
/// # Errors
///
/// `units/unreadable` when it does not read.
pub fn read(root: &Path, target: &str) -> Result<Option<UnitsRecord>, Box<Diagnostic>> {
    let rel = record_path(target);
    let Ok(text) = std::fs::read_to_string(root.join(&rel)) else {
        return Ok(None);
    };
    let source = sherpa_text::read(&text, &rel);
    if let Some(d) = source.diagnostics.first() {
        return Err(Box::new(d.clone()));
    }
    let data = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
    serde_json::from_value(data).map(Some).map_err(|e| {
        Box::new(
            Diagnostic::error(UNREADABLE)
                .at(rel, None)
                .with("reason", e.to_string()),
        )
    })
}

/// The record's bytes, in canonical form.
///
/// # Errors
///
/// When it has no YAML form, which a record never lacks.
pub fn text(record: &UnitsRecord) -> Result<String, sherpa_brief::write::WriteError> {
    sherpa_brief::write::to_text(record)
}

/// Every person unit's path of `target` in the project at `root`.
#[must_use]
pub fn paths(root: &Path, target: &str) -> Vec<String> {
    read(root, target)
        .ok()
        .flatten()
        .map_or_else(Vec::new, |r| r.units.into_keys().collect())
}
