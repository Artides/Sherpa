//! Generation outside flows (09-generation.md): thin adapters onto the engine's `generate`, cold
//! generation and its proof, reuse, restore, replay, and the reads beside them. Writes run on
//! the call's code side (`Env::code`) under the writer lock; reads on the host's packs and plan
//! settings, and write nothing.

use std::collections::BTreeMap;

use base64::Engine as _;
use serde_json::{Value, json};
use sherpa_base::{Cancel, Diagnostic};
use sherpa_engine::flow::Code;
use sherpa_engine::generate::plan::{self, Plan};
use sherpa_engine::generate::run::{self, GenerateError, Generation};
use sherpa_engine::generate::{cache, person, replay, restore, reuse};
use sherpa_engine::interview::Env;
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;

use super::{Host, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;

fn unbound(method: &str) -> Outcome {
    Outcome::rule(&catalogue::UNBOUND).with("method", method)
}

fn snapshot(root: &std::path::Path) -> Result<Snapshot, Box<Outcome>> {
    Snapshot::read(root)
        .map_err(|e| Box::new(Outcome::failed(1, "ir/read").with("why", e.to_string())))
}

/// The targets a call names: `target`, or every target of the plan's settings.
fn targets(params: &Params, settings: &plan::Settings) -> Vec<String> {
    params
        .text("target")
        .map_or_else(|| settings.targets.clone(), |t| vec![t.to_owned()])
}

/// The pack of `target`, or `gen/no-pack` (exit 5, 09 FS-GEN-12).
fn pack_of<'p>(packs: &'p BTreeMap<String, Pack>, target: &str) -> Result<&'p Pack, Box<Outcome>> {
    packs
        .get(target)
        .ok_or_else(|| Box::new(Outcome::failed(5, "gen/no-pack").with("target", target)))
}

fn refused(e: &GenerateError) -> Outcome {
    match e {
        GenerateError::Refused(ds) => {
            let first = ds
                .iter()
                .find(|d| d.severity == sherpa_base::Severity::Error)
                .or_else(|| ds.first());
            let out = first.map_or_else(
                || Outcome::failed(5, "gen/refused"),
                |d| Outcome::diagnostic(5, d),
            );
            match to_value(ds) {
                Ok(v) => out.producing(json!({"diagnostics": v})),
                Err(o) => *o,
            }
        }
        other => Outcome::failed(1, "gen/failed").with("why", other.to_string()),
    }
}

/// A write on the code side: the call's environment, its code side and the project as read.
type CodeCall<'f> = dyn FnMut(&Env<'_>, &Code<'_>, &Snapshot) -> Result<Outcome, Box<Outcome>> + 'f;

/// The plans of the targets a read names, with the project they were made on.
type Plans = (Snapshot, Vec<(String, Plan)>);

/// Runs `f` with the call's code side under the writer lock; `method/unbound` on a host
/// that composes none.
fn on_code(host: &dyn Host, cancel: &Cancel, doing: &str, f: &mut CodeCall<'_>) -> Outcome {
    let mut run = |env: &Env<'_>| -> Result<Outcome, Box<Outcome>> {
        let Some(code) = env.code else {
            return Ok(unbound(doing));
        };
        let snap = snapshot(env.root)?;
        f(env, code, &snap)
    };
    super::more::locked(host, cancel, doing, &mut run)
}

fn generation<'a>(
    env: &'a Env<'a>,
    code: &'a Code<'a>,
    snap: &'a Snapshot,
    pack: &'a Pack,
    target: &str,
) -> Generation<'a> {
    Generation {
        root: env.root,
        snapshot: snap,
        pack,
        settings: code.plan,
        recipe_settings: code
            .recipe_settings
            .get(target)
            .cloned()
            .unwrap_or_default(),
        tools: code.tools,
        implementer: code.implementer,
        escalation: code.escalation,
        limits: code.limits,
        cancel: code.cancel,
    }
}

/// The worse of two exits: refused (5) over cancelled (4) over failed (1) over waits (3).
const fn worse(a: u8, b: u8) -> u8 {
    const fn rank(e: u8) -> u8 {
        match e {
            5 => 5,
            4 => 4,
            1 => 3,
            3 => 2,
            0 => 0,
            _ => 1,
        }
    }
    if rank(b) > rank(a) { b } else { a }
}

