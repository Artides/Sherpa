//! `ir/provenance.ts`, with `loadLog` of `spec/decisions.ts`.

use crate::js::*;
use crate::scopes::contains_quote;
use crate::workspace::{IrFile, Workspace, validate_against};
use serde_json::Value as Json;
use std::rc::Rc;

pub struct DecisionLog {
    pub entries: Vec<Json>,
    pub diagnostics: Vec<Diagnostic>,
}

/// `loadLog`: the log, or nothing when its file does not exist.
pub fn load_log(ws: &Workspace, log: &str) -> Result<Option<DecisionLog>, String> {
    let path = ws.dir().join("decisions").join(format!("{log}.yaml"));
    if !path.exists() {
        return Ok(None);
    }
    let source = Source::new(&ws.rel(&path), &read_text(&path)?)?;
    let mut diagnostics = validate_against(&ws.ajv, &source, "decisions.schema.json")?;
    let entries: Vec<Json> = if diagnostics.is_empty() {
        arr(at(&source.data, "entries")).to_vec()
    } else {
        Vec::new()
    };
    let mut seen: Vec<String> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let id = text(at(entry, "id"));
        if seen.contains(&id) {
            diagnostics.push(source.finding(
                &[k("entries"), i(index), k("id")],
                "decisions/ids",
                format!("the entry {id} appears twice"),
            ));
        }
        seen.push(id.clone());
        let sup = at(entry, "supersedes");
        if truthy(sup) && !entries[..index].iter().any(|e| at(e, "id") == sup) {
            diagnostics.push(source.finding(
                &[k("entries"), i(index), k("supersedes")],
                "decisions/supersedes",
                format!(
                    "{id} supersedes {}, which is not an earlier entry",
                    text(sup)
                ),
            ));
        }
    }
    if diagnostics.is_empty() && !is(at(&source.data, "log"), log) {
        diagnostics.push(source.finding(
            &[k("log")],
            "decisions/name",
            format!(
                "the log is named {} and its file {log}",
                text(at(&source.data, "log"))
            ),
        ));
    }
    Ok(Some(DecisionLog {
        entries,
        diagnostics,
    }))
}

struct Sourced<'a> {
    path: Path,
    origin: &'a Json,
}

