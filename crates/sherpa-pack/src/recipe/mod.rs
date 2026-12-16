//! Running recipes: a pack's declarative steps over a platform's tools
//! (`docs/rewrite/spec/10-packs.md` FS-PACK-29 to FS-PACK-38).
//!
//! A recipe is checked whole before any step runs ([`compile`]): every expression in the recipe
//! place, every name bound once, every emit of its role's shape. It then runs its steps one after the
//! other ([`exec`]); programs go through a [`ToolRunner`], so tests answer them from recordings and
//! nothing real starts.

mod compile;
mod exec;
mod fsops;
mod parse;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sherpa_base::{Cancel, Diagnostic, RuleId};
use sherpa_expr::{ExprEnv, Key, Schema, Scope, Ty, Val};
use sherpa_tools::{Exit, ToolCall, ToolRunner};

use crate::Pack;
use crate::model::{Fact, Recipe};

/// The folders a recipe works in. Each is an absolute path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    /// The project's root.
    pub root: PathBuf,
    /// The work folder: the only place a recipe writes (FS-PACK-33).
    pub work: PathBuf,
    /// The installed pack's folder.
    pub pack: PathBuf,
    /// The person's cache, when a program writes there (FS-PACK-37).
    pub cache: Option<PathBuf>,
}

impl Roots {
    /// The folders of `target` in the project at `root`: the work folder is
    /// `.sherpa/cache/build/<target>/` and the installed pack `.sherpa/packs/<target>/`.
    #[must_use]
    pub fn of(root: &Path, target: &str) -> Self {
        Self {
            root: root.to_path_buf(),
            work: root.join(".sherpa/cache/build").join(target),
            pack: root.join(".sherpa/packs").join(target),
            cache: None,
        }
    }
}

/// The environment a recipe builds for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// A debug build.
    Debug,
    /// A release build.
    Release,
}

impl Environment {
    /// Its name in the recipe's scope.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}

/// The inputs of a role (FS-PACK-32): a name is in the recipe's scope only when the caller gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inputs {
    /// `subject`: the IR file or composition the call is about.
    pub subject: Option<serde_json::Value>,
    /// `files`: the files of `format` and `lint`, absolute.
    pub files: Option<Vec<String>>,
    /// `form`: the delivery form.
    pub form: Option<String>,
    /// `hostOnly`: the host-only names (FS-PACK-41).
    pub host_only: Option<Vec<String>>,
}

/// One call of a recipe: the pack, the folders and the scope it runs with.
pub struct Call<'a> {
    /// The pack.
    pub pack: &'a Pack,
    /// The folders.
    pub roots: &'a Roots,
    /// The environment.
    pub environment: Environment,
    /// `project`: what the recipe may read about the project.
    pub project: serde_json::Value,
    /// `settings`: the non-secret settings the recipe names, resolved.
    pub settings: BTreeMap<String, String>,
    /// The resolved secrets, by setting: given only to the environment of the steps that name them
    /// (FS-PACK-27), and redacted from everything the engine keeps.
    pub secrets: BTreeMap<String, String>,
    /// The role's inputs.
    pub inputs: Inputs,
}

impl fmt::Debug for Call<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Call")
            .field("target", &self.pack.manifest.target)
            .field("roots", &self.roots)
            .field("environment", &self.environment)
            .field("settings", &self.settings)
            .field("secrets", &self.secrets.keys().collect::<Vec<_>>())
            .field("inputs", &self.inputs)
            .finish_non_exhaustive()
    }
}

/// What a check recipe gives (FS-PACK-35). `ok` is required when the recipe ends.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CheckResult {
    /// Whether the check passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    /// A message for a person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The value checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// A fingerprint of what was checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// When what was checked expires: an RFC 3339 date.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
}

/// The artifact a package recipe gives (FS-PACK-35).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Artifact {
    /// Its path.
    pub path: String,
    /// Its kind.
    pub kind: String,
    /// Its checksum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
}

/// A recipe's result, typed by its role (FS-PACK-35). Roles whose result is problems, tests or
/// lines give [`RoleResult::Output`]: the engine reads [`Outcome::output`] with the read rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RoleResult {
    /// Read from the combined output.
    Output,
    /// Facts, a set of `(kind, value)` pairs.
    Facts {
        /// The facts.
        facts: BTreeSet<Fact>,
    },
    /// A check's result.
    Check(CheckResult),
    /// A package's artifact.
    Package {
        /// The artifact, when emitted.
        #[serde(skip_serializing_if = "Option::is_none")]
        artifact: Option<Artifact>,
    },
    /// No result (`app.launch`).
    Nothing,
}

impl RoleResult {
    /// The empty result of `role`.
    #[must_use]
    pub fn of(role: &str) -> Self {
        match role {
            "app.declared" | "library.declared" => Self::Facts {
                facts: BTreeSet::new(),
            },
            "check" => Self::Check(CheckResult::default()),
            "app.package" | "library.package" => Self::Package { artifact: None },
            "app.launch" => Self::Nothing,
            _ => Self::Output,
        }
    }
}

/// How a recipe ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// Every step ran and the result has its role's shape.
    Done,
    /// A step failed, or the recipe was refused before any step ran; the steps after it did not run.
    Failed(Box<Diagnostic>),
    /// A person cancelled (exit 4).
    Cancelled,
}

/// One program a recipe ran, as the run log keeps it (FS-PACK-30): the portable call, with
/// secrets shown as [`sherpa_tools::SECRET`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunEntry {
    /// The step's ID or position.
    pub step: String,
    /// The call.
    pub call: ToolCall,
    /// How the program ended.
    pub exit: Exit,
    /// How long it ran, in milliseconds.
    pub millis: u64,
}

