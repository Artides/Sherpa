//! Running a case (12 FS-EVAL-15…18): each repetition in a fresh copy of its material, made outside
//! the project, with its own call cache and run log, through the runner with the provider of the
//! run; the role's answers are tapped as they come, and the kind's program scores them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use sherpa_base::{Cancel, Diagnostic, FixedClock, RuleId, SeededIds, Timestamp};
use sherpa_brief::check::Context as BriefContext;
use sherpa_brief::model::Link;
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::question::PlatformWords;
use sherpa_brief::{EntryId, LinkId, Phase};
use sherpa_model::provider::Capabilities;
use sherpa_model::{
    Answer, CallCache, ModelConfig, Provider, ProviderError, Providers, Request, RunLog, Runner,
    Unbound, Usage,
};

use super::case::{CASE_INVALID, Case, Kind, Material as MaterialRef, Point};
use super::kinds;
use super::metric::{Metric, Value as MetricValue};
use super::score::{self, CaseResult, Repetition};
use crate::interview::{Env, NoFailpoints, Settings};

/// A run that would reach a real provider without a person's command (FS-EVAL-17, FS-EVAL-38).
pub const REAL_REFUSED: RuleId = RuleId::new("eval/real-run-refused");

/// What the reference app gives a case: its request and brief name, and its committed state at a
/// named point of a scenario (16-reference-app.md FS-APP-33).
pub trait Material: Sync {
    /// The app's request, which starts a flow at [`Point::Start`].
    fn request(&self) -> &str;
    /// The brief's ID.
    fn brief(&self) -> &str;
    /// The identity the scripted developer acts under.
    fn author(&self) -> &str;
    /// Writes the project at `point` into the empty folder `root`.
    ///
    /// # Errors
    ///
    /// Why it cannot.
    fn make(&self, point: Point, root: &Path) -> Result<(), String>;
}

/// What one answer of the developer released (16-reference-app.md FS-APP-17…21, FS-APP-33).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Released {
    /// The topic's fact.
    Fact,
    /// A deep item.
    Deep,
    /// Nothing more: the topic was released before.
    Nothing,
    /// "I don't know."
    Unknown,
    /// An option picked by number.
    Chosen,
    /// A read-back confirmed.
    Confirmed,
    /// A variant's late answer.
    Late,
}

impl Released {
    /// Whether the answer settles or opens its topic for coverage.
    #[must_use]
    pub const fn answers_topic(self) -> bool {
        matches!(
            self,
            Self::Fact | Self::Deep | Self::Nothing | Self::Unknown | Self::Chosen
        )
    }
}

/// The scripted developer of one case (FS-EVAL-18): its answers are a function of the script,
/// the link before the question and the question's labels.
pub trait Developer {
    /// The answer to the interviewer's turn `turn` of `link`, with what it released.
    ///
    /// # Errors
    ///
    /// Why the script cannot answer: the question should never have reached a person.
    fn answer(&self, link: &Link, turn: u32) -> Result<(String, Released), String>;
    /// Whether a fact or deep item of the link's phase is unreleased before `turn`.
    fn unreleased(&self, link: &Link, turn: u32) -> bool;
    /// The deep items of `phase`.
    fn deep(&self, phase: Phase) -> usize;
    /// The amendment the script plants, with the entries it is about.
    fn amendment(&self) -> Option<(String, Vec<EntryId>)>;
}

/// The scripts of the reference app, by name.
pub trait Developers: Sync {
    /// The developer of `script`: the app's script, or the named variant of it.
    ///
    /// # Errors
    ///
    /// Why there is no such script.
    fn developer(&self, script: Option<&str>) -> Result<Box<dyn Developer>, String>;
}

/// The provider a case's calls go to: the configured one in a real run, stand-ins in tests.
pub trait CaseProviders: Sync {
    /// The provider of repetition `repetition` (from 1) of `case`, on the copy at `root`.
    fn provider(&self, case: &Case, repetition: u32, root: &Path) -> Arc<dyn Provider>;
}

