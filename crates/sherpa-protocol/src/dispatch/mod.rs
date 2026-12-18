//! Calls onto the engine: one function per method, shared by the CLI and the server, so both fronts
//! run the same code and answer the same bytes (FS-PROTO-11, FS-PROTO-42).
//!
//! The engine's environment (model providers, tools, clock, IDs, packs) is the [`Host`]'s: the
//! binary builds it from the process's settings, tests from their stand-ins.

mod files;
mod flows;
mod gates;
mod gc;
mod generation;
mod more;
mod oracles;
mod reads;
mod release;
pub mod scope;
mod uml;

use std::path::Path;

use serde_json::Value;
use sherpa_base::{Cancel, Diagnostic, Timestamp};
use sherpa_engine::interview::{Env, InterviewError, Settings};

use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::Params;
use crate::table::{Kind, Method};

pub use gc::Limits as GcLimits;
pub use release::{NO_TERMINAL, prompted_item};

/// What the engine needs from the process that runs a call.
pub trait Host: Send + Sync {
    /// The project's root.
    fn root(&self) -> &Path;
    /// The interview's settings, which statuses read.
    fn settings(&self) -> &Settings;
    /// The time reads and acts read (a standing clock in tests, FS-PROTO-23).
    fn now(&self) -> Timestamp;
    /// The person who owns the process: every act names them (FS-PROTO-15).
    fn author(&self) -> String;
    /// The settings folder (`$SHERPA_HOME` or `~/.config/sherpa`), when there is one.
    fn home(&self) -> Option<&Path>;
    /// Runs `f` with the engine's environment for one call, cancelled by `cancel`.
    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome;
    /// The process's environment, read once (13-targets-release.md FS-REL-05).
    fn env_vars(&self) -> std::collections::BTreeMap<String, String> {
        std::collections::BTreeMap::new()
    }
    /// `--allow-env` (FS-REL-05).
    fn allow_env(&self) -> bool {
        false
    }
    /// The installed packs, by target (10-packs.md FS-PACK-02), when the host composes them.
    fn packs(&self) -> Option<&std::collections::BTreeMap<String, sherpa_pack::load::Pack>> {
        None
    }
    /// What generation's plan needs (09-generation.md FS-GEN-12), when the host composes it.
    fn plan_settings(&self) -> Option<&sherpa_engine::generate::plan::Settings> {
        None
    }
    /// The engine's own packs, embedded in the binary: `(target, path, bytes)` (10-packs.md
    /// FS-PACK-02, Q-PACK-7).
    fn engine_packs(&self) -> &'static [(&'static str, &'static str, &'static [u8])] {
        &[]
    }
    /// The project's model configuration, when it loads (12-eval.md FS-EVAL-06).
    fn model_config(&self) -> Option<&sherpa_model::ModelConfig> {
        None
    }
    /// The run log the calls' model entries are appended to, when the host keeps one in a known
    /// place: the server tails it while a write runs (FS-PROTO-25 `progress` and `log`).
    fn run_log(&self) -> Option<std::path::PathBuf> {
        None
    }
    /// The secrets known in the process, never to be sent (FS-PROTO-29).
    fn secrets(&self) -> Vec<String> {
        Vec::new()
    }
}

/// The person's terminal, for the one method that reads from it: `target.secret --prompt`
/// (13-targets-release.md FS-REL-12). Only the command line has one; the server never does.
pub trait Terminal: Send + Sync {
    /// Whether standard input is a terminal.
    fn is_terminal(&self) -> bool;
    /// Shows `prompt` and reads one line without echo; the line end is not part of it.
    ///
    /// # Errors
    ///
    /// The terminal's error.
    fn read_hidden(&self, prompt: &str) -> std::io::Result<String>;
}

/// The operating system's credential store (13-targets-release.md FS-REL-11, FS-REL-12).
pub trait SecretStore: Send + Sync {
    /// Stores `value` under `service` and `account`, replacing an item there, with an empty list
    /// of trusted applications, so that every later read asks the person.
    ///
    /// # Errors
    ///
    /// Why the store refused, in words that never hold the value.
    fn store(&self, service: &str, account: &str, value: &str) -> Result<(), String>;
}

