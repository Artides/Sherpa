//! `interpreter/oracle.ts`: the stored oracles of a frozen IR, `vectors.json` and for a feature `walks.json`. Written at
//! freeze and by the two rewrite commands, read afterwards; at the entry of G3 and G4 they are checked against the engine.

use crate::js::*;
use crate::version::{ORACLE_VERSION, build_vectors};
use crate::walks::build_walks;
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use std::path::PathBuf;
use std::rc::Rc;

type R<T> = Result<T, String>;

fn kinds_of(file: &IrFile) -> &'static [&'static str] {
    if file.kind == "feature" {
        &["vectors", "walks"]
    } else {
        &["vectors"]
    }
}

/// `computeOracles`: the bytes the engine would store now, by kind.
pub fn compute_oracles(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Vec<(&'static str, String)>> {
    let mut out = vec![(
        "vectors",
        format!(
            "{}\n",
            sherpa_js::stringify_pretty(&build_vectors(ws, file)?)
        ),
    )];
    if file.kind == "feature" {
        out.push((
            "walks",
            format!("{}\n", sherpa_js::stringify_pretty(&build_walks(ws, file)?)),
        ));
    }
    Ok(out)
}

pub fn oracle_path(root: &std::path::Path, file: &IrFile, kind: &str) -> PathBuf {
    sherpa_store::store::Paths::new(root)
        .tests(&file.id, &file.version)
        .join(format!("{kind}.json"))
}

/// `oracleProblems`: `{file, rule, message}` for each stored oracle of a frozen file that is missing, of another oracle
/// version, or not what this version computes.
pub fn oracle_problems(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Vec<Json>> {
    let mut problems = Vec::new();
    let mut computed: Option<Vec<(&'static str, String)>> = None;
    for &kind in kinds_of(file) {
        let path = oracle_path(&ws.root, file, kind);
        let rel = ws.rel(&path);
        let command = format!("sherpa {kind} write {}", file.id);
        let (id, version) = (&file.id, &file.version);
        let problem =
            |rule: &str, message: String| json!({"file": rel, "rule": rule, "message": message});
        if !path.exists() {
            problems.push(problem(
                "oracle/version",
                format!("{id} {version} has no {kind}.json: it was frozen before the engine wrote one. Run \"{command}\", which writes it and reopens G3"),
            ));
            continue;
        }
        let stored = read_text(&path)?;
        let oracle = match serde_json::from_str::<Json>(&stored) {
            Ok(Json::Null) | Err(_) => {
                problems.push(problem(
                    "oracle/edited",
                    format!("{kind}.json of {id} {version} is not valid JSON: it is not what the engine wrote"),
                ));
                continue;
            }
            Ok(Json::Object(o)) => o.get("oracle").cloned(),
            Ok(_) => None,
        };
        if oracle.as_ref().and_then(Json::as_str) != Some(ORACLE_VERSION) {
            let was = match &oracle {
                None | Some(Json::Null) => "with no version".to_string(),
                other => text(other.as_ref()),
            };
            problems.push(problem(
                "oracle/version",
                format!("{kind}.json of {id} {version} was computed by oracle {was}, and the engine's is {ORACLE_VERSION}. The file is left as it is; run \"{command}\", which rewrites it, shows what changes and reopens G3"),
            ));
            continue;
        }
        if computed.is_none() {
            computed = Some(compute_oracles(ws, file)?);
        }
        let now = computed
            .as_ref()
            .and_then(|c| c.iter().find(|(k, _)| *k == kind))
            .map(|(_, t)| t.as_str());
        if now != Some(stored.as_str()) {
            problems.push(problem(
                "oracle/edited",
                format!("{kind}.json of {id} {version} is not what oracle {ORACLE_VERSION} computes from the frozen IR: a stored oracle is never edited by hand. Run \"{command}\" to write it again"),
            ));
        }
    }
    Ok(problems)
}

fn records_of(stored: Option<&str>) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let Some(Ok(Json::Object(data))) = stored.map(serde_json::from_str::<Json>) else {
        return out;
    };
    let mut put = |key: String, value: Option<String>| match out.iter_mut().find(|(k, _)| *k == key)
    {
        Some(e) => e.1 = value,
        None => out.push((key, value)),
    };
    let str_of = |v: Option<&Json>| v.map(sherpa_js::stringify);
    for s in arr(data.get("scenarios")) {
        put(
            format!("scenario {}", text(get(Some(s), "id"))),
            str_of(get(Some(s), "records")),
        );
    }
    for w in arr(data.get("walks")) {
        put(
            format!("walk {}", text(get(Some(w), "id"))),
            str_of(Some(w)),
        );
    }
    for m in arr(data.get("machines")) {
        let key = format!(
            "{} {} {}",
            text(get(Some(m), "machine")),
            text(get(Some(m), "state")),
            text(get(Some(m), "event"))
        );
        put(key, str_of(get(Some(m), "outcomes")));
    }
    for key in ["invariants", "cases", "samples"] {
        if data.get(key).is_some() {
            put(key.to_string(), str_of(data.get(key)));
        }
    }
    out
}

/// `rewriteOracle`: rewrites one stored oracle of a frozen IR with the engine's oracle version, an explicit event.
pub fn rewrite_oracle(ws: &Rc<Workspace>, ir_id: &str, kind: &str) -> R<Json> {
    let Some(file) = ws.file(ir_id) else {
        return Err(format!("there is no IR {ir_id}"));
    };
    if !is(file.get("status"), "frozen") {
        return Err(format!(
            "{ir_id} {} is a draft; its oracles are written when it is frozen",
            file.version
        ));
    }
    if !kinds_of(&file).contains(&kind) {
        return Err(format!(
            "{ir_id} is a {}: only a feature has walks",
            file.kind
        ));
    }
    let path = oracle_path(&ws.root, &file, kind);
    let before = if path.exists() {
        Some(read_text(&path)?)
    } else {
        None
    };
    let computed = compute_oracles(ws, &file)?;
    let after = computed
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, t)| t.clone())
        .unwrap_or_default();
    let old = records_of(before.as_deref());
    let now = records_of(Some(&after));
    let mut keys: Vec<String> = Vec::new();
    for (k, _) in old.iter().chain(now.iter()) {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    let value = |list: &[(String, Option<String>)], k: &str| {
        list.iter()
            .find(|(x, _)| x == k)
            .and_then(|(_, v)| v.clone())
    };
    let mut records: Vec<String> = keys
        .into_iter()
        .filter(|k| value(&old, k) != value(&now, k))
        .collect();
    records.sort_by(|a, b| sherpa_js::compare_utf16(a, b));
    let changed = before.as_deref() != Some(after.as_str());
    if changed {
        sherpa_store::store::write_text(&path, after.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(
        json!({"ir": ir_id, "version": file.version, "kind": kind, "file": ws.rel(&path), "changed": changed, "records": records}),
    )
}
