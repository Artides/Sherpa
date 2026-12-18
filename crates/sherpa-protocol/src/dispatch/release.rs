//! Targets, release, approvers and G5 (13-targets-release.md): thin adapters onto the engine's
//! release functions. Reads build the release context from the host's packs, with a tool runner
//! that refuses every call (a read runs no tool, FS-REL-02); writes build it from the call's
//! environment under the writer lock, with the act's `key` (FS-REL-17).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};
use sherpa_base::{Cancel, Diagnostic, FixedClock, Hash, SystemIds};
use sherpa_brief::Brief;
use sherpa_engine::gate::result::Status;
use sherpa_engine::interview::Env;
use sherpa_engine::release::{self, Home, Release, ReleaseError};
use sherpa_ir::model::IrFile;
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::recipe::Environment;
use sherpa_tools::{ToolCall, ToolError, ToolOutcome, ToolRunner};

use super::{Host, to_value};
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;

/// The tools of a read: none runs.
pub(super) struct NoTools;

impl ToolRunner for NoTools {
    fn run(&self, call: &ToolCall, _: &Cancel) -> Result<ToolOutcome, ToolError> {
        Err(ToolError::Unrecorded(format!(
            "{} (a read runs no tool)",
            call.program
        )))
    }
}

pub(super) static NO_PACKS: BTreeMap<String, Pack> = BTreeMap::new();

/// The outcome of a release error: its exit, its first rule and that rule's parameters.
pub(crate) fn from_release(e: &ReleaseError) -> Outcome {
    let exit = e.exit();
    match e {
        ReleaseError::Refused(d) | ReleaseError::Usage(d) => Outcome::diagnostic(exit, d),
        ReleaseError::Waits(ds) => {
            let first = ds.first().map_or_else(
                || Outcome::failed(3, "settings/missing"),
                |d| Outcome::diagnostic(3, d),
            );
            match to_value(ds) {
                Ok(v) => first.producing(json!({"waiting": v})),
                Err(o) => *o,
            }
        }
        other => {
            let rule = other
                .rules()
                .into_iter()
                .next()
                .unwrap_or_else(|| "release/failed".to_owned());
            Outcome::failed(exit, &rule).with("why", other.to_string())
        }
    }
}

/// The person's settings folder: `$SHERPA_HOME` or `~/.config/sherpa` as the process's
/// environment says, else the host's.
pub(super) fn home_of(host: &dyn Host) -> Option<Home> {
    Home::from_env(&host.env_vars()).or_else(|| host.home().map(Home::at))
}

/// Runs `f` on a read's release context: the host's packs, no tool, the host's clock.
pub(super) fn read<T>(host: &dyn Host, f: impl FnOnce(&Release<'_>) -> T) -> T {
    let home = home_of(host);
    let env = host.env_vars();
    let clock = FixedClock::new(host.now());
    let cancel = Cancel::new();
    let ctx = Release {
        root: host.root(),
        home: home.as_ref(),
        env: &env,
        packs: host.packs().unwrap_or(&NO_PACKS),
        tools: &NoTools,
        local: &NoTools,
        clock: &clock,
        ids: &SystemIds,
        cancel: &cancel,
        allow_env: host.allow_env(),
        key: None,
    };
    f(&ctx)
}

/// Runs `f` on a write's release context under the writer lock: the call's packs, tools, clock
/// and IDs, and the act's `key`.
fn write(
    host: &dyn Host,
    params: &Params,
    cancel: &Cancel,
    doing: &str,
    f: &mut dyn FnMut(&Release<'_>, &Env<'_>) -> Result<Outcome, ReleaseError>,
) -> Outcome {
    let home = home_of(host);
    let vars = host.env_vars();
    let key = params.text("key");
    let mut run = |env: &Env<'_>| -> Result<Outcome, Box<Outcome>> {
        let (packs, tools): (&BTreeMap<String, Pack>, &dyn ToolRunner) = match env.code {
            Some(c) => (c.packs, c.tools),
            None => (host.packs().unwrap_or(&NO_PACKS), &NoTools),
        };
        // 13 FS-REL-19 (reading of 2026-12-18 (M10)): `git` and `ssh-keygen` run here, whatever
        // answers the recipes.
        let local = sherpa_tools::ProcessRunner::new(host.root());
        let ctx = Release {
            root: host.root(),
            home: home.as_ref(),
            env: &vars,
            packs,
            tools,
            local: &local,
            clock: env.clock,
            ids: env.ids,
            cancel,
            allow_env: host.allow_env(),
            key,
        };
        Ok(f(&ctx, env).unwrap_or_else(|e| from_release(&e)))
    };
    super::more::locked(host, cancel, doing, &mut run)
}