/// Everything a case run needs.
pub struct Harness<'a> {
    /// The project's model configuration (FS-EVAL-15).
    pub config: &'a ModelConfig,
    /// The interview's settings.
    pub settings: &'a Settings,
    /// The project's targets.
    pub context: &'a BriefContext,
    /// The packs' platform words.
    pub platform: &'a PlatformWords,
    /// The packs' vocabulary.
    pub vocabulary: &'a Vocabulary,
    /// The reference app.
    pub material: &'a dyn Material,
    /// Its scripts.
    pub developers: &'a dyn Developers,
    /// Where the calls go.
    pub providers: &'a dyn CaseProviders,
    /// A machine folder outside the project for the copies and their caches (FS-EVAL-15,
    /// FS-EVAL-22).
    pub work: &'a Path,
    /// The time every act of a copy carries; it never reaches the result (FS-EVAL-19).
    pub at: Timestamp,
    /// Whether a person commanded a run on a real provider (`eval run`, FS-EVAL-17).
    pub real: bool,
}

/// Why a case could not be run at all.
#[derive(Debug, thiserror::Error)]
pub enum CaseError {
    /// The case or its material is invalid (`eval/case-invalid`).
    #[error("the case is invalid: {}", .0.first().map_or("", |d| d.rule.as_str()))]
    Invalid(Vec<Diagnostic>),
    /// A real provider without a person's command (`eval/real-run-refused`, exit 5).
    #[error("a case run would reach a real provider without a person's command")]
    Real(Box<Diagnostic>),
    /// A copy could not be made.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// One answer the provider gave in a repetition.
#[derive(Debug, Clone)]
pub struct Tapped {
    /// The call's label.
    pub label: String,
    /// The model it was asked of.
    pub model: String,
    /// The structured output.
    pub output: Value,
    /// Its usage, when the provider reports one.
    pub usage: Option<Usage>,
}

/// A provider that keeps every answer it passes on: the role's outputs, scored by program.
pub struct Tap {
    inner: Arc<dyn Provider>,
    seen: Mutex<Vec<Tapped>>,
}

impl Tap {
    /// A tap on `inner`.
    #[must_use]
    pub fn new(inner: Arc<dyn Provider>) -> Self {
        Self {
            inner,
            seen: Mutex::new(Vec::new()),
        }
    }

    /// The answers so far whose label starts with `prefix`.
    #[must_use]
    pub fn outputs(&self, prefix: &str) -> Vec<Tapped> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter(|t| t.label.starts_with(prefix))
            .cloned()
            .collect()
    }
}

impl Provider for Tap {
    fn kind(&self) -> &'static str {
        self.inner.kind()
    }

    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn is_simulated(&self) -> bool {
        self.inner.is_simulated()
    }

    fn is_notional(&self) -> bool {
        self.inner.is_notional()
    }

    fn call(&self, request: &Request, cancel: &Cancel) -> Result<Answer, ProviderError> {
        let answer = self.inner.call(request, cancel)?;
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(Tapped {
                label: request.label.as_str().to_owned(),
                model: request.model.clone(),
                output: answer.output.clone().unwrap_or(Value::Null),
                usage: answer.usage,
            });
        Ok(answer)
    }

    fn unused(&self) -> Vec<String> {
        self.inner.unused()
    }
}

/// One copy of a case's material in a repetition, with its runner.
pub struct Copy {
    /// The copy's project folder.
    pub root: PathBuf,
    /// Its runner: its own cache and run log, G0 not bound (FS-EVAL-17).
    pub runner: Runner,
    /// The answers the provider gave.
    pub tap: Arc<Tap>,
    /// Whether the provider's cost is notional.
    pub notional: bool,
    ids: SeededIds<FixedClock>,
    clock: FixedClock,
}

impl Copy {
    /// The interview's environment on this copy.
    #[must_use]
    pub fn env<'a>(&'a self, h: &'a Harness<'_>) -> Env<'a> {
        Env {
            root: &self.root,
            runner: &self.runner,
            ids: &self.ids,
            clock: &self.clock,
            settings: h.settings,
            context: h.context,
            platform: h.platform,
            vocabulary: h.vocabulary,
            failpoints: &NoFailpoints,
            code: None,
            acts: None,
        }
    }
}