/// What the command line lends a call that may prompt the person: its terminal and the store a
/// prompted secret goes to.
#[derive(Clone, Copy)]
pub struct Prompt<'a> {
    /// The terminal.
    pub terminal: &'a dyn Terminal,
    /// The credential store.
    pub store: &'a dyn SecretStore,
}

impl std::fmt::Debug for Prompt<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prompt").finish_non_exhaustive()
    }
}

/// The outcome of an engine error (FS-PROTO-10): its exit and its rule, and the diagnostic's
/// parameters when it has one.
#[must_use]
pub fn from_error(e: &InterviewError) -> Outcome {
    let exit = e.exit();
    let diagnostic: Option<&Diagnostic> = match e {
        InterviewError::Usage(d)
        | InterviewError::Refused(d)
        | InterviewError::Record(d)
        | InterviewError::Locked(d) => Some(d),
        InterviewError::Stopped(s) => Some(&s.diagnostic),
        _ => None,
    };
    if let Some(d) = diagnostic {
        return Outcome::diagnostic(exit, d);
    }
    let rule = e.rule().unwrap_or_else(|| match e {
        InterviewError::Cancelled => catalogue::CANCELLED.as_str().to_owned(),
        InterviewError::Killed(_) => "write/killed".to_owned(),
        InterviewError::Io(_) => "io/failed".to_owned(),
        _ => "write/failed".to_owned(),
    });
    let mut out = Outcome::failed(exit, &rule);
    if matches!(e, InterviewError::Io(_) | InterviewError::Killed(_)) {
        out = out.with("why", e.to_string());
    }
    if matches!(e, InterviewError::Cancelled) {
        out = out.with("started", true);
    }
    out
}

/// The JSON of a serializable value, or a failed outcome.
pub(crate) fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, Box<Outcome>> {
    serde_json::to_value(value)
        .map_err(|e| Box::new(Outcome::failed(1, "write/failed").with("why", e.to_string())))
}

/// Runs `method` with checked `params` (FS-PROTO-03 ran already). `cancel` stops a long call.
#[must_use]
pub fn call(host: &dyn Host, method: &Method, params: &Params, cancel: &Cancel) -> Outcome {
    call_prompted(host, method, params, cancel, None)
}

/// [`call`] from a front that can prompt the person (the command line, FS-REL-12).
#[must_use]
pub fn call_prompted(
    host: &dyn Host,
    method: &Method,
    params: &Params,
    cancel: &Cancel,
    prompt: Option<Prompt<'_>>,
) -> Outcome {
    if cancel.is_cancelled() {
        return Outcome::rule(&catalogue::CANCELLED).with("started", false);
    }
    // 08 FS-FLOW-62: a call on a flow that lives in a worktree runs on that worktree.
    match scope::worktree(host, method, params) {
        Err(refused) => return *refused,
        Ok(Some(root)) => {
            let scoped = scope::Scoped { inner: host, root };
            return run(&scoped, method, params, cancel, prompt);
        }
        Ok(None) => {}
    }
    run(host, method, params, cancel, prompt)
}