fn environment(params: &Params) -> Environment {
    match params.text("env") {
        Some("debug") => Environment::Debug,
        _ => Environment::Release,
    }
}

/// The project's compositions, in ID order.
fn compositions(root: &Path) -> Vec<String> {
    Snapshot::read(root).map_or_default(|s| {
        s.working
            .iter()
            .filter(|(_, e)| matches!(e.ir, IrFile::Composition(_)))
            .map(|(id, _)| id.clone())
            .collect()
    })
}

/// The app a call names, or the project's only one (`app/needed`, exit 2, when it has several or
/// none).
fn app_of(root: &Path, params: &Params) -> Result<String, Box<Outcome>> {
    if let Some(a) = params.text("app") {
        return Ok(a.to_owned());
    }
    let all = compositions(root);
    match all.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(Box::new(
            Outcome::failed(2, "app/needed").with("apps", json!(all)),
        )),
    }
}

/// The brief of a composition (08 FS-FLOW: the brief of the last flow that froze it), loaded.
fn brief_of(host: &dyn Host, app: &str) -> Option<Brief> {
    let name = sherpa_engine::flow::start::brief_of(host.root(), app)?;
    sherpa_brief::load::load(host.root(), &name, &sherpa_brief::check::Context::default()).brief
}

fn value_of<T: serde::Serialize>(v: &T) -> Result<Value, ReleaseError> {
    Ok(serde_json::to_value(v)?)
}

/// `target.show {target?, app?, env?}` (FS-REL-02): every resolved value; a read.
pub fn target_show(host: &dyn Host, params: &Params) -> Outcome {
    read(host, |ctx| {
        let config = ctx.config();
        let targets: Vec<String> = match params.text("target") {
            Some(t) => vec![t.to_owned()],
            None => config.targets.clone(),
        };
        let mut out = serde_json::Map::new();
        for t in &targets {
            match release::settings::show(ctx, t, params.text("app"), environment(params)) {
                Ok(r) => match to_value(&r) {
                    Ok(v) => {
                        out.insert(t.clone(), v);
                    }
                    Err(o) => return *o,
                },
                Err(e) => return from_release(&e),
            }
        }
        Outcome::ok(json!({"targets": out}))
    })
}

/// `release.show {app?}` (FS-REL-28): a read.
pub fn release_show(host: &dyn Host, params: &Params) -> Outcome {
    let app = match app_of(host.root(), params) {
        Ok(a) => a,
        Err(o) => return *o,
    };
    let brief = brief_of(host, &app);
    read(host, |ctx| {
        let shown = release::record::show(ctx, &app, brief.as_ref());
        to_value(&shown).map_or_else(|o| *o, Outcome::ok)
    })
}

/// `release.packetText {app, packet}` (FS-PROTO-36, FS-REL-41): the exact text of a staged G5
/// packet; a read.
pub fn release_packet_text(host: &dyn Host, params: &Params) -> Outcome {
    let app = match app_of(host.root(), params) {
        Ok(a) => a,
        Err(o) => return *o,
    };
    let Some(packet) = params.text("packet").and_then(|p| p.parse::<Hash>().ok()) else {
        return Outcome::rule(&catalogue::PARAMS).with("param", "packet");
    };
    let path = host
        .root()
        .join(release::g5::packets_dir(&app))
        .join(format!("{}.json", packet.short(64)));
    let Ok(bytes) = std::fs::read(&path) else {
        return Outcome::failed(2, release::g5::STALE.as_str()).with("packet", packet.to_string());
    };
    match serde_json::from_slice::<release::g5::ReleasePacket>(&bytes) {
        Ok(p) => Outcome::ok(json!({"packet": packet.to_string(), "text": p.text()})),
        Err(e) => Outcome::failed(1, "packet/unreadable").with("why", e.to_string()),
    }
}

