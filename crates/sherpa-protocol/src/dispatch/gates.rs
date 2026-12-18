//! `gate.run` on G1 to G4 outside a flow (07-gates.md FS-GATE-05; reading of 2026-12-18 (M10)):
//! a person's check of committed state. Each gate runs on its subject as the project holds it
//! outside every flow, its judge layers replayed from the verdict records where they can be
//! (FS-GATE-20, FS-GATE-21): G1 on a brief, G2 on a frozen IR file, G3 on a frozen IR file at a
//! target (`<ir>@<target>`), G4 on a composition. A subject an unfinished flow holds is the flow's
//! (`flow/held`, exit 5), a draft is its flow's (`flow/not-frozen`, exit 5). Nothing is asked and
//! no findings record is written; a verdict record is written only for judge checks that had to be
//! called ([`sherpa_engine::gate::Records::Called`]), so a run that replays every judge changes no
//! byte (16-reference-app.md FS-APP-57).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use sherpa_base::{Cancel, Diagnostic};
use sherpa_engine::flow::{self, State};
use sherpa_engine::gate::{self, GateResult, Status, g1, g2, g3, g4};
use sherpa_engine::interview::Env;
use sherpa_ir::model::Status as IrStatus;
use sherpa_ir::project::Snapshot;

use super::{Host, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;

/// The outcome of a gate's result, with `extra` members (as G5's): exit 0 when it passes, 1 when
/// it fails, the result's own exit when it waits.
fn outcome(result: &GateResult, extra: Value) -> Outcome {
    let mut v = match to_value(result) {
        Ok(v) => v,
        Err(o) => return *o,
    };
    if let (Value::Object(o), Value::Object(e)) = (&mut v, extra) {
        o.extend(e);
    }
    match result.status {
        Status::Pass => Outcome::ok(v),
        Status::Fail => Outcome::failed(1, "gate/fail").producing(v),
        _ => Outcome::failed(result.exit(), "gate/waits").producing(v),
    }
}

fn gate_error(e: &gate::GateError) -> Box<Outcome> {
    let exit = e.exit();
    let rule = e.rule().unwrap_or_else(|| "gate/failed".to_owned());
    Box::new(Outcome::failed(exit, &rule).with("why", e.to_string()))
}

fn held(f: &flow::FlowRecord, what: &str, subject: &str) -> Box<Outcome> {
    Box::new(
        Outcome::failed(5, flow::HELD.as_str())
            .with(what, subject)
            .with("flow", f.id.to_string())
            .with("title", f.title.clone()),
    )
}

fn unfinished(f: &flow::FlowRecord) -> bool {
    matches!(f.state, State::Open | State::Parked | State::Elsewhere)
}

/// The frozen IR file `ir`, no unfinished flow holding it.
fn frozen(host: &dyn Host, snapshot: &Snapshot, ir: &str) -> Result<(), Box<Outcome>> {
    if let Some(f) = flow::start::holder(host.root(), ir) {
        return Err(held(&f, "ir", ir));
    }
    match snapshot.working.get(ir) {
        Some(e) if e.ir.header().status == IrStatus::Frozen => Ok(()),
        Some(_) => Err(Box::new(
            Outcome::failed(5, flow::NOT_FROZEN.as_str()).with("ir", ir),
        )),
        None => Err(Box::new(
            Outcome::rule(&catalogue::PARAMS)
                .with("param", "subject")
                .with("ir", ir),
        )),
    }
}

/// The subject hashes of every verdict record of `gate` on `subject`: a check keeps them all, as
/// it changes no record of a flow (a verdict it writes is added beside them).
fn kept(host: &dyn Host, gate: gate::Gate, subject: &str) -> BTreeSet<sherpa_base::Hash> {
    gate::records::verdicts(host.root(), gate, subject)
        .into_iter()
        .map(|r| r.subject_hash)
        .collect()
}

fn snapshot(host: &dyn Host) -> Result<Snapshot, Box<Outcome>> {
    Snapshot::read(host.root())
        .map_err(|e| Box::new(Outcome::failed(1, "record/unreadable").with("why", e.to_string())))
}

fn no_code() -> Box<Outcome> {
    Box::new(Outcome::failed(5, "pack/missing").with("why", "the host composes no code side"))
}

/// Every subject of `gate` a check may run on: G1 every brief no unfinished flow holds; G2 every
/// frozen IR file no such flow holds; G3 each of those at each target that generates it (only
/// `target` when given); G4 every frozen composition.
fn every_subject(
    host: &dyn Host,
    snapshot: &Snapshot,
    gate: &str,
    target: Option<&str>,
) -> Vec<String> {
    let root = host.root();
    let free = |ir: &str| {
        flow::start::holder(root, ir).is_none()
            && snapshot
                .working
                .get(ir)
                .is_some_and(|e| e.ir.header().status == IrStatus::Frozen)
    };
    match gate {
        "G1" => {
            let flows = flow::all(root);
            let mut briefs: Vec<String> = std::fs::read_dir(root.join(".sherpa/briefs"))
                .map_or_default(|d| {
                    d.filter_map(Result::ok)
                        .filter_map(|e| {
                            e.file_name()
                                .to_str()
                                .and_then(|n| n.strip_suffix(".brief.yaml"))
                                .map(str::to_owned)
                        })
                        .collect()
                });
            briefs.retain(|b| !flows.iter().any(|f| f.brief == *b && unfinished(f)));
            briefs.sort();
            briefs
        }
        "G2" => snapshot
            .working
            .keys()
            .filter(|ir| free(ir))
            .cloned()
            .collect(),
        "G3" => {
            let view = sherpa_engine::generate::view::frozen_view(snapshot);
            let targets: Vec<String> = match target {
                Some(t) => vec![t.to_owned()],
                None => sherpa_engine::release::config::ProjectConfig::read(root).targets,
            };
            targets
                .iter()
                .flat_map(|t| {
                    view.ids_for(t)
                        .into_iter()
                        .filter(|ir| free(ir))
                        .map(|ir| g3::subject(&ir, t))
                        .collect::<Vec<_>>()
                })
                .collect()
        }
        "G4" => snapshot
            .working
            .iter()
            .filter(|(_, e)| e.ir.kind() == sherpa_ir::Kind::Composition)
            .map(|(id, _)| id.clone())
            .filter(|c| free(c))
            .collect(),
        _ => Vec::new(),
    }
}

/// The worse of two exits: failed (1) over refused (5) over waits (3) over passed (0); any other
/// exit as the larger.
const fn worse(a: u8, b: u8) -> u8 {
    match (a, b) {
        (1, _) | (_, 1) => 1,
        (5, _) | (_, 5) => 5,
        (3, _) | (_, 3) => 3,
        (x, y) if x > y => x,
        (_, y) => y,
    }
}

/// `gate.run {gate: G1…G4, subject?, target?}`: on one subject (`<ir>` with `target`, or
/// `<ir>@<target>`, for G3), or on every subject of the gate, each answered in `results` with the
/// worst exit.
pub fn run(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let gate = params.text("gate").unwrap_or_default().to_owned();
    let target = params.text("target").map(str::to_owned);
    let one = params
        .text("subject")
        .map(|s| match (&target, gate.as_str()) {
            (Some(t), "G3") if !s.contains('@') => g3::subject(s, t),
            _ => s.to_owned(),
        });
    let mut go = |env: &Env<'_>| -> Result<Outcome, Box<Outcome>> {
        let check = |subject: &str| match gate.as_str() {
            "G1" => g1_check(host, env, subject),
            "G2" => g2_check(host, env, subject),
            "G3" => g3_check(host, env, subject),
            "G4" => g4_check(host, env, subject),
            _ => Err(Box::new(
                Outcome::rule(&catalogue::PARAMS).with("param", "gate"),
            )),
        };
        if let Some(subject) = &one {
            return check(subject);
        }
        let snapshot = snapshot(host)?;
        let mut exit = 0;
        let mut results = Vec::new();
        for subject in every_subject(host, &snapshot, &gate, target.as_deref()) {
            let out = check(&subject).unwrap_or_else(|o| *o);
            exit = worse(exit, out.exit);
            results.push(json!({
                "subject": subject,
                "exit": out.exit,
                "rule": out.rule,
                "result": out.result,
            }));
        }
        // The worst exit names the rule of the first subject that had it.
        let rule = results
            .iter()
            .find(|r| r["exit"] == json!(exit))
            .and_then(|r| r["rule"].as_str())
            .unwrap_or("gate/waits")
            .to_owned();
        let v = json!({"gate": gate, "results": results});
        Ok(match exit {
            0 => Outcome::ok(v),
            e => Outcome::failed(e, &rule).producing(v),
        })
    };
    super::more::locked(host, cancel, "gate.run", &mut go)
}

