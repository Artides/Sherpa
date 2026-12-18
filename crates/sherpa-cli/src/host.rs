//! The host the binary runs the engine on: built from the project's configuration, the settings
//! folder and the process's environment (FS-PROTO-23, FS-PROTO-31).
//!
//! Models answer from `SHERPA_RECORDING` when it is set, otherwise from the configured providers.
//! The code side of a flow (packs, tools, implementers) is not composed here yet, so a flow run
//! by the binary stops before its green-light packet (08 FS-FLOW-28, `code: None`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sherpa_base::{
    Cancel, Clock, FixedClock, IdSource, SeededIds, SystemClock, SystemIds, Timestamp,
};
use sherpa_brief::check::Context as BriefContext;
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::question::PlatformWords;
use sherpa_engine::interview::{Env, NoFailpoints, Settings};
use sherpa_engine::release::home::Home;
use sherpa_model::{CallCache, ModelConfig, Providers, Recording, RunLog, Runner};
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;

/// The process's host.
pub struct ProcessHost {
    root: PathBuf,
    home: Option<PathBuf>,
    settings: Settings,
    now: Option<Timestamp>,
    /// The model runner; a read needs none, so a configuration that does not load fails only
    /// the writes.
    runner: Result<Runner, String>,
    ids: Box<dyn IdSource + Send + Sync>,
    context: BriefContext,
    platform: PlatformWords,
    vocabulary: Vocabulary,
    author: String,
    secrets: Vec<String>,
}

impl std::fmt::Debug for ProcessHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessHost")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn clock_of(now: Option<Timestamp>) -> Box<dyn Clock + Send + Sync> {
    match now {
        Some(t) => Box::new(FixedClock::new(t)),
        None => Box::new(SystemClock),
    }
}

/// The person running the process, as git names them (`git var GIT_AUTHOR_IDENT`).
fn author(root: &Path) -> String {
    std::process::Command::new("git")
        .args(["var", "GIT_AUTHOR_IDENT"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map_or_default(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

/// The model runner of the project: answers from `SHERPA_RECORDING` when set, otherwise the
/// configured providers.
fn runner(
    root: &Path,
    config_value: &serde_json::Value,
    env: &BTreeMap<String, String>,
    now: Option<Timestamp>,
    cancel: &Cancel,
) -> Result<Runner, String> {
    let (config, found) = ModelConfig::load(config_value, ".sherpa/config.yaml");
    let config = config.ok_or_else(|| {
        let rules: Vec<String> = found.iter().map(|d| d.rule.to_string()).collect();
        format!(".sherpa/config.yaml does not load: {}", rules.join(", "))
    })?;
    let (providers, secrets) = match env.get("SHERPA_RECORDING").filter(|r| !r.is_empty()) {
        Some(path) => {
            let recording = Recording::load(Path::new(path)).map_err(|e| e.to_string())?;
            (Providers::Every(Arc::new(recording)), Vec::new())
        }
        None => Providers::from_config(&config, &BTreeMap::new())?,
    };
    let run = format!("R-{}", std::process::id());
    let runner = Runner::new(
        config,
        providers,
        CallCache::new(root.join(".sherpa/cache/calls")),
        RunLog::open(
            root.join(format!(".sherpa/runs/{run}.jsonl")),
            run,
            clock_of(now),
        ),
    )
    .with_cancel(cancel.clone());
    for s in &secrets {
        runner.register_secret(s);
    }
    Ok(runner)
}

impl ProcessHost {
    /// The host for `root` with the global options given and the process's environment.
    ///
    /// # Errors
    ///
    /// A message when the clock, the configuration or a provider does not resolve.
    pub fn new(root: &Path, globals: &Globals, cancel: &Cancel) -> Result<Self, String> {
        let env: BTreeMap<String, String> = std::env::vars().collect();
        let now = globals
            .now
            .clone()
            .or_else(|| env.get("SHERPA_NOW").cloned())
            .map(|t| t.parse::<Timestamp>().map_err(|e| format!("--now: {e}")))
            .transpose()?;
        let config_text =
            std::fs::read_to_string(root.join(".sherpa/config.yaml")).unwrap_or_default();
        let config_value = sherpa_text::read(&config_text, ".sherpa/config.yaml")
            .root
            .map_or(serde_json::Value::Null, |n| n.to_json());
        let home = Home::from_env(&env).map(|h| h.dir);
        let runner = runner(root, &config_value, &env, now, cancel);
        let ids: Box<dyn IdSource + Send + Sync> = match env.get("SHERPA_SEED") {
            Some(seed) => {
                let seed = seed
                    .parse::<u64>()
                    .map_err(|_| "SHERPA_SEED is not a number".to_owned())?;
                match now {
                    Some(t) => Box::new(SeededIds::new(FixedClock::new(t), seed)),
                    None => Box::new(SeededIds::new(SystemClock, seed)),
                }
            }
            None => Box::new(SystemIds),
        };
        let targets = config_value["targets"]
            .as_object()
            .map(|t| t.keys().cloned().collect());
        Ok(Self {
            root: root.to_path_buf(),
            home,
            settings: Settings::default(),
            now,
            runner,
            ids,
            context: BriefContext { targets },
            platform: PlatformWords::default(),
            vocabulary: Vocabulary::all(),
            author: author(root),
            secrets: Vec::new(),
        })
    }
}

impl Host for ProcessHost {
    fn root(&self) -> &Path {
        &self.root
    }

    fn settings(&self) -> &Settings {
        &self.settings
    }

    fn now(&self) -> Timestamp {
        self.now.unwrap_or_else(|| SystemClock.now())
    }

    fn author(&self) -> String {
        self.author.clone()
    }

    fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    fn secrets(&self) -> Vec<String> {
        let mut all = self.secrets.clone();
        if let Ok(r) = &self.runner {
            all.extend(r.secrets());
        }
        all
    }

    fn with_env(&self, _cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        let runner = match &self.runner {
            Ok(r) => r,
            Err(why) => return Outcome::failed(2, "settings/invalid").with("why", why.as_str()),
        };
        let clock = clock_of(self.now);
        let env = Env {
            root: &self.root,
            runner,
            ids: self.ids.as_ref(),
            clock: clock.as_ref(),
            settings: &self.settings,
            context: &self.context,
            platform: &self.platform,
            vocabulary: &self.vocabulary,
            failpoints: &NoFailpoints,
            code: None,
        };
        f(&env)
    }
}
