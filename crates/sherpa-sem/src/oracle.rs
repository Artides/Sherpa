//! Stored oracles: what is written at freeze, the check at the entry of G3 and G4, and the explicit
//! rewrite (FS-SEM-38…42). This module computes and compares bytes; the store writes them.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value as Json;
use sherpa_base::canonical::{CanonicalError, to_canonical_file};
use sherpa_base::{Diagnostic, RuleId};
use sherpa_ir::IrFile;
use sherpa_ir::model::header::Status;
use thiserror::Error;

use crate::program::Program;
use crate::vectors::{ORACLE_VERSION, vectors};
use crate::walks::walks;

/// A stored oracle of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Oracle {
    /// The vectors file of a domain, port or feature file.
    Vectors,
    /// The walks file of a feature.
    Walks,
}

impl Oracle {
    /// The file name under the version's tests folder.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Vectors => "vectors.json",
            Self::Walks => "walks.json",
        }
    }

    /// Its path, relative to the project's `.sherpa` folder (FS-REC, `tests/<id>/<version>/`).
    #[must_use]
    pub fn path(self, id: &str, version: &str) -> String {
        format!("tests/{id}/{version}/{}", self.file_name())
    }

    /// The stored oracles a file has: none for a composition (FS-SEM-38).
    #[must_use]
    pub const fn of(ir: &IrFile) -> &'static [Self] {
        match ir {
            IrFile::Domain(_) | IrFile::Port(_) => &[Self::Vectors],
            IrFile::Feature(_) => &[Self::Vectors, Self::Walks],
            IrFile::Composition(_) => &[],
        }
    }
}

/// Why an oracle cannot be computed or rewritten.
#[derive(Debug, Error)]
pub enum OracleError {
    /// The file has no oracle of this kind.
    #[error("{id} has no {kind} oracle")]
    NotHeld {
        /// The IR ID.
        id: String,
        /// The oracle's file name.
        kind: &'static str,
    },
    /// The file is a draft (FS-SEM-41).
    #[error("{0} is a draft; only a frozen file's oracle is rewritten")]
    Draft(String),
    /// The computed value is not canonical JSON.
    #[error(transparent)]
    Canonical(#[from] CanonicalError),
}

/// The bytes of a file's oracle as the engine computes it (FS-SEM-39).
///
/// # Errors
///
/// [`OracleError::NotHeld`] when the file has no such oracle; [`OracleError::Canonical`] when a
/// value cannot be written as canonical JSON.
pub fn compute(prog: &Program<'_>, oracle: Oracle) -> Result<String, OracleError> {
    let not_held = || OracleError::NotHeld {
        id: prog.id().to_owned(),
        kind: oracle.file_name(),
    };
    if !Oracle::of(&prog.entry().ir).contains(&oracle) {
        return Err(not_held());
    }
    match oracle {
        Oracle::Vectors => Ok(to_canonical_file(&vectors(prog).0.ok_or_else(not_held)?)?),
        Oracle::Walks => Ok(to_canonical_file(&walks(prog).ok_or_else(not_held)?)?),
    }
}

/// The oracle version a stored file declares, when it is JSON with an `oracle` member.
fn declared_version(stored: &str) -> Option<String> {
    let value: Json = serde_json::from_str(stored).ok()?;
    value.get("oracle")?.as_str().map(str::to_owned)
}

/// The check of one stored oracle at the entry of G3 or G4 (FS-SEM-40): `oracle/version` when it
/// is missing or of another oracle version (nothing is computed), `oracle/edited` when it differs
/// from what the engine computes, nothing when it is equal.
///
/// # Errors
///
/// As [`compute`].
pub fn check(
    prog: &Program<'_>,
    oracle: Oracle,
    path: &str,
    stored: Option<&str>,
) -> Result<Option<Diagnostic>, OracleError> {
    let rewrite = match oracle {
        Oracle::Vectors => "vectors.write",
        Oracle::Walks => "walks.write",
    };
    let version = stored.and_then(declared_version);
    if version.as_deref() != Some(ORACLE_VERSION) {
        return Ok(Some(
            Diagnostic::error(RuleId::new("oracle/version"))
                .at(path, None)
                .with("found", version.unwrap_or_default())
                .with("expected", ORACLE_VERSION)
                .with("rewrite", rewrite),
        ));
    }
    let computed = compute(prog, oracle)?;
    Ok((stored != Some(computed.as_str())).then(|| {
        Diagnostic::error(RuleId::new("oracle/edited"))
            .at(path, None)
            .with("rewrite", rewrite)
    }))
}

/// The outcome of rewriting a stored oracle (FS-SEM-41).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rewrite {
    /// The new bytes.
    #[serde(skip)]
    pub bytes: String,
    /// Whether they differ from the stored ones.
    pub changed: bool,
    /// The keys of the records that changed, were added or were removed, sorted by UTF-8 bytes.
    pub keys: Vec<String>,
}

/// Rewrites one stored oracle of a frozen file with the engine's oracle version (FS-SEM-41).
///
/// # Errors
///
/// [`OracleError::Draft`] for a draft; otherwise as [`compute`].
pub fn rewrite(
    prog: &Program<'_>,
    oracle: Oracle,
    stored: Option<&str>,
) -> Result<Rewrite, OracleError> {
    let header = prog.entry().ir.header();
    if header.status == Status::Draft {
        return Err(OracleError::Draft(header.id.clone()));
    }
    let bytes = compute(prog, oracle)?;
    let old: Json = stored
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Json::Null);
    let new: Json = serde_json::from_str(&bytes).unwrap_or(Json::Null);
    let before = records(&old);
    let after = records(&new);
    let keys: BTreeSet<String> = before
        .iter()
        .filter(|(k, v)| after.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .chain(after.keys().filter(|k| !before.contains_key(*k)).cloned())
        .collect();
    Ok(Rewrite {
        changed: stored != Some(bytes.as_str()),
        bytes,
        keys: keys.into_iter().collect(),
    })
}

/// The records of a stored oracle by their keys (FS-SEM-41).
fn records(value: &Json) -> BTreeMap<String, &Json> {
    let mut out = BTreeMap::new();
    let list = |name: &str| {
        value
            .get(name)
            .and_then(Json::as_array)
            .map_or(&[][..], Vec::as_slice)
    };
    let text = |v: &Json, name: &str| v.get(name).and_then(Json::as_str).unwrap_or("").to_owned();
    for s in list("scenarios") {
        out.insert(format!("scenario {}", text(s, "id")), s);
    }
    for w in list("walks") {
        out.insert(format!("walk {}", text(w, "id")), w);
    }
    for m in list("machines") {
        let key = format!(
            "machine {} {} {}",
            text(m, "machine"),
            text(m, "state"),
            text(m, "event")
        );
        out.insert(key, m);
    }
    for name in ["samples", "invariants", "cases"] {
        if let Some(v) = value.get(name) {
            out.insert(name.to_owned(), v);
        }
    }
    out
}