/// What running a recipe gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// How it ended.
    pub ended: Ended,
    /// What it emitted up to its end, kept with a failure for the gate's packet.
    pub result: RoleResult,
    /// The combined output of its runs, in order, secrets redacted.
    pub output: String,
    /// The programs it ran.
    pub runs: Vec<RunEntry>,
}

/// The recipe `id` of the pack, and its JSON Pointer in the manifest: the pack's own recipes first,
/// then each delivery form's.
#[must_use]
pub fn recipe<'p>(pack: &'p Pack, id: &str) -> Option<(String, &'p Recipe)> {
    if let Some(r) = pack.manifest.recipes.get(id) {
        return Some((format!("/recipes/{id}"), r));
    }
    let deliver = &pack.manifest.deliver;
    [("app", &deliver.app), ("library", &deliver.library)]
        .into_iter()
        .find_map(|(name, form)| {
            form.as_ref()?
                .recipes
                .get(id)
                .map(|r| (format!("/deliver/{name}/recipes/{id}"), r))
        })
}

/// The ID of the recipe of `role`: the delivery form's when `form` is given and it has one, else the
/// pack's (FS-PACK-29).
#[must_use]
pub fn for_role<'p>(pack: &'p Pack, role: &str, form: Option<&str>) -> Option<&'p str> {
    let deliver = &pack.manifest.deliver;
    let in_form = match form {
        Some("app") => deliver.app.as_ref(),
        Some("library") => deliver.library.as_ref(),
        _ => None,
    };
    let find = |m: &'p BTreeMap<String, Recipe>| {
        m.iter()
            .find(|(_, r)| r.role == role)
            .map(|(id, _)| id.as_str())
    };
    in_form
        .and_then(|f| find(&f.recipes))
        .or_else(|| find(&pack.manifest.recipes))
}

/// Runs the recipe `id` of `call`'s pack. Programs go through `tools`; `cancel` stops the running
/// program and ends the recipe as cancelled.
pub fn run(call: &Call<'_>, id: &str, tools: &dyn ToolRunner, cancel: &Cancel) -> Outcome {
    let role = recipe(call.pack, id).map(|(_, r)| r.role.clone());
    let mut outcome = Outcome {
        ended: Ended::Done,
        result: role.as_deref().map_or(RoleResult::Output, RoleResult::of),
        output: String::new(),
        runs: Vec::new(),
    };
    let Some(role) = role else {
        outcome.ended = Ended::Failed(Box::new(
            Diagnostic::error(RuleId::new("pack/unknown-recipe")).with("recipe", id),
        ));
        return outcome;
    };
    let env = ExprEnv::recipe(Schema::default());
    let (mut scope, vars) = base(call);
    let reserved = scope
        .vars
        .iter()
        .map(|(n, _)| n.clone())
        .chain(scope.dynamic.iter().cloned());
    let mut compiler = compile::Compiler::new(call.pack, &env, &role, reserved);
    let steps = match compiler.recipe(id, &mut scope) {
        Ok(steps) => steps,
        Err(d) => {
            outcome.ended = Ended::Failed(d);
            return outcome;
        }
    };
    let mut exec = exec::Exec::new(call, tools, cancel, &env, vars, outcome.result);
    let ended = match exec.steps(&steps).and_then(|()| exec.finish()) {
        Ok(()) => Ended::Done,
        Err(exec::Stop::Failed(d)) => Ended::Failed(d),
        Err(exec::Stop::Cancelled) => Ended::Cancelled,
    };
    let (result, output, runs) = exec.into_parts();
    Outcome {
        ended,
        result,
        output,
        runs,
    }
}

/// The scope every recipe starts with (FS-PACK-32), and its values.
fn base(call: &Call<'_>) -> (Scope, Vec<(String, Val)>) {
    let text = |p: &Path| Val::String(p.to_string_lossy().into_owned());
    let strings = |l: &[String]| Val::List(l.iter().cloned().map(Val::String).collect());
    let mut scope = Scope::default();
    let mut vars = Vec::new();
    let mut add = |scope: Scope, name: &str, ty: Option<Ty>, value: Val| {
        vars.push((name.to_owned(), value));
        match ty {
            Some(ty) => scope.with(name, ty),
            None => scope.with_json(name),
        }
    };
    let r = call.roots;
    scope = add(scope, "root", Some(Ty::STRING), text(&r.root));
    scope = add(scope, "work", Some(Ty::STRING), text(&r.work));
    scope = add(scope, "pack", Some(Ty::STRING), text(&r.pack));
    scope = add(scope, "project", None, Val::from_json(&call.project));
    let target = Val::String(call.pack.manifest.target.clone());
    scope = add(scope, "target", Some(Ty::STRING), target);
    let environment = Val::String(call.environment.name().to_owned());
    scope = add(scope, "environment", Some(Ty::STRING), environment);
    let settings = call
        .settings
        .iter()
        .map(|(k, v)| (Key::String(k.clone()), Val::String(v.clone())))
        .collect();
    let map = Ty::Map(Box::new(Ty::STRING), Box::new(Ty::STRING));
    scope = add(scope, "settings", Some(map), Val::Map(settings));
    let i = &call.inputs;
    if let Some(s) = &i.subject {
        scope = add(scope, "subject", None, Val::from_json(s));
    }
    if let Some(f) = &i.files {
        scope = add(scope, "files", Some(Ty::list(Ty::STRING)), strings(f));
    }
    if let Some(f) = &i.form {
        scope = add(scope, "form", Some(Ty::STRING), Val::String(f.clone()));
    }
    if let Some(h) = &i.host_only {
        scope = add(scope, "hostOnly", Some(Ty::list(Ty::STRING)), strings(h));
    }
    (scope, vars)
}
