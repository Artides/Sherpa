//! `ir/link.ts`: unique IDs, provided elements, interface snapshots, acyclic dependencies; the hashes they rest on.

use crate::js::*;
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use std::rc::Rc;

const PROSE: [&str; 5] = ["title", "description", "rationale", "origin", "annotations"];

/// An element without its prose: what a dependent relies on.
pub fn strip_prose(value: &Json) -> Json {
    match value {
        Json::Array(a) => Json::Array(a.iter().map(strip_prose).collect()),
        Json::Object(o) => Json::Object(
            sherpa_js::js_entries(o)
                .into_iter()
                .filter(|(k, _)| !PROSE.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), strip_prose(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn collection(data: &Json, kind: &str) -> Option<Vec<Json>> {
    let list = |key: &str| arr(at(data, key)).to_vec();
    Some(match kind {
        "type" => list("types"),
        "error" => list("errors"),
        "event" => list("events"),
        "stateMachine" => {
            let mut v = list("stateMachines");
            if truthy(at(data, "stateMachine")) {
                v.push(at(data, "stateMachine").cloned().unwrap_or(Json::Null));
            }
            v
        }
        "operation" => list("operations"),
        "useCase" => list("useCases"),
        "screen" => list("screens"),
        "entry" => arr(get(at(data, "navigation"), "entries")).to_vec(),
        "exit" => arr(get(at(data, "navigation"), "exits")).to_vec(),
        _ => return None,
    })
}

/// The element a file provides under a kind and an ID.
pub fn provided_element(data: &Json, kind: &str, id: &str) -> Option<Json> {
    collection(data, kind)?
        .into_iter()
        .find(|e| is(at(e, "id"), id))
}

/// What a file provides: the kind of its `provides` entry for an ID.
pub fn provided_kind(data: &Json, id: &str) -> Option<String> {
    arr(at(data, "provides"))
        .iter()
        .find(|p| is(at(p, "element"), id))
        .and_then(|p| at(p, "kind"))
        .map(|k| text(Some(k)))
}

/// The interface snapshot a requirement must carry, computed from the provider.
pub fn snapshot_of(provider: &IrFile, uses: &[String]) -> Json {
    let elements: Vec<Json> = uses
        .iter()
        .map(|id| {
            let kind = provided_kind(provider.data(), id).unwrap_or_else(|| "type".into());
            let element = provided_element(provider.data(), &kind, id).unwrap_or(json!({}));
            json!({"id": id, "kind": kind, "signature": strip_prose(&element)})
        })
        .collect();
    let elements = Json::Array(elements);
    json!({"version": provider.version, "hash": hash_of(&elements), "elements": elements})
}

/// The hash of an IR file's content: everything but its freeze record, its status and the scenarios' locks.
pub fn ir_hash(data: &Json) -> String {
    let Json::Object(o) = data else {
        return hash_of(data);
    };
    let mut content = o.clone();
    content.shift_remove("frozen");
    content.shift_remove("status");
    if let Some(Json::Array(scenarios)) = content.get("scenarios").cloned() {
        let stripped: Vec<Json> = scenarios
            .into_iter()
            .map(|s| match s {
                Json::Object(mut m) => {
                    m.shift_remove("lock");
                    Json::Object(m)
                }
                // `({ lock, ...s })` of a value that is not an object: its own enumerable properties, none for a primitive.
                Json::Array(a) => Json::Object(
                    a.into_iter()
                        .enumerate()
                        .map(|(i, v)| (i.to_string(), v))
                        .collect(),
                ),
                Json::String(st) => Json::Object(
                    st.encode_utf16()
                        .enumerate()
                        .map(|(i, c)| (i.to_string(), Json::String(String::from_utf16_lossy(&[c]))))
                        .collect(),
                ),
                _ => Json::Object(Obj::new()),
            })
            .collect();
        content.insert("scenarios".into(), Json::Array(stripped));
    }
    hash_of(&Json::Object(content))
}

fn each_id_collection(value: &Json, path: &mut Vec<Part>, visit: &mut dyn FnMut(&[Json], &[Part])) {
    match value {
        Json::Array(a) => {
            if !a.is_empty()
                && a.iter()
                    .all(|v| v.is_object() && at(v, "id").is_some_and(Json::is_string))
            {
                visit(a, path);
            }
            for (n, item) in a.iter().enumerate() {
                path.push(i(n));
                each_id_collection(item, path, visit);
                path.pop();
            }
        }
        Json::Object(o) => {
            for (key, item) in sherpa_js::js_entries(o) {
                if key == "snapshot" {
                    continue;
                }
                path.push(k(key));
                each_id_collection(item, path, visit);
                path.pop();
            }
        }
        _ => {}
    }
}

fn path_text(path: &[Part]) -> String {
    path.iter()
        .map(|p| match p {
            Part::Key(s) => s.clone(),
            Part::Index(n) => sherpa_js::js_number(*n),
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// `linkFile`.
pub fn link_file(ws: &Workspace, file: &Rc<IrFile>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let src = &file.source;
    each_id_collection(file.data(), &mut Vec::new(), &mut |items, path| {
        let mut seen: Vec<&str> = Vec::new();
        for (n, item) in items.iter().enumerate() {
            let id = id_of(item).unwrap_or_default();
            if seen.contains(&id) {
                out.push(src.finding(
                    &with(path, &[i(n), k("id")]),
                    "ids/unique",
                    format!("the ID {id} is used twice in {}", path_text(path)),
                ));
            }
            seen.push(id);
        }
    });

    for (n, provided) in arr(file.get("provides")).iter().enumerate() {
        let kind = text(at(provided, "kind"));
        let element = text(at(provided, "element"));
        if provided_element(file.data(), &kind, &element).is_none() {
            out.push(src.finding(
                &[k("provides"), i(n)],
                "link/provides",
                format!("the file provides the {kind} {element}, which it does not define"),
            ));
        }
    }

    let mut aliases: Vec<String> = Vec::new();
    for (n, requirement) in arr(file.get("requires")).iter().enumerate() {
        let here = [k("requires"), i(n)];
        let alias = text(at(requirement, "as"));
        let ir = text(at(requirement, "ir"));
        if aliases.contains(&alias) {
            out.push(src.finding(
                &with(&here, &[k("as")]),
                "link/alias",
                format!("the alias {alias} is used twice"),
            ));
        }
        aliases.push(alias);
        let Some(provider) = ws.provider_of(file, requirement) else {
            out.push(src.finding(
                &with(&here, &[k("ir")]),
                "link/unknown-ir",
                format!("there is no IR {ir}"),
            ));
            continue;
        };
        let range = text(at(requirement, "version"));
        if !satisfies(&provider.version, &range) {
            out.push(src.finding(
                &with(&here, &[k("version")]),
                "link/version",
                format!("{ir} is at version {}, outside {range}", provider.version),
            ));
        }
        let uses: Vec<String> = arr(at(requirement, "uses"))
            .iter()
            .map(|u| text(Some(u)))
            .collect();
        let mut complete = true;
        for (j, id) in uses.iter().enumerate() {
            if provided_kind(provider.data(), id).is_none_or(|k| k.is_empty()) {
                out.push(src.finding(
                    &with(&here, &[k("uses"), i(j)]),
                    "link/not-provided",
                    format!("{ir} does not provide {id}"),
                ));
                complete = false;
            }
        }
        if !complete {
            continue;
        }
        let expected = snapshot_of(&provider, &uses);
        match at(requirement, "snapshot").filter(|s| truthy(Some(s))) {
            None => out.push(src.finding(
                &here,
                "link/snapshot",
                format!("the requirement on {ir} has no interface snapshot; run \"sherpa ir link\""),
            )),
            Some(actual) if hash_of(actual) != hash_of(&expected) => out.push(src.finding(
                &with(&here, &[k("snapshot")]),
                "link/snapshot",
                format!(
                    "the interface snapshot of {ir} is not what {ir} {} declares; run \"sherpa ir link\"",
                    provider.version
                ),
            )),
            Some(_) => {}
        }
    }

    if let Some(cycle) = find_cycle(ws, file) {
        out.push(src.finding(
            &[k("requires")],
            "link/cycle",
            format!("the dependencies form a cycle: {}", cycle.join(" -> ")),
        ));
    }
    out
}

fn find_cycle(ws: &Workspace, start: &IrFile) -> Option<Vec<String>> {
    fn visit(
        ws: &Workspace,
        start: &IrFile,
        file: &IrFile,
        trail: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        for requirement in arr(file.get("requires")) {
            let Some(next) = at(requirement, "ir")
                .and_then(Json::as_str)
                .and_then(|id| ws.file(id))
            else {
                continue;
            };
            if next.id == start.id {
                let mut t = trail.clone();
                t.push(next.id.clone());
                return Some(t);
            }
            if trail.contains(&next.id) {
                continue;
            }
            trail.push(next.id.clone());
            let found = visit(ws, start, &next, trail);
            trail.pop();
            if found.is_some() {
                return found;
            }
        }
        None
    }
    visit(ws, start, start, &mut vec![start.id.clone()])
}
