//! Random walks of a feature (FS-SEM-27…31): seeded runs that send the person's events, with port
//! answers drawn to keep each operation's contract.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use sha2::{Digest, Sha256};
use sherpa_base::{CanonicalError, Hash, Hashed, SplitMix64, hash_of};
use sherpa_expr::{Literals, Ty, TypePlace, Val, from_wire, to_wire};
use sherpa_ir::IrFile;
use sherpa_ir::hash::content_hash;
use sherpa_ir::model::feature::{Effect, FeatureBody, Screen};
use sherpa_ir::report::join;

use crate::program::Program;
use crate::record::{Outcome, Record};
use crate::run::{
    Answered, Drawer, Drive, DriveStart, DriveStep, RunResult, ScriptAnswer, ValueSource, run,
};
use crate::samples::{Sampler, field_value, first_broken, invariant_literals, with_field};
use crate::values::retype;
use crate::vectors::{MAX_CASE_STRING, ORACLE_VERSION};

/// Walks kept per feature (FS-SEM-31).
pub const WALKS: usize = 30;
/// Indexes tried at most (FS-SEM-31).
pub const MAX_INDEXES: usize = 300;
/// Events a walk sends at most (FS-SEM-29).
pub const MAX_EVENTS: u64 = 12;
/// Tries to add one step (FS-SEM-29).
pub const TRIES: usize = 6;

/// The most events an aimed run sends before it gives up (FS-SEM-54).
pub const MAX_AIM: usize = 24;

#[derive(Serialize)]
#[serde(transparent)]
struct SeedContent<'a>(&'a Json);

impl Hashed for SeedContent<'_> {
    const PURPOSE: &'static str = "walk-seed/1";
}

/// The walk seed of a feature's data (FS-SEM-27): its content without the version and the freeze
/// record.
///
/// # Errors
///
/// When the data has no canonical form.
pub fn seed(data: &Json) -> Result<Hash, CanonicalError> {
    let mut content = data.clone();
    if let Json::Object(map) = &mut content {
        for key in ["version", "status", "frozen"] {
            map.remove(key);
        }
    }
    hash_of(&SeedContent(&content))
}

/// The generator of walk `index` (FS-SEM-28).
#[must_use]
pub fn generator(seed: &str, index: usize) -> SplitMix64 {
    let digest = Sha256::digest(format!("{seed}:{index}").as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);
    SplitMix64::new(u64::from_be_bytes(first))
}

/// Where a stored walk starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WalkStart {
    /// A navigation entry.
    Entry(String),
    /// A screen with its parameter values.
    Screen {
        /// The screen.
        id: String,
        /// Its parameter values, in wire form.
        with: Map<String, Json>,
    },
}

/// A step of a stored walk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WalkStep {
    /// The event the person sends.
    pub event: String,
    /// Its arguments, in wire form.
    pub with: Map<String, Json>,
}

/// An answer of a stored walk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WalkAnswer {
    /// `alias.operation`.
    pub operation: String,
    /// The answer.
    #[serde(flatten)]
    pub outcome: Outcome,
}

/// A kept walk (FS-SEM-31).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Walk {
    /// `walk01` … `walk30`.
    pub id: String,
    /// "Random walk 1" …
    pub title: String,
    /// The index it was generated at.
    pub index: usize,
    /// Its start.
    pub start: WalkStart,
    /// Its steps.
    pub steps: Vec<WalkStep>,
    /// Its script.
    pub answers: Vec<WalkAnswer>,
    /// The records of its run.
    pub records: Vec<Record>,
}

/// A feature's walks file (FS-SEM-31).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Walks {
    /// The oracle version.
    pub oracle: String,
    /// The IR ID.
    pub ir: String,
    /// The IR version.
    pub version: String,
    /// The IR's content hash.
    pub hash: String,
    /// The walk seed.
    pub seed: String,
    /// Indexes tried.
    pub tried: usize,
    /// Walks dropped: failed or repeated.
    pub dropped: usize,
    /// The kept walks.
    pub walks: Vec<Walk>,
}

/// A typed value.
type Typed = (Ty, Val);

