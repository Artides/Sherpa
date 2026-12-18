//! `gc.plan` and `gc` (01 FS-REC-19, FS-REC-20; FS-PROTO-39): machine files past their limits.
//! The limits are the person's settings `gc.cacheDays`, `gc.cacheSize` and `gc.runLogDays`.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use super::{Host, to_value};
use crate::outcome::Outcome;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// The limits, from the settings folder (defaults: 30 days, 2 GB, 90 days).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// Cache entries not used for this many days go.
    pub cache_days: i64,
    /// Then the least recently used while the cache is over this many bytes.
    pub cache_size: u64,
    /// Run logs older than this many days go.
    pub run_log_days: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            cache_days: 30,
            cache_size: 2_000_000_000,
            run_log_days: 90,
        }
    }
}

/// `2 GB`, `500MB`, `1000` (bytes); powers of 1000.
fn size_of(text: &str) -> Option<u64> {
    let t = text.trim();
    let (digits, unit) = t
        .find(|c: char| !c.is_ascii_digit())
        .map_or((t, ""), |i| (&t[..i], t[i..].trim()));
    let n: u64 = digits.parse().ok()?;
    let factor = match unit {
        "" => 1,
        "KB" => 1000,
        "MB" => 1_000_000,
        "GB" => 1_000_000_000,
        _ => return None,
    };
    n.checked_mul(factor)
}

impl Limits {
    /// The limits the settings folder's `settings.yaml` names, defaults for the rest.
    #[must_use]
    pub fn of_home(home: Option<&Path>) -> Self {
        let mut out = Self::default();
        let Some(home) = home else { return out };
        let settings = sherpa_engine::release::home::Home::at(home).read("settings.yaml");
        let gc = &settings["gc"];
        if let Some(d) = gc["cacheDays"].as_i64() {
            out.cache_days = d;
        }
        match &gc["cacheSize"] {
            Value::Number(n) => {
                if let Some(n) = n.as_u64() {
                    out.cache_size = n;
                }
            }
            Value::String(s) => {
                if let Some(n) = size_of(s) {
                    out.cache_size = n;
                }
            }
            _ => {}
        }
        if let Some(d) = gc["runLogDays"].as_i64() {
            out.run_log_days = d;
        }
        out
    }
}

/// One machine file or folder `gc` would remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Removal {
    /// Its path, relative to the root.
    pub path: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// Days since it was last written.
    pub age_days: i64,
    /// The limit it passed: `gc.cacheDays`, `gc.cacheSize`, `gc.runLogDays`, or `done` for a
    /// staging copy of a finished flow.
    pub limit: String,
}

fn size(path: &Path) -> u64 {
    if path.is_dir() {
        std::fs::read_dir(path).map_or(0, |d| {
            d.filter_map(Result::ok).map(|e| size(&e.path())).sum()
        })
    } else {
        std::fs::metadata(path).map_or(0, |m| m.len())
    }
}

fn modified_ms(path: &Path) -> i64 {
    let newest = |p: &Path| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    };
    if path.is_dir() {
        std::fs::read_dir(path)
            .map_or(0, |d| {
                d.filter_map(Result::ok)
                    .map(|e| modified_ms(&e.path()))
                    .max()
                    .unwrap_or(0)
            })
            .max(newest(path))
    } else {
        newest(path)
    }
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_or_default(|d| d.filter_map(Result::ok).map(|e| e.path()).collect());
    out.sort();
    out
}