/// `delivery.show {app?}` (FS-REL-30): per target, the form and its source; a read.
pub fn delivery_show(host: &dyn Host, params: &Params) -> Outcome {
    let app = match app_of(host.root(), params) {
        Ok(a) => a,
        Err(o) => return *o,
    };
    let brief = brief_of(host, &app);
    read(host, |ctx| {
        let shown = release::delivery::show(ctx, &app, brief.as_ref());
        to_value(&shown).map_or_else(|o| *o, |v| Outcome::ok(json!({"app": app, "targets": v})))
    })
}

/// `library.surface {app, target}` (FS-REL-32): a read.
pub fn library_surface(host: &dyn Host, params: &Params) -> Outcome {
    let (Some(app), Some(target)) = (params.text("app"), params.text("target")) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    read(host, |ctx| {
        match release::delivery::surface(ctx, app, target) {
            Ok(names) => Outcome::ok(json!({"app": app, "target": target, "surface": names})),
            Err(e) => from_release(&e),
        }
    })
}

/// `approvers.list` (FS-REL-20): the chain's versions and the head's people; a read. A chain
/// with a problem is listed with its problems and exits 1.
pub fn approvers_list(host: &dyn Host) -> Outcome {
    match sherpa_sign::Chain::read(host.root()) {
        Ok(None) => Outcome::ok(json!({"versions": [], "people": []})),
        Ok(Some(chain)) => {
            let trusted = home_of(host).is_some_and(|h| {
                h.trusted_roots(&host.env_vars())
                    .contains(&chain.root.to_string())
            });
            let versions: Vec<Value> = chain
                .versions
                .iter()
                .map(|v| json!({"number": v.number, "author": v.act.author.clone()}))
                .collect();
            let people = chain.head().map_or_else(Vec::new, |v| v.people.clone());
            match to_value(&people) {
                Ok(p) => Outcome::ok(json!({
                    "root": chain.root.to_string(),
                    "trusted": trusted,
                    "versions": versions,
                    "people": p,
                })),
                Err(o) => *o,
            }
        }
        Err(found) => {
            let first = found
                .first()
                .cloned()
                .unwrap_or_else(|| Diagnostic::error(sherpa_sign::CHAIN));
            match to_value(&found) {
                Ok(v) => Outcome::diagnostic(1, &first).producing(json!({"problems": v})),
                Err(o) => *o,
            }
        }
    }
}

/// The settings `target.link` sets, from `[{field, env?, value}]`.
fn sets(params: &Params) -> Result<Vec<release::settings::Set>, Box<Outcome>> {
    let bad = || Box::new(Outcome::rule(&catalogue::PARAMS).with("param", "set"));
    let list = match params.json("set") {
        Some(Value::Array(a)) => a.clone(),
        Some(one @ Value::Object(_)) => vec![one.clone()],
        _ => return Err(bad()),
    };
    list.into_iter()
        .map(|item| {
            let field = item["field"].as_str().ok_or_else(bad)?.to_owned();
            let env = match item.get("env").and_then(Value::as_str) {
                None => None,
                Some("debug") => Some(Environment::Debug),
                Some("release") => Some(Environment::Release),
                Some(_) => return Err(bad()),
            };
            let value = item.get("value").cloned().ok_or_else(bad)?;
            Ok(release::settings::Set { field, env, value })
        })
        .collect()
}

fn linked(l: &release::settings::Linked) -> Outcome {
    let written: Vec<Value> = l
        .written
        .iter()
        .map(|(field, place)| json!({"field": field, "place": place}))
        .collect();
    Outcome::ok(json!({"written": written}))
}

/// `target.link {target, set, app?, machine?}` (FS-REL-08).
pub fn target_link(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(target) = params.text("target") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let sets = match sets(params) {
        Ok(s) => s,
        Err(o) => return *o,
    };
    let app = params.text("app");
    let machine = params.flag("machine");
    write(host, params, cancel, "target.link", &mut |ctx, _| {
        release::settings::link(ctx, target, &sets, app, machine).map(|l| linked(&l))
    })
}

/// `target.unlink {target, fields, app?}` (FS-REL-08).
pub fn target_unlink(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(target) = params.text("target") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let fields = params.list("fields");
    let app = params.text("app");
    write(host, params, cancel, "target.unlink", &mut |ctx, _| {
        release::settings::unlink(ctx, target, &fields, app).map(|l| linked(&l))
    })
}