/// A walk being generated.
pub(crate) struct Draft {
    pub(crate) start: DriveStart,
    pub(crate) steps: Vec<(String, Vec<(String, Val)>)>,
    pub(crate) answers: Vec<ScriptAnswer>,
}

impl Draft {
    pub(crate) fn drive(&self, name: &str) -> Drive<'static> {
        Drive {
            name: name.to_owned(),
            at: String::new(),
            start: self.start.clone(),
            steps: self
                .steps
                .iter()
                .map(|(event, args)| DriveStep::Send {
                    event: event.clone(),
                    with: args
                        .iter()
                        .map(|(k, v)| (k.clone(), ValueSource::Value(v.clone())))
                        .collect(),
                })
                .collect(),
            answers: self.answers.clone(),
        }
    }
}

/// The walk generator of one feature program.
pub struct Walker<'a, 'p> {
    prog: &'a Program<'p>,
    body: &'p FeatureBody,
    sampler: Sampler<'a, 'p>,
    plain: BTreeMap<Ty, Vec<Val>>,
    /// During an aimed run, the operation whose calls all fail and the error (FS-SEM-54).
    force: Option<(String, String)>,
}

/// Draws answers past a script's end (FS-SEM-30).
struct AnswerDrawer<'w, 'a, 'p> {
    walker: &'w mut Walker<'a, 'p>,
    rng: &'w mut SplitMix64,
    seen: &'w [Typed],
}

impl<'a, 'p> Walker<'a, 'p> {
    /// A generator for `prog`, a feature; `None` for any other file.
    #[must_use]
    pub fn new(prog: &'a Program<'p>) -> Option<Self> {
        Some(Self {
            prog,
            body: prog.feature()?,
            sampler: Sampler::new(prog),
            plain: BTreeMap::new(),
            force: None,
        })
    }

    fn local(&self, text: &str, place: TypePlace) -> Option<Ty> {
        self.prog.root.typing.local(text, place)
    }

    /// The plain values of `ty` (FS-SEM-30).
    pub(crate) fn plain(&mut self, ty: &Ty) -> Vec<Val> {
        if let Some(found) = self.plain.get(ty) {
            return found.clone();
        }
        let root = self.prog.root;
        let values = match ty {
            Ty::Record(name) => self.record_values(name),
            _ => self.sampler.candidates(root, ty, &Literals::default()),
        };
        self.plain.insert(ty.clone(), values.clone());
        values
    }

    /// A record type's sample and its valid one-field variants, as the root names them.
    fn record_values(&mut self, name: &str) -> Vec<Val> {
        let root = self.prog.root;
        let Some((index, def, owner)) = root.typing.declaration(name) else {
            return Vec::new();
        };
        let owner_id = owner.ir.header().id.clone();
        let Some(file) = self.prog.file(&owner_id) else {
            return Vec::new();
        };
        let Some(Val::Record(base)) = self.sampler.sample_of(&owner_id, index, def) else {
            return Vec::new();
        };
        let to = Ty::Record(name.to_owned());
        let mut out = vec![retype(&Val::Record(base.clone()), &to, root.env.schema())];
        let literals = invariant_literals(file, index, def);
        let fields = file
            .env
            .schema()
            .records
            .get(&def.meta().id)
            .map_or_else(Vec::new, |r| r.fields.clone());
        for (field, fty) in &fields {
            let current = field_value(&base, field, fty);
            for candidate in self.sampler.candidates(file, fty, &literals) {
                let long =
                    matches!(&candidate, Val::String(s) if s.chars().count() > MAX_CASE_STRING);
                if candidate == current || long {
                    continue;
                }
                let variant = Val::Record(with_field(&base, field, &candidate));
                if first_broken(file, index, def, &variant).is_none() {
                    out.push(retype(&variant, &to, root.env.schema()));
                }
            }
        }
        out
    }

