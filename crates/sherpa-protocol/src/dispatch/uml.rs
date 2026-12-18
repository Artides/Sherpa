//! The diagram and outline reads of 15-diagrams.md, and `diagram.layout`: typed data computed in
//! memory from the project snapshot, never written (FS-UML-01, FS-UML-21), but for the positions a
//! person moves (FS-UML-30).

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use sherpa_base::{Diagnostic, Hash};
use sherpa_ir::project::Snapshot;
use sherpa_ir::version::Version;
use sherpa_uml::{Format, Project, TraceInput};

use super::{Host, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;

/// Where the positions a person gave are kept (FS-UML-30).
pub const LAYOUT: &str = ".sherpa/views/layout.yaml";
/// Where the Markdown view of each IR file is kept (FS-UML-28).
pub const VIEWS: &str = ".sherpa/views";

fn uml_error(e: &sherpa_uml::UmlError) -> Outcome {
    Outcome::failed(2, e.rule().as_str()).with("why", e.to_string())
}

fn version(params: &Params) -> Result<Option<Version>, Box<Outcome>> {
    params
        .text("version")
        .map(|v| {
            v.parse()
                .map_err(|_| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "version")))
        })
        .transpose()
}

/// The trace inputs of the project's briefs: their entries; units are not read yet.
fn briefs(host: &dyn Host) -> Vec<TraceInput> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir(host.root().join(".sherpa/briefs")) else {
        return out;
    };
    let mut names: Vec<String> = dir
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        let loaded =
            sherpa_brief::load::load(host.root(), &name, &sherpa_brief::check::Context::default());
        if let Some(brief) = loaded.brief {
            out.push(TraceInput::from_brief(&brief));
        }
    }
    out
}

/// The positions kept, by diagram, then node.
fn read_layout(host: &dyn Host) -> (Map<String, Value>, Option<Vec<u8>>) {
    let bytes = std::fs::read(host.root().join(LAYOUT)).ok();
    let data = bytes
        .as_deref()
        .map(|b| sherpa_text::read(&String::from_utf8_lossy(b), LAYOUT))
        .and_then(|s| s.root.map(|n| n.to_json()))
        .and_then(|v| v.get("diagrams").cloned())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();
    (data, bytes)
}

/// The diagram methods.
pub fn call(host: &dyn Host, name: &str, params: &Params) -> Outcome {
    let snapshot = match Snapshot::read(host.root()) {
        Ok(s) => s,
        Err(e) => return Outcome::failed(1, "project/unreadable").with("why", e.to_string()),
    };
    let mut found = Vec::new();
    let links = sherpa_ir::link::link(&snapshot, &mut found);
    let traces = briefs(host);
    let project = Project {
        snapshot: &snapshot,
        links: &links,
        root: Some(host.root()),
        briefs: &traces,
    };
    let run = || -> Result<Outcome, Box<Outcome>> {
        let v = version(params)?;
        let need = |n: &str| {
            params
                .text(n)
                .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", n)))
        };
        Ok(match name {
            "ir.diagrams" => match project.list(params.text("id"), v) {
                Ok(l) => Outcome::ok(to_value(&l)?),
                Err(e) => uml_error(&e),
            },
            "ir.diagram" => {
                let known: Option<Hash> = params.text("known").and_then(|k| k.parse().ok());
                match project.fetch(need("diagram")?, known.as_ref(), v) {
                    Ok(f) => Outcome::ok(to_value(&f)?),
                    Err(e) => uml_error(&e),
                }
            }
            "ir.diagramText" => {
                let format = match need("format")? {
                    "mermaid" => Format::Mermaid,
                    _ => Format::Plantuml,
                };
                match project.diagram(need("diagram")?, v, None) {
                    Ok(d) => Outcome::ok(to_value(&sherpa_uml::export(&d, format))?),
                    Err(e) => uml_error(&e),
                }
            }
            "ir.outline" => match project.outline(need("id")?, v) {
                Ok(o) => Outcome::ok(to_value(&o)?),
                Err(e) => uml_error(&e),
            },
            "ir.storyboard" => match project.storyboard(need("id")?, v, None) {
                Ok(s) => Outcome::ok(to_value(&s)?),
                Err(e) => uml_error(&e),
            },
            "diagram.positions" => {
                let id = need("diagram")?;
                let d = match project.diagram(id, None, None) {
                    Ok(d) => d,
                    Err(e) => return Ok(uml_error(&e)),
                };
                let (layout, bytes) = read_layout(host);
                let kept = layout
                    .get(id)
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let orphans = sherpa_uml::layout::orphans(&d, kept.keys().map(String::as_str));
                Outcome::ok(json!({
                    "diagram": id,
                    "positions": kept,
                    "orphans": orphans,
                    "version": bytes.as_deref().map(super::reads::version_of),
                }))
            }
            "diagram.layout" => layout(host, &project, params)?,
            _ => Outcome::rule(&catalogue::UNBOUND).with("method", name),
        })
    };
    run().unwrap_or_else(|o| *o)
}