fn sourced_elements(data: &Json) -> Vec<Sourced<'_>> {
    fn visit<'a>(value: &'a Json, path: &mut Vec<Part>, out: &mut Vec<Sourced<'a>>) {
        match value {
            Json::Array(a) => {
                for (n, item) in a.iter().enumerate() {
                    path.push(i(n));
                    visit(item, path, out);
                    path.pop();
                }
            }
            Json::Object(o) => {
                if truthy(o.get("origin")) && o.get("id").is_some_and(Json::is_string) {
                    out.push(Sourced {
                        path: path.clone(),
                        origin: &o["origin"],
                    });
                }
                for (key, item) in sherpa_js::js_entries(o) {
                    if key != "requires" && key != "origin" {
                        path.push(k(key));
                        visit(item, path, out);
                        path.pop();
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    visit(data, &mut Vec::new(), &mut out);
    out
}

/// Every ID an element of the file carries, the file's own left out.
fn element_ids(data: &Json) -> Vec<String> {
    fn visit(value: &Json, out: &mut Vec<String>, top: bool) {
        match value {
            Json::Array(a) => a.iter().for_each(|x| visit(x, out, false)),
            Json::Object(o) => {
                if !top && let Some(Json::String(id)) = o.get("id") {
                    out.push(id.clone());
                }
                for (key, item) in sherpa_js::js_entries(o) {
                    if key != "requires" && !(top && key == "id") {
                        visit(item, out, false);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    visit(data, &mut out, true);
    out
}

/// `checkProvenance`.
pub fn check_provenance(ws: &Workspace, file: &Rc<IrFile>) -> Result<Vec<Diagnostic>, String> {
    let mut out = Vec::new();
    let src = &file.source;
    let log_name = file
        .get("log")
        .filter(|v| truthy(Some(v)))
        .map(|v| text(Some(v)));
    let log = match &log_name {
        Some(n) => load_log(ws, n)?,
        None => None,
    };
    if let (Some(n), None) = (&log_name, &log) {
        out.push(src.finding(
            &[k("log")],
            "origin/log",
            format!("there is no decision log {n}"),
        ));
    }
    if let Some(l) = &log {
        out.extend(l.diagnostics.iter().cloned());
    }
    let mut superseded: Vec<(String, String)> = Vec::new();
    for entry in log
        .as_ref()
        .map(|l| l.entries.as_slice())
        .unwrap_or_default()
    {
        if truthy(at(entry, "supersedes")) {
            let key = text(at(entry, "supersedes"));
            let value = text(at(entry, "id"));
            match superseded.iter_mut().find(|(k, _)| *k == key) {
                Some(e) => e.1 = value,
                None => superseded.push((key, value)),
            }
        }
    }
    let citations = arr(file.get("citations"));
    let assumptions = arr(file.get("assumptions"));
    let ids = element_ids(file.data());
    let in_log = |r: Option<&Json>| {
        log.as_ref()
            .is_some_and(|l| l.entries.iter().any(|e| at(e, "id") == r))
    };
    let rule = |r: Option<&Json>| {
        ws.rules
            .iter()
            .any(|x| r.and_then(Json::as_str) == Some(x.id.as_str()))
    };
    let cited = |r: Option<&Json>| citations.iter().any(|c| at(c, "id") == r);

    let decision = |out: &mut Vec<Diagnostic>, r: Option<&Json>, path: &[Part]| {
        let Some(n) = &log_name else {
            out.push(src.finding(
                path,
                "origin/log",
                format!("the origin names the decision {} and the file names no decision log; add \"log\" to its header", text(r)),
            ));
            return;
        };
        if log.is_none() {
            return;
        }
        if !in_log(r) {
            out.push(src.finding(
                path,
                "origin/unresolved",
                format!("the decision log {n} has no entry {}", text(r)),
            ));
            return;
        }
        let key = text(r);
        if let Some((_, by)) = superseded.iter().find(|(k, _)| *k == key) {
            out.push(src.finding(
                path,
                "origin/superseded",
                format!("the decision {key} was superseded by {by}"),
            ));
        }
    };

    for sourced in sourced_elements(file.data()) {
        let here = with(&sourced.path, &[k("origin")]);
        let origin = Some(sourced.origin);
        let r = get(origin, "ref");
        match get(origin, "type").and_then(Json::as_str) {
            Some("decision") => decision(&mut out, r, &with(&here, &[k("ref")])),
            Some("rule") => {
                if !rule(r) {
                    out.push(src.finding(
                        &with(&here, &[k("ref")]),
                        "origin/unresolved",
                        format!("there is no team rule {}", text(r)),
                    ));
                }
            }
            Some("documentation") => {
                if !cited(r) {
                    out.push(src.finding(
                        &with(&here, &[k("ref")]),
                        "origin/unresolved",
                        format!("the file has no citation {}", text(r)),
                    ));
                }
            }
            Some("assumption") => {
                if !assumptions.iter().any(|a| at(a, "id") == r) {
                    out.push(src.finding(
                        &with(&here, &[k("ref")]),
                        "origin/unresolved",
                        format!("the file has no assumption {}", text(r)),
                    ));
                }
            }
            Some("inference") => {
                for (n, premise) in arr(get(origin, "premises")).iter().enumerate() {
                    let p = Some(premise);
                    let known = in_log(p)
                        || rule(p)
                        || cited(p)
                        || premise.as_str().is_some_and(|s| ids.iter().any(|x| x == s));
                    if !known {
                        out.push(src.finding(
                            &with(&here, &[k("premises"), i(n)]),
                            "origin/premise",
                            format!("the premise {} is not a decision, a rule, a citation or an element of the file", text(p)),
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    for (n, entry) in arr(file.get("ladder")).iter().enumerate() {
        decision(
            &mut out,
            at(entry, "decision"),
            &[k("ladder"), i(n), k("decision")],
        );
    }

    for (n, citation) in citations.iter().enumerate() {
        let snapshot = at(citation, "snapshot").filter(|s| truthy(Some(s)));
        let Some(snapshot) = snapshot else {
            out.push(src.finding(
                &[k("citations"), i(n)],
                "citation/snapshot",
                format!("the citation {} has no stored snapshot; a verifier reads only stored snapshots", text(at(citation, "id"))),
            ));
            continue;
        };
        let rel = text(at(snapshot, "path"));
        let path = ws.root.join(&rel);
        if !path.exists() {
            out.push(src.finding(
                &[k("citations"), i(n), k("snapshot"), k("path")],
                "citation/snapshot",
                format!("there is no snapshot at {rel}"),
            ));
            continue;
        }
        let content = read_text(&path)?;
        if !is(at(snapshot, "hash"), &sha256(content.as_bytes())) {
            out.push(src.finding(
                &[k("citations"), i(n), k("snapshot"), k("hash")],
                "citation/snapshot",
                format!("the snapshot at {rel} is not the one the citation was taken from"),
            ));
            continue;
        }
        if !contains_quote(&content, &text(at(citation, "excerpt"))) {
            out.push(src.finding(
                &[k("citations"), i(n), k("excerpt")],
                "citation/excerpt",
                format!(
                    "the excerpt of {} is not in its snapshot",
                    text(at(citation, "id"))
                ),
            ));
        }
    }
    Ok(out)
}