    /// The choices for a value of `ty` given `seen` (FS-SEM-30).
    fn choices(&mut self, ty: &Ty, seen: &[Typed], rng: &mut SplitMix64) -> Vec<Val> {
        let mut out: Vec<Val> = Vec::new();
        for (t, v) in seen {
            if t == ty && !out.contains(v) {
                out.push(v.clone());
            }
        }
        if let Ty::List(item) = ty {
            let mut pool = self.plain(item);
            pool.extend(
                seen.iter()
                    .filter(|(t, _)| t == &**item)
                    .map(|(_, v)| v.clone()),
            );
            for n in 0..4 {
                if n > 0 && pool.is_empty() {
                    continue;
                }
                let list: Vec<Val> = (0..n).map(|_| pool[rng.pick(pool.len())].clone()).collect();
                out.push(Val::List(list));
            }
        }
        out.extend(self.plain(ty));
        out
    }

    /// A value picked from the choices of `ty`.
    fn pick(&mut self, ty: &Ty, seen: &[Typed], rng: &mut SplitMix64) -> Option<Val> {
        let choices = self.choices(ty, seen, rng);
        if choices.is_empty() {
            return None;
        }
        Some(choices[rng.pick(choices.len())].clone())
    }

    /// Values for a list of typed parameters.
    fn args(
        &mut self,
        params: &[(String, String)],
        seen: &[Typed],
        rng: &mut SplitMix64,
    ) -> Option<Vec<(String, Val)>> {
        let mut out = Vec::new();
        for (name, text) in params {
            let ty = self.local(text, TypePlace::Value)?;
            out.push((name.clone(), self.pick(&ty, seen, rng)?));
        }
        Some(out)
    }

