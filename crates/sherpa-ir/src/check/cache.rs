//! The check cache: each file's diagnostics kept by a key over everything its check reads, so an
//! unchanged file, whose providers are unchanged, is not checked again (FS-IR-83).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use sherpa_base::{Diagnostic, Hash, Hashed, hash_of};

use super::{Checker, Context, sort};
use crate::link::{Links, link};
use crate::project::{Entry, Snapshot};

/// The cache folder, relative to the project root: machine files, never committed.
pub const CACHE_DIR: &str = ".sherpa/cache/checks";

/// What a cached check returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cached {
    /// The diagnostics, equal to an uncached check's.
    pub diagnostics: Vec<Diagnostic>,
    /// The files checked again (not from the cache).
    pub checked: BTreeSet<String>,
}

#[derive(Serialize)]
struct Key<'a> {
    engine: &'static str,
    file: &'a str,
    providers: BTreeMap<String, &'a str>,
    failed: Vec<&'a str>,
    assets: Vec<(String, Option<Hash>)>,
    brief: Option<&'a BTreeSet<String>>,
    decisions: Option<&'a BTreeSet<String>>,
    rules: Option<&'a BTreeSet<String>>,
    targets: Option<&'a BTreeSet<String>>,
    context_tokens: Option<u64>,
}

impl Hashed for Key<'_> {
    const PURPOSE: &'static str = "ir-check/1";
}

/// Every file `id` resolves to, directly or through its providers.
pub(crate) fn providers<'s>(links: &Links<'s>, id: &str, out: &mut BTreeMap<String, &'s Entry>) {
    for resolution in links.of(id).into_iter().flat_map(BTreeMap::values) {
        let provider = resolution.provider;
        let key = format!("{}@{}", provider.ir.header().id, resolution.version);
        if out.insert(key, provider).is_none() {
            providers(links, &provider.ir.header().id, out);
        }
    }
}

fn key(entry: &Entry, links: &Links<'_>, context: &Context) -> Option<Hash> {
    let id = &entry.ir.header().id;
    let mut resolved = BTreeMap::new();
    providers(links, id, &mut resolved);
    // The bytes of every asset the file or a provider declares: catalogues are read across files.
    let assets = match &context.root {
        Some(root) => std::iter::once(entry)
            .chain(resolved.values().copied())
            .flat_map(|e| e.ir.header().assets.iter())
            .map(|a| {
                let bytes = std::fs::read(root.join(&a.path)).ok();
                (a.path.clone(), bytes.map(|b| Hash::of_bytes(&b)))
            })
            .collect(),
        None => Vec::new(),
    };
    let failed = entry
        .ir
        .header()
        .requires
        .iter()
        .filter(|r| links.failed(id, &r.alias))
        .map(|r| r.alias.as_str())
        .collect();
    hash_of(&Key {
        engine: env!("CARGO_PKG_VERSION"),
        file: &entry.text,
        providers: resolved
            .into_iter()
            .map(|(k, e)| (k, e.text.as_str()))
            .collect(),
        failed,
        assets,
        brief: context.brief.as_ref(),
        decisions: context.decisions.as_ref(),
        rules: context.rules.as_ref(),
        targets: context.targets.as_ref(),
        context_tokens: context.context_tokens,
    })
    .ok()
}

/// Checks `snapshot` as [`super::check`] does, reusing each file's diagnostics from `cache` when its
/// key is unchanged and storing the ones it computes. Writes only under `cache`. Only a write may
/// call it (14 FS-PROTO-05, Q-PROTO-1); a read calls [`check_reading`].
#[must_use]
pub fn check_cached(snapshot: &Snapshot, context: &Context, cache: &Path) -> Cached {
    checked(snapshot, context, cache, true)
}

/// Checks `snapshot` as [`check_cached`] does, reusing what `cache` holds and computing the rest in
/// memory, but writing nothing: what a read uses (14 FS-PROTO-05, Q-PROTO-1).
#[must_use]
pub fn check_reading(snapshot: &Snapshot, context: &Context, cache: &Path) -> Cached {
    checked(snapshot, context, cache, false)
}

fn checked(snapshot: &Snapshot, context: &Context, cache: &Path, store: bool) -> Cached {
    let mut out = snapshot.diagnostics.clone();
    let links = link(snapshot, &mut out);
    let mut rechecked = BTreeSet::new();
    for (id, entry) in &snapshot.working {
        let key = key(entry, &links, context);
        let path = key.map(|k| cache.join(format!("{}.json", k.short(64))));
        let stored: Option<Vec<Diagnostic>> = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok());
        if let Some(reused) = stored {
            out.extend(reused);
            continue;
        }
        let mut checker = Checker::new(snapshot, &links, entry, context);
        checker.run();
        let found = checker.finish();
        if store
            && let Some(p) = path
            && let Ok(bytes) = sherpa_base::to_canonical_bytes(&found)
        {
            // A cache that cannot be written only costs time.
            let _ = sherpa_store::write_atomic(&p, &bytes);
        }
        out.extend(found);
        rechecked.insert(id.clone());
    }
    sort(&mut out);
    Cached {
        diagnostics: out,
        checked: rechecked,
    }
}
