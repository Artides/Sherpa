//! `ir/version.ts` (`checkVersion`) and `interpreter/vectors.ts`.

use crate::interp::run_scenarios;
use crate::js::*;
use crate::link::{ir_hash, snapshot_of};
use crate::samples::{contract_cases, invariant_vectors};
use crate::scopes::{is_ignored, is_terminal, leaves};
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use std::rc::Rc;

pub const ORACLE_VERSION: &str = "1.0.0";

fn machine_vectors(machine: &Json) -> Vec<Json> {
    let mut out = Vec::new();
    for state in arr(at(machine, "states")) {
        let sid = text(at(state, "id"));
        for event in arr(at(machine, "events")) {
            let eid = text(at(event, "id"));
            let ignored = is_terminal(Some(machine), &sid) || is_ignored(Some(machine), &sid, &eid);
            let outcomes: Vec<Json> = if ignored {
                Vec::new()
            } else {
                arr(at(machine, "transitions"))
                    .iter()
                    .filter(|t| at(t, "event") == at(event, "id") && leaves(t, &sid))
                    .map(|t| {
                        let mut o = Obj::new();
                        o.insert(
                            "transition".into(),
                            at(t, "id").cloned().unwrap_or(Json::Null),
                        );
                        if let Some(g) = at(t, "guard") {
                            o.insert("guard".into(), g.clone());
                        }
                        o.insert("to".into(), at(t, "to").cloned().unwrap_or(Json::Null));
                        Json::Object(o)
                    })
                    .collect()
            };
            out.push(json!({"machine": at(machine, "id"), "state": at(state, "id"), "event": at(event, "id"), "outcomes": outcomes}));
        }
    }
    out
}

/// `buildVectors`: the vectors of an IR, or the message of what the engine throws while computing them.
pub fn build_vectors(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> Result<Json, String> {
    let mut machines: Vec<Json> = arr(file.get("stateMachines")).to_vec();
    if truthy(file.get("stateMachine")) {
        machines.push(file.get("stateMachine").cloned().unwrap_or(Json::Null));
    }
    let mut scenarios = Vec::new();
    if file.kind == "feature" {
        for result in run_scenarios(ws, file)? {
            if at(&result, "ok") != Some(&Json::Bool(true)) {
                return Err(format!(
                    "the scenario {} fails: {}",
                    text(at(&result, "id")),
                    text(get(at(&result, "failure"), "message"))
                ));
            }
            scenarios.push(json!({"id": at(&result, "id"), "records": at(&result, "records")}));
        }
    }
    let mut out = json!({
        "oracle": ORACLE_VERSION,
        "ir": file.id,
        "version": file.version,
        "irHash": ir_hash(file.data()),
        "scenarios": scenarios,
        "machines": machines.iter().flat_map(machine_vectors).collect::<Vec<_>>(),
    });
    if file.kind == "domain" {
        let (samples, invariants) = invariant_vectors(ws, file)?;
        out["samples"] = Json::Object(samples);
        out["invariants"] = Json::Array(invariants);
    }
    if file.kind == "port" {
        out["cases"] = Json::Array(contract_cases(ws, file)?);
    }
    Ok(out)
}

/// `vectorOutputs`.
pub fn vector_outputs(v: &Json) -> Json {
    json!({
        "scenarios": at(v, "scenarios").cloned().unwrap_or(Json::Null),
        "machines": at(v, "machines").cloned().unwrap_or(Json::Null),
        "invariants": at(v, "invariants").filter(|x| !x.is_null()).cloned().unwrap_or(json!([])),
        "cases": at(v, "cases").filter(|x| !x.is_null()).cloned().unwrap_or(json!([])),
    })
}

fn parts(v: &str) -> Vec<f64> {
    v.split('.')
        .map(sherpa_cel::jsnum::string_to_number)
        .collect()
}

/// `bumped`: the next version at a level (`undefined + 1` is NaN, and `${undefined}` is "undefined", as JavaScript has them).
pub fn bumped(version: &str, level: &str) -> String {
    let p = parts(version);
    let at = |n: usize| p.get(n).copied();
    let text = |v: Option<f64>| v.map_or_else(|| "undefined".to_string(), sherpa_js::js_number);
    let next = |v: Option<f64>| sherpa_js::js_number(v.map_or(f64::NAN, |x| x + 1.0));
    match level {
        "major" => format!("{}.0.0", next(at(0))),
        "minor" => format!("{}.{}.0", text(at(0)), next(at(1))),
        _ => format!("{}.{}.{}", text(at(0)), text(at(1)), next(at(2))),
    }
}

/// `levelBetween`.
pub fn level_between(from: &str, to: &str) -> &'static str {
    let (a, b) = (parts(from), parts(to));
    let p = |v: &Vec<f64>, n: usize| v.get(n).copied().unwrap_or(f64::NAN);
    // `!==` on numbers: NaN differs from everything.
    if p(&a, 0) != p(&b, 0) || p(&a, 0).is_nan() {
        "major"
    } else if p(&a, 1) != p(&b, 1) || p(&a, 1).is_nan() {
        "minor"
    } else {
        "patch"
    }
}

