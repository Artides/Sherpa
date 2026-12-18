//! The stored oracles and their view trees (04-semantics.md FS-SEM-41, FS-SEM-43), `pack.check`
//! (10-packs.md FS-PACK-03), `eval.check` (12-eval.md FS-EVAL-06) and `flow.briefDiff`
//! (05-interview-brief.md FS-BRIEF-41): thin adapters onto the engine.

use serde_json::{Value, json};
use sherpa_base::{Cancel, Diagnostic, RuleId};
use sherpa_brief::Brief;
use sherpa_engine::interview::Env;
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_sem::oracle::{Oracle, OracleError};

use super::{Host, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;

fn snapshot(root: &std::path::Path) -> Result<Snapshot, Box<Outcome>> {
    Snapshot::read(root)
        .map_err(|e| Box::new(Outcome::failed(1, "ir/read").with("why", e.to_string())))
}

/// The oracle's text as stored for a frozen file, or as the engine computes it for a draft.
fn oracle_text(
    root: &std::path::Path,
    s: &Snapshot,
    e: &Entry,
    oracle: Oracle,
) -> Result<Option<String>, Box<Outcome>> {
    if !Oracle::of(&e.ir).contains(&oracle) {
        return Ok(None);
    }
    let header = e.ir.header();
    if header.status == sherpa_ir::model::Status::Frozen {
        let rel = format!(
            ".sherpa/{}",
            oracle.path(&header.id, &header.version.to_string())
        );
        return Ok(std::fs::read_to_string(root.join(rel)).ok());
    }
    let mut sink = Vec::new();
    let links = sherpa_ir::link::link(s, &mut sink);
    let prepared = sherpa_sem::scenarios::Prepared::new(s, &links, e, Some(root));
    sherpa_sem::oracle::compute(&prepared.program(), oracle)
        .map(Some)
        .map_err(|err| Box::new(Outcome::failed(1, "oracle/compute").with("why", err.to_string())))
}

/// Each step's `{step, screen, state, view}` of a list of `{id, records}`.
fn trees(list: &Value) -> Vec<Value> {
    list.as_array().map_or_else(Vec::new, |items| {
        items
            .iter()
            .map(|item| {
                let steps: Vec<Value> = item["records"].as_array().map_or_else(Vec::new, |rs| {
                    rs.iter()
                        .map(|r| {
                            json!({
                                "step": r["step"],
                                "screen": r.get("screen"),
                                "state": r.get("state"),
                                "view": r["view"],
                            })
                        })
                        .collect()
                });
                json!({"id": item["id"], "steps": steps})
            })
            .collect()
    })
}

/// `ir.views {id, version?}` (FS-SEM-43): the view tree of every step of every written scenario
/// and walk, from the stored oracle of a frozen file or computed for a draft. A read.
pub fn ir_views(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = params
            .text("id")
            .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS)))?;
        let s = snapshot(host.root())?;
        let e = super::reads::entry(&s, id, params.text("version"))?;
        if !matches!(e.ir, sherpa_ir::model::IrFile::Feature(_)) {
            return Ok(Outcome::failed(2, "views/not-a-feature").with("id", id));
        }
        let parse = |t: Option<String>| -> Value {
            t.and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or(Value::Null)
        };
        let vectors = parse(oracle_text(host.root(), &s, e, Oracle::Vectors)?);
        let walks = parse(oracle_text(host.root(), &s, e, Oracle::Walks)?);
        Ok(Outcome::ok(json!({
            "id": id,
            "version": e.ir.header().version.to_string(),
            "scenarios": trees(&vectors["scenarios"]),
            "walks": trees(&walks["walks"]),
        })))
    };
    run().unwrap_or_else(|o| *o)
}