    fn screen(&self, id: &str) -> Option<&'p Screen> {
        self.body.screens.iter().find(|s| s.meta.id == id)
    }

    /// The values seen after a record (FS-SEM-30), depth first in wire order.
    fn seen(&self, record: &Record) -> Vec<Typed> {
        let schema = self.prog.root.env.schema();
        let mut out = Vec::new();
        let mut add = |ty: Option<Ty>, json: &Json| {
            if let Some(ty) = ty
                && let Ok(v) = from_wire(json, &ty, schema)
            {
                flatten(&ty, &v, schema, &mut out);
            }
        };
        if let Some(screen) = record.screen.as_deref().and_then(|s| self.screen(s)) {
            for f in &screen.fields {
                if let Some(json) = record.view_state.get(&f.meta.id) {
                    add(self.local(&f.ty, TypePlace::Value), json);
                }
            }
            for d in &screen.derived {
                if let Some(json) = record.derived.get(&d.meta.id) {
                    add(self.local(&d.ty, TypePlace::Value), json);
                }
            }
        }
        for call in &record.calls {
            if let Outcome::Returns(json) = &call.outcome
                && let Some((op, port)) = self.prog.root.typing.operation(&call.operation)
            {
                let ty = self
                    .prog
                    .root
                    .typing
                    .ty(port, &op.output, TypePlace::Output);
                if ty != Some(Ty::Unit) {
                    add(ty, json);
                }
            }
        }
        out
    }

    /// The person's events of a screen in a state: those handled there and those ignored there
    /// (FS-SEM-29).
    fn person_events(
        screen: &Screen,
        state: &str,
        body: &FeatureBody,
    ) -> (Vec<String>, Vec<String>) {
        let mut sent: BTreeSet<&str> = BTreeSet::new();
        let effects = screen
            .machine
            .transitions
            .iter()
            .flat_map(|t| &t.effects)
            .chain(screen.machine.states.iter().flat_map(|s| &s.entry));
        for e in effects {
            if let Effect::Run(run) = e {
                sent.extend(run.on_success.as_deref());
                sent.extend(run.on_failure.as_deref());
            }
        }
        for r in &body.navigation.routes {
            if r.to == screen.meta.id
                && let Some(send) = &r.on_arrive
            {
                sent.insert(send.event.as_str());
            }
        }
        let mut handled = Vec::new();
        let mut ignored = Vec::new();
        for e in &screen.machine.events {
            let id = e.meta.id.as_str();
            if sent.contains(id) {
                continue;
            }
            if screen
                .machine
                .transitions
                .iter()
                .any(|t| t.event == id && t.from.iter().any(|f| f == state))
            {
                handled.push(id.to_owned());
            } else if screen
                .machine
                .ignored
                .iter()
                .any(|g| g.states.iter().any(|s| s == state) && g.events.iter().any(|x| x == id))
            {
                ignored.push(id.to_owned());
            }
        }
        (handled, ignored)
    }

    fn run_draft(&mut self, draft: &Draft, seen: &[Typed], rng: &mut SplitMix64) -> RunResult {
        let prog = self.prog;
        let drive = draft.drive("walk");
        let mut drawer = AnswerDrawer {
            walker: self,
            rng,
            seen,
        };
        run(prog, &drive, Some(&mut drawer), false)
    }

    /// The start of walk with generator `rng` (FS-SEM-29 step 2).
    fn start(&mut self, rng: &mut SplitMix64) -> Option<DriveStart> {
        let entries = &self.body.navigation.entries;
        if !entries.is_empty() && (rng.below(10) < 6 || self.body.screens.is_empty()) {
            return Some(DriveStart::Entry(
                entries[rng.pick(entries.len())].meta.id.clone(),
            ));
        }
        let screens = &self.body.screens;
        if screens.is_empty() {
            return None;
        }
        let screen = &screens[rng.pick(screens.len())];
        let params: Vec<(String, String)> = screen
            .params
            .iter()
            .map(|p| (p.meta.id.clone(), p.ty.clone()))
            .collect();
        let args = self.args(&params, &[], rng)?;
        Some(DriveStart::Screen {
            id: screen.meta.id.clone(),
            with: args
                .into_iter()
                .map(|(k, v)| (k, ValueSource::Value(v)))
                .collect(),
        })
    }

    /// Generates walk `index` (FS-SEM-29): its draft and the records of its last run, or `None`
    /// when it is dropped.
    pub(crate) fn walk(&mut self, seed: &str, index: usize) -> Option<(Draft, Vec<Record>)> {
        let mut rng = generator(seed, index);
        let length = 1 + rng.below(MAX_EVENTS);
        let mut draft = Draft {
            start: self.start(&mut rng)?,
            steps: Vec::new(),
            answers: Vec::new(),
        };
        let first = self.run_draft(&draft, &[], &mut rng);
        if !first.passed() {
            return None;
        }
        draft.answers = first.answers;
        let mut last = first.records.last()?.clone();
        for _ in 0..length {
            let Some(screen) = last.screen.as_deref().and_then(|s| self.screen(s)) else {
                break;
            };
            let state = last.state.clone().unwrap_or_default();
            if screen
                .machine
                .states
                .iter()
                .any(|s| s.meta.id == state && s.terminal)
            {
                break;
            }
            let (handled, ignored) = Self::person_events(screen, &state, self.body);
            let shown = self.seen(&last);
            let mut added = false;
            for _ in 0..TRIES {
                let take_handled =
                    !handled.is_empty() && (ignored.is_empty() || rng.below(100) < 85);
                let pool = if take_handled { &handled } else { &ignored };
                if pool.is_empty() {
                    break;
                }
                let event = pool[rng.pick(pool.len())].clone();
                let params: Vec<(String, String)> = screen
                    .machine
                    .events
                    .iter()
                    .find(|e| e.meta.id == event)
                    .map_or_else(Vec::new, |e| {
                        e.params
                            .iter()
                            .map(|p| (p.meta.id.clone(), p.ty.clone()))
                            .collect()
                    });
                let Some(args) = self.args(&params, &shown, &mut rng) else {
                    continue;
                };
                let mut tried = Draft {
                    start: draft.start.clone(),
                    steps: draft.steps.clone(),
                    answers: draft.answers.clone(),
                };
                tried.steps.push((event, args));
                let result = self.run_draft(&tried, &shown, &mut rng);
                if result.passed()
                    && let Some(record) = result.records.last()
                {
                    last = record.clone();
                    tried.answers = result.answers;
                    draft = tried;
                    added = true;
                    break;
                }
            }
            if !added {
                break;
            }
        }
        let fin = run(self.prog, &draft.drive("walk"), None, false);
        fin.passed().then_some((draft, fin.records))
    }

    /// Aimed run `index` towards `goal` (FS-SEM-54): it starts on an entry from which the goal
    /// can be reached (even indexes) or on the goal's screen, then sends, at each step, a person's
    /// event that leads nearer to one of the goal's places (any handled event when none does),
    /// and, once there, the goal's event. `None` when it cannot go on or does not reach the goal
    /// within [`MAX_AIM`] events.
    pub(crate) fn aimed(
        &mut self,
        seed: &str,
        index: usize,
        goal: &crate::aim::Goal,
    ) -> Option<(Draft, Vec<Record>)> {
        self.force.clone_from(&goal.fail);
        let found = self.aimed_run(seed, index, goal);
        self.force = None;
        found
    }

    fn aimed_run(
        &mut self,
        seed: &str,
        index: usize,
        goal: &crate::aim::Goal,
    ) -> Option<(Draft, Vec<Record>)> {
        let mut rng = generator(seed, index);
        let dist = crate::aim::distances(self.body, goal);
        let mut draft = Draft {
            start: self.aim_start(goal, &dist, index, &mut rng)?,
            steps: Vec::new(),
            answers: Vec::new(),
        };
        let first = self.run_draft(&draft, &[], &mut rng);
        if !first.passed() {
            return None;
        }
        draft.answers = first.answers;
        let mut last = first.records.last()?.clone();
        let mut arrived = false;
        let mut warm = goal.wants.len() + index / 2 % 3;
        for _ in 0..MAX_AIM {
            let screen = self.screen(last.screen.as_deref()?)?;
            let state = last.state.clone().unwrap_or_default();
            let place = (screen.meta.id.clone(), state.clone());
            arrived = dist.get(&place) == Some(&0);
            let warming = arrived && warm > 0 && goal.event.is_some();
            let events: Vec<String> = if warming {
                warm -= 1;
                let (handled, _) = Self::person_events(screen, &state, self.body);
                let others: Vec<String> = handled
                    .into_iter()
                    .filter(|e| Some(e) != goal.event.as_ref())
                    .collect();
                let assigning: Vec<String> = others
                    .iter()
                    .filter(|e| {
                        screen.machine.transitions.iter().any(|t| {
                            t.event == **e
                                && t.from.contains(&state)
                                && t.assign.keys().any(|k| goal.wants.contains(k))
                        })
                    })
                    .cloned()
                    .collect();
                if assigning.is_empty() {
                    others
                } else {
                    assigning
                }
            } else if arrived {
                match &goal.event {
                    None => break,
                    Some(e) => vec![e.clone()],
                }
            } else {
                let (handled, _) = Self::person_events(screen, &state, self.body);
                let here = dist.get(&place).copied().unwrap_or(usize::MAX);
                let nearer: Vec<String> = handled
                    .iter()
                    .filter(|e| {
                        crate::aim::next_places(self.body, screen, &state, e)
                            .iter()
                            .any(|p| dist.get(p).is_some_and(|d| *d < here))
                    })
                    .cloned()
                    .collect();
                if nearer.is_empty() { handled } else { nearer }
            };
            if events.is_empty() {
                if warming {
                    continue;
                }
                return None;
            }
            let (tried, record) = self.aim_step(&draft, screen, &events, &last, &mut rng)?;
            draft = tried;
            last = record;
            if arrived && !warming {
                break;
            }
        }
        if !arrived {
            return None;
        }
        let fin = run(self.prog, &draft.drive("aim"), None, false);
        fin.passed().then_some((draft, fin.records))
    }

    /// One step of an aimed run: the first of [`TRIES`] drawn sends among `events` that passes.
    fn aim_step(
        &mut self,
        draft: &Draft,
        screen: &Screen,
        events: &[String],
        last: &Record,
        rng: &mut SplitMix64,
    ) -> Option<(Draft, Record)> {
        let shown = self.seen(last);
        for _ in 0..TRIES {
            let event = events[rng.pick(events.len())].clone();
            let params: Vec<(String, String)> = screen
                .machine
                .events
                .iter()
                .find(|e| e.meta.id == event)
                .map_or_else(Vec::new, |e| {
                    e.params
                        .iter()
                        .map(|p| (p.meta.id.clone(), p.ty.clone()))
                        .collect()
                });
            let Some(args) = self.args(&params, &shown, rng) else {
                continue;
            };
            let mut tried = Draft {
                start: draft.start.clone(),
                steps: draft.steps.clone(),
                answers: draft.answers.clone(),
            };
            tried.steps.push((event, args));
            let result = self.run_draft(&tried, &shown, rng);
            if result.passed()
                && let Some(record) = result.records.last()
            {
                let record = record.clone();
                tried.answers = result.answers;
                return Some((tried, record));
            }
        }
        None
    }

    /// The start of an aimed run: on even indexes an entry from whose screen the goal can be
    /// reached, when there is one; otherwise the goal's screen with drawn parameters.
    fn aim_start(
        &mut self,
        goal: &crate::aim::Goal,
        dist: &BTreeMap<crate::aim::Place, usize>,
        index: usize,
        rng: &mut SplitMix64,
    ) -> Option<DriveStart> {
        let entries: Vec<&str> = self
            .body
            .navigation
            .entries
            .iter()
            .filter(|e| {
                self.screen(&e.screen).is_some_and(|sc| {
                    crate::aim::opened(self.body, sc)
                        .into_iter()
                        .any(|st| dist.contains_key(&(sc.meta.id.clone(), st)))
                })
            })
            .map(|e| e.meta.id.as_str())
            .collect();
        if !entries.is_empty() && index.is_multiple_of(2) {
            return Some(DriveStart::Entry(
                entries[rng.pick(entries.len())].to_owned(),
            ));
        }
        let screen = self.screen(&goal.screen)?;
        let params: Vec<(String, String)> = screen
            .params
            .iter()
            .map(|p| (p.meta.id.clone(), p.ty.clone()))
            .collect();
        let args = self.args(&params, &[], rng)?;
        Some(DriveStart::Screen {
            id: screen.meta.id.clone(),
            with: args
                .into_iter()
                .map(|(k, v)| (k, ValueSource::Value(v)))
                .collect(),
        })
    }

    /// A draft in stored form.
    fn stored(&self, draft: &Draft, records: Vec<Record>, n: usize, index: usize) -> Option<Walk> {
        let schema = self.prog.root.env.schema();
        let start = match &draft.start {
            DriveStart::Entry(e) => WalkStart::Entry(e.clone()),
            DriveStart::Screen { id, with } => {
                let screen = self.screen(id)?;
                let mut map = Map::new();
                for (k, v) in with {
                    let ValueSource::Value(v) = v else {
                        return None;
                    };
                    let p = screen.params.iter().find(|p| p.meta.id == *k)?;
                    let ty = self.local(&p.ty, TypePlace::Value)?;
                    map.insert(k.clone(), to_wire(v, &ty, schema).ok()?);
                }
                WalkStart::Screen {
                    id: id.clone(),
                    with: map,
                }
            }
        };
        let mut steps = Vec::new();
        for ((event, _), record) in draft.steps.iter().zip(records.iter().skip(1)) {
            let crate::record::Action::Send { with, .. } = &record.action else {
                return None;
            };
            steps.push(WalkStep {
                event: event.clone(),
                with: with.clone(),
            });
        }
        let mut answers = Vec::new();
        for a in &draft.answers {
            let outcome = match &a.answer {
                Answered::Fails(e) => Outcome::Fails(e.clone()),
                Answered::Returns(ValueSource::Value(v)) => {
                    let (op, port) = self.prog.root.typing.operation(&a.operation)?;
                    let ty = self
                        .prog
                        .root
                        .typing
                        .ty(port, &op.output, TypePlace::Output)?;
                    if ty == Ty::Unit {
                        Outcome::Returns(Json::Null)
                    } else {
                        Outcome::Returns(to_wire(v, &ty, schema).ok()?)
                    }
                }
                Answered::Returns(ValueSource::Expr(_)) => return None,
            };
            answers.push(WalkAnswer {
                operation: a.operation.clone(),
                outcome,
            });
        }
        Some(Walk {
            id: format!("walk{n:02}"),
            title: format!("Random walk {n}"),
            index,
            start,
            steps,
            answers,
            records,
        })
    }
}