/// `generate {target?}` (FS-GEN-20): each target in turn, applied all or nothing per target.
pub fn generate(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    on_code(host, cancel, "generate", &mut |env, code, snap| {
        let mut exit = 0;
        let mut rule = None;
        let mut out = serde_json::Map::new();
        for target in targets(params, code.plan) {
            let pack = pack_of(code.packs, &target)?;
            let g = generation(env, code, snap, pack, &target);
            let (e, report, found) = match run::generate(&g, &target) {
                Ok(run::Outcome::Applied(r)) => (0, Some(r), Vec::new()),
                Ok(run::Outcome::Waiting(r, d)) => (3, Some(r), d),
                Ok(run::Outcome::Failed(r, d)) => (1, Some(r), d),
                Ok(run::Outcome::Cancelled) => (4, None, Vec::new()),
                Err(e) => {
                    let o = refused(&e);
                    (o.exit, None, Vec::new())
                }
            };
            if e != 0 && worse(exit, e) == e {
                rule = Some(found.first().map_or_else(
                    || match e {
                        4 => catalogue::CANCELLED.as_str().to_owned(),
                        5 => "gen/refused".to_owned(),
                        _ => "gen/failed".to_owned(),
                    },
                    |d| d.rule.to_string(),
                ));
            }
            exit = worse(exit, e);
            out.insert(
                target.clone(),
                json!({"exit": e, "report": to_value(&report)?, "diagnostics": to_value(&found)?}),
            );
            if e == 4 {
                break;
            }
        }
        let result = json!({"targets": out});
        Ok(match rule {
            None => Outcome::ok(result),
            Some(r) => Outcome::failed(exit, &r).producing(result),
        })
    })
}

/// `generate.cold {target}` (FS-GEN-39): nothing of the project changes.
pub fn cold(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(target) = params.text("target") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    on_code(host, cancel, "generate.cold", &mut |env, code, snap| {
        let pack = pack_of(code.packs, target)?;
        let g = generation(env, code, snap, pack, target);
        match run::cold(&g, target) {
            Ok(Some(files)) => {
                let passed = files.values().all(|f| f.passed);
                let v = json!({"target": target, "files": to_value(&files)?});
                Ok(if passed {
                    Outcome::ok(v)
                } else {
                    Outcome::failed(1, "gen/cold/failed").producing(v)
                })
            }
            Ok(None) => Ok(Outcome::rule(&catalogue::CANCELLED).with("started", true)),
            Err(e) => Ok(refused(&e)),
        }
    })
}

/// `generate.coldProof {target, k?, n? | units?}` (FS-GEN-40, FS-GEN-41): the proof's record is
/// the one file written.
pub fn cold_proof(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(target) = params.text("target") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let count = |name: &str| {
        params
            .count(name)
            .map_or(Ok(3), usize::try_from)
            .map_err(|_| Box::new(Outcome::rule(&catalogue::PARAMS).with("param", name)))
    };
    let (k, n) = match (count("k"), count("n")) {
        (Ok(k), Ok(n)) => (k, n),
        (Err(o), _) | (_, Err(o)) => return *o,
    };
    let units = Some(params.list("units")).filter(|u| !u.is_empty());
    on_code(
        host,
        cancel,
        "generate.coldProof",
        &mut |env, code, snap| {
            let pack = pack_of(code.packs, target)?;
            let g = generation(env, code, snap, pack, target);
            match run::cold_proof(&g, target, k, n, units.as_deref()) {
                Ok(Some(proof)) => {
                    let v = json!({"proof": to_value(&proof)?, "path": run::proof_path(target)});
                    Ok(if proof.holds {
                        Outcome::ok(v)
                    } else {
                        Outcome::failed(1, "gen/cold-proof/fails").producing(v)
                    })
                }
                Ok(None) => Ok(Outcome::rule(&catalogue::CANCELLED).with("started", true)),
                Err(e) => Ok(refused(&e)),
            }
        },
    )
}

