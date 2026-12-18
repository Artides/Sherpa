//! The host the binary runs the engine on: built from the project's configuration, the settings
//! folder and the process's environment (FS-PROTO-23, FS-PROTO-31).
//!
//! Models answer from `SHERPA_RECORDING` when it is set, otherwise from the configured providers,
//! bound by G0's accepted baseline (12-eval.md FS-EVAL-01). Tools answer from `SHERPA_TOOLS` when
//! it is set (a tool recording, 00-principles.md FS-PRIN-19), otherwise by running the pack's
//! programs, each call recorded when `SHERPA_TOOLS_RECORD` names a file (a shadow run). The code side of a flow is composed from the installed packs (10-packs.md
//! FS-PACK-02), the configuration's repair bounds and the implementer on the model layer
//! (09-generation.md FS-GEN-27, FS-GEN-31). Each call gets its own runner, bound to the call's own
//! cancel signal, so `rpc.cancel` and an interrupt stop the call's model calls (FS-PROTO-09).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sherpa_base::{
    Cancel, Clock, FixedClock, IdSource, SeededIds, SystemClock, SystemIds, Timestamp,
};
use sherpa_brief::check::Context as BriefContext;
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::question::PlatformWords;
use sherpa_engine::flow::Code;
use sherpa_engine::generate::{installed, model::ModelImplementer, plan, run::Limits};
use sherpa_engine::interview::{Env, NoFailpoints, Settings};
use sherpa_engine::release::home::Home;
use sherpa_model::{
    CallCache, G0Bind, ModelConfig, Providers, Recording, Role, RunLog, Runner, Unbound,
};
use sherpa_pack::load::Pack;
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_tools::ToolRunner;

/// The model side: the configuration and the providers, or why they do not resolve.
struct Models {
    config: ModelConfig,
    providers: Providers,
    /// Whether every call is answered by a recording (G0 then does not bind).
    recorded: bool,
    secrets: Vec<String>,
}