/// `checkVersion`.
pub fn check_version(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> Result<Vec<Diagnostic>, String> {
    let mut out = Vec::new();
    let add = |out: &mut Vec<Diagnostic>, rule: &str, message: String| {
        out.push(file.source.finding(&[k("version")], rule, message))
    };
    let copies = ws.frozen_of(&file.id);
    if let Some(same) = copies.iter().find(|c| c.version == file.version) {
        if ir_hash(same.data()) != ir_hash(file.data()) {
            add(
                &mut out,
                "version/frozen",
                format!(
                    "{} {} is frozen and this content differs from it; a change needs a new version (\"sherpa ir bump\")",
                    file.id, file.version
                ),
            );
        }
        return Ok(out);
    }
    if let Some(newer) = copies
        .iter()
        .find(|c| compare_versions(&c.version, &file.version) > 0.0)
    {
        add(
            &mut out,
            "version/order",
            format!(
                "{} {} is already frozen; a new version comes after it",
                file.id, newer.version
            ),
        );
    }
    let Some(previous) = ws.previous_frozen(&file.id, &file.version) else {
        return Ok(out);
    };
    let level = level_between(&previous.version, &file.version);
    if level == "major" {
        return Ok(out);
    }
    let provided: Vec<String> = arr(previous.get("provides"))
        .iter()
        .map(|p| text(at(p, "element")))
        .collect();
    let before = snapshot_of(&previous, &provided);
    let after = snapshot_of(file, &provided);
    let (b, a) = (arr(at(&before, "elements")), arr(at(&after, "elements")));
    let broken: Vec<String> = b
        .iter()
        .enumerate()
        .filter(|(n, x)| a.get(*n).is_none_or(|y| hash_of(x) != hash_of(y)))
        .map(|(_, x)| text(at(x, "id")))
        .collect();
    if !broken.is_empty() {
        add(
            &mut out,
            &format!("version/{level}"),
            format!(
                "a {level} version keeps what {} provided, and {} changed or went away; this is a major version",
                previous.version,
                broken.join(", ")
            ),
        );
    }
    if level == "minor" || !broken.is_empty() {
        return Ok(out);
    }
    let stored = ws
        .dir()
        .join("tests")
        .join(&file.id)
        .join(&previous.version)
        .join("vectors.json");
    if !stored.exists() {
        add(
            &mut out,
            "version/patch",
            format!(
                "the vectors of {} are missing, so the patch cannot be proved to change no behavior",
                previous.version
            ),
        );
        return Ok(out);
    }
    let now = match build_vectors(ws, file) {
        Ok(v) => vector_outputs(&v),
        Err(m) if m.starts_with("gap(") => return Err(m),
        Err(m) => {
            add(
                &mut out,
                "version/patch",
                format!("the vectors of this version cannot be computed: {m}"),
            );
            return Ok(out);
        }
    };
    let then: Json = serde_json::from_str(&read_text(&stored)?).map_err(|e| e.to_string())?;
    if hash_of(&now) != hash_of(&vector_outputs(&then)) {
        add(
            &mut out,
            "version/patch",
            format!(
                "a patch version changes no behavior, and the vectors differ from those of {}; this is a minor or a major version",
                previous.version
            ),
        );
    }
    Ok(out)
}