/// `vectors.write {id}` and `walks.write {id}` (FS-SEM-41): one stored oracle of a frozen file
/// rewritten with the engine's oracle version; a draft is refused (exit 5), and so is
/// `walks.write` on a file that is not a feature.
pub fn oracle_write(host: &dyn Host, params: &Params, cancel: &Cancel, oracle: Oracle) -> Outcome {
    let Some(id) = params.text("id").map(str::to_owned) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let doing = match oracle {
        Oracle::Vectors => "vectors.write",
        Oracle::Walks => "walks.write",
    };
    let mut run = |env: &Env<'_>| -> Result<Outcome, Box<Outcome>> {
        let s = snapshot(env.root)?;
        let e = s
            .working
            .get(&id)
            .ok_or_else(|| Box::new(Outcome::failed(2, "ir/unknown").with("id", id.as_str())))?;
        let header = e.ir.header();
        let rel = format!(".sherpa/{}", oracle.path(&id, &header.version.to_string()));
        let stored = std::fs::read_to_string(env.root.join(&rel)).ok();
        let mut sink = Vec::new();
        let links = sherpa_ir::link::link(&s, &mut sink);
        let prepared = sherpa_sem::scenarios::Prepared::new(&s, &links, e, Some(env.root));
        let rewrite =
            match sherpa_sem::oracle::rewrite(&prepared.program(), oracle, stored.as_deref()) {
                Ok(r) => r,
                Err(OracleError::Draft(_)) => {
                    return Ok(Outcome::failed(5, "oracle/draft").with("id", id.as_str()));
                }
                Err(OracleError::NotHeld { .. }) => {
                    return Ok(Outcome::failed(5, "oracle/not-held")
                        .with("id", id.as_str())
                        .with("oracle", oracle.file_name()));
                }
                Err(err) => {
                    return Ok(Outcome::failed(1, "oracle/compute").with("why", err.to_string()));
                }
            };
        if rewrite.changed {
            sherpa_store::write_atomic(&env.root.join(&rel), rewrite.bytes.as_bytes()).map_err(
                |err| Box::new(Outcome::failed(1, "write/failed").with("why", err.to_string())),
            )?;
        }
        Ok(Outcome::ok(json!({
            "id": id,
            "path": rel,
            "changed": rewrite.changed,
            "keys": rewrite.keys,
        })))
    };
    super::more::locked(host, cancel, doing, &mut run)
}

/// `pack.check {pack}` (FS-PACK-03): every diagnostic of the installed pack of a target, or of
/// a pack folder inside the project; a read. Exit 1 when one is an error.
pub fn pack_check(host: &dyn Host, params: &Params) -> Outcome {
    let Some(pack) = params.text("pack") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let installed = host
        .root()
        .join(sherpa_engine::generate::installed::PACKS_DIR)
        .join(pack);
    let dir = if !pack.contains('/') && installed.is_dir() {
        installed
    } else {
        match crate::params::inside(host.root(), pack) {
            Ok(d) => d,
            Err(o) => return *o,
        }
    };
    if !dir.is_dir() {
        return Outcome::failed(2, "pack/missing").with("pack", pack);
    }
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned());
    let (files, mut found) = match sherpa_pack::read_folder(&dir) {
        Ok(r) => r,
        Err(e) => return Outcome::failed(1, "pack/unreadable").with("why", e.to_string()),
    };
    let loaded = sherpa_pack::load::load(files, folder.as_deref());
    found.extend(loaded.diagnostics);
    let errors = found
        .iter()
        .any(|d| d.severity == sherpa_base::Severity::Error);
    let result = match to_value(&found) {
        Ok(v) => json!({
            "pack": pack,
            "hash": loaded.hash.map(|h| h.to_string()),
            "diagnostics": v,
        }),
        Err(o) => return *o,
    };
    if errors {
        Outcome::failed(1, "pack/invalid").producing(result)
    } else {
        Outcome::ok(result)
    }
}

/// `eval.check` (FS-EVAL-06): per role, `measured` or `blocked` with the inputs that changed;
/// exit 1 when a role is blocked. A read; it needs the project's model configuration.
pub fn eval_check(host: &dyn Host) -> Outcome {
    use sherpa_engine::eval::{group, suite};
    let Some(config) = host.model_config() else {
        return Outcome::failed(2, "settings/invalid").with("why", "no model configuration");
    };
    let suite = match suite::with_project(host.root()) {
        Ok(s) => s,
        Err(found) => {
            let first = found
                .first()
                .cloned()
                .unwrap_or_else(|| Diagnostic::error(RuleId::new("eval/suite")));
            return match to_value(&found) {
                Ok(v) => Outcome::diagnostic(1, &first).producing(json!({"diagnostics": v})),
                Err(o) => *o,
            };
        }
    };
    let fingerprint = match group::fingerprint(config, &sherpa_model::prompts::ENGINE, &suite) {
        Ok(f) => f,
        Err(e) => return Outcome::failed(1, "eval/fingerprint").with("why", e.to_string()),
    };
    let (baseline, mut found) = match group::read_baseline(host.root()) {
        Ok(b) => (b, Vec::new()),
        Err(d) => (None, vec![*d]),
    };
    let states = group::check(&fingerprint, baseline.as_ref());
    let roles: serde_json::Map<String, Value> = states
        .iter()
        .map(|(r, s)| {
            (
                r.as_str().to_owned(),
                serde_json::to_value(s).unwrap_or(Value::Null),
            )
        })
        .collect();
    let exit = group::check_exit(&states);
    found.sort_by(|a, b| a.rule.as_str().cmp(b.rule.as_str()));
    let result = match to_value(&found) {
        Ok(d) => json!({"roles": roles, "diagnostics": d}),
        Err(o) => return *o,
    };
    if exit == 0 {
        Outcome::ok(result)
    } else {
        Outcome::failed(1, "eval/blocked").producing(result)
    }
}