/// The process's host.
pub struct ProcessHost {
    root: PathBuf,
    home: Option<PathBuf>,
    env: BTreeMap<String, String>,
    allow_env: bool,
    settings: Settings,
    now: Option<Timestamp>,
    /// The models; a read needs none, so a configuration that does not load fails only the
    /// writes.
    models: Result<Models, String>,
    ids: Box<dyn IdSource + Send + Sync>,
    context: BriefContext,
    platform: PlatformWords,
    vocabulary: Vocabulary,
    author: String,
    packs: BTreeMap<String, Pack>,
    plan: plan::Settings,
    limits: Limits,
    person_units: u32,
    tools: Box<dyn ToolRunner>,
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

/// The person running the process, as git names them: `Name <email>` of
/// `git var GIT_AUTHOR_IDENT`, without the time git appends (13-targets-release.md FS-REL-16).
fn author(root: &Path) -> String {
    let ident = std::process::Command::new("git")
        .args(["var", "GIT_AUTHOR_IDENT"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map_or_default(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
    ident
        .find('>')
        .map_or(ident.clone(), |end| ident[..=end].to_owned())
}

/// The models of the project: answers from `SHERPA_RECORDING` when set, otherwise the
/// configured providers.
fn models(
    config_value: &serde_json::Value,
    env: &BTreeMap<String, String>,
) -> Result<Models, String> {
    let (config, found) = ModelConfig::load(config_value, ".sherpa/config.yaml");
    let config = config.ok_or_else(|| {
        let rules: Vec<String> = found.iter().map(|d| d.rule.to_string()).collect();
        format!(".sherpa/config.yaml does not load: {}", rules.join(", "))
    })?;
    if let Some(path) = env.get("SHERPA_RECORDING").filter(|r| !r.is_empty()) {
        let recording = Recording::load(Path::new(path)).map_err(|e| e.to_string())?;
        return Ok(Models {
            config,
            providers: Providers::Every(Arc::new(recording)),
            recorded: true,
            secrets: Vec::new(),
        });
    }
    let (providers, secrets) = Providers::from_config(&config, &BTreeMap::new())?;
    Ok(Models {
        config,
        providers,
        recorded: false,
        secrets,
    })
}

fn same_providers(p: &Providers) -> Providers {
    match p {
        Providers::Named(m) => Providers::Named(m.clone()),
        Providers::Every(one) => Providers::Every(Arc::clone(one)),
    }
}

/// G0's bind on this project: its accepted baseline against the fingerprint of the configuration
/// (12-eval.md FS-EVAL-01); a project whose suite or baseline does not read binds every role.
fn g0_bind(root: &Path, config: &ModelConfig) -> Box<dyn G0Bind> {
    use sherpa_engine::eval::{group, suite};
    let measured = || -> Option<group::Measured> {
        let suite = suite::with_project(root).ok()?;
        let fingerprint =
            group::fingerprint(config, &sherpa_model::prompts::ENGINE, &suite).ok()?;
        let baseline = group::read_baseline(root).ok()?;
        Some(group::Measured::new(&group::check(
            &fingerprint,
            baseline.as_ref(),
        )))
    };
    match measured() {
        Some(m) => Box::new(m),
        None => Box::new(sherpa_model::Unmeasured),
    }
}

/// The environment variables whose values are SDK and tool paths of this machine, written as
/// `{env:<NAME>}` in a tool recording.
const TOOL_PATHS: [&str; 5] = [
    "DEVELOPER_DIR",
    "ANDROID_HOME",
    "ANDROID_SDK_ROOT",
    "JAVA_HOME",
    "GRADLE_USER_HOME",
];

/// The shortest machine setting written as a placeholder: shorter values are too likely to stand
/// for something else in a program's output.
const SHORTEST_VALUE: usize = 3;

/// This machine's values, each with its placeholder, for a tool recording (10-packs.md FS-PACK-37's
/// reading of 2026-12-18): the project's root `{root}`, the home folder `{home}`, the settings
/// folder `{settings}`, every text value of this machine's settings (`machine.yaml`, then the
/// project's machine file) as `{machine:<target>.<field>}`, and the SDK and tool paths of
/// [`TOOL_PATHS`] as `{env:<NAME>}`.
#[must_use]
pub fn machine_places(
    root: &Path,
    home: Option<&Home>,
    env: &BTreeMap<String, String>,
) -> sherpa_tools::Places {
    use sherpa_tools::Places;
    let mut places = Places::default().with(Places::ROOT, root);
    if let Some(h) = env.get("HOME").filter(|h| !h.is_empty()) {
        places = places.with("{home}", Path::new(h));
    }
    if let Some(home) = home {
        places = places.with("{settings}", &home.dir);
        for file in [
            sherpa_engine::release::home::MACHINE.to_owned(),
            Home::project_file(root),
        ] {
            let doc = home.read(&file);
            let Some(targets) = doc.get("targets").and_then(serde_json::Value::as_object) else {
                continue;
            };
            for (target, fields) in targets {
                let Some(fields) = fields.as_object() else {
                    continue;
                };
                for (field, value) in fields {
                    if let Some(v) = value.as_str().filter(|v| v.len() >= SHORTEST_VALUE) {
                        places = places.with_value(format!("{{machine:{target}.{field}}}"), v);
                    }
                }
            }
        }
    }
    for name in TOOL_PATHS {
        if let Some(v) = env.get(name).filter(|v| !v.is_empty()) {
            places = places.with(format!("{{env:{name}}}"), Path::new(v));
        }
    }
    places
}

/// The tools: a recording when `SHERPA_TOOLS` names one; the programs themselves, each call and
/// outcome recorded, when `SHERPA_TOOLS_RECORD` names a file; otherwise the programs themselves.
/// A recording made or replayed here writes this machine's values as placeholders
/// ([`machine_places`]).
fn tools(
    root: &Path,
    home: Option<&Home>,
    env: &BTreeMap<String, String>,
) -> Result<Box<dyn ToolRunner>, String> {
    let given = |name: &str| env.get(name).filter(|t| !t.is_empty());
    match (given("SHERPA_TOOLS"), given("SHERPA_TOOLS_RECORD")) {
        (Some(_), Some(_)) => {
            Err("SHERPA_TOOLS and SHERPA_TOOLS_RECORD: replay or record, not both".to_owned())
        }
        (Some(path), None) if !Path::new(path).is_file() => {
            Err(format!("SHERPA_TOOLS: no tool recording at {path}"))
        }
        (Some(path), None) => sherpa_tools::Replay::from_file(Path::new(path))
            .map(|r| Box::new(r.on_machine(machine_places(root, home, env))) as Box<dyn ToolRunner>)
            .map_err(|e| format!("SHERPA_TOOLS: {e}")),
        (None, Some(path)) => Ok(Box::new(
            sherpa_tools::Recorder::new(sherpa_tools::ProcessRunner::new(root), path)
                .on_machine(machine_places(root, home, env)),
        )),
        (None, None) => Ok(Box::new(sherpa_tools::ProcessRunner::new(root))),
    }
}

impl ProcessHost {
    /// The values the code flow's recipes read, by target: this machine's settings
    /// (`machine.yaml`, then the project's machine file), then each setting's `from` places
    /// (13 FS-REL-04, reading of 2026-12-18 (M10)). Resolving them runs no tool.
    fn recipe_settings(
        &self,
        clock: &dyn Clock,
        cancel: &Cancel,
    ) -> BTreeMap<String, BTreeMap<String, String>> {
        let home = self.home.as_deref().map(Home::at);
        let ctx = sherpa_engine::release::Release {
            root: &self.root,
            home: home.as_ref(),
            env: &self.env,
            packs: &self.packs,
            tools: self.tools.as_ref(),
            local: self.tools.as_ref(),
            clock,
            ids: self.ids.as_ref(),
            cancel,
            allow_env: self.allow_env,
            key: None,
        };
        sherpa_engine::release::settings::code_values(&ctx)
    }

    /// The host for `root` with the global options given and the process's environment.
    ///
    /// # Errors
    ///
    /// A message when the clock, the seed or the tool recording does not resolve.
    pub fn new(root: &Path, globals: &Globals) -> Result<Self, String> {
        let env: BTreeMap<String, String> = std::env::vars().collect();
        Self::with_vars(root, globals, env)
    }

    /// The host for `root` with the global options given and the environment `env`.
    ///
    /// # Errors
    ///
    /// A message when the clock, the seed or the tool recording does not resolve.
    pub fn with_vars(
        root: &Path,
        globals: &Globals,
        env: BTreeMap<String, String>,
    ) -> Result<Self, String> {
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
        let home_folder = Home::from_env(&env);
        let home = home_folder.as_ref().map(|h| h.dir.clone());
        let models = models(&config_value, &env);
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
        let targets: Vec<String> = installed::targets(&config_value);
        let (packs, _) = installed::packs(root, &targets);
        let plan = installed::settings(&config_value, models.as_ref().ok().map(|m| &m.config));
        let platform = sherpa_engine::interview::platform_words(
            &packs
                .values()
                .map(|p| &p.manifest.platform)
                .collect::<Vec<_>>(),
        );
        let tools = tools(root, home_folder.as_ref(), &env)?;
        let person_units = sherpa_engine::release::config::ProjectConfig::read(root).person_units;
        Ok(Self {
            root: root.to_path_buf(),
            home,
            allow_env: globals.allow_env,
            settings: Settings::default(),
            now,
            models,
            ids,
            context: BriefContext {
                targets: Some(targets.iter().cloned().collect()),
            },
            platform,
            vocabulary: Vocabulary::all(),
            author: author(root),
            packs,
            limits: installed::limits(&config_value),
            plan,
            person_units,
            tools,
            env,
        })
    }

    /// The run of this process: `R-<pid>`, its log at `.sherpa/runs/R-<pid>.jsonl`.
    fn run_name() -> String {
        format!("R-{}", std::process::id())
    }

    fn runner(&self, models: &Models, cancel: &Cancel) -> Runner {
        let run = Self::run_name();
        let g0: Box<dyn G0Bind> = if models.recorded {
            Box::new(Unbound)
        } else {
            g0_bind(&self.root, &models.config)
        };
        let runner = Runner::new(
            models.config.clone(),
            same_providers(&models.providers),
            CallCache::new(self.root.join(".sherpa/cache/calls")),
            RunLog::open(
                self.root.join(format!(".sherpa/runs/{run}.jsonl")),
                run,
                clock_of(self.now),
            ),
        )
        .with_g0(g0)
        .with_cancel(cancel.clone());
        for s in &models.secrets {
            runner.register_secret(s);
        }
        runner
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

    fn env_vars(&self) -> BTreeMap<String, String> {
        self.env.clone()
    }

    fn allow_env(&self) -> bool {
        self.allow_env
    }

    fn packs(&self) -> Option<&BTreeMap<String, Pack>> {
        Some(&self.packs)
    }

    fn plan_settings(&self) -> Option<&plan::Settings> {
        Some(&self.plan)
    }

    fn engine_packs(&self) -> &'static [(&'static str, &'static str, &'static [u8])] {
        crate::ENGINE_PACKS
    }

    fn run_log(&self) -> Option<PathBuf> {
        Some(
            self.root
                .join(format!(".sherpa/runs/{}.jsonl", Self::run_name())),
        )
    }

    fn model_config(&self) -> Option<&ModelConfig> {
        self.models.as_ref().ok().map(|m| &m.config)
    }

    fn secrets(&self) -> Vec<String> {
        self.models.as_ref().map_or_default(|m| m.secrets.clone())
    }

    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        let models = match &self.models {
            Ok(m) => m,
            Err(why) => return Outcome::failed(2, "settings/invalid").with("why", why.as_str()),
        };
        let runner = self.runner(models, cancel);
        let implementer = ModelImplementer::new(&runner, &models.config, Role::Implementer);
        let escalation =
            ModelImplementer::new(&runner, &models.config, Role::EscalationImplementer);
        let clock = clock_of(self.now);
        let code = Code {
            packs: &self.packs,
            plan: &self.plan,
            recipe_settings: self.recipe_settings(clock.as_ref(), cancel),
            tools: self.tools.as_ref(),
            implementer: &implementer,
            escalation: &escalation,
            limits: self.limits,
            cancel,
            person_units: self.person_units,
        };
        let env = Env {
            root: &self.root,
            runner: &runner,
            ids: self.ids.as_ref(),
            clock: clock.as_ref(),
            settings: &self.settings,
            context: &self.context,
            platform: &self.platform,
            vocabulary: &self.vocabulary,
            failpoints: &NoFailpoints,
            code: Some(&code),
            acts: None,
        };
        f(&env)
    }
}