/// Standard input is not a terminal, or the front has none, for `--prompt` (FS-REL-12, exit 2).
pub const NO_TERMINAL: &str = "secret/no-terminal";

/// The credential store's item a prompted secret of `target`'s `field` goes to, in the project at
/// `root`: service `sherpa.<project key>`, account `<target>.<field>` (13 FS-REL-12, reading of
/// 2026-12-18).
#[must_use]
pub fn prompted_item(root: &std::path::Path, target: &str, field: &str) -> (String, String) {
    (
        format!("sherpa.{}", sherpa_engine::release::home::project_key(root)),
        format!("{target}.{field}"),
    )
}

/// `target.secret {target, field, ref | prompt}` (FS-REL-12): a reference only; with `prompt`,
/// on a front with a terminal, the value read without echo goes to the credential store and its
/// `keychain:` reference is recorded. The value is never written, returned or sent.
pub fn target_secret(
    host: &dyn Host,
    params: &Params,
    cancel: &Cancel,
    prompt: Option<super::Prompt<'_>>,
) -> Outcome {
    let (Some(target), Some(field)) = (params.text("target"), params.text("field")) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let asked = params.flag("prompt");
    match (params.text("ref"), asked) {
        (Some(_), true) | (None, false) => {
            return Outcome::rule(&catalogue::PARAMS).with("param", "ref");
        }
        _ => {}
    }
    if asked {
        // Refused before anything runs: no terminal, no prompt.
        let Some(prompt) = prompt.filter(|p| p.terminal.is_terminal()) else {
            return Outcome::failed(2, NO_TERMINAL);
        };
        return write(host, params, cancel, "target.secret", &mut |ctx, _| {
            release::settings::secret_field(ctx, target, field)?;
            let (service, account) = prompted_item(ctx.root, target, field);
            let reference = format!("keychain:{service}/{account}");
            let value = prompt
                .terminal
                .read_hidden(&format!("{target} {field}: "))
                .map_err(|e| {
                    ReleaseError::Usage(Box::new(
                        Diagnostic::error(sherpa_base::RuleId::new(NO_TERMINAL))
                            .with("reason", e.to_string()),
                    ))
                })?;
            // Nothing typed, or the store refused (the person declined its prompt): it waits for
            // the person, as a reference that does not resolve (FS-REL-11).
            let unresolved = |why: Option<String>| {
                let mut d = Diagnostic::error(sherpa_pack::settings::SECRET_UNRESOLVED)
                    .with("field", field)
                    .with("reference", reference.clone());
                if let Some(w) = why {
                    d = d.with("reason", w);
                }
                ReleaseError::Waits(vec![d])
            };
            if value.is_empty() {
                return Err(unresolved(None));
            }
            // Known to the process from now on: nothing it keeps or sends holds it.
            sherpa_store::secrets::register(&value);
            prompt
                .store
                .store(&service, &account, &value)
                .map_err(|why| unresolved(Some(why)))?;
            release::settings::secret(ctx, target, field, &reference)
                .map(|()| Outcome::ok(json!({"target": target, "field": field, "ref": reference})))
        });
    }
    let reference = params.text("ref").unwrap_or_default();
    write(host, params, cancel, "target.secret", &mut |ctx, _| {
        release::settings::secret(ctx, target, field, reference)
            .map(|()| Outcome::ok(json!({"target": target, "field": field, "ref": reference})))
    })
}

/// `approvers.simulate` (FS-REL-22).
pub fn approvers_simulate(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    write(host, params, cancel, "approvers.simulate", &mut |ctx, _| {
        release::acts::simulate(ctx).map(|s| {
            Outcome::ok(json!({
                "key": s.key.display().to_string(),
                "root": s.root.to_string(),
                "person": release::acts::SIMULATED,
            }))
        })
    })
}

/// `approvers.trust {root}` (FS-REL-21): writes only the person's settings folder.
pub fn approvers_trust(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(root) = params.text("root").and_then(|r| r.parse::<Hash>().ok()) else {
        return Outcome::rule(&catalogue::PARAMS).with("param", "root");
    };
    write(host, params, cancel, "approvers.trust", &mut |ctx, _| {
        let home = ctx
            .home
            .ok_or_else(|| ReleaseError::refused(Diagnostic::error(release::settings::NO_HOME)))?;
        release::acts::trust(home, &root).map(|()| Outcome::ok(json!({"root": root.to_string()})))
    })
}