/// G1's review layers on brief `brief`.
fn g1_check(host: &dyn Host, env: &Env<'_>, brief: &str) -> Result<Outcome, Box<Outcome>> {
    if !host
        .root()
        .join(sherpa_brief::write::brief_path(brief))
        .exists()
    {
        return Err(Box::new(
            Outcome::failed(5, flow::BRIEF.as_str()).with("brief", brief),
        ));
    }
    if let Some(f) = flow::all(host.root())
        .into_iter()
        .find(|f| f.brief == brief && unfinished(f))
    {
        return Err(held(&f, "brief", brief));
    }
    let out = g1::G1 {
        root: env.root,
        runner: env.runner,
        ids: env.ids,
        context: env.context,
        keep: kept(host, gate::Gate::G1, brief),
    }
    .check(brief)
    .map_err(|e| gate_error(&e))?;
    Ok(outcome(&out.result, json!({})))
}

/// G2 on the frozen IR file `ir`, resting on its brief as the project holds it: a frozen file
/// froze under a confirmed brief, and every file it requires is frozen.
fn g2_check(host: &dyn Host, env: &Env<'_>, ir: &str) -> Result<Outcome, Box<Outcome>> {
    let snapshot = snapshot(host)?;
    frozen(host, &snapshot, ir)?;
    let Some(name) = flow::start::brief_of(host.root(), ir) else {
        return Err(Box::new(
            Outcome::failed(5, flow::BRIEF.as_str()).with("ir", ir),
        ));
    };
    let loaded = sherpa_brief::load::load(host.root(), &name, env.context);
    let Some(brief) = loaded.brief else {
        let d = loaded
            .diagnostics
            .into_iter()
            .next()
            .unwrap_or_else(|| Diagnostic::error(sherpa_brief::load::UNREADABLE));
        return Err(Box::new(Outcome::diagnostic(1, &d)));
    };
    let drafts = BTreeSet::new();
    let out = g2::G2 {
        root: env.root,
        runner: env.runner,
        ids: env.ids,
        limits: g2::Limits::from_settings(env.settings),
        targets: env
            .context
            .targets
            .as_ref()
            .map_or_else(Vec::new, |t| t.iter().cloned().collect()),
        keep: kept(host, gate::Gate::G2, ir),
        judges: true,
    }
    .check(&g2::Subject {
        ir,
        brief: &brief,
        brief_confirmed: true,
        drafts: &drafts,
        flow: None,
    })
    .map_err(|e| gate_error(&e))?;
    Ok(outcome(&out.result, json!({})))
}