/// Copies the folder `from` into `to`.
///
/// # Errors
///
/// An I/O error.
pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()))?;
        } else {
            std::fs::copy(&path, to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn fresh(dir: &Path) -> std::io::Result<()> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)
}

/// Makes `material` of `case` in the empty folder `root` and applies its edits, each of which must
/// match exactly once (FS-EVAL-07). Verdict records go: a copy keeps none from elsewhere
/// (FS-EVAL-15).
///
/// # Errors
///
/// [`CaseError::Invalid`] naming the case and the edit, or the point that cannot be made.
pub fn make_material(
    h: &Harness<'_>,
    case: &Case,
    material: &MaterialRef,
    root: &Path,
) -> Result<(), CaseError> {
    fresh(root)?;
    h.material.make(material.point, root).map_err(|reason| {
        CaseError::Invalid(vec![
            Diagnostic::error(CASE_INVALID)
                .with("case", case.id())
                .with("point", material.point.name())
                .with("reason", reason),
        ])
    })?;
    for (i, edit) in material.edits.iter().enumerate() {
        let path = root.join(&edit.file);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let found = text.matches(edit.find.as_str()).count();
        if found != 1 {
            return Err(CaseError::Invalid(vec![
                Diagnostic::error(CASE_INVALID)
                    .at(edit.file.clone(), None)
                    .pointer(format!("/edits/{i}"))
                    .with("case", case.id())
                    .with("edit", i.to_string())
                    .with("matches", found.to_string()),
            ]));
        }
        sherpa_store::write_atomic(
            &path,
            text.replacen(&edit.find, &edit.replace, 1).as_bytes(),
        )
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    }
    let verdicts = root.join(crate::gate::VERDICTS_DIR);
    if verdicts.exists() {
        std::fs::remove_dir_all(verdicts)?;
    }
    Ok(())
}

/// Checks a case's material as its kind requires (FS-EVAL-07): every edit applies and the brief the
/// edits touch still loads with no error.
///
/// # Errors
///
/// [`CaseError::Invalid`] naming the case and what failed.
pub fn check_material(h: &Harness<'_>, case: &Case) -> Result<(), CaseError> {
    let materials = std::iter::once(("seeded", &case.file.material))
        .chain(case.file.sound.iter().map(|m| ("sound", m)));
    for (which, material) in materials {
        let root = h.work.join(case.id()).join("check").join(which);
        make_material(h, case, material, &root)?;
        if material.point != Point::Start {
            let loaded = sherpa_brief::load::load(&root, h.material.brief(), h.context);
            if let Some(d) = loaded
                .diagnostics
                .iter()
                .find(|d| d.severity == sherpa_base::Severity::Error)
            {
                return Err(CaseError::Invalid(vec![
                    Diagnostic::error(CASE_INVALID)
                        .with("case", case.id())
                        .with("material", which)
                        .with("reason", d.rule.as_str().to_owned()),
                ]));
            }
        }
        std::fs::remove_dir_all(&root)?;
    }
    Ok(())
}

fn copy_of(
    h: &Harness<'_>,
    case: &Case,
    material: &MaterialRef,
    repetition: u32,
    which: &str,
) -> Result<Copy, CaseError> {
    let base = h.work.join(case.id()).join(repetition.to_string());
    let root = base.join(which);
    make_material(h, case, material, &root)?;
    let machine = base.join(format!("{which}.machine"));
    fresh(&machine)?;
    let inner = h.providers.provider(case, repetition, &root);
    if !inner.is_simulated() && !h.real {
        return Err(CaseError::Real(Box::new(
            Diagnostic::error(REAL_REFUSED)
                .with("case", case.id())
                .with("provider", inner.kind()),
        )));
    }
    let notional = inner.is_notional();
    let tap = Arc::new(Tap::new(inner));
    let provider: Arc<dyn Provider> = tap.clone();
    // spec: FS-EVAL-17
    // A case's calls are the measurement: G0 does not bind them.
    let runner = Runner::new(
        h.config.clone(),
        Providers::Every(provider),
        CallCache::new(machine.join("cache")),
        RunLog::open(
            machine.join("run.jsonl"),
            format!("eval-{}-{repetition}", case.id()),
            Box::new(FixedClock::new(h.at)),
        ),
    )
    .with_g0(Box::new(Unbound));
    Ok(Copy {
        root,
        runner,
        tap,
        notional,
        ids: SeededIds::new(FixedClock::new(h.at), u64::from(repetition)),
        clock: FixedClock::new(h.at),
    })
}