/// The people `approvers.sign` adds: each `{id, name, key}`, `key` the path of a public key
/// file, read here so that no key line travels as a parameter (FS-PROTO-04).
fn added(host: &dyn Host, params: &Params) -> Result<Vec<sherpa_sign::Person>, Box<Outcome>> {
    let bad = |why: &str| {
        Box::new(
            Outcome::rule(&catalogue::PARAMS)
                .with("param", "add")
                .with("why", why),
        )
    };
    let list = match params.json("add") {
        None => return Ok(Vec::new()),
        Some(Value::Array(a)) => a.clone(),
        Some(one @ Value::Object(_)) => vec![one.clone()],
        Some(_) => return Err(bad("not a list of people")),
    };
    list.into_iter()
        .map(|p| {
            let (Some(id), Some(name), Some(path)) =
                (p["id"].as_str(), p["name"].as_str(), p["key"].as_str())
            else {
                return Err(bad("a person needs id, name and key"));
            };
            let file = if Path::new(path).is_absolute() {
                std::path::PathBuf::from(path)
            } else {
                host.root().join(path)
            };
            let line = std::fs::read_to_string(&file)
                .map_err(|_| bad("the public key file does not read"))?;
            Ok(sherpa_sign::Person {
                id: id.to_owned(),
                name: name.to_owned(),
                key: line.trim().to_owned(),
            })
        })
        .collect()
}

/// `approvers.sign {add?, remove?, key?}` (FS-REL-20): the chain's next version.
pub fn approvers_sign(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let add = match added(host, params) {
        Ok(a) => a,
        Err(o) => return *o,
    };
    let remove = params.list("remove");
    write(host, params, cancel, "approvers.sign", &mut |ctx, _| {
        release::acts::sign(ctx, add.clone(), &remove)
            .map(|n| Outcome::ok(json!({"version": n, "path": sherpa_sign::approvers::path(n)})))
    })
}

/// `release.cut {app, version?}` (FS-REL-26): exit 3 showing the head when no version is given.
pub fn release_cut(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(app) = params.text("app").map(str::to_owned) else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let brief = brief_of(host, &app);
    let version = params.text("version");
    write(
        host,
        params,
        cancel,
        "release.cut",
        &mut |ctx, _| match release::record::cut(ctx, &app, version, brief.as_ref())? {
            release::record::Cut::Cut(v) => Ok(Outcome::ok(json!({
                "app": app,
                "number": v.number,
                "version": value_of(&v)?,
            }))),
            release::record::Cut::Shown { head, least } => {
                let head =
                    head.map(|(v, b)| json!({"version": v.map(|v| v.to_string()), "build": b}));
                let least =
                    least.map(|l| json!({"version": l.version.to_string(), "reasons": l.reasons}));
                Ok(Outcome::failed(3, "release/version-needed")
                    .producing(json!({"app": app, "head": head, "least": least})))
            }
        },
    )
}

/// `<composition>@<target>[:<env>]`.
fn artifact(subject: &str) -> Option<(&str, &str, Environment)> {
    let (app, rest) = subject.split_once('@')?;
    let (target, env) = match rest.split_once(':') {
        Some((t, "debug")) => (t, Environment::Debug),
        Some((t, "release")) => (t, Environment::Release),
        Some(_) => return None,
        None => (rest, Environment::Release),
    };
    (!app.is_empty() && !target.is_empty()).then_some((app, target, env))
}

