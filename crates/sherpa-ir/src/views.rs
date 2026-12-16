//! `interpreter/views.ts`: the accessibility tree the view tests of a feature must read after every step (M14, 0100).

use crate::interp::{Interpreter, TextOf};
use crate::js::*;
use crate::scopes::parse_catalog;
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use std::rc::Rc;

type R<T> = Result<T, String>;

/// Names every JavaScript object has through its prototype: `name in args` is true for them.
const PROTOTYPE: [&str; 7] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "toLocaleString",
];

/// `textsOf`: the feature's catalog texts in its source language, with `{name}` placeholders filled in.
fn texts_of(ws: &Workspace, file: &IrFile) -> R<(Json, TextOf)> {
    let strings = file.get("strings");
    let language = match get(strings, "language") {
        None | Some(Json::Null) => Json::String("en".into()),
        Some(l) => l.clone(),
    };
    let catalog_id = get(strings, "catalog");
    let asset = arr(file.get("assets"))
        .iter()
        .find(|a| match (get(Some(a), "id"), catalog_id) {
            (None, None) => true,
            (Some(x), Some(y)) => x == y && !x.is_object() && !x.is_array(),
            _ => false,
        });
    let catalog = match asset {
        Some(a) => {
            let path = ws.root.join(text(get(Some(a), "path")));
            parse_catalog(&crate::js::read_text(&path)?).ok()
        }
        None => None,
    };
    let lang = text(Some(&language));
    let re = regex::Regex::new(r"\{([A-Za-z][A-Za-z0-9]*)\}").expect("a fixed pattern");
    let text_of: TextOf = Rc::new(move |key: &Json, args: &Obj| {
        let raw = match (&catalog, key) {
            (Some(c), Json::String(k)) => c
                .text(k)
                .and_then(|entry| entry.iter().find(|(l, _)| *l == lang))
                .map(|(_, t)| t.clone()),
            _ => None,
        };
        let Some(raw) = raw else {
            return key.clone();
        };
        let out = re.replace_all(&raw, |c: &regex::Captures| {
            let name = &c[1];
            match args.get(name) {
                Some(Json::String(s)) => s.clone(),
                Some(other) => sherpa_js::stringify(other),
                None if PROTOTYPE.contains(&name) => "undefined".to_string(),
                None => c[0].to_string(),
            }
        });
        Json::String(out.into_owned())
    });
    Ok((language, text_of))
}