/// The briefs a flow showed in its packets, with their hashes.
fn packet_briefs(root: &std::path::Path, flow: &sherpa_base::RecordId) -> Vec<Brief> {
    let dir = root.join(sherpa_engine::gate::packet::packets_dir(flow));
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<std::path::PathBuf> =
        read.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    paths
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|t| serde_json::from_str::<Value>(&t).ok())
        .filter_map(|v| v.get("brief").cloned())
        .filter_map(|b| serde_json::from_value::<Brief>(b).ok())
        .collect()
}

/// `flow.briefDiff {id, from?, to?}` (FS-BRIEF-41): a read. `from` defaults to the brief the
/// flow's confirmation readied (the last packet a person was shown for it), `to` to the current
/// brief; each is a hash among the briefs of the flow's packets and the current one.
pub fn brief_diff(host: &dyn Host, params: &Params) -> Outcome {
    let run = || -> Result<Outcome, Box<Outcome>> {
        let id = params
            .flow_id("id")
            .ok_or_else(|| Box::new(Outcome::rule(&catalogue::PARAMS)))?;
        let root = host.root();
        let record = sherpa_engine::flow::read(root, &id).map_err(|e| {
            Box::new(super::from_error(
                &sherpa_engine::interview::InterviewError::from(e),
            ))
        })?;
        let loaded = sherpa_brief::load::load(
            root,
            &record.brief,
            &sherpa_brief::check::Context::default(),
        );
        let current = loaded.brief.ok_or_else(|| {
            Box::new(Outcome::failed(1, "brief/unreadable").with("brief", record.brief.as_str()))
        })?;
        let mut known = packet_briefs(root, &id);
        known.push(current.clone());
        let by_hash = |h: &str| -> Result<Brief, Box<Outcome>> {
            known
                .iter()
                .find(|b| b.hash().is_ok_and(|x| x.to_string() == h))
                .cloned()
                .ok_or_else(|| Box::new(Outcome::failed(2, "brief/unknown-hash").with("hash", h)))
        };
        let to = match params.text("to") {
            Some(h) => by_hash(h)?,
            None => current.clone(),
        };
        let from = match params.text("from") {
            Some(h) => by_hash(h)?,
            None => match &record.confirmed {
                Some(c) => by_hash(&c.brief.to_string())?,
                None => known.first().cloned().unwrap_or_else(|| current.clone()),
            },
        };
        let s = snapshot(root)?;
        let matrix = sherpa_engine::write::trace::matrix(&s, &to);
        let flow_links = sherpa_brief::load::link_files(root, &record.brief)
            .unwrap_or_default()
            .into_iter()
            .filter(|(link, kind)| {
                let path = sherpa_brief::write::link_path(link, *kind);
                let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
                sherpa_brief::load::read_link(&text, &path)
                    .value
                    .is_some_and(|l| l.flow == id)
            })
            .map(|(link, _)| link)
            .collect();
        let frozen = sherpa_brief::diff::Frozen {
            cited: sherpa_brief::diff::frozen_citations(&s, &matrix),
            flow_links,
        };
        let entries = sherpa_brief::diff::diff(&from, &to, &frozen);
        let hash = |b: &Brief| b.hash().map_or_default(|h| h.to_string());
        Ok(Outcome::ok(json!({
            "flow": id.to_string(),
            "from": hash(&from),
            "to": hash(&to),
            "entries": to_value(&entries)?,
        })))
    };
    run().unwrap_or_else(|o| *o)
}