impl Drawer for AnswerDrawer<'_, '_, '_> {
    fn draw(
        &mut self,
        prog: &Program<'_>,
        operation: &str,
        args: &[(String, Val)],
    ) -> Option<ScriptAnswer> {
        let (op, port) = prog.root.typing.operation(operation)?;
        if let Some((forced, error)) = &self.walker.force
            && forced == operation
        {
            return Some(ScriptAnswer {
                operation: operation.to_owned(),
                answer: Answered::Fails(error.clone()),
                expect: Vec::new(),
            });
        }
        if !op.raises.is_empty() && self.rng.below(4) == 0 {
            let error = op.raises[self.rng.pick(op.raises.len())].error.clone();
            return Some(ScriptAnswer {
                operation: operation.to_owned(),
                answer: Answered::Fails(error),
                expect: Vec::new(),
            });
        }
        let out = prog.root.typing.ty(port, &op.output, TypePlace::Output)?;
        let valid = |v: &Val| answer_holds(prog, operation, args, v);
        let mut options: Vec<Val> = Vec::new();
        if let Ty::List(item) = &out {
            let items: Vec<Val> = self
                .walker
                .choices(item, self.seen, self.rng)
                .into_iter()
                .filter(|u| valid(&Val::List(vec![u.clone()])))
                .collect();
            if !items.is_empty() {
                for k in 0..8 {
                    let n = 1 + k % 3;
                    let list = (0..n)
                        .map(|_| items[self.rng.pick(items.len())].clone())
                        .collect();
                    options.push(Val::List(list));
                }
            }
        }
        options.extend(self.walker.choices(&out, self.seen, self.rng));
        let mut keyed: Vec<(u64, usize, Val)> = options
            .into_iter()
            .enumerate()
            .map(|(i, v)| (self.rng.next_u64(), i, v))
            .collect();
        keyed.sort_by_key(|(k, i, _)| (*k, *i));
        let schema = prog.root.env.schema();
        let value = keyed
            .into_iter()
            .map(|(_, _, v)| v)
            .find(|v| (out == Ty::Unit || to_wire(v, &out, schema).is_ok()) && valid(v))?;
        Some(ScriptAnswer {
            operation: operation.to_owned(),
            answer: Answered::Returns(ValueSource::Value(value)),
            expect: Vec::new(),
        })
    }
}