/// `viewVectors`: the scenarios run on the reference semantics, and at each record the tree of the screen on top.
pub fn view_vectors(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Json> {
    if file.kind != "feature" {
        return Err(format!(
            "{} is a {}: only a feature has views",
            file.id, file.kind
        ));
    }
    let (language, text_of) = texts_of(ws, file)?;
    let mut scenarios = Vec::new();
    for scenario in arr(file.get("scenarios")) {
        let mut it = Interpreter::with_views(ws, file, text_of.clone());
        it.run(scenario)?;
        let steps: Vec<Json> = it
            .trees
            .iter()
            .map(|(step, screen, tree)| json!({"step": step, "screen": screen, "tree": tree}))
            .collect();
        scenarios.push(json!({"id": get(Some(scenario), "id"), "steps": steps}));
    }
    Ok(
        json!({"ir": file.id, "version": file.version, "language": language, "scenarios": scenarios}),
    )
}

fn key_of(e: &Json) -> String {
    match get(Some(e), "item") {
        Some(item) => format!("{}[{}]", text(get(Some(e), "id")), text(Some(item))),
        None => text(get(Some(e), "id")),
    }
}

/// `compareTrees`: one step, what the view shows against what the IR says, by node and item.
pub fn compare_trees(expected: &[Json], observed: &[Json]) -> Vec<Json> {
    let mut problems = Vec::new();
    let find = |list: &[Json], k: &str| list.iter().rev().find(|e| key_of(e) == k).cloned();
    let has = |list: &[Json], k: &str| list.iter().any(|e| key_of(e) == k);
    let quote = |v: Option<&Json>| sherpa_js::stringify(v.unwrap_or(&Json::Null));
    for e in expected {
        let k = key_of(e);
        let Some(o) = find(observed, &k) else {
            problems.push(json!({"rule": "view/missing", "message": format!("{k} is not in the accessibility tree and the IR shows it")}));
            continue;
        };
        if let Some(label) = get(Some(e), "label")
            && get(Some(&o), "label") != Some(label)
        {
            problems.push(json!({"rule": "view/label", "message": format!("{k} is read as {} and the IR says {}", quote(get(Some(&o), "label")), quote(Some(label)))}));
        }
        if let Some(enabled) = get(Some(e), "enabled") {
            let shown = match get(Some(&o), "enabled") {
                None | Some(Json::Null) => Json::Bool(true),
                Some(x) => x.clone(),
            };
            if &shown != enabled {
                let is_disabled = get(Some(&o), "enabled") == Some(&Json::Bool(false));
                problems.push(json!({"rule": "view/enabled", "message": format!(
                    "{k} is {} and the IR says it is {}",
                    if is_disabled { "disabled" } else { "enabled" },
                    if truthy(Some(enabled)) { "enabled" } else { "disabled" }
                )}));
            }
        }
    }
    for o in observed {
        let k = key_of(o);
        if !has(expected, &k) {
            problems.push(json!({"rule": "view/extra", "message": format!("{k} is in the accessibility tree and the IR does not show it here")}));
        }
    }
    let a: Vec<String> = expected
        .iter()
        .map(key_of)
        .filter(|k| has(observed, k))
        .collect();
    let b: Vec<String> = observed
        .iter()
        .map(key_of)
        .filter(|k| has(expected, k))
        .collect();
    if a.join("\u{0}") != b.join("\u{0}") {
        problems.push(json!({"rule": "view/order", "message": format!("the reading order is {} and the IR says {}", b.join(", "), a.join(", "))}));
    }
    problems
}

/// `viewObservationProblems`: what a view test printed (`SHERPA-VIEW` lines) against the expected trees.
pub fn view_observation_problems(expected: &Json, output: &str, suite: &str) -> Vec<Json> {
    let marker = "SHERPA-VIEW ";
    let mut lines: Vec<(String, Vec<Json>)> = Vec::new();
    for line in output.split('\n') {
        let Some(at_) = line.find(marker) else {
            continue;
        };
        let Ok(o) = serde_json::from_str::<Json>(&line[at_ + marker.len()..]) else {
            continue;
        };
        if get(Some(&o), "suite") != Some(&Json::String(suite.to_string())) {
            continue;
        }
        let key = format!(
            "{}#{}",
            text(get(Some(&o), "scenario")),
            text(get(Some(&o), "step"))
        );
        let tree = arr(get(Some(&o), "tree")).to_vec();
        match lines.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 = tree,
            None => lines.push((key, tree)),
        }
    }
    let shown: Vec<String> = lines
        .iter()
        .flat_map(|(_, t)| t.iter().map(|e| text(get(Some(e), "id"))))
        .collect();
    let mut problems = Vec::new();
    for scenario in arr(get(Some(expected), "scenarios")) {
        let sid = text(get(Some(scenario), "id"));
        for step in arr(get(Some(scenario), "steps")) {
            let n = get(Some(step), "step").cloned().unwrap_or(Json::Null);
            let key = format!("{sid}#{}", text(Some(&n)));
            let Some((_, observed)) = lines.iter().find(|(k, _)| *k == key) else {
                problems.push(json!({"rule": "view/unobserved", "message": format!("{sid}, step {}: the view test printed no tree", text(Some(&n))), "scenario": sid, "step": n}));
                continue;
            };
            for p in compare_trees(arr(get(Some(step), "tree")), observed) {
                let message = text(get(Some(&p), "message"));
                let id = message.split([' ', '[']).next().unwrap_or("").to_string();
                let rule = text(get(Some(&p), "rule"));
                let rule = if rule == "view/missing" && shown.contains(&id) {
                    "view/hidden".to_string()
                } else {
                    rule
                };
                problems.push(json!({
                    "rule": rule,
                    "message": format!("{sid}, step {} on {}: {message}", text(Some(&n)), text(get(Some(step), "screen"))),
                    "scenario": sid,
                    "step": n,
                }));
            }
        }
    }
    problems
}
