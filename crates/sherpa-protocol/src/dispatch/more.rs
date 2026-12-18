//! The project's own methods and the reads beside generation: `init`, `brief.answer`,
//! `records.normalize`, `hook.install`, `trace.matrix`, `drift`, `pack.list` and `pack.install`.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sherpa_base::{Cancel, Diagnostic};
use sherpa_engine::flow::{acts, lock};
use sherpa_engine::interview::Env;
use sherpa_engine::records;
use sherpa_ir::project::Snapshot;

use super::{Host, from_error, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;

fn diagnostic(exit: u8, d: &Diagnostic) -> Outcome {
    Outcome::diagnostic(exit, d)
}

/// Runs `f` in the host's environment under the writer lock (FS-PROTO-07), then keeps
/// `.sherpa/.gitignore` (01 FS-REC-02) unless the call was refused or stopped.
pub(super) fn locked(
    host: &dyn Host,
    cancel: &Cancel,
    doing: &str,
    f: &mut dyn FnMut(&Env<'_>) -> Result<Outcome, Box<Outcome>>,
) -> Outcome {
    let mut run = |env: &Env<'_>| -> Outcome {
        let _held = match lock::hold(env, doing.to_owned()) {
            Ok(h) => h,
            Err(e) => return from_error(&e),
        };
        let out = f(env).unwrap_or_else(|o| *o);
        if matches!(out.exit, 0 | 1 | 3)
            && let Err(e) = records::write_gitignore(host.root())
        {
            return Outcome::failed(1, "write/failed").with("why", e.to_string());
        }
        out
    };
    host.with_env(cancel, &mut run)
}

/// `init` (01 FS-REC-02, FS-REC-03): makes the folder a project. It creates `.sherpa/`, writes
/// `.sherpa/.gitignore` and creates `config.yaml` once, when there is none; a project keeps every
/// byte but its `.gitignore`.
pub fn init(host: &dyn Host, _cancel: &Cancel) -> Outcome {
    let root = host.root();
    let mut written = Vec::new();
    let config = root.join(".sherpa/config.yaml");
    if !config.exists() {
        if let Err(e) = sherpa_store::write_atomic(&config, b"targets: []\n") {
            return Outcome::failed(1, "write/failed").with("why", e.to_string());
        }
        written.push(".sherpa/config.yaml".to_owned());
    }
    match records::write_gitignore(root) {
        Ok(true) => written.push(".sherpa/.gitignore".to_owned()),
        Ok(false) => {}
        Err(e) => return Outcome::failed(1, "write/failed").with("why", e.to_string()),
    }
    Outcome::ok(json!({"written": written}))
}

/// `brief.answer` (FS-PROTO-38).
pub fn brief_answer(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let (Some(brief), Some(question), Some(answer)) = (
        params.text("brief"),
        params.text("question"),
        params.text("answer"),
    ) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let author = host.author();
    let home = super::release::home_of(host);
    let vars = host.env_vars();
    let key = params.text("key");
    let mut run = |env: &Env<'_>| -> Outcome {
        // 13 FS-REL-17, FS-REL-19: the decision is signed on this machine when the project signs.
        let local = sherpa_tools::ProcessRunner::new(host.root());
        let ctx = sherpa_engine::release::Release {
            root: host.root(),
            home: home.as_ref(),
            env: &vars,
            packs: host.packs().unwrap_or(&super::release::NO_PACKS),
            tools: &local,
            local: &local,
            clock: env.clock,
            ids: env.ids,
            cancel,
            allow_env: host.allow_env(),
            key,
        };
        let signer = sherpa_engine::release::acts::Signer { ctx: &ctx };
        let env = &Env {
            acts: Some(&signer),
            ..*env
        };
        match acts::answer_outside(env, brief, question, answer, &author) {
            Ok((did, id)) => Outcome::ok(json!({
                "decision": id.to_string(),
                "closes": question,
                "repeated": did == sherpa_engine::interview::Acted::Repeated,
            })),
            Err(e) => from_error(&e),
        }
    };
    host.with_env(cancel, &mut run)
}

