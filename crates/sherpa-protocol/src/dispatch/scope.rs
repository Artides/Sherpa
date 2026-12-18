//! The tree a call runs on (08-flows.md FS-FLOW-61, FS-FLOW-62; 14-protocol.md FS-PROTO-19): a
//! `flow.*` call on a flow, or a call scoped by `flow`, whose record in this tree is a stub
//! (`elsewhere`) runs on the worktree the stub names, with that tree's own writer lock. A stub
//! that names a folder which is not a worktree of this repository is refused (`flow/not-mine`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sherpa_base::{Cancel, RecordId, Timestamp};
use sherpa_engine::flow::State;
use sherpa_engine::interview::{Env, Settings};

use super::Host;
use crate::outcome::Outcome;
use crate::params::Params;
use crate::table::Method;

/// A stub naming a folder that is not a worktree of this project's repository (exit 5).
pub const NOT_MINE: &str = "flow/not-mine";

/// The flow a call is about: a `flow.*` method's `id`, otherwise its `flow` scope.
fn named(method: &Method, params: &Params) -> Option<RecordId> {
    if method.is_flow() {
        params.flow_id("id")
    } else {
        params.flow_id("flow")
    }
}

/// The worktree a call runs on, when the flow it names lives in one; `None` for this tree.
///
/// # Errors
///
/// The refusal to answer instead: `flow/unknown` (exit 2) for a scope naming no flow of this
/// tree, `flow/not-mine` (exit 5) for a stub naming a foreign folder.
pub fn worktree(
    host: &dyn Host,
    method: &Method,
    params: &Params,
) -> Result<Option<PathBuf>, Box<Outcome>> {
    let Some(id) = named(method, params) else {
        return Ok(None);
    };
    let root = host.root();
    let record = match sherpa_engine::flow::read(root, &id) {
        Ok(r) => r,
        // A flow method reports its own unknown flow; finding.decide names its flow, not a scope.
        Err(_) if method.is_flow() || method.name == "finding.decide" => return Ok(None),
        Err(_) => {
            return Err(Box::new(
                Outcome::failed(2, sherpa_engine::flow::UNKNOWN.as_str())
                    .with("flow", id.to_string()),
            ));
        }
    };
    let (State::Elsewhere, Some(folder)) = (record.state, record.worktree.as_deref()) else {
        return Ok(None);
    };
    let not_mine = || {
        Box::new(
            Outcome::failed(5, NOT_MINE)
                .with("flow", id.to_string())
                .with("worktree", folder),
        )
    };
    let path = if Path::new(folder).is_absolute() {
        PathBuf::from(folder)
    } else {
        root.join(folder)
    };
    let path = path.canonicalize().map_err(|_| not_mine())?;
    let here = root.canonicalize().map_err(|_| not_mine())?;
    let main = sherpa_engine::release::home::main_tree(&here);
    let is_worktree = path != here
        && path.join(".git").is_file()
        && path.join(".sherpa").is_dir()
        && sherpa_engine::release::home::main_tree(&path) == main;
    if is_worktree {
        Ok(Some(path))
    } else {
        Err(not_mine())
    }
}

/// A host whose project is a worktree of another host's project: everything but the root, and
/// the root of the environment it hands the engine, is the other host's.
pub struct Scoped<'a> {
    /// The host of the project.
    pub inner: &'a dyn Host,
    /// The worktree's root.
    pub root: PathBuf,
}

impl Host for Scoped<'_> {
    fn root(&self) -> &Path {
        &self.root
    }
    fn settings(&self) -> &Settings {
        self.inner.settings()
    }
    fn now(&self) -> Timestamp {
        self.inner.now()
    }
    fn author(&self) -> String {
        self.inner.author()
    }
    fn home(&self) -> Option<&Path> {
        self.inner.home()
    }
    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        let root = self.root.as_path();
        self.inner.with_env(cancel, &mut |env| {
            let scoped = Env { root, ..*env };
            f(&scoped)
        })
    }
    fn env_vars(&self) -> BTreeMap<String, String> {
        self.inner.env_vars()
    }
    fn allow_env(&self) -> bool {
        self.inner.allow_env()
    }
    fn packs(&self) -> Option<&BTreeMap<String, sherpa_pack::load::Pack>> {
        self.inner.packs()
    }
    fn plan_settings(&self) -> Option<&sherpa_engine::generate::plan::Settings> {
        self.inner.plan_settings()
    }
    fn engine_packs(&self) -> &'static [(&'static str, &'static str, &'static [u8])] {
        self.inner.engine_packs()
    }
    fn model_config(&self) -> Option<&sherpa_model::ModelConfig> {
        self.inner.model_config()
    }
    fn run_log(&self) -> Option<PathBuf> {
        self.inner.run_log()
    }
    fn secrets(&self) -> Vec<String> {
        self.inner.secrets()
    }
}