fn gate_outcome(result: &sherpa_engine::gate::result::GateResult, extra: Value) -> Outcome {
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

/// `gate.run {gate: G5, subject}` (FS-REL-34): `subject` is the artifact,
/// `<composition>@<target>[:<env>]`. G1 to G4 outside a flow are a check of committed state
/// ([`super::gates`]).
pub fn gate_run(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    if params.text("gate") != Some("G5") {
        return super::gates::run(host, params, cancel);
    }
    let Some((app, target, env)) = params.text("subject").and_then(artifact) else {
        return Outcome::rule(&catalogue::PARAMS).with("param", "subject");
    };
    let brief = brief_of(host, app);
    let online = params.flag("online");
    write(host, params, cancel, "gate.run", &mut |ctx, _| {
        let args = release::g5::Args {
            app,
            target,
            env,
            online,
            brief: brief.as_ref(),
        };
        let out = release::g5::run(ctx, args)?;
        let packet = out.packet.as_ref().map(|(h, _)| h.to_string());
        Ok(gate_outcome(
            &out.result,
            json!({"packet": packet, "warnings": value_of(&out.warnings)?, "recipesRun": out.recipes_run}),
        ))
    })
}

/// `gate.approve {gate, subject, packet, key?}` (FS-REL-42): G5 only (`gate/flow-only`, exit 5,
/// for any other gate, before anything is read).
pub fn gate_approve(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let gate = match params.text("gate") {
        Some("G1") => sherpa_engine::gate::Gate::G1,
        Some("G2") => sherpa_engine::gate::Gate::G2,
        Some("G3") => sherpa_engine::gate::Gate::G3,
        Some("G4") => sherpa_engine::gate::Gate::G4,
        Some("G5") => sherpa_engine::gate::Gate::G5,
        _ => return Outcome::rule(&catalogue::PARAMS).with("param", "gate"),
    };
    let Some(packet) = params.text("packet").and_then(|p| p.parse::<Hash>().ok()) else {
        return Outcome::rule(&catalogue::PARAMS).with("param", "packet");
    };
    let subject = params.text("subject").unwrap_or_default();
    let parsed = artifact(subject);
    if gate == sherpa_engine::gate::Gate::G5 && parsed.is_none() {
        return Outcome::rule(&catalogue::PARAMS).with("param", "subject");
    }
    let (app, target, env) = parsed.unwrap_or((subject, "", Environment::Release));
    let brief = brief_of(host, app);
    write(host, params, cancel, "gate.approve", &mut |ctx, _| {
        let args = release::g5::Args {
            app,
            target,
            env,
            online: false,
            brief: brief.as_ref(),
        };
        release::g5::gate_approve(ctx, gate, args, &packet).map(|id| {
            Outcome::ok(json!({"approval": id.to_string(), "packet": packet.to_string()}))
        })
    })
}

/// `target.check {target?, app?, env?, online?}` (FS-REL-43): per target, the `record`, `floors`
/// and `local` layers; the worst exit of the targets.
pub fn target_check(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let app = match app_of(host.root(), params) {
        Ok(a) => a,
        Err(o) => return *o,
    };
    let brief = brief_of(host, &app);
    let env = environment(params);
    let online = params.flag("online");
    write(host, params, cancel, "target.check", &mut |ctx, _| {
        let targets: Vec<String> = match params.text("target") {
            Some(t) => vec![t.to_owned()],
            None => ctx.config().targets,
        };
        let mut exit = 0;
        let mut out = serde_json::Map::new();
        for t in &targets {
            let args = release::g5::Args {
                app: &app,
                target: t,
                env,
                online,
                brief: brief.as_ref(),
            };
            let (e, findings) = release::g5::check_target(ctx, args)?;
            exit = worse(exit, e);
            let warnings = release::target::warnings(ctx, &app, t, None);
            out.insert(
                t.clone(),
                json!({"exit": e, "findings": value_of(&findings)?, "warnings": value_of(&warnings)?}),
            );
        }
        let result = json!({"app": app, "targets": out});
        Ok(match exit {
            0 => Outcome::ok(result),
            1 => Outcome::failed(1, "target/check-failed").producing(result),
            e => Outcome::failed(e, "target/waits").producing(result),
        })
    })
}

/// The worse of two exits of `target.check`: failed (1) over waits (3) over passed (0).
const fn worse(a: u8, b: u8) -> u8 {
    match (a, b) {
        (1, _) | (_, 1) => 1,
        (3, _) | (_, 3) => 3,
        _ => {
            if a > b {
                a
            } else {
                b
            }
        }
    }
}

/// `run {target, app?}` (FS-REL-45): the pack's launch recipe; never a gate.
pub fn run(host: &dyn Host, params: &Params, cancel: &Cancel) -> Outcome {
    let Some(target) = params.text("target") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let app = match app_of(host.root(), params) {
        Ok(a) => a,
        Err(o) => return *o,
    };
    let brief = brief_of(host, &app);
    write(host, params, cancel, "run", &mut |ctx, _| {
        let ran = release::target::run(ctx, target, &app, brief.as_ref())?;
        Ok(Outcome::ok(
            json!({"app": app, "target": target, "ran": value_of(&ran)?}),
        ))
    })
}
