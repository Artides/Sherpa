//! Reads of the project as a whole, of the IR, of briefs and of gate records. A read writes nothing
//! (FS-PROTO-05) and takes no lock (FS-PROTO-06).

use std::path::Path;

use serde_json::{Value, json};
use sherpa_base::{Diagnostic, Hash, Severity};
use sherpa_engine::flow::{self, drive};
use sherpa_engine::gate::{Gate, records};
use sherpa_ir::check::{CACHE_DIR, Context, check_reading};
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_ir::{integrity, refs};

use super::{Host, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;

/// The version of a file's bytes (FS-REC-13).
#[must_use]
pub fn version_of(bytes: &[u8]) -> String {
    Hash::of_bytes(bytes).to_string()
}

fn snapshot(host: &dyn Host) -> Result<Snapshot, Box<Outcome>> {
    Snapshot::read(host.root())
        .map_err(|e| Box::new(Outcome::failed(1, "project/unreadable").with("why", e.to_string())))
}

/// The context the IR check reads.
#[must_use]
pub fn ir_context(root: &Path) -> Context {
    Context {
        root: Some(root.to_path_buf()),
        brief: None,
        decisions: None,
        rules: None,
        targets: None,
        context_tokens: None,
    }
}

fn sorted(mut found: Vec<Diagnostic>) -> Vec<Diagnostic> {
    found.sort_by(|a, b| {
        (&a.file, a.span.map(|s| s.start.byte), &a.pointer, &a.rule).cmp(&(
            &b.file,
            b.span.map(|s| s.start.byte),
            &b.pointer,
            &b.rule,
        ))
    });
    found.dedup();
    found
}

fn report(found: Vec<Diagnostic>) -> Outcome {
    let found = sorted(found);
    let failed = found.iter().any(|d| d.severity == Severity::Error);
    match to_value(&found) {
        Ok(v) => {
            let result = json!({"diagnostics": v});
            if failed {
                Outcome::failed(1, "check/failed").producing(result)
            } else {
                Outcome::ok(result)
            }
        }
        Err(o) => *o,
    }
}

fn ir_diagnostics(host: &dyn Host, snapshot: &Snapshot, only: Option<&str>) -> Vec<Diagnostic> {
    let root = host.root();
    let mut found = check_reading(snapshot, &ir_context(root), &root.join(CACHE_DIR)).diagnostics;
    found.extend(integrity::check(snapshot));
    if let Some(id) = only {
        let path = format!("{}/{id}.yaml", sherpa_ir::project::IR_DIR);
        found.retain(|d| d.file.as_deref().is_none_or(|f| f == path));
    }
    found
}

/// `ir.check` (FS-IR-83 as amended by Q-PROTO-1): reads the check cache, writes nothing.
pub fn ir_check(host: &dyn Host, params: &Params) -> Outcome {
    match snapshot(host) {
        Ok(s) => report(ir_diagnostics(host, &s, params.text("id"))),
        Err(o) => *o,
    }
}

/// `check` (FS-PROTO-35): the IR part and the records' checks the engine has.
pub fn check(host: &dyn Host) -> Outcome {
    let s = match snapshot(host) {
        Ok(s) => s,
        Err(o) => return *o,
    };
    let mut found = ir_diagnostics(host, &s, None);
    found.extend(crate::dispatch::uml::view_diagnostics(host, &s));
    // 01 FS-REC-01, FS-REC-07: files outside the map, records not in canonical layout.
    found.extend(sherpa_engine::records::check(host.root()));
    // FS-PROTO-39: the `gc` limits belong to the settings folder, never to the project.
    found.extend(crate::dispatch::gc::out_of_scope(host.root()));
    // 13 FS-REL-06: settings in a wrong place, read against the installed packs.
    if let Some(packs) = host.packs() {
        let env = host.env_vars();
        let home = host.home().map(sherpa_engine::release::home::Home::at);
        let tools = sherpa_tools::ProcessRunner::new(host.root());
        let cancel = sherpa_base::Cancel::new();
        let ctx = sherpa_engine::release::Release {
            root: host.root(),
            home: home.as_ref(),
            env: &env,
            packs,
            tools: &tools,
            local: &tools,
            clock: &sherpa_base::SystemClock,
            ids: &sherpa_base::SystemIds,
            cancel: &cancel,
            allow_env: host.allow_env(),
            key: None,
        };
        found.extend(sherpa_engine::release::settings::check(&ctx));
    }
    report(found)
}

/// `ir.replay` (FS-IR-76).
pub fn ir_replay(host: &dyn Host) -> Outcome {
    match snapshot(host) {
        Ok(s) => report(integrity::replay(&s)),
        Err(o) => *o,
    }
}

/// `ir.refs` (FS-IR-68).
pub fn ir_refs(host: &dyn Host, params: &Params) -> Outcome {
    let (Some(ir), Some(element)) = (params.text("ir"), params.text("element")) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let s = match snapshot(host) {
        Ok(s) => s,
        Err(o) => return *o,
    };
    let Some(mut found) = refs::refs(&s, ir, element) else {
        return Outcome::failed(1, "ir/unknown-element")
            .with("ir", ir)
            .with("element", element);
    };
    found.sort_by(|a, b| {
        (&a.path, a.span.map(|s| s.start.byte), &a.pointer).cmp(&(
            &b.path,
            b.span.map(|s| s.start.byte),
            &b.pointer,
        ))
    });
    to_value(&found).map_or_else(|o| *o, |v| Outcome::ok(json!({"refs": v})))
}

/// The entry of `id` at `version`, or the working one.
pub(crate) fn entry<'a>(
    s: &'a Snapshot,
    id: &str,
    version: Option<&str>,
) -> Result<&'a Entry, Box<Outcome>> {
    let unknown = || Box::new(Outcome::failed(2, "ir/unknown").with("id", id));
    match version {
        None => s.working.get(id).ok_or_else(unknown),
        Some(v) => {
            let v = v.parse().map_err(|_| {
                Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "version"))
            })?;
            s.at(id, v).ok_or_else(|| {
                Box::new(
                    Outcome::failed(2, "ir/unknown-version")
                        .with("id", id)
                        .with("version", v.to_string()),
                )
            })
        }
    }
}