/// Whether a returned value keeps the operation's postconditions for `args`.
fn answer_holds(prog: &Program<'_>, operation: &str, args: &[(String, Val)], value: &Val) -> bool {
    let Some((op, port)) = prog.root.typing.operation(operation) else {
        return false;
    };
    let Some(file) = prog.file(&port.ir.header().id) else {
        return false;
    };
    let IrFile::Port(doc) = &port.ir else {
        return false;
    };
    let Some(index) = doc
        .body
        .operations
        .iter()
        .position(|o| o.meta.id == op.meta.id)
    else {
        return false;
    };
    let schema = file.env.schema();
    let mut vars = Vec::new();
    for (f, (name, v)) in op.input.iter().zip(args) {
        let Some(ty) = file.typing.local(&f.ty, TypePlace::Value) else {
            return false;
        };
        vars.push((name.clone(), retype(v, &ty, schema)));
    }
    if op.output != "unit" {
        let Some(ty) = file.typing.local(&op.output, TypePlace::Output) else {
            return false;
        };
        vars.push(("result".to_owned(), retype(value, &ty, schema)));
    }
    let at = join(&join("/operations", index), "postconditions");
    (0..op.postconditions.len()).all(|j| {
        let p = join(&join(&at, j), "expr");
        file.exprs
            .get(&p)
            .and_then(|c| file.env.eval(c, vars.iter().cloned()).ok())
            == Some(Val::Bool(true))
    })
}