/// Runs `method` on `host`'s tree.
fn run(
    host: &dyn Host,
    method: &Method,
    params: &Params,
    cancel: &Cancel,
    prompt: Option<Prompt<'_>>,
) -> Outcome {
    let out = match method.name {
        "workspace.state" => reads::workspace_state(host),
        "check" => reads::check(host),
        "ir.check" => reads::ir_check(host, params),
        "ir.replay" => reads::ir_replay(host),
        "ir.refs" => reads::ir_refs(host, params),
        "ir.read" => reads::ir_read(host, params),
        "ir.vectors" => reads::ir_vectors(host, params),
        "brief.read" => reads::brief_read(host, params),
        "verdict.read" => reads::verdict_read(host, params),
        "gate.results" => reads::gate_results(host, params),
        "inbox.list" => flows::inbox_list(host),
        "flow.status" => flows::status(host, params),
        "flow.show" => flows::show(host, params),
        "flow.cost" => flows::cost(host, params),
        "flow.packetText" => flows::packet_text(host, params),
        "flow.preview" => flows::preview(host, params),
        "file.read" => files::read(host, params),
        "file.provenance" => files::provenance(host, params),
        "gc.plan" => gc::plan(host),
        "gc" => gc::run(host),
        "trace.matrix" => more::trace_matrix(host, params),
        "drift" => more::drift(host, params),
        "pack.list" => more::pack_list(host),
        "pack.install" => more::pack_install(host, params, cancel),
        "init" => more::init(host, cancel),
        "brief.answer" => more::brief_answer(host, params, cancel),
        "records.normalize" => more::records_normalize(host, params, cancel),
        "hook.install" => more::hook_install(host, cancel),
        "target.show" => release::target_show(host, params),
        "release.show" => release::release_show(host, params),
        "release.packetText" => release::release_packet_text(host, params),
        "delivery.show" => release::delivery_show(host, params),
        "library.surface" => release::library_surface(host, params),
        "approvers.list" => release::approvers_list(host),
        "target.link" => release::target_link(host, params, cancel),
        "target.unlink" => release::target_unlink(host, params, cancel),
        "target.secret" => release::target_secret(host, params, cancel, prompt),
        "approvers.simulate" => release::approvers_simulate(host, params, cancel),
        "approvers.trust" => release::approvers_trust(host, params, cancel),
        "approvers.sign" => release::approvers_sign(host, params, cancel),
        "release.cut" => release::release_cut(host, params, cancel),
        "gate.run" => release::gate_run(host, params, cancel),
        "gate.approve" => release::gate_approve(host, params, cancel),
        "target.check" => release::target_check(host, params, cancel),
        "run" => release::run(host, params, cancel),
        "generate" => generation::generate(host, params, cancel),
        "generate.cold" => generation::cold(host, params, cancel),
        "generate.coldProof" => generation::cold_proof(host, params, cancel),
        "generate.reuse" => generation::reuse(host, params, cancel),
        "drift.restore" => generation::restore(host, params, cancel),
        "generate.plan" => generation::plan_read(host, params),
        "replay" => generation::replay_read(host, params),
        "file.engine" => generation::file_engine(host, params),
        "hand.list" => generation::hand_list(host, params),
        "ir.views" => oracles::ir_views(host, params),
        "vectors.write" => {
            oracles::oracle_write(host, params, cancel, sherpa_sem::oracle::Oracle::Vectors)
        }
        "walks.write" => {
            oracles::oracle_write(host, params, cancel, sherpa_sem::oracle::Oracle::Walks)
        }
        "pack.check" => oracles::pack_check(host, params),
        "eval.check" => oracles::eval_check(host),
        "eval.calibration" => Outcome::ok(serde_json::json!({
            "rows": serde_json::to_value(sherpa_engine::gate::calibration::report(host.root()))
                .unwrap_or(Value::Null),
        })),
        "flow.briefDiff" => oracles::brief_diff(host, params),
        "ir.outline" | "ir.diagrams" | "ir.diagram" | "ir.diagramText" | "ir.storyboard"
        | "diagram.positions" | "diagram.layout" => uml::call(host, method.name, params),
        name if method.kind == Kind::Write
            && (name.starts_with("flow.")
                || name == "finding.decide"
                || name == "inbox.notify")
            && bound(name) =>
        {
            flows::write(host, method, params, cancel)
        }
        _ => Outcome::rule(&catalogue::UNBOUND).with("method", method.name),
    };
    if method.kind == Kind::Write && out.exit != 2 {
        refresh_check_cache(host, method);
    }
    out
}

/// Every write that checks the project refreshes the check cache (FS-PROTO-05, Q-PROTO-1).
fn refresh_check_cache(host: &dyn Host, method: &Method) {
    if !matches!(method.name, "flow.next" | "generate" | "gate.run") {
        return;
    }
    let root = host.root();
    if let Ok(snapshot) = sherpa_ir::project::Snapshot::read(root) {
        let context = reads::ir_context(root);
        let _ = sherpa_ir::check::check_cached(
            &snapshot,
            &context,
            &root.join(sherpa_ir::check::CACHE_DIR),
        );
    }
}

/// The `{exit, rule}` of the methods the engine does not bind yet, for the reference and tests.
#[must_use]
pub fn bound(name: &str) -> bool {
    !matches!(
        name,
        "eval.run" | "eval.canary" | "eval.stability" | "eval.accept"
    )
}
