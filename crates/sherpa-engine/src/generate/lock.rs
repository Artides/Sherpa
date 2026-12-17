//! The lock of a target (FS-GEN-13, FS-GEN-14): every file of the generated tree, with the key it
//! was written and last validated under and the hash of its body.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RuleId};

/// The lock of `target`, relative to the project root: kept with the engine's records, never in
/// the generated tree, so the generated code holds nothing of the engine's.
#[must_use]
pub fn path(target: &str) -> String {
    format!(".sherpa/locks/{target}.json")
}
/// The one lock format this engine reads and writes.
pub const FORMAT: u32 = 1;

/// The lock of one target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Lock {
    /// `1`.
    pub format: u32,
    /// The target.
    pub target: String,
    /// The pack it was written with.
    pub pack: PackRef,
    /// Each file of the tree, by path relative to the target's root.
    pub files: BTreeMap<String, LockEntry>,
}

/// The pack a lock was written with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackRef {
    /// Its target.
    pub target: String,
    /// Its version.
    pub version: String,
    /// Its pack hash.
    pub hash: Hash,
}

/// Who a file's bytes come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// The engine: a program or the implementer.
    Engine,
    /// A person (FS-GEN-36).
    Person,
}

/// A person unit's rung (FS-GEN-36).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rung {
    /// Kept as written; programs renew it.
    Seed,
    /// Kept as a whole unit.
    Unit,
}

/// Who wrote a model unit's body. Enters no key and no hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provenance {
    /// The model.
    pub model: String,
    /// The provider.
    pub provider: String,
    /// The effort.
    pub effort: String,
    /// The hash of the call that wrote the body.
    pub call: Hash,
    /// The repair attempts the body took.
    pub repairs: u32,
}

/// One file of the lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockEntry {
    /// The unit's ID.
    pub unit: String,
    /// `template`, `data` or `model`.
    pub writer: String,
    /// The IR it is made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ir: Option<String>,
    /// That IR's version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The key the bytes were written under.
    pub key: Hash,
    /// The key the checks last passed under.
    pub validated_under: Hash,
    /// For a model unit, the inputs half of `validatedUnder`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<Hash>,
    /// For a model unit, the process half of `validatedUnder`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<Hash>,
    /// The hash of the body.
    pub content: Hash,
    /// Who the bytes come from.
    pub origin: Origin,
    /// A person unit's rung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rung: Option<Rung>,
    /// Who wrote a model unit's body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
}

/// The lock of `target` read from the project at `root`: `None` when there is none; `gen/lock-format` when it
/// is not a lock this engine writes (FS-GEN-14).
///
/// # Errors
///
/// The `gen/lock-format` diagnostic.
pub fn read(root: &Path, target: &str) -> Result<Option<Lock>, Box<Diagnostic>> {
    let relative = path(target);
    let path = root.join(&relative);
    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(None);
    };
    let refuse = |reason: String| {
        Box::new(
            Diagnostic::error(RuleId::new("gen/lock-format"))
                .at(relative.clone(), None)
                .with("reason", reason),
        )
    };
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| refuse(e.to_string()))?;
    if value.get("format").and_then(serde_json::Value::as_u64) != Some(u64::from(FORMAT)) {
        return Err(refuse(format!("format is not {FORMAT}")));
    }
    let lock: Lock = serde_json::from_value(value).map_err(|e| refuse(e.to_string()))?;
    if lock.target != target {
        return Err(refuse(format!("the lock is of target {}", lock.target)));
    }
    Ok(Some(lock))
}

/// The lock's bytes: canonical JSON (FS-REC-08).
///
/// # Errors
///
/// When it has no canonical form, which a lock never lacks.
pub fn bytes(lock: &Lock) -> Result<String, sherpa_base::CanonicalError> {
    sherpa_base::to_canonical_file(lock)
}
