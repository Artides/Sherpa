//! A change made in a copy of the project, brought into the project in one journaled step (S1-02, P-A, P-B).

use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

fn skip() -> &'static Regex {
    static SKIP: OnceLock<Regex> = OnceLock::new();
    SKIP.get_or_init(|| {
        Regex::new(r"^(\.git|\.sherpa/runs|\.sherpa/cache|\.sherpa/\.lock|\.sherpa/changes/[^/]+/apply)(/|$)|(^|/)(\.swiftpm|\.build|build|\.gradle|DerivedData|node_modules)(/|$)|\.sherpa-tmp$").unwrap()
    })
}

/// What a swap writes, in order, and removes.
#[derive(Debug, Default, PartialEq)]
pub struct Journal {
    pub write: Vec<String>,
    pub remove: Vec<String>,
}

fn hashes(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    fn visit(root: &Path, rel: &str, out: &mut BTreeMap<String, String>) {
        let Ok(entries) = fs::read_dir(if rel.is_empty() {
            root.to_path_buf()
        } else {
            root.join(rel)
        }) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            if skip().is_match(&path) {
                continue;
            }
            let Ok(meta) = fs::metadata(root.join(&path)) else {
                continue;
            };
            if meta.is_dir() {
                visit(root, &path, out);
            } else if meta.is_file()
                && let Ok(bytes) = fs::read(root.join(&path))
            {
                out.insert(path, format!("{:x}", Sha256::digest(&bytes)));
            }
        }
    }
    visit(root, "", &mut out);
    out
}

fn js_sort(v: &mut [String]) {
    v.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

/// The files of `copy` that differ from the project's, and the project's files the copy no longer has.
pub fn differences(project: &Path, copy: &Path, first: &[String], under: Option<&str>) -> Journal {
    let within = |m: BTreeMap<String, String>| -> BTreeMap<String, String> {
        match under {
            None => m,
            Some(u) => m
                .into_iter()
                .filter(|(p, _)| p == u || p.starts_with(&format!("{u}/")))
                .collect(),
        }
    };
    let before = within(hashes(project));
    let after = within(hashes(copy));
    let write: Vec<String> = after
        .iter()
        .filter(|(p, h)| before.get(*p) != Some(*h))
        .map(|(p, _)| p.clone())
        .collect();
    let mut rest: Vec<String> = write
        .iter()
        .filter(|p| !first.contains(p))
        .cloned()
        .collect();
    js_sort(&mut rest);
    let mut ordered: Vec<String> = first
        .iter()
        .filter(|p| write.contains(p))
        .cloned()
        .collect();
    ordered.extend(rest);
    let mut remove: Vec<String> = before
        .keys()
        .filter(|p| !after.contains_key(*p))
        .cloned()
        .collect();
    js_sort(&mut remove);
    Journal {
        write: ordered,
        remove,
    }
}

fn apply_dir(project: &Path, id: &str) -> std::path::PathBuf {
    project
        .join(".sherpa")
        .join("changes")
        .join(id)
        .join("apply")
}

/// Brings the differences of `copy` into the project, journaled; gives the paths changed.
pub fn swap_in(
    project: &Path,
    copy: &Path,
    id: &str,
    first: &[String],
    under: Option<&str>,
) -> Result<Vec<String>, String> {
    let journal = differences(project, copy, first, under);
    let dir = apply_dir(project, id);
    let _ = fs::remove_dir_all(&dir);
    for path in &journal.write {
        let to = dir.join("files").join(path);
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::copy(copy.join(path), &to).map_err(|e| e.to_string())?;
    }
    let text =
        serde_json::to_string_pretty(&json!({"write": journal.write, "remove": journal.remove}))
            .unwrap();
    crate::store::write_text(&dir.join("journal.json"), format!("{text}\n").as_bytes())
        .map_err(|e| e.to_string())?;
    finish(project, &dir)?;
    Ok(journal.write.into_iter().chain(journal.remove).collect())
}

fn finish(project: &Path, dir: &Path) -> Result<(), String> {
    let text = fs::read_to_string(dir.join("journal.json")).map_err(|e| e.to_string())?;
    let journal: Value =
        serde_json::from_str(&text).map_err(|_| "the text is not valid JSON".to_string())?;
    let list = |k: &str| -> Vec<String> {
        journal
            .get(k)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    for path in list("write") {
        let staged = dir.join("files").join(&path);
        if !staged.exists() {
            continue;
        }
        let to = project.join(&path);
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::rename(&staged, &to).map_err(|e| e.to_string())?;
    }
    for path in list("remove") {
        let _ = fs::remove_file(project.join(path));
    }
    let _ = fs::remove_dir_all(dir);
    Ok(())
}

/// Finishes every swap a process left part way, and takes away what one left before its journal was written.
pub fn finish_swaps(project: &Path) -> Result<Vec<String>, String> {
    let changes = project.join(".sherpa").join("changes");
    let Ok(entries) = fs::read_dir(&changes) else {
        return Ok(Vec::new());
    };
    let mut done = Vec::new();
    for id in entries
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
    {
        let dir = changes.join(&id).join("apply");
        if !dir.exists() {
            continue;
        }
        if dir.join("journal.json").exists() {
            finish(project, &dir)?;
            done.push(id);
        } else {
            let _ = fs::remove_dir_all(&dir);
        }
    }
    Ok(done)
}