/// `records.normalize {paths?}` (FS-PROTO-40): the committed records rewritten in canonical
/// layout, and the Markdown views rewritten from their IR files or removed (15 FS-UML-28); a
/// record whose data does not read is listed and left as it is (exit 1).
pub fn records_normalize(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let only = Some(params.list("paths")).filter(|l| !l.is_empty());
    let mut run = |_: &Env<'_>| -> Result<Outcome, Box<Outcome>> {
        let root = host.root();
        let normalized = records::normalize(root, only.as_deref())
            .map_err(|e| Box::new(Outcome::failed(1, "write/failed").with("why", e.to_string())))?;
        let mut paths = normalized.rewritten.clone();
        let stale: Vec<String> = Snapshot::read(root).map_or_default(|s| {
            super::uml::view_diagnostics(host, &s)
                .into_iter()
                .filter_map(|d| d.file)
                .collect()
        });
        let views: Vec<String> = stale
            .into_iter()
            .filter(|p| only.as_ref().is_none_or(|o| o.contains(p)))
            .collect();
        if !views.is_empty() {
            super::uml::write_views(root)
                .map_err(|why| Box::new(Outcome::failed(1, "write/failed").with("why", why)))?;
            paths.extend(views);
        }
        paths.sort();
        paths.dedup();
        let invalid = to_value(&normalized.invalid)?;
        let result = json!({"paths": paths, "invalid": invalid});
        if normalized.invalid.is_empty() {
            Ok(Outcome::ok(result))
        } else {
            Ok(Outcome::failed(1, records::INVALID.as_str()).producing(result))
        }
    };
    locked(host, cancel, "records.normalize", &mut run)
}

/// `hook.install` (09 FS-GEN-19).
pub fn hook_install(host: &dyn Host, cancel: &Cancel) -> Outcome {
    let mut run = |_: &Env<'_>| -> Result<Outcome, Box<Outcome>> {
        match sherpa_engine::generate::hook::install(host.root()) {
            Ok(p) => Ok(Outcome::ok(json!({"hook": p.display().to_string()}))),
            Err(d) => Ok(diagnostic(1, &d)),
        }
    };
    locked(host, cancel, "hook.install", &mut run)
}

/// `trace.matrix {brief?}` (FS-PROTO-37): per brief, 02 FS-IR-85's matrix, with, per element,
/// the units each target's lock generated from its IR file. A read.
pub fn trace_matrix(host: &dyn Host, params: &Params) -> Outcome {
    let root = host.root();
    let snapshot = match Snapshot::read(root) {
        Ok(s) => s,
        Err(e) => return Outcome::failed(1, "ir/read").with("why", e.to_string()),
    };
    let briefs: Vec<String> = match params.text("brief") {
        Some(b) => vec![b.to_owned()],
        None => std::fs::read_dir(root.join(".sherpa/briefs")).map_or_default(|d| {
            let mut names: Vec<String> = d
                .filter_map(Result::ok)
                .filter_map(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .strip_suffix(".brief.yaml")
                        .map(str::to_owned)
                })
                .collect();
            names.sort();
            names
        }),
    };
    // Every target with a lock: the units generated so far.
    let targets: Vec<String> = std::fs::read_dir(root.join(".sherpa/locks")).map_or_default(|d| {
        let mut t: Vec<String> = d
            .filter_map(Result::ok)
            .filter_map(|e| {
                e.file_name()
                    .to_string_lossy()
                    .strip_suffix(".json")
                    .map(str::to_owned)
            })
            .collect();
        t.sort();
        t
    });
    let mut units: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for target in &targets {
        if let Ok(Some(lock)) = sherpa_engine::generate::lock::read(root, target) {
            for e in lock.files.values() {
                if let Some(ir) = &e.ir {
                    units
                        .entry(ir.clone())
                        .or_default()
                        .entry(target.clone())
                        .or_default()
                        .push(e.unit.clone());
                }
            }
        }
    }
    for by_target in units.values_mut() {
        for list in by_target.values_mut() {
            list.sort();
            list.dedup();
        }
    }
    let mut out = serde_json::Map::new();
    for name in briefs {
        let loaded =
            sherpa_brief::load::load(root, &name, &sherpa_brief::check::Context::default());
        let Some(brief) = loaded.brief else {
            return Outcome::failed(2, "brief/unknown").with("brief", name);
        };
        let matrix = sherpa_engine::write::trace::matrix(&snapshot, &brief);
        let mut v = match to_value(&matrix) {
            Ok(v) => v,
            Err(o) => return *o,
        };
        if let Value::Object(o) = &mut v {
            o.insert("units".to_owned(), json!(units));
        }
        out.insert(name, v);
    }
    Outcome::ok(json!({"briefs": out}))
}