/// A value and every value nested in it, depth first in wire order.
fn flatten(ty: &Ty, value: &Val, schema: &sherpa_expr::Schema, out: &mut Vec<Typed>) {
    out.push((ty.clone(), value.clone()));
    match (ty, value) {
        (Ty::Record(name), Val::Record(r)) => {
            for (field, fty) in schema
                .records
                .get(name)
                .map_or(&[][..], |r| r.fields.as_slice())
            {
                if let Some(v) = r.fields.get(field) {
                    let inner = match fty {
                        Ty::Optional(t) => t.as_ref(),
                        other => other,
                    };
                    flatten(inner, v, schema, out);
                }
            }
        }
        (Ty::List(item), Val::List(items)) => {
            for v in items {
                flatten(item, v, schema, out);
            }
        }
        (Ty::Map(_, vt), Val::Map(entries)) => {
            for v in entries.values() {
                flatten(vt, v, schema, out);
            }
        }
        (Ty::Optional(inner), Val::Optional(Some(v))) => flatten(inner, v, schema, out),
        _ => {}
    }
}

/// The walks of a feature program (FS-SEM-31); `None` for any other file.
#[must_use]
pub fn walks(prog: &Program<'_>) -> Option<Walks> {
    let entry = prog.entry();
    let seed = seed(&entry.data).ok()?.to_string();
    let mut walker = Walker::new(prog)?;
    let mut kept: Vec<Walk> = Vec::new();
    let mut tried = 0;
    let mut dropped = 0;
    while kept.len() < WALKS && tried < MAX_INDEXES {
        let index = tried;
        tried += 1;
        let Some((draft, records)) = walker.walk(&seed, index) else {
            dropped += 1;
            continue;
        };
        if kept.iter().any(|w| w.records == records) {
            dropped += 1;
            continue;
        }
        match walker.stored(&draft, records, kept.len() + 1, index) {
            Some(w) => kept.push(w),
            None => dropped += 1,
        }
    }
    let header = entry.ir.header();
    Some(Walks {
        oracle: ORACLE_VERSION.to_owned(),
        ir: header.id.clone(),
        version: header.version.to_string(),
        hash: content_hash(&entry.data).map_or_else(|_| String::new(), |h| h.to_string()),
        seed,
        tried,
        dropped,
        walks: kept,
    })
}