/// `ir.read` (FS-PROTO-36).
pub fn ir_read(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = params
            .text("id")
            .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS)))?;
        let s = snapshot(host)?;
        let e = entry(&s, id, params.text("version"))?;
        let header = e.ir.header();
        let text = match params.text("view") {
            Some("markdown") => sherpa_sem::markdown::markdown(&e.ir),
            _ => e.text.clone(),
        };
        Ok(Outcome::ok(json!({
            "id": id,
            "path": e.path,
            "text": text,
            "status": to_value(&header.status)?,
            "version": header.version.to_string(),
            "fileVersion": version_of(e.text.as_bytes()),
        })))
    };
    run().unwrap_or_else(|o| *o)
}

/// `ir.vectors` (FS-SEM-38): the stored vectors of a feature's version.
pub fn ir_vectors(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = params
            .text("id")
            .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS)))?;
        let s = snapshot(host)?;
        let e = entry(&s, id, params.text("version"))?;
        let version = e.ir.header().version.to_string();
        let path = format!(".sherpa/tests/{id}/{version}/vectors.json");
        let bytes = std::fs::read(host.root().join(&path))
            .map_err(|_| Box::new(Outcome::failed(1, "vectors/missing").with("path", &*path)))?;
        let vectors: Value = serde_json::from_slice(&bytes)
            .map_err(|_| Box::new(Outcome::failed(1, "vectors/unreadable").with("path", &*path)))?;
        Ok(Outcome::ok(json!({
            "id": id, "version": version, "path": path,
            "fileVersion": version_of(&bytes), "vectors": vectors,
        })))
    };
    run().unwrap_or_else(|o| *o)
}

/// `brief.read` (FS-PROTO-36): the brief's text, its version and its chain.
pub fn brief_read(host: &dyn Host, params: &Params) -> Outcome {
    let Some(name) = params.text("brief") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let path = sherpa_brief::write::brief_path(name);
    let Ok(bytes) = std::fs::read(host.root().join(&path)) else {
        return Outcome::failed(2, "brief/unknown").with("brief", name);
    };
    let links = sherpa_brief::load::link_files(host.root(), name).unwrap_or_default();
    let mut chain = Vec::new();
    for (id, kind) in &links {
        let link_path = sherpa_brief::write::link_path(id, *kind);
        let text = std::fs::read(host.root().join(&link_path)).unwrap_or_default();
        let read = sherpa_brief::load::read_link(&String::from_utf8_lossy(&text), &link_path);
        let (flow, closed) = read.value.as_ref().map_or((None, false), |l| {
            (
                Some(l.flow.to_string()),
                l.turns
                    .iter()
                    .any(|t| matches!(t.body, sherpa_brief::TurnBody::Ready(_))),
            )
        });
        chain.push(json!({
            "link": id.to_string(),
            "kind": to_value(kind).unwrap_or(Value::Null),
            "path": link_path,
            "flow": flow,
            "fileVersion": version_of(&text),
            "closed": closed,
        }));
    }
    Outcome::ok(json!({
        "brief": name,
        "path": path,
        "text": String::from_utf8_lossy(&bytes),
        "fileVersion": version_of(&bytes),
        "chain": chain,
    }))
}