/// `generate.reuse {target, from}` (FS-GEN-24): fills the unit cache from another project's
/// tree; a machine file only.
pub fn reuse(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let (Some(target), Some(from)) = (params.text("target"), params.text("from")) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let from = std::path::Path::new(from);
    if !from.is_dir() {
        return Outcome::failed(2, "reuse/no-project").with("from", from.display().to_string());
    }
    on_code(host, cancel, "generate.reuse", &mut |env, code, _| {
        let pack = pack_of(code.packs, target)?;
        match reuse::reuse(env.root, target, from, pack) {
            Ok(r) => Ok(Outcome::ok(json!({"taken": r.taken, "skipped": r.skipped}))),
            Err(e) => Ok(Outcome::failed(1, "cache/write").with("why", e.to_string())),
        }
    })
}

/// `drift.restore {target?, path?}` (FS-GEN-17): what needs no model, written back.
pub fn restore(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let only = params.text("path").map(|p| vec![p.to_owned()]);
    on_code(host, cancel, "drift.restore", &mut |env, code, snap| {
        let mut blocking = false;
        let mut out = serde_json::Map::new();
        for target in targets(params, code.plan) {
            let pack = pack_of(code.packs, &target)?;
            let p = plan::plan(env.root, snap, &target, pack, code.plan);
            let r = restore::restore(env.root, &p, pack, only.as_deref()).map_err(|e| {
                Box::new(Outcome::failed(1, "write/failed").with("why", e.to_string()))
            })?;
            blocking |= r.blocking;
            out.insert(
                target,
                json!({"restored": r.restored, "left": to_value(&r.left)?}),
            );
        }
        let result = json!({"targets": out});
        Ok(if blocking {
            Outcome::failed(1, "gen/drift").producing(result)
        } else {
            Outcome::ok(result)
        })
    })
}

/// The plans of the targets a read names.
fn plans(host: &dyn Host, params: &Params, method: &str) -> Result<Plans, Box<Outcome>> {
    let (Some(packs), Some(settings)) = (host.packs(), host.plan_settings()) else {
        return Err(Box::new(unbound(method)));
    };
    let snap = snapshot(host.root())?;
    let mut out = Vec::new();
    for target in targets(params, settings) {
        let pack = pack_of(packs, &target)?;
        let p = plan::plan(host.root(), &snap, &target, pack, settings);
        out.push((target, p));
    }
    Ok((snap, out))
}

fn plan_json(p: &Plan) -> Value {
    let units: Vec<Value> = p
        .units
        .iter()
        .map(|u| {
            json!({
                "unit": u.unit.id,
                "path": u.unit.path,
                "state": u.state.name(),
                "key": u.key.to_string(),
            })
        })
        .collect();
    let removals: Vec<Value> = p
        .removals
        .iter()
        .map(|s| json!({"path": s.path, "state": s.state.name()}))
        .collect();
    json!({
        "units": units,
        "removals": removals,
        "unknown": p.unknown,
        "waiting": serde_json::to_value(&p.waiting).unwrap_or(Value::Null),
        "diagnostics": serde_json::to_value(&p.diagnostics).unwrap_or(Value::Null),
    })
}

/// `generate.plan {target?}` (FS-GEN-12): a read.
pub fn plan_read(host: &dyn Host, params: &Params) -> Outcome {
    match plans(host, params, "generate.plan") {
        Ok((_, ps)) => {
            let mut out = serde_json::Map::new();
            for (t, p) in &ps {
                out.insert(t.clone(), plan_json(p));
            }
            if ps.iter().any(|(_, p)| p.refused()) {
                Outcome::failed(1, "gen/plan-refused").producing(json!({"targets": out}))
            } else {
                Outcome::ok(json!({"targets": out}))
            }
        }
        Err(o) => *o,
    }
}

/// `replay {target?}` (FS-GEN-42): what `generate` would do, with no model, tool or write; exit
/// 1 when anything would change.
pub fn replay_read(host: &dyn Host, params: &Params) -> Outcome {
    let (snap, ps) = match plans(host, params, "replay") {
        Ok(x) => x,
        Err(o) => return *o,
    };
    let Some(packs) = host.packs() else {
        return unbound("replay");
    };
    let mut all: Vec<Diagnostic> = Vec::new();
    for (t, p) in &ps {
        if let Some(pack) = packs.get(t) {
            all.extend(replay::replay(host.root(), &snap, p, pack));
        }
    }
    match to_value(&all) {
        Ok(v) if all.is_empty() => Outcome::ok(json!({"diagnostics": v})),
        Ok(v) => Outcome::failed(1, "replay/differs").producing(json!({"diagnostics": v})),
        Err(o) => *o,
    }
}