/// What `gc` would remove, in a fixed order.
#[must_use]
pub fn planned(host: &dyn Host, limits: &Limits) -> Vec<Removal> {
    let root = host.root();
    let now = host.now().millis();
    let rel = |p: &Path| {
        p.strip_prefix(root)
            .unwrap_or(p)
            .to_string_lossy()
            .into_owned()
    };
    let flows = sherpa_engine::flow::all(root);
    let open = flows.iter().any(|f| !f.finished());
    let mut out = Vec::new();
    // Staging copies of flows that are done or closed.
    for dir in entries(&root.join(sherpa_engine::flow::stage::STAGING)) {
        let name = dir
            .file_name()
            .map_or_default(|n| n.to_string_lossy().into_owned());
        let finished = flows
            .iter()
            .any(|f| f.id.to_string() == name && f.finished());
        if finished {
            out.push(Removal {
                path: rel(&dir),
                bytes: size(&dir),
                age_days: (now - modified_ms(&dir)).max(0) / DAY_MS,
                limit: "done".to_owned(),
            });
        }
    }
    // Cache entries; a cache entry an open flow may resume from stays (FS-REC-20).
    let mut cache: Vec<(i64, PathBuf)> = Vec::new();
    if !open {
        for folder in ["calls", "checks", "eval"] {
            for e in entries(&root.join(".sherpa/cache").join(folder)) {
                cache.push((modified_ms(&e), e));
            }
        }
    }
    let mut kept_bytes: u64 = 0;
    let mut kept: Vec<(i64, PathBuf, u64)> = Vec::new();
    for (at, p) in cache {
        let age = (now - at).max(0) / DAY_MS;
        let bytes = size(&p);
        if age > limits.cache_days {
            out.push(Removal {
                path: rel(&p),
                bytes,
                age_days: age,
                limit: "gc.cacheDays".to_owned(),
            });
        } else {
            kept_bytes = kept_bytes.saturating_add(bytes);
            kept.push((at, p, bytes));
        }
    }
    kept.sort();
    for (at, p, bytes) in kept {
        if kept_bytes <= limits.cache_size {
            break;
        }
        kept_bytes = kept_bytes.saturating_sub(bytes);
        out.push(Removal {
            path: rel(&p),
            bytes,
            age_days: (now - at).max(0) / DAY_MS,
            limit: "gc.cacheSize".to_owned(),
        });
    }
    for log in entries(&root.join(".sherpa/runs")) {
        let age = (now - modified_ms(&log)).max(0) / DAY_MS;
        if age > limits.run_log_days {
            out.push(Removal {
                path: rel(&log),
                bytes: size(&log),
                age_days: age,
                limit: "gc.runLogDays".to_owned(),
            });
        }
    }
    out
}

/// The `gc` limits a project file sets (FS-PROTO-39): they live in the person's settings folder
/// only, so `gc` in `.sherpa/config.yaml` or `.sherpa/settings.yaml` is `settings/out-of-scope`
/// at its key, and is never read.
#[must_use]
pub fn out_of_scope(root: &Path) -> Vec<sherpa_base::Diagnostic> {
    [
        sherpa_engine::release::config::CONFIG,
        sherpa_engine::release::config::SETTINGS,
    ]
    .iter()
    .filter(|rel| {
        sherpa_engine::release::config::read_value(root, rel)
            .get("gc")
            .is_some()
    })
    .map(|rel| {
        sherpa_base::Diagnostic::error(sherpa_base::RuleId::new("settings/out-of-scope"))
            .at(*rel, None)
            .pointer("/gc")
            .with("setting", "gc")
    })
    .collect()
}

/// `gc.plan`: what `gc` would remove; removes nothing. A project file's `gc` limits are reported
/// and not used (FS-PROTO-39).
pub fn plan(host: &dyn Host) -> Outcome {
    let limits = Limits::of_home(host.home());
    let found = planned(host, &limits);
    let total: u64 = found.iter().map(|r| r.bytes).sum();
    let scope = out_of_scope(host.root());
    match (to_value(&found), to_value(&limits), to_value(&scope)) {
        (Ok(f), Ok(l), Ok(d)) => {
            Outcome::ok(json!({"remove": f, "bytes": total, "limits": l, "diagnostics": d}))
        }
        (Err(o), _, _) | (_, Err(o), _) | (_, _, Err(o)) => *o,
    }
}

/// `gc`: removes what `gc.plan` lists, under the writer lock.
pub fn run(host: &dyn Host) -> Outcome {
    let cancel = sherpa_base::Cancel::new();
    let mut go = |env: &sherpa_engine::interview::Env<'_>| -> Outcome {
        let _held = match sherpa_engine::flow::lock::hold(env, "gc") {
            Ok(h) => h,
            Err(e) => return super::from_error(&e),
        };
        let limits = Limits::of_home(host.home());
        let found = planned(host, &limits);
        let mut removed = Vec::new();
        let mut freed: u64 = 0;
        for r in &found {
            let p = host.root().join(&r.path);
            let gone = if p.is_dir() {
                std::fs::remove_dir_all(&p)
            } else {
                std::fs::remove_file(&p)
            };
            if gone.is_ok() {
                freed = freed.saturating_add(r.bytes);
                removed.push(r.path.clone());
            }
        }
        Outcome::ok(json!({"removed": removed, "bytes": freed}))
    };
    host.with_env(&cancel, &mut go)
}