fn gate_of(text: &str) -> Option<Gate> {
    match text {
        "G1" => Some(Gate::G1),
        "G2" => Some(Gate::G2),
        "G3" => Some(Gate::G3),
        "G4" => Some(Gate::G4),
        "G5" => Some(Gate::G5),
        _ => None,
    }
}

/// `verdict.read` (FS-PROTO-37): a gate's verdict records on a subject, newest first.
pub fn verdict_read(host: &dyn Host, params: &Params) -> Outcome {
    let (Some(gate), Some(subject)) = (
        params.text("gate").and_then(gate_of),
        params.text("subject"),
    ) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let mut found = records::verdicts(host.root(), gate, subject);
    found.reverse();
    to_value(&found).map_or_else(|o| *o, |v| Outcome::ok(json!({"verdicts": v})))
}

/// `gate.results` (FS-GATE-05): each gate's findings record per subject.
pub fn gate_results(host: &dyn Host, params: &Params) -> Outcome {
    let dir = host.root().join(sherpa_engine::gate::FINDINGS_DIR);
    let mut out = Vec::new();
    let gates: Vec<&str> = params
        .text("gate")
        .map_or_else(|| vec!["G1", "G2", "G3", "G4", "G5"], |g| vec![g]);
    for g in gates {
        let Some(gate) = gate_of(g) else { continue };
        let Ok(entries) = std::fs::read_dir(dir.join(g)) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter_map(|n| n.strip_suffix(".yaml").map(str::to_owned))
            .collect();
        names.sort();
        for subject in names {
            if params.text("subject").is_some_and(|s| s != subject) {
                continue;
            }
            if let Ok(Some(record)) = records::read_findings(host.root(), gate, &subject) {
                out.push(json!({"gate": g, "subject": subject, "record": to_value(&record).unwrap_or(Value::Null)}));
            }
        }
    }
    Outcome::ok(json!({"results": out}))
}

/// `workspace.state` (FS-PROTO-34): briefs, IR files, flows, the inbox's count, the gates.
pub fn workspace_state(host: &dyn Host) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let root = host.root();
        let s = snapshot(host)?;
        let flows = flow::all(root);
        let held: Vec<(String, Vec<String>)> = flows
            .iter()
            .filter(|f| !f.finished())
            .map(|f| (f.id.to_string(), flow::start::holds(root, f)))
            .collect();
        let mut ir = Vec::new();
        for (id, e) in &s.working {
            let header = e.ir.header();
            let holder = held
                .iter()
                .find(|(_, holds)| holds.iter().any(|h| h == id))
                .map(|(f, _)| f.clone());
            ir.push(json!({
                "id": id,
                "kind": to_value(&e.ir.kind())?,
                "status": to_value(&header.status)?,
                "version": header.version.to_string(),
                "fileVersion": version_of(e.text.as_bytes()),
                "heldBy": holder,
            }));
        }
        let mut open = Vec::new();
        // The inbox's count from the statuses read here (one status per flow, FS-PROTO-06): the
        // questions a flow's wait lists, and its own open questions not listed (as inbox.list).
        let mut questions = 0;
        for f in flows.iter().filter(|f| !f.finished()) {
            let st = drive::status(root, f, host.settings())
                .map_err(|e| Box::new(super::from_error(&e)))?;
            let listed: Vec<String> = st
                .waiting
                .as_ref()
                .map_or_else(Vec::new, |w| w.list.iter().map(|a| a.id.clone()).collect());
            questions += listed.len()
                + f.open_questions()
                    .filter(|q| !listed.contains(&q.id.to_string()))
                    .count();
            open.push(super::flows::status_value(f, &st)?);
        }
        let mut briefs = Vec::new();
        if let Ok(dir) = std::fs::read_dir(root.join(".sherpa/briefs")) {
            let mut names: Vec<String> = dir
                .filter_map(Result::ok)
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            for name in names {
                let path = sherpa_brief::write::brief_path(&name);
                if let Ok(bytes) = std::fs::read(root.join(&path)) {
                    briefs.push(
                        json!({"brief": name, "path": path, "fileVersion": version_of(&bytes)}),
                    );
                }
            }
        }
        let pending = sherpa_store::apply::pending(root);
        Ok(Outcome::ok(json!({
            "root": root.display().to_string(),
            "applyPending": pending,
            "briefs": briefs,
            "ir": ir,
            "flows": open,
            "inbox": questions,
        })))
    };
    run().unwrap_or_else(|o| *o)
}
