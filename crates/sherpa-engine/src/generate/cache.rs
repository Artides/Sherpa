//! The unit cache (FS-GEN-23): model units' bodies under the key they were validated under, with
//! their provenance. A machine file: deleting it changes no result, only whether a call is needed.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sherpa_base::Hash;

use super::lock::Provenance;

/// The cache's folder in the project.
pub const UNITS: &str = ".sherpa/cache/units";

/// One cached body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cached {
    /// The key it is validated under.
    pub key: Hash,
    /// The body, without a header line.
    pub body: String,
    /// The hash of the body.
    pub content: Hash,
    /// Who wrote it.
    pub provenance: Provenance,
}

fn path_of(root: &Path, key: &Hash) -> PathBuf {
    root.join(UNITS).join(format!("{}.json", key.short(64)))
}

/// Why a body could not be cached.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    /// The record has no canonical form.
    #[error(transparent)]
    Canonical(#[from] sherpa_base::CanonicalError),
    /// The file could not be written.
    #[error(transparent)]
    Store(#[from] sherpa_store::StoreError),
}

/// Writes `body` to the cache under `key`.
///
/// # Errors
///
/// [`CacheError`] when the file cannot be written.
pub fn store(
    root: &Path,
    key: Hash,
    body: &str,
    provenance: &Provenance,
) -> Result<(), CacheError> {
    let cached = Cached {
        key,
        body: body.to_owned(),
        content: Hash::of_bytes(body.as_bytes()),
        provenance: provenance.clone(),
    };
    let text = sherpa_base::to_canonical_file(&cached)?;
    sherpa_store::write_atomic(&path_of(root, &key), text.as_bytes())?;
    Ok(())
}

/// The body cached under `key`, when there is one whose content is what it says.
#[must_use]
pub fn lookup(root: &Path, key: &Hash) -> Option<Cached> {
    let text = std::fs::read_to_string(path_of(root, key)).ok()?;
    let cached: Cached = serde_json::from_str(&text).ok()?;
    (cached.key == *key && cached.content == Hash::of_bytes(cached.body.as_bytes()))
        .then_some(cached)
}