/// G3 on `<ir>@<target>`, as at staging, on the code the target's lock records.
fn g3_check(host: &dyn Host, env: &Env<'_>, subject: &str) -> Result<Outcome, Box<Outcome>> {
    let Some((ir, target)) = subject.rsplit_once('@') else {
        return Err(Box::new(
            Outcome::rule(&catalogue::PARAMS).with("param", "subject"),
        ));
    };
    let snapshot = snapshot(host)?;
    frozen(host, &snapshot, ir)?;
    let code = env.code.ok_or_else(no_code)?;
    let Some(pack) = code.packs.get(target) else {
        return Err(Box::new(
            Outcome::failed(5, "pack/missing").with("target", target),
        ));
    };
    let out = g3::G3 {
        root: env.root,
        pack,
        settings: code.plan,
        recipe_settings: code
            .recipe_settings
            .get(target)
            .cloned()
            .unwrap_or_default(),
        tools: code.tools,
        runner: env.runner,
        ids: env.ids,
        cancel: code.cancel,
        keep: kept(host, gate::Gate::G3, subject),
        rerun: false,
    }
    .check(ir, target)
    .map_err(|e| gate_error(&e))?;
    Ok(outcome(
        &out.result,
        json!({"code": out.code.map(|c| c.to_string())}),
    ))
}

/// G4 on composition `composition`, every file of its closure frozen and held by no flow.
fn g4_check(host: &dyn Host, env: &Env<'_>, composition: &str) -> Result<Outcome, Box<Outcome>> {
    let snapshot = snapshot(host)?;
    frozen(host, &snapshot, composition)?;
    for ir in g4::closure(&snapshot, composition) {
        frozen(host, &snapshot, &ir)?;
    }
    let code = env.code.ok_or_else(no_code)?;
    // The caps flows raised for person units, as the units records hold them (08 FS-FLOW-52).
    let caps: BTreeMap<String, u32> = g4::targets_of(&snapshot, composition)
        .iter()
        .filter_map(|t| {
            sherpa_engine::generate::person::read(host.root(), t)
                .ok()
                .flatten()
        })
        .flat_map(|r| r.caps_by_subject())
        .collect();
    let out = g4::G4 {
        root: env.root,
        packs: code.packs,
        settings: code.plan,
        recipe_settings: code.recipe_settings.clone(),
        tools: code.tools,
        cancel: code.cancel,
        voided: BTreeSet::new(),
        person_units: code.person_units,
        caps,
        delivery: Vec::new(),
        staged: BTreeMap::new(),
    }
    .check(composition)
    .map_err(|e| gate_error(&e))?;
    let parity = to_value(&out.parity)?;
    Ok(outcome(
        &out.result,
        json!({"complete": out.complete, "parity": parity}),
    ))
}