/// `diagram.layout` (FS-UML-30): positions of a diagram's nodes, written canonically under the
/// writer lock; `base` refuses a write on a version the client did not see (FS-PROTO-08).
fn layout(
    host: &dyn Host,
    project: &Project<'_>,
    params: &Params,
) -> Result<Outcome, Box<Outcome>> {
    let id = params
        .text("diagram")
        .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "diagram")))?;
    let Some(Value::Object(given)) = params.json("positions") else {
        return Ok(Outcome::rule(&catalogue::PARAMS).with("param", "positions"));
    };
    let d = match project.diagram(id, None, None) {
        Ok(d) => d,
        Err(e) => return Ok(uml_error(&e)),
    };
    if let Err(e) = sherpa_uml::layout::check_positions(&d, given.keys().map(String::as_str)) {
        return Ok(uml_error(&e));
    }
    for (node, p) in given {
        let ok = p.is_null() || (p["x"].is_number() && p["y"].is_number());
        if !ok {
            return Ok(Outcome::rule(&catalogue::PARAMS)
                .with("param", "positions")
                .with("node", node.clone()));
        }
    }
    let cancel = sherpa_base::Cancel::new();
    let mut write = |env: &sherpa_engine::interview::Env<'_>| -> Outcome {
        let _held = match sherpa_engine::flow::lock::hold(env, format!("diagram.layout {id}")) {
            Ok(h) => h,
            Err(e) => return super::from_error(&e),
        };
        let (mut layout, bytes) = read_layout(host);
        let live = bytes.as_deref().map(super::reads::version_of);
        if let Some(base) = params.text("base")
            && live.as_deref() != Some(base)
        {
            return Outcome::rule(&catalogue::BASE_STALE)
                .with("file", LAYOUT)
                .with("given", base)
                .with("live", live.unwrap_or_else(|| "none".to_owned()));
        }
        let mut nodes: BTreeMap<String, Value> = layout
            .get(id)
            .and_then(Value::as_object)
            .map_or_default(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        for (node, p) in given {
            if p.is_null() {
                nodes.remove(node);
            } else {
                nodes.insert(node.clone(), json!({"x": p["x"], "y": p["y"]}));
            }
        }
        if nodes.is_empty() {
            layout.remove(id);
        } else {
            layout.insert(id.to_owned(), json!(nodes));
        }
        let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
        for (k, v) in layout {
            sorted.insert(k, v);
        }
        let data = json!({"sherpa": "1.0", "record": "layout", "diagrams": sorted});
        let text = match sherpa_text::to_yaml(&data) {
            Ok(t) => t,
            Err(e) => return Outcome::failed(1, "write/failed").with("why", e.to_string()),
        };
        if let Err(e) = sherpa_store::write_atomic(&host.root().join(LAYOUT), text.as_bytes()) {
            return Outcome::failed(1, "write/failed").with("why", e.to_string());
        }
        Outcome::ok(json!({"file": LAYOUT, "version": super::reads::version_of(text.as_bytes())}))
    };
    Ok(host.with_env(&cancel, &mut write))
}

/// `view/stale` and `view/orphan` (FS-UML-28): the Markdown view records that differ from their
/// IR file's view, or name no IR file.
#[must_use]
pub fn view_diagnostics(host: &dyn Host, snapshot: &Snapshot) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir(host.root().join(VIEWS)) else {
        return out;
    };
    for e in dir.filter_map(Result::ok) {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".md") else {
            continue;
        };
        let path = format!("{VIEWS}/{name}");
        match snapshot.working.get(id) {
            None => {
                out.push(Diagnostic::error(sherpa_uml::rules::VIEW_ORPHAN).at(path.clone(), None));
            }
            Some(entry) => {
                let want = sherpa_sem::markdown::markdown(&entry.ir);
                let have = std::fs::read_to_string(e.path()).unwrap_or_default();
                if want != have {
                    out.push(
                        Diagnostic::error(sherpa_uml::rules::VIEW_STALE).at(path.clone(), None),
                    );
                }
            }
        }
    }
    out
}

/// Writes the Markdown view record of every working IR file and removes orphans (FS-UML-28).
///
/// # Errors
///
/// The path that could not be written.
pub fn write_views(root: &std::path::Path) -> Result<Vec<String>, String> {
    let snapshot = Snapshot::read(root).map_err(|e| e.to_string())?;
    let mut changed = Vec::new();
    for (id, entry) in &snapshot.working {
        let path = format!("{VIEWS}/{id}.md");
        let want = sherpa_sem::markdown::markdown(&entry.ir);
        if std::fs::read_to_string(root.join(&path)).ok().as_deref() != Some(want.as_str()) {
            sherpa_store::write_atomic(&root.join(&path), want.as_bytes())
                .map_err(|e| format!("{path}: {e}"))?;
            changed.push(path);
        }
    }
    if let Ok(dir) = std::fs::read_dir(root.join(VIEWS)) {
        for e in dir.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".md")
                && !snapshot.working.contains_key(id)
            {
                let _ = std::fs::remove_file(e.path());
                changed.push(format!("{VIEWS}/{name}"));
            }
        }
    }
    Ok(changed)
}

/// 15 FS-UML-24: for a rename of `element` to `to` in `ir`, each node ID of the file's diagrams
/// that names the element as one segment of its ID path, before and after; the engine moves no
/// position itself.
pub fn renamed_nodes(
    root: &std::path::Path,
    ir: &str,
    element: &str,
    to: &str,
) -> Vec<(String, String)> {
    let Ok(snapshot) = Snapshot::read(root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let links = sherpa_ir::link::link(&snapshot, &mut found);
    let project = Project::new(&snapshot, &links, Some(root));
    let Ok(entry) = project.entry(ir, None) else {
        return Vec::new();
    };
    let separators = |c: char| matches!(c, ':' | '/' | '.' | '#' | '@');
    let mut out: Vec<(String, String)> = Vec::new();
    for d in project.diagrams_of_entry(entry) {
        for n in d.nodes {
            let mut after = String::new();
            let mut hit = false;
            let mut seg = String::new();
            for c in n.id.chars().chain(std::iter::once('\u{0}')) {
                if c == '\u{0}' || separators(c) {
                    if seg == element {
                        after.push_str(to);
                        hit = true;
                    } else {
                        after.push_str(&seg);
                    }
                    seg.clear();
                    if c != '\u{0}' {
                        after.push(c);
                    }
                } else {
                    seg.push(c);
                }
            }
            if hit {
                out.push((n.id, after));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
