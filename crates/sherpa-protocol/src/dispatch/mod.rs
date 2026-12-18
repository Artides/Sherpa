//! Calls onto the engine: one function per method, shared by the CLI and the server, so both fronts
//! run the same code and answer the same bytes (FS-PROTO-11, FS-PROTO-42).
//!
//! The engine's environment (model providers, tools, clock, IDs, packs) is the [`Host`]'s: the
//! binary builds it from the process's settings, tests from their stand-ins.

mod files;
mod flows;
mod gc;
mod more;
mod reads;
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
    /// The secrets known in the process, never to be sent (FS-PROTO-29).
    fn secrets(&self) -> Vec<String> {
        Vec::new()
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
    if cancel.is_cancelled() {
        return Outcome::rule(&catalogue::CANCELLED).with("started", false);
    }
    if let Some(scope) = params.flow_id("flow")
        && !method.is_flow()
        && method.name != "finding.decide"
        && sherpa_engine::flow::read(host.root(), &scope).is_err()
    {
        // 08 FS-FLOW-62: a scoped call names a flow; worktrees are not built, so the flow
        // must live in this tree.
        return Outcome::failed(2, sherpa_engine::flow::UNKNOWN.as_str())
            .with("flow", scope.to_string());
    }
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
        "init" => more::init(host, cancel),
        "brief.answer" => more::brief_answer(host, params, cancel),
        "records.normalize" => more::records_normalize(host, params, cancel),
        "hook.install" => more::hook_install(host, cancel),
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
        "flow.briefDiff"
            | "gate.run"
            | "gate.approve"
            | "ir.views"
            | "vectors.write"
            | "walks.write"
            | "generate"
            | "generate.cold"
            | "generate.coldProof"
            | "generate.reuse"
            | "drift.restore"
            | "generate.plan"
            | "hand.list"
            | "file.engine"
            | "replay"
            | "pack.check"
            | "library.surface"
            | "pack.install"
            | "target.show"
            | "release.show"
            | "release.packetText"
            | "delivery.show"
            | "approvers.list"
            | "target.link"
            | "target.unlink"
            | "target.secret"
            | "approvers.simulate"
            | "approvers.trust"
            | "target.check"
            | "run"
            | "release.cut"
            | "approvers.sign"
            | "eval.check"
            | "eval.calibration"
            | "eval.run"
            | "eval.canary"
            | "eval.stability"
            | "eval.accept"
    )
}
