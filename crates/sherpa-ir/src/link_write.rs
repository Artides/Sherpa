//! What only the engine writes into draft IR files (src/core/ir/link-write.ts): the interface snapshot of every
//! requirement, copied from the provider, and the hash of every bound asset, each as a recorded `link` or `asset-hash`
//! operation. A frozen file is never touched.

use crate::js::{arr, at, hash_of, is, sha256, truthy};
use crate::link::{provided_kind, snapshot_of};
use crate::operations::{Who, apply_and_record};
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use sherpa_yaml::compose::{Kind, Node};
use sherpa_yaml::scalars::Value as Scalar;
use std::path::Path;
use std::rc::Rc;

/// `dependencyOrder`: providers before the files that require them.
pub fn dependency_order(ws: &Workspace) -> Vec<Rc<IrFile>> {
    fn visit(
        ws: &Workspace,
        file: &Rc<IrFile>,
        trail: &mut Vec<String>,
        done: &mut Vec<Rc<IrFile>>,
    ) {
        if done.iter().any(|f| Rc::ptr_eq(f, file)) || trail.contains(&file.id) {
            return;
        }
        trail.push(file.id.clone());
        for requirement in arr(file.get("requires")) {
            if let Some(next) = at(requirement, "ir")
                .and_then(Json::as_str)
                .and_then(|id| ws.file(id))
            {
                visit(ws, &next, trail, done);
            }
        }
        done.push(file.clone());
    }
    let mut done = Vec::new();
    for file in &ws.files {
        visit(ws, file, &mut Vec::new(), &mut done);
    }
    done
}

fn project_path(root: &Path, rel: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(sherpa_settings::join(&[&root.display().to_string(), rel]))
}

fn write(root: &Path, file: &str, op: Json) -> Result<(), String> {
    let after = apply_and_record(root, file, &op, &Who::default())?;
    sherpa_store::store::write_text(&project_path(root, file), after.as_bytes())
        .map_err(|e| e.to_string())
}

/// `writeLinks`: the files changed.
pub fn write_links(root: &Path) -> Result<Vec<String>, String> {
    let mut changed = fill_missing_hashes(root)?;
    let order: Vec<String> = dependency_order(&*crate::load(root)?)
        .iter()
        .map(|f| f.id.clone())
        .collect();
    for id in order {
        let ws = crate::load(root)?;
        let Some(file) = ws.file(&id) else { continue };
        if is(file.get("status"), "frozen") {
            continue;
        }
        let mut set = Vec::new();
        for (i, requirement) in arr(file.get("requires")).iter().enumerate() {
            let Some(provider) = ws.provider_of(&file, requirement) else {
                continue;
            };
            let uses = arr(at(requirement, "uses"));
            let names: Vec<String> = uses
                .iter()
                .filter_map(|u| u.as_str().map(String::from))
                .collect();
            if names.len() != uses.len()
                || !names.iter().all(|u| {
                    provided_kind(provider.data(), u).is_some_and(|k| truthy(Some(&json!(k))))
                })
            {
                continue;
            }
            let expected = snapshot_of(&provider, &names);
            if let Some(snapshot) = at(requirement, "snapshot")
                && truthy(Some(snapshot))
                && hash_of(snapshot) == hash_of(&expected)
            {
                continue;
            }
            set.push(json!({"path": ["requires", i, "snapshot"], "value": expected}));
        }
        for (i, asset) in arr(file.get("assets")).iter().enumerate() {
            let rel = at(asset, "path").and_then(Json::as_str).unwrap_or_default();
            let Ok(bytes) = std::fs::read(project_path(root, rel)) else {
                continue;
            };
            let hash = sha256(&bytes);
            if is(at(asset, "hash"), &hash) {
                continue;
            }
            set.push(json!({"path": ["assets", i, "hash"], "value": hash}));
        }
        if set.is_empty() {
            continue;
        }
        write(
            root,
            &file.path,
            json!({"kind": "set", "by": "link", "set": set}),
        )?;
        if !changed.contains(&file.path) {
            changed.push(file.path.clone());
        }
    }
    Ok(changed)
}

fn key_is(n: &Node, key: &str) -> bool {
    matches!(&n.kind, Kind::Scalar(Scalar::Str(k)) if *k == key.encode_utf16().collect::<Vec<u16>>())
}

/// `map.get(key)` on a parsed map: the first pair with that key.
fn value_of<'a>(map: &'a Node, key: &str) -> Option<Option<&'a Node>> {
    let Kind::Map(pairs) = &map.kind else {
        return None;
    };
    pairs
        .iter()
        .find(|p| key_is(&p.key, key))
        .map(|p| p.value.as_ref())
}

fn string_of(n: Option<&Node>) -> Option<String> {
    match n.map(|n| &n.kind) {
        Some(Kind::Scalar(Scalar::Str(s))) => Some(String::from_utf16_lossy(s)),
        _ => None,
    }
}

/// `fillMissingHashes`: an asset bound with no hash, in a draft no schema accepts yet, gets its hash.
fn fill_missing_hashes(root: &Path) -> Result<Vec<String>, String> {
    let dir = root.join(".sherpa").join("ir");
    let mut changed = Vec::new();
    for path in sherpa_store::store::list_files(&dir, ".yaml") {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let doc = sherpa_yaml::document::SourceDocument::parse(&text)?;
        if !doc.syntax.is_empty() {
            continue;
        }
        let Some(top) = doc
            .doc
            .contents
            .as_ref()
            .filter(|n| matches!(n.kind, Kind::Map(_)))
        else {
            continue;
        };
        if string_of(value_of(top, "status").flatten()).as_deref() == Some("frozen") {
            continue;
        }
        let Some(Some(assets)) = value_of(top, "assets") else {
            continue;
        };
        let Kind::Seq(items) = &assets.kind else {
            continue;
        };
        let mut set = Vec::new();
        for (i, asset) in items.iter().enumerate() {
            if !matches!(asset.kind, Kind::Map(_)) || value_of(asset, "hash").is_some() {
                continue;
            }
            let Some(rel) = string_of(value_of(asset, "path").flatten()) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(project_path(root, &rel)) else {
                continue;
            };
            set.push(json!({"path": ["assets", i, "hash"], "value": sha256(&bytes)}));
        }
        if set.is_empty() {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let file = format!(".sherpa/ir/{name}");
        write(
            root,
            &file,
            json!({"kind": "set", "by": "asset-hash", "set": set}),
        )?;
        changed.push(file);
    }
    Ok(changed)
}