/// What one repetition measured; `Err` is why it stopped (an unplanned question, an engine
/// stop), which fails the repetition.
pub type Measured = Result<BTreeMap<Metric, MetricValue>, String>;

/// The copies of one repetition: the seeded material and, when the case has it, the sound one.
pub struct Copies {
    /// The seeded material.
    pub seeded: Copy,
    /// The sound material.
    pub sound: Option<Copy>,
}

fn repetition(h: &Harness<'_>, case: &Case, k: u32) -> Result<Repetition, CaseError> {
    let seeded = copy_of(h, case, &case.file.material, k, "seeded")?;
    let sound = case
        .file
        .sound
        .as_ref()
        .map(|m| copy_of(h, case, m, k, "sound"))
        .transpose()?;
    let copies = Copies { seeded, sound };
    let measured = match h.developers.developer(case.file.material.script.as_deref()) {
        Ok(developer) => kinds::run(h, case, developer.as_ref(), &copies),
        Err(e) => Err(format!("the script does not load: {e}")),
    };
    let mut cost = score::Cost::default();
    for c in std::iter::once(&copies.seeded).chain(copies.sound.iter()) {
        for t in c.tap.outputs("") {
            if let (Some(usage), Some(prices)) = (t.usage, h.config.prices(&t.model)) {
                cost.usd += sherpa_model::cost(&usage, prices);
            }
        }
        cost.notional |= c.notional;
    }
    Ok(match measured {
        Ok(metrics) => Repetition {
            metrics,
            stopped: None,
            cost,
        },
        Err(reason) => Repetition {
            metrics: BTreeMap::new(),
            stopped: Some(reason),
            cost,
        },
    })
}

/// Runs `case`: `k` repetitions, each in fresh copies with no shared cache (FS-EVAL-15,
/// FS-EVAL-16), scored by program (FS-EVAL-11). A kind this milestone does not run is `not-run`.
///
/// # Errors
///
/// [`CaseError`] when the case's material is invalid, a copy cannot be made, or the provider is
/// real without a person's command.
// spec: FS-EVAL-15, FS-EVAL-16
pub fn run_case(h: &Harness<'_>, case: &Case) -> Result<CaseResult, CaseError> {
    if !kinds::runs(case.kind()) {
        return Ok(score::not_run(
            case,
            format!(
                "the kind {} runs once its steps exist (M7 and later)",
                case.kind().name()
            ),
        ));
    }
    if case.kind().is_judge() && case.file.sound.is_none() {
        return Err(CaseError::Invalid(vec![
            Diagnostic::error(CASE_INVALID)
                .with("case", case.id())
                .with("reason", "no-sound-material"),
        ]));
    }
    let mut reps = Vec::new();
    for k in 1..=case.k() {
        reps.push(repetition(h, case, k)?);
    }
    Ok(score::score(case, reps))
}

/// Reads link `id` of brief `brief` in `root`.
///
/// # Errors
///
/// Why it does not read.
pub fn read_link(root: &Path, brief: &str, id: &LinkId) -> Result<Link, String> {
    let files = sherpa_brief::load::link_files(root, brief).map_err(|e| e.to_string())?;
    let kind = files.get(id).ok_or_else(|| format!("no link {id}"))?;
    let path = sherpa_brief::write::link_path(id, *kind);
    let text = std::fs::read_to_string(root.join(&path)).map_err(|e| e.to_string())?;
    sherpa_brief::load::read_link(&text, &path)
        .value
        .ok_or_else(|| format!("the link {id} does not read"))
}

/// The kinds of a case this milestone can run.
#[must_use]
pub const fn runnable(kind: Kind) -> bool {
    kinds::runs(kind)
}