/// `drift {target?}` (09 FS-GEN-17): a read with an exit.
pub fn drift(host: &dyn Host, params: &Params) -> Outcome {
    let root = host.root();
    let (Some(packs), Some(settings)) = (host.packs(), host.plan_settings()) else {
        return Outcome::rule(&catalogue::UNBOUND).with("method", "drift");
    };
    let snapshot = match Snapshot::read(root) {
        Ok(s) => s,
        Err(e) => return Outcome::failed(1, "ir/read").with("why", e.to_string()),
    };
    let targets: Vec<String> = match params.text("target") {
        Some(t) => vec![t.to_owned()],
        None => settings.targets.clone(),
    };
    let mut found = Vec::new();
    let mut blocking = false;
    for target in &targets {
        let Some(pack) = packs.get(target) else {
            found.push(
                Diagnostic::error(sherpa_base::RuleId::new("gen/no-pack"))
                    .with("target", target.as_str()),
            );
            blocking = true;
            continue;
        };
        let plan = sherpa_engine::generate::plan::plan(root, &snapshot, target, pack, settings);
        let d = sherpa_engine::generate::drift::drift(&plan);
        blocking |= d.blocking;
        found.extend(d.diagnostics);
    }
    match to_value(&found) {
        Ok(v) if blocking => Outcome::failed(1, "gen/drift").producing(json!({"diagnostics": v})),
        Ok(v) => Outcome::ok(json!({"diagnostics": v})),
        Err(o) => *o,
    }
}

/// The engine's pack of each target, as files.
fn engine_packs(host: &dyn Host) -> BTreeMap<String, sherpa_pack::load::Files> {
    let mut out: BTreeMap<String, sherpa_pack::load::Files> = BTreeMap::new();
    for (target, path, bytes) in host.engine_packs() {
        out.entry((*target).to_owned())
            .or_default()
            .insert((*path).to_owned(), bytes.to_vec());
    }
    out
}

/// `pack.list` (10 FS-PACK-02): the engine's packs and the installed ones with their versions
/// and pack hashes; each installed pack says whether it equals the engine's of its target.
pub fn pack_list(host: &dyn Host) -> Outcome {
    let Some(packs) = host.packs() else {
        return Outcome::rule(&catalogue::UNBOUND).with("method", "pack.list");
    };
    let engine: BTreeMap<String, (Option<String>, Option<sherpa_base::Hash>)> = engine_packs(host)
        .into_iter()
        .map(|(target, files)| {
            let hash = sherpa_pack::load::pack_hash(&files);
            let loaded = sherpa_pack::load::load(files, Some(&target));
            let version = loaded.pack.map(|p| p.manifest.version);
            (target, (version, hash))
        })
        .collect();
    let list: Vec<Value> = packs
        .iter()
        .map(|(target, p)| {
            json!({
                "target": target,
                "version": p.manifest.version,
                "hash": p.hash.to_string(),
                "engine": engine.get(target).is_some_and(|(_, h)| *h == Some(p.hash)),
            })
        })
        .collect();
    let engine: Vec<Value> = engine
        .iter()
        .map(|(target, (version, hash))| {
            json!({"target": target, "version": version, "hash": hash.map(|h| h.to_string())})
        })
        .collect();
    Outcome::ok(json!({"installed": list, "engine": engine}))
}

/// `pack.install {target, force?}` (10 FS-PACK-02): the engine's pack copied into the project.
pub fn pack_install(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(target) = params.text("target").map(str::to_owned) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let force = params.flag("force");
    let files = engine_packs(host).remove(&target).unwrap_or_default();
    let mut run = |_: &Env<'_>| -> Result<Outcome, Box<Outcome>> {
        match sherpa_engine::generate::installed::install(host.root(), &target, &files, force) {
            Ok(written) => Ok(Outcome::ok(json!({
                "target": target,
                "hash": sherpa_pack::load::pack_hash(&files).map(|h| h.to_string()),
                "written": written,
            }))),
            Err(d) if d.rule == sherpa_engine::generate::installed::INSTALLED => {
                Ok(diagnostic(5, &d))
            }
            Err(d) if d.rule == sherpa_engine::generate::installed::NO_ENGINE_PACK => {
                Ok(diagnostic(2, &d))
            }
            Err(d) => Ok(diagnostic(1, &d)),
        }
    };
    locked(host, cancel, "pack.install", &mut run)
}
