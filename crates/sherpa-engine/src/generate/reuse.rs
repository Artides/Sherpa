//! Reuse from another tree (FS-GEN-24): the bodies of another checkout's model units enter this
//! project's unit cache, under the key they were validated under.

use std::path::Path;

use sherpa_base::Hash;
use sherpa_pack::load::Pack;

use super::cache::{self, CacheError};
use super::lock::{self, Origin};
use super::plan::{body, target_root};

/// What reuse took and skipped.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reused {
    /// The paths whose bodies entered the cache.
    pub taken: Vec<String>,
    /// The paths skipped: a person unit, or a file that is not what its entry says.
    pub skipped: Vec<String>,
}

/// Reads the tree of `target` in the project at `from` and caches its model bodies in `root`.
/// A lock this engine refuses takes nothing.
///
/// # Errors
///
/// [`CacheError`] when a body cannot be cached.
pub fn reuse(root: &Path, target: &str, from: &Path, pack: &Pack) -> Result<Reused, CacheError> {
    let mut out = Reused::default();
    let dir = target_root(from, target);
    let Ok(Some(lock)) = lock::read(from, target) else {
        return Ok(out);
    };
    let sources = regex::Regex::new(&pack.manifest.read.sources).ok();
    for (path, entry) in &lock.files {
        if entry.writer != "model" {
            continue;
        }
        let provenance = entry.provenance.as_ref();
        let bytes = std::fs::read(dir.join(path)).ok();
        let header = sources.as_ref().is_some_and(|r| r.is_match(path));
        let text = bytes
            .as_deref()
            .map(|b| body(b, header))
            .filter(|b| Hash::of_bytes(b) == entry.content)
            .and_then(|b| String::from_utf8(b.to_vec()).ok());
        match (entry.origin, text, provenance) {
            (Origin::Engine, Some(text), Some(prov)) => {
                cache::store(root, entry.validated_under, &text, prov)?;
                out.taken.push(path.clone());
            }
            _ => out.skipped.push(path.clone()),
        }
    }
    Ok(out)
}