/// The state (FS-GEN-16) of the unit at `path` under `generated/<target>/` in the target's plan;
/// `None` when the host cannot plan or no unit plans the path.
pub(crate) fn unit_state(host: &dyn Host, target: &str, path: &str) -> Option<&'static str> {
    let (packs, settings) = (host.packs()?, host.plan_settings()?);
    let pack = packs.get(target)?;
    let snap = snapshot(host.root()).ok()?;
    let p = plan::plan(host.root(), &snap, target, pack, settings);
    p.units
        .iter()
        .find(|u| u.unit.path == path)
        .map(|u| u.state.name())
}

/// `file.engine {path}` (FS-PROTO-36): the bytes the engine would write for a generated file
/// without a model (a program unit's, or a model unit's cached body under the plan's key, as
/// `drift.restore` would), or `unknown`.
pub fn file_engine(host: &dyn Host, params: &Params) -> Outcome {
    let Some(rel) = params.text("path") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    if let Err(o) = crate::params::inside(host.root(), rel) {
        return *o;
    }
    let unknown = || Outcome::ok(json!({"path": rel, "unknown": true}));
    let Some((target, inner)) = rel
        .strip_prefix("generated/")
        .and_then(|r| r.split_once('/'))
    else {
        return unknown();
    };
    let (Some(packs), Some(settings)) = (host.packs(), host.plan_settings()) else {
        return unbound("file.engine");
    };
    let Some(pack) = packs.get(target) else {
        return unknown();
    };
    let snap = match snapshot(host.root()) {
        Ok(s) => s,
        Err(o) => return *o,
    };
    let p = plan::plan(host.root(), &snap, target, pack, settings);
    let Some(u) = p.units.iter().find(|u| u.unit.path == inner) else {
        return unknown();
    };
    let bytes = match u.unit.decl.writer {
        Writer::Template | Writer::Data => u.bytes.clone(),
        Writer::Model => cache::lookup(host.root(), &u.key).map(|c| {
            let line = plan::has_header(pack, &u.unit)
                .then(|| plan::header_line(pack, &u.unit, &u.key).ok())
                .flatten();
            match line {
                Some(l) => format!("{l}\n{}", c.body).into_bytes(),
                None => c.body.into_bytes(),
            }
        }),
    };
    let Some(bytes) = bytes else {
        return unknown();
    };
    let version = super::reads::version_of(&bytes);
    match String::from_utf8(bytes) {
        Ok(text) => Outcome::ok(json!({"path": rel, "text": text, "version": version})),
        Err(e) => Outcome::ok(json!({
            "path": rel,
            "base64": base64::engine::general_purpose::STANDARD.encode(e.into_bytes()),
            "version": version,
        })),
    }
}

/// `hand.list {target?}` (08 FS-FLOW-47): per target, the person units with their state in the
/// plan, the raised caps and the retired units; a read.
pub fn hand_list(host: &dyn Host, params: &Params) -> Outcome {
    let root = host.root();
    let listed: Vec<String> = match (params.text("target"), host.plan_settings()) {
        (Some(t), _) => vec![t.to_owned()],
        (None, Some(s)) => s.targets.clone(),
        (None, None) => sherpa_engine::release::ProjectConfig::read(root).targets,
    };
    let planned = plans(host, params, "hand.list").ok();
    let mut out = serde_json::Map::new();
    for target in listed {
        let record = match person::read(root, &target) {
            Ok(r) => r.unwrap_or_else(|| person::UnitsRecord::new(&target)),
            Err(d) => return Outcome::diagnostic(1, &d),
        };
        let states: BTreeMap<String, &str> = planned
            .as_ref()
            .and_then(|(_, ps)| ps.iter().find(|(t, _)| *t == target))
            .map_or_default(|(_, p)| {
                p.units
                    .iter()
                    .filter(|u| record.units.contains_key(&u.unit.path))
                    .map(|u| (u.unit.path.clone(), u.state.name()))
                    .collect()
            });
        let mut v = match to_value(&record) {
            Ok(v) => v,
            Err(o) => return *o,
        };
        if let Value::Object(o) = &mut v {
            o.insert("states".to_owned(), json!(states));
        }
        out.insert(target, v);
    }
    Outcome::ok(json!({"targets": out}))
}