/// A stored walk as a drive, to run it as a scenario (FS-SEM-29).
#[must_use]
pub fn drive(prog: &Program<'_>, walk: &Walk) -> Option<Drive<'static>> {
    let body = prog.feature()?;
    let typing = &prog.root.typing;
    let schema = prog.root.env.schema();
    let value = |text: &str, place: TypePlace, json: &Json| -> Option<Val> {
        let ty = typing.local(text, place)?;
        from_wire(json, &ty, schema).ok()
    };
    let start = match &walk.start {
        WalkStart::Entry(e) => DriveStart::Entry(e.clone()),
        WalkStart::Screen { id, with } => {
            let screen = body.screens.iter().find(|s| s.meta.id == *id)?;
            let mut args = Vec::new();
            for p in &screen.params {
                if let Some(json) = with.get(&p.meta.id) {
                    let v = value(&p.ty, TypePlace::Value, json)?;
                    args.push((p.meta.id.clone(), ValueSource::Value(v)));
                }
            }
            DriveStart::Screen {
                id: id.clone(),
                with: args,
            }
        }
    };
    let mut steps = Vec::new();
    for (j, step) in walk.steps.iter().enumerate() {
        let on = walk.records.get(j)?.screen.as_deref()?;
        let screen = body.screens.iter().find(|s| s.meta.id == on)?;
        let event = screen
            .machine
            .events
            .iter()
            .find(|e| e.meta.id == step.event)?;
        let mut with = Vec::new();
        for (k, json) in &step.with {
            let param = event.params.iter().find(|p| p.meta.id == *k)?;
            with.push((
                k.clone(),
                ValueSource::Value(value(&param.ty, TypePlace::Value, json)?),
            ));
        }
        steps.push(DriveStep::Send {
            event: step.event.clone(),
            with,
        });
    }
    let mut answers = Vec::new();
    for a in &walk.answers {
        let answer = match &a.outcome {
            Outcome::Fails(e) => Answered::Fails(e.clone()),
            Outcome::Returns(json) => {
                let (op, port) = typing.operation(&a.operation)?;
                let ty = typing.ty(port, &op.output, TypePlace::Output)?;
                let v = if ty == Ty::Unit {
                    Val::Unit
                } else {
                    from_wire(json, &ty, schema).ok()?
                };
                Answered::Returns(ValueSource::Value(v))
            }
        };
        answers.push(ScriptAnswer {
            operation: a.operation.clone(),
            answer,
            expect: Vec::new(),
        });
    }
    Some(Drive {
        name: walk.id.clone(),
        at: String::new(),
        start,
        steps,
        answers,
    })
}
