//! `generate {target}` (FS-GEN-20 to FS-GEN-35): the plan written in a staging copy, the IR files
//! generated one at a time in their order, each model unit written once and checked with its IR,
//! repaired within its bounds, and the result applied to the project all or nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use sherpa_base::{Cancel, Diagnostic, RuleId};
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;
use sherpa_pack::recipe::Roots;
use sherpa_sem::oracle::Oracle;
use sherpa_tools::ToolRunner;

use super::cache;
use super::check::{self, Checked, Checker, Failure, ModelUnit, Subject};
use super::implement::{
    Answer, Brief, Ended, ImplementError, Implementer, Refused, Request, Tools, spec_gap,
};
use super::lock::{Origin, Provenance, Rung};
use super::plan::{Plan, Planned, Settings, State, body, has_header, header_line, plan};
use super::view::frozen_view;
use super::write::{self, Written};

/// The bounds of the repair loop (FS-GEN-32), from the project's configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The implementer's attempts.
    pub implementer_attempts: u32,
    /// The escalation implementer's attempts.
    pub escalation_attempts: u32,
    /// The turns of one session.
    pub turns: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            implementer_attempts: 3,
            escalation_attempts: 2,
            turns: 30,
        }
    }
}

/// What a generation runs with.
pub struct Generation<'a> {
    /// The project's root.
    pub root: &'a Path,
    /// The project as read.
    pub snapshot: &'a Snapshot,
    /// The installed pack of the target.
    pub pack: &'a Pack,
    /// What the plan needs.
    pub settings: &'a Settings,
    /// The non-secret settings the pack's recipes read.
    pub recipe_settings: BTreeMap<String, String>,
    /// The tools.
    pub tools: &'a dyn ToolRunner,
    /// The implementer.
    pub implementer: &'a dyn Implementer,
    /// The escalation implementer.
    pub escalation: &'a dyn Implementer,
    /// The repair bounds.
    pub limits: Limits,
    /// The cancel signal.
    pub cancel: &'a Cancel,
}

impl std::fmt::Debug for Generation<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Generation")
            .field("root", &self.root)
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

/// How the bytes of a changed unit came (FS-GEN-35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Came {
    /// A program wrote them.
    Program,
    /// Only the header line was rewritten.
    Restamped,
    /// The unit cache.
    Cache,
    /// The implementer's first writing.
    Implementer,
    /// A repair by the implementer.
    Repair,
    /// A repair by the escalation implementer.
    Escalation,
    /// The check passed on the bytes as they were.
    Revalidated,
    /// The file was removed.
    Removed,
}

/// One changed unit in the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitLine {
    /// The unit.
    pub unit: String,
    /// Its path.
    pub path: String,
    /// Its state before.
    pub before: State,
    /// How its bytes came.
    pub came: Came,
    /// The repair attempts it took.
    #[serde(skip_serializing_if = "is_zero")]
    pub attempts: u32,
    /// The model that wrote it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if signature"
)]
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The outcome of one IR file (FS-GEN-35).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
pub enum IrOutcome {
    /// Nothing of it changed.
    Unchanged,
    /// Its units were written and its check passed.
    Generated,
    /// It stopped, with the stop's rule.
    Stopped {
        /// The rule.
        rule: String,
    },
    /// It was skipped because a file it requires stopped.
    Skipped {
        /// The file that stopped.
        because: String,
    },
}

/// The generation report of a target (FS-GEN-35): no time and no duration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// The target.
    pub target: String,
    /// Each IR file's outcome.
    pub files: BTreeMap<String, IrOutcome>,
    /// Each unit that changed, in path order.
    pub units: Vec<UnitLine>,
    /// The minimal-diff advice (FS-GEN-34): each region of a unit written again that changed
    /// although its element did not.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub advice: Vec<Advice>,
}

/// One piece of minimal-diff advice (`gen/minimal-diff`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    /// The unit.
    pub unit: String,
    /// The element whose region changed, as its trace mark names it.
    pub element: String,
}

/// How a generation ended.
#[derive(Debug)]
pub enum Outcome {
    /// Everything was applied (exit 0).
    Applied(Report),
    /// Nothing was applied: a person must act (exit 3).
    Waiting(Report, Vec<Diagnostic>),
    /// Nothing was applied: a tool failed (exit 1).
    Failed(Report, Vec<Diagnostic>),
    /// Nothing was applied: a person cancelled (exit 4).
    Cancelled,
}

impl Outcome {
    /// The exit code.
    #[must_use]
    pub const fn exit(&self) -> i32 {
        match self {
            Self::Applied(_) => 0,
            Self::Failed(..) => 1,
            Self::Waiting(..) => 3,
            Self::Cancelled => 4,
        }
    }
}

/// Why a generation could not run at all.
#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    /// The plan is refused.
    #[error("the plan is refused")]
    Refused(Vec<Diagnostic>),
    /// The staging copy could not be made.
    #[error("the staging copy: {0}")]
    Staging(#[from] std::io::Error),
    /// Writing failed.
    #[error(transparent)]
    Write(#[from] write::WriteError),
    /// The report has no YAML form.
    #[error("the report: {0}")]
    Report(String),
}

/// The staging copy's folder.
pub const STAGE: &str = ".sherpa/cache/stage";

/// The report's path.
#[must_use]
pub fn report_path(target: &str) -> String {
    format!(".sherpa/reports/generate-{target}.yaml")
}

fn copy_tree(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let path = e.path();
        if skip(&path) {
            continue;
        }
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&path, &dest, skip)?;
        } else {
            std::fs::copy(&path, &dest)?;
        }
    }
    Ok(())
}

/// A fresh staging copy of the project for `target`: every file but `.git` and the machine
/// caches, which stay the project's.
fn staging(root: &Path, folder: &str) -> std::io::Result<PathBuf> {
    let dir = root.join(STAGE).join(folder);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    let git = root.join(".git");
    let caches = root.join(".sherpa/cache");
    copy_tree(root, &dir, &|p| p == git || p == caches)?;
    Ok(dir)
}

/// The check subject of `ir` at `version` from its planned units (FS-GEN-28): its model units with
/// their headers, stubs and elements, and its stored scenarios read from `root`.
#[must_use]
pub fn check_subject(
    root: &Path,
    snapshot: &Snapshot,
    pack: &Pack,
    ir: &str,
    version: &str,
    units: &[&Planned],
) -> Subject {
    Subject {
        id: ir.to_owned(),
        version: version.to_owned(),
        kind: kind_of(snapshot, ir),
        units: units
            .iter()
            .filter(|p| p.unit.decl.writer == Writer::Model)
            .map(|p| {
                let mut elements = BTreeSet::new();
                if let Some(s) = &p.slice {
                    ids_in(s, &mut elements);
                }
                ModelUnit {
                    id: p.unit.id.clone(),
                    path: p.unit.path.clone(),
                    header: has_header(pack, &p.unit)
                        .then(|| header_line(pack, &p.unit, &p.key).ok())
                        .flatten(),
                    stub: p.stub.clone().unwrap_or_default(),
                    elements,
                }
            })
            .collect(),
        scenarios: scenarios(root, ir, version),
    }
}

fn needs_writing(state: State) -> bool {
    matches!(
        state,
        State::New | State::Missing | State::Stale | State::Stub
    )
}

fn ids_in(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(m) => {
            if let Some(Value::String(id)) = m.get("id") {
                out.insert(id.clone());
            }
            m.values().for_each(|v| ids_in(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| ids_in(v, out)),
        _ => {}
    }
}

/// The stored scenarios of `id` at `version`, by scenario ID.
fn scenarios(root: &Path, id: &str, version: &str) -> BTreeMap<String, Vec<Value>> {
    let path = root.join(".sherpa").join(Oracle::Vectors.path(id, version));
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return BTreeMap::new();
    };
    v.get("scenarios")
        .and_then(Value::as_array)
        .map_or_else(BTreeMap::new, |scs| {
            scs.iter()
                .filter_map(|s| {
                    Some((
                        s.get("id")?.as_str()?.to_owned(),
                        s.get("records")?.as_array()?.clone(),
                    ))
                })
                .collect()
        })
}

/// The kind name of `ir`, or the empty text.
fn kind_of(snapshot: &Snapshot, ir: &str) -> String {
    snapshot
        .working
        .get(ir)
        .map_or_else(String::new, |e| e.ir.header().kind.name().to_owned())
}

/// The IDs of the files `ir` requires.
fn requires_of(snapshot: &Snapshot, ir: &str) -> Vec<String> {
    snapshot.working.get(ir).map_or_else(Vec::new, |e| {
        e.ir.header()
            .requires
            .iter()
            .map(|r| r.ir.clone())
            .collect()
    })
}

/// The state of one IR's generation, as it runs.
struct Bodies {
    /// Each model unit's body by path, and who wrote it.
    written: BTreeMap<String, Written>,
    /// How each unit's body came.
    came: BTreeMap<String, (Came, u32)>,
}

struct Run<'g, 'a> {
    g: &'g Generation<'a>,
    plan: &'g Plan,
    stage: PathBuf,
    roots: Roots,
    bodies: Bodies,
    /// Cold: no cache is read or written and no previous file is given (FS-GEN-39).
    cold: bool,
    /// The previous body of each unit written again from it, by path (FS-GEN-34).
    previous: BTreeMap<String, String>,
    /// The minimal-diff advice found so far.
    advice: Vec<Advice>,
}

impl Run<'_, '_> {
    fn target_dir(&self) -> PathBuf {
        self.stage.join("generated").join(&self.plan.target)
    }

    fn header(&self, p: &Planned) -> Option<String> {
        has_header(self.g.pack, &p.unit)
            .then(|| header_line(self.g.pack, &p.unit, &p.key).ok())
            .flatten()
    }

    fn put(&self, p: &Planned, text: &str) -> std::io::Result<()> {
        let path = self.target_dir().join(&p.unit.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = self
            .header(p)
            .map_or_else(|| text.to_owned(), |h| format!("{h}\n{text}"));
        std::fs::write(path, bytes)
    }

    fn read_body(&self, p: &Planned) -> Option<String> {
        let bytes = std::fs::read(self.target_dir().join(&p.unit.path)).ok()?;
        let b = body(&bytes, has_header(self.g.pack, &p.unit));
        String::from_utf8(b.to_vec()).ok()
    }

    fn units_of<'p>(&'p self, ir: &str) -> Vec<&'p Planned> {
        self.plan
            .units
            .iter()
            .filter(|p| p.unit.ir.as_ref().is_some_and(|(i, _)| i == ir))
            .collect()
    }

    fn checker(&self) -> Checker<'_> {
        Checker {
            pack: self.g.pack,
            roots: &self.roots,
            tools: self.g.tools,
            cancel: self.g.cancel,
            settings: self.g.recipe_settings.clone(),
        }
    }

    fn subject(&self, ir: &str, version: &str, units: &[&Planned]) -> Subject {
        check_subject(
            self.g.root,
            self.g.snapshot,
            self.g.pack,
            ir,
            version,
            units,
        )
    }

    /// The first-writing request of `p` (FS-GEN-27).
    fn request(&self, p: &Planned, previous: Option<String>) -> Request {
        let pack = self.g.pack;
        let guides = sherpa_pack::units::guides(pack, &p.unit, "implementer");
        let (ir, _) = p.unit.ir.clone().unwrap_or_default();
        let mut irs = vec![ir.clone()];
        if let Some(e) = self.g.snapshot.working.get(&ir) {
            irs.extend(e.ir.header().requires.iter().map(|r| r.ir.clone()));
        }
        let mut context = BTreeMap::new();
        for q in &self.plan.units {
            let Some((qi, _)) = &q.unit.ir else { continue };
            if !irs.contains(qi) || q.unit.decl.test || q.unit.id == p.unit.id {
                continue;
            }
            match q.unit.decl.writer {
                Writer::Template => {
                    if let Some(b) = q
                        .bytes
                        .as_ref()
                        .and_then(|b| String::from_utf8(b.clone()).ok())
                    {
                        context.insert(q.unit.path.clone(), b);
                    }
                }
                Writer::Model if *qi == ir => {
                    if let Some(s) = &q.stub {
                        context.insert(q.unit.path.clone(), s.clone());
                    }
                }
                _ => {}
            }
        }
        Request {
            unit: p.unit.id.clone(),
            path: p.unit.path.clone(),
            slice: p.slice.clone().unwrap_or(Value::Null),
            stub: p.stub.clone().unwrap_or_default(),
            guides,
            context,
            previous,
            cold: self.cold,
            rules: pack
                .manifest
                .rules
                .as_ref()
                .and_then(|f| pack.text(f))
                .map(str::to_owned),
        }
    }

    /// Writes `p` for the first time or again: from the cache, or with one implementer call.
    fn first_writing(
        &mut self,
        ir: &str,
        p: &Planned,
        previous: Option<String>,
    ) -> Result<Option<Diagnostic>, ImplementError> {
        if previous.is_none()
            && !self.cold
            && let Some(c) = cache::lookup(self.g.root, &p.key)
        {
            self.install(p, c.body, c.provenance, Came::Cache, 0);
            return Ok(None);
        }
        if let Some(b) = &previous {
            self.previous.insert(p.unit.path.clone(), b.clone());
        }
        let reply = self.g.implementer.write(&self.request(p, previous))?;
        match reply.answer {
            Answer::Body(b) => {
                self.install(p, b, reply.provenance, Came::Implementer, 0);
                Ok(None)
            }
            Answer::SpecGap { element, words } => Ok(Some(spec_gap(ir, &element, &words))),
        }
    }

    fn install(&mut self, p: &Planned, body: String, provenance: Provenance, came: Came, n: u32) {
        // A write that fails here surfaces as a missing file in the rules stage.
        let _ = self.put(p, &body);
        self.bodies
            .written
            .insert(p.unit.path.clone(), Written { body, provenance });
        self.bodies.came.insert(p.unit.path.clone(), (came, n));
    }

    /// Runs one IR's generation; `Ok(None)` when it passed.
    fn generate_ir(&mut self, ir: &str, version: &str) -> Result<Option<Stop>, ImplementError> {
        let units: Vec<Planned> = self.units_of(ir).into_iter().cloned().collect();
        let refs: Vec<&Planned> = units.iter().collect();
        let to_write: Vec<&Planned> = refs
            .iter()
            .copied()
            .filter(|p| {
                p.unit.decl.writer == Writer::Model && (self.cold || needs_writing(p.state))
            })
            .collect();
        for p in &to_write {
            if self.g.cancel.is_cancelled() {
                return Err(ImplementError::Cancelled);
            }
            let previous = (p.state == State::Stale && !self.cold)
                .then(|| {
                    let bytes = std::fs::read(
                        super::plan::target_root(self.g.root, &self.plan.target).join(&p.unit.path),
                    )
                    .ok()?;
                    String::from_utf8(body(&bytes, has_header(self.g.pack, &p.unit)).to_vec()).ok()
                })
                .flatten();
            if let Some(gap) = self.first_writing(ir, p, previous)? {
                return Ok(Some(Stop::Waiting(gap)));
            }
        }
        let subject = self.subject(ir, version, &refs);
        let mut checked = self.checker().check(&subject);
        let revalidating: Vec<&Planned> = refs
            .iter()
            .copied()
            .filter(|p| p.state == State::Revalidate)
            .collect();
        if !revalidating.is_empty() && matches!(checked, Checked::Failed(_)) {
            // A failed revalidation writes those units again from their bytes (FS-GEN-25).
            for p in &revalidating {
                let previous = self.read_body(p);
                if let Some(gap) = self.first_writing(ir, p, previous)? {
                    return Ok(Some(Stop::Waiting(gap)));
                }
            }
            checked = self.checker().check(&subject);
        } else if checked == Checked::Passed {
            for p in &revalidating {
                if let Some(b) = self.read_body(p) {
                    let provenance = self
                        .plan
                        .lock
                        .as_ref()
                        .and_then(|l| l.files.get(&p.unit.path))
                        .and_then(|e| e.provenance.clone())
                        .unwrap_or_else(super::implement::engine_provenance);
                    self.install(p, b, provenance, Came::Revalidated, 0);
                }
            }
        }
        if matches!(checked, Checked::Failed(_)) {
            // FS-GEN-37: a person unit the check no longer passes on escalates (a unit) or gives
            // way (a seed, written again from its bytes).
            if let Some(stop) = self.person_failed(ir, &refs)? {
                return Ok(Some(stop));
            }
            if refs.iter().any(|p| self.person_rung(p) == Some(Rung::Seed)) {
                checked = self.checker().check(&subject);
            }
        }
        let checked = match checked {
            Checked::Passed => {
                self.passed(&subject);
                // A seed that gave way with a region changed outside the changed elements stops
                // its IR (FS-GEN-37).
                if let Some(p) = refs.iter().find(|p| {
                    self.person_rung(p) == Some(Rung::Seed)
                        && self.advice.iter().any(|a| a.unit == p.unit.id)
                }) {
                    return Ok(Some(Stop::Waiting(escalation(ir, &p.unit.path, "outside"))));
                }
                return Ok(None);
            }
            Checked::Cancelled => return Err(ImplementError::Cancelled),
            Checked::Tool(d) => return Ok(Some(Stop::Tool(*d))),
            Checked::Failed(f) => f,
        };
        if check::outside_units(&checked, &subject) {
            let files: BTreeSet<String> = checked
                .problems
                .iter()
                .filter_map(|p| p.file.clone())
                .collect();
            return Ok(Some(Stop::Waiting(
                Diagnostic::error(RuleId::new("gen/outside-units"))
                    .with("ir", ir)
                    .with("stage", checked.stage.name())
                    .with("files", files.into_iter().collect::<Vec<_>>().join(", ")),
            )));
        }
        self.repair(ir, &subject, checked)
    }

    /// The rung of `p` when it is a person unit whose key changed (FS-GEN-37).
    fn person_rung(&self, p: &Planned) -> Option<Rung> {
        if p.state != State::NeedsRevalidation {
            return None;
        }
        self.plan
            .lock
            .as_ref()?
            .files
            .get(&p.unit.path)
            .filter(|e| e.origin == Origin::Person)
            .and_then(|e| e.rung)
    }

    /// A failed check with person units among `units` (FS-GEN-37): each `unit` escalates with
    /// `contract`, its proposal written by the implementer from the person's bytes under
    /// `.sherpa/units/<target>/proposals/`; each seed is written again from its bytes.
    fn person_failed(
        &mut self,
        ir: &str,
        units: &[&Planned],
    ) -> Result<Option<Stop>, ImplementError> {
        let mut escalated: Option<Stop> = None;
        for p in units {
            match self.person_rung(p) {
                Some(Rung::Unit) => {
                    let previous = self.read_body(p);
                    let reply = self.g.implementer.write(&self.request(p, previous))?;
                    if let Answer::Body(b) = reply.answer {
                        let at = self.g.root.join(super::person::proposal_path(
                            &self.plan.target,
                            &p.unit.path,
                        ));
                        if let Some(parent) = at.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        // A proposal is advice for a person: a failed write leaves the
                        // question without it, never the IR without its stop.
                        let _ = std::fs::write(&at, b);
                    }
                    if escalated.is_none() {
                        escalated = Some(Stop::Waiting(escalation(ir, &p.unit.path, "contract")));
                    }
                }
                Some(Rung::Seed) => {
                    let previous = self.read_body(p);
                    if let Some(gap) = self.first_writing(ir, p, previous)? {
                        return Ok(Some(Stop::Waiting(gap)));
                    }
                }
                None => {}
            }
        }
        Ok(escalated)
    }

    /// The repair loop (FS-GEN-31, FS-GEN-32).
    fn repair(
        &mut self,
        ir: &str,
        subject: &Subject,
        first: Failure,
    ) -> Result<Option<Stop>, ImplementError> {
        let writable: Vec<String> = subject.units.iter().map(|u| u.path.clone()).collect();
        let mut failure = first;
        let mut attempt = 0;
        let tiers = [
            (
                self.g.implementer,
                self.g.limits.implementer_attempts,
                Came::Repair,
            ),
            (
                self.g.escalation,
                self.g.limits.escalation_attempts,
                Came::Escalation,
            ),
        ];
        for (who, attempts, came) in tiers {
            let mut left = attempts;
            while left > 0 {
                if self.g.cancel.is_cancelled() {
                    return Err(ImplementError::Cancelled);
                }
                let brief = Brief {
                    ir: ir.to_owned(),
                    failure: failure.clone(),
                    writable: writable.clone(),
                    attempt: attempt + 1,
                    cold: self.cold,
                };
                let checker = self.checker();
                let target_dir = self.target_dir();
                let mut session = Session {
                    checker: &checker,
                    subject,
                    dir: &target_dir,
                    writable: &writable,
                    attempts: left,
                    turns: self.g.limits.turns,
                    used: 0,
                    written: BTreeSet::new(),
                    last: None,
                    ended: None,
                };
                let provenance = who.repair(&brief, &mut session)?;
                if session.used == 0 && session.ended.is_none() {
                    session.used = 1;
                    session.last = Some(checker.check(subject));
                }
                let used = session.used.min(left);
                left -= used;
                attempt += used;
                let written = std::mem::take(&mut session.written);
                let ended = session.ended.take();
                let last = session.last.take();
                drop(checker);
                self.keep_repaired(&written, &provenance, came, attempt);
                match ended {
                    Some(Ended::SpecGap { element, words }) => {
                        return Ok(Some(Stop::Waiting(spec_gap(ir, &element, &words))));
                    }
                    Some(Ended::TestDefect { test, words }) => {
                        return Ok(Some(Stop::Waiting(
                            Diagnostic::error(RuleId::new("gen/test-defect"))
                                .with("ir", ir)
                                .with("test", test)
                                .with("words", words),
                        )));
                    }
                    _ => {}
                }
                match last {
                    Some(Checked::Passed) => {
                        self.passed(subject);
                        return Ok(None);
                    }
                    Some(Checked::Cancelled) => return Err(ImplementError::Cancelled),
                    Some(Checked::Tool(d)) => return Ok(Some(Stop::Tool(*d))),
                    Some(Checked::Failed(f)) => failure = f,
                    None => {}
                }
            }
        }
        let units: Vec<&str> = subject.units.iter().map(|u| u.id.as_str()).collect();
        Ok(Some(Stop::Waiting(
            Diagnostic::error(RuleId::new("model/bound-reached"))
                .with("loop", "implementer")
                .with("ir", ir)
                .with("stage", failure.stage.name())
                .with("units", units.join(", ")),
        )))
    }

    /// Keeps the bodies a repair session wrote, with the attempt count they took.
    fn keep_repaired(
        &mut self,
        written: &BTreeSet<String>,
        provenance: &Provenance,
        came: Came,
        attempt: u32,
    ) {
        for path in written {
            if let Some(p) = self.plan.units.iter().find(|p| &p.unit.path == path)
                && let Some(b) = self.read_body(p)
            {
                let mut prov = provenance.clone();
                prov.repairs = attempt;
                self.bodies.written.insert(
                    path.clone(),
                    Written {
                        body: b,
                        provenance: prov,
                    },
                );
                self.bodies.came.insert(path.clone(), (came, attempt));
            }
        }
    }

    /// The regions of `now` that differ from `before` although their element did not change
    /// between the version the lock names and the plan's (FS-GEN-34).
    fn minimal_diff(&self, p: &Planned, before: &str, now: &str) -> Vec<Advice> {
        let Ok(mark) = regex::Regex::new(&self.g.pack.manifest.read.mark) else {
            return Vec::new();
        };
        let Some((ir, version)) = &p.unit.ir else {
            return Vec::new();
        };
        let old_version = self
            .plan
            .lock
            .as_ref()
            .and_then(|l| l.files.get(&p.unit.path))
            .and_then(|e| e.version.as_deref())
            .and_then(|v| v.parse().ok());
        let new_version = version.parse().ok();
        let (Some(ov), Some(nv)) = (old_version, new_version) else {
            return Vec::new();
        };
        let (Some(old), Some(new)) = (self.g.snapshot.at(ir, ov), self.g.snapshot.at(ir, nv))
        else {
            return Vec::new();
        };
        let (was, is) = (regions(&mark, before), regions(&mark, now));
        is.iter()
            .filter(|(id, text)| was.get(*id).is_some_and(|w| w != *text))
            .filter(|(id, _)| element_of(&old.data, id) == element_of(&new.data, id))
            .map(|(id, _)| Advice {
                unit: p.unit.id.clone(),
                element: id.clone(),
            })
            .collect()
    }

    /// After an IR's check passed: the bodies as they stand (a formatter may have changed them)
    /// enter the unit cache under the keys they are now validated under (FS-GEN-23).
    fn passed(&mut self, subject: &Subject) {
        for u in &subject.units {
            let Some(p) = self.plan.units.iter().find(|p| p.unit.path == u.path) else {
                continue;
            };
            let Some(b) = self.read_body(p) else { continue };
            if let Some(before) = self.previous.get(&u.path) {
                let advice = self.minimal_diff(p, before, &b);
                self.advice.extend(advice);
            }
            if let Some(w) = self.bodies.written.get_mut(&u.path) {
                w.body.clone_from(&b);
                // The cache is a machine file: a failed write only costs a call later.
                if !self.cold {
                    let _ = cache::store(self.g.root, p.key, &b, &w.provenance);
                }
            }
        }
    }
}

/// The escalation of the person unit at `path` of `ir` (FS-GEN-37): `contract`, `outside` or
/// `gone`.
fn escalation(ir: &str, path: &str, kind: &str) -> Diagnostic {
    Diagnostic::error(RuleId::new(ESCALATION))
        .with("ir", ir.to_owned())
        .with("path", path.to_owned())
        .with("kind", kind.to_owned())
}

/// The escalation of a person unit (FS-GEN-37, exit 3).
pub const ESCALATION: &str = "gen/escalation";

/// Why an IR stopped.
enum Stop {
    /// A person must act (exit 3).
    Waiting(Diagnostic),
    /// A tool failed (exit 1).
    Tool(Diagnostic),
}

/// The tools of one repair session, enforced by the engine (FS-GEN-31).
struct Session<'s, 'c> {
    checker: &'s Checker<'c>,
    subject: &'s Subject,
    dir: &'s Path,
    writable: &'s [String],
    attempts: u32,
    turns: u32,
    used: u32,
    written: BTreeSet<String>,
    last: Option<Checked>,
    ended: Option<Ended>,
}

impl Session<'_, '_> {
    fn turn(&mut self) -> Result<(), Refused> {
        if self.ended.is_some() {
            return Err(Refused {
                reason: "the session has ended".to_owned(),
            });
        }
        if self.turns == 0 {
            return Err(Refused {
                reason: "no turn left".to_owned(),
            });
        }
        self.turns -= 1;
        Ok(())
    }

    fn inside(path: &str) -> bool {
        !path.is_empty()
            && !path.starts_with('/')
            && !path.split('/').any(|c| c == ".." || c.is_empty())
    }
}

impl Tools for Session<'_, '_> {
    fn read(&mut self, path: &str) -> Result<String, Refused> {
        self.turn()?;
        if !Self::inside(path) {
            return Err(Refused {
                reason: format!("{path} is not in the tree"),
            });
        }
        std::fs::read_to_string(self.dir.join(path)).map_err(|e| Refused {
            reason: format!("{path}: {e}"),
        })
    }

    fn write(&mut self, path: &str, body: &str) -> Result<(), Refused> {
        self.turn()?;
        let Some(u) = self.subject.units.iter().find(|u| u.path == path) else {
            return Err(Refused {
                reason: format!("{path} is not a model unit of {}", self.subject.id),
            });
        };
        if !self.writable.iter().any(|w| w == path) {
            return Err(Refused {
                reason: format!("{path} is not writable"),
            });
        }
        let text = u
            .header
            .as_ref()
            .map_or_else(|| body.to_owned(), |h| format!("{h}\n{body}"));
        std::fs::write(self.dir.join(path), text).map_err(|e| Refused {
            reason: format!("{path}: {e}"),
        })?;
        self.written.insert(path.to_owned());
        Ok(())
    }

    fn check(&mut self) -> Result<Checked, Refused> {
        self.turn()?;
        if self.used >= self.attempts {
            return Err(Refused {
                reason: "no attempt left".to_owned(),
            });
        }
        self.used += 1;
        let c = self.checker.check(self.subject);
        self.last = Some(c.clone());
        Ok(c)
    }

    fn spec_gap(&mut self, element: &str, words: &str) {
        self.ended = Some(Ended::SpecGap {
            element: element.to_owned(),
            words: words.to_owned(),
        });
    }

    fn test_defect(&mut self, test: &str, words: &str) {
        self.ended = Some(Ended::TestDefect {
            test: test.to_owned(),
            words: words.to_owned(),
        });
    }
}

fn program_came(p: &Planned) -> Option<Came> {
    match p.state {
        State::Current => None,
        _ if p.unit.decl.writer == Writer::Model => None,
        _ => Some(Came::Program),
    }
}

/// The bodies the staging copy starts from (FS-GEN-21): each model unit to write stands as its
/// stub, the others keep their bytes.
fn first_bodies(g: &Generation<'_>, plan: &Plan) -> BTreeMap<String, Written> {
    let mut first = BTreeMap::new();
    for p in &plan.units {
        if p.unit.decl.writer != Writer::Model {
            continue;
        }
        let kept = (!needs_writing(p.state))
            .then(|| {
                let bytes = std::fs::read(
                    super::plan::target_root(g.root, &plan.target).join(&p.unit.path),
                )
                .ok()?;
                String::from_utf8(body(&bytes, has_header(g.pack, &p.unit)).to_vec()).ok()
            })
            .flatten();
        let text = kept.unwrap_or_else(|| p.stub.clone().unwrap_or_default());
        let provenance = plan
            .lock
            .as_ref()
            .and_then(|l| l.files.get(&p.unit.path))
            .and_then(|e| e.provenance.clone())
            .unwrap_or_else(super::implement::engine_provenance);
        first.insert(
            p.unit.path.clone(),
            Written {
                body: text,
                provenance,
            },
        );
    }
    first
}

/// Every IR file of the plan generated in order; the IR files that stopped, by ID.
fn run_files(run: &mut Run<'_, '_>, report: &mut Report) -> Result<BTreeMap<String, Stop>, ()> {
    let g = run.g;
    let mut stopped: BTreeMap<String, Stop> = BTreeMap::new();
    for ir in frozen_view(g.snapshot).order() {
        let units = run.units_of(&ir);
        let Some(version) = units
            .first()
            .and_then(|p| p.unit.ir.as_ref().map(|(_, v)| v.clone()))
        else {
            continue;
        };
        if units
            .iter()
            .all(|p| matches!(p.state, State::Current | State::Person | State::InChange))
        {
            report.files.insert(ir, IrOutcome::Unchanged);
            continue;
        }
        if let Some(because) = requires_of(g.snapshot, &ir).into_iter().find(|r| {
            stopped.contains_key(r)
                || matches!(report.files.get(r), Some(IrOutcome::Skipped { .. }))
        }) {
            report.files.insert(ir, IrOutcome::Skipped { because });
            continue;
        }
        let stop = match run.generate_ir(&ir, &version) {
            Err(ImplementError::Cancelled) => return Err(()),
            Err(ImplementError::Stopped(d)) => Some(Stop::Tool(*d)),
            Ok(stop) => stop,
        };
        match stop {
            None => {
                report.files.insert(ir, IrOutcome::Generated);
            }
            Some(stop) => {
                let rule = match &stop {
                    Stop::Waiting(d) | Stop::Tool(d) => d.rule.as_str().to_owned(),
                };
                report.files.insert(ir.clone(), IrOutcome::Stopped { rule });
                stopped.insert(ir, stop);
            }
        }
    }
    Ok(stopped)
}

/// The report's unit lines: each unit that changed, then each removal.
fn unit_lines(run: &Run<'_, '_>) -> Vec<UnitLine> {
    let mut out = Vec::new();
    for p in &run.plan.units {
        let came = run
            .bodies
            .came
            .get(&p.unit.path)
            .copied()
            .or_else(|| program_came(p).map(|c| (c, 0)));
        if let Some((came, attempts)) = came {
            let model = run
                .bodies
                .written
                .get(&p.unit.path)
                .filter(|_| p.unit.decl.writer == Writer::Model)
                .map_or_else(String::new, |w| w.provenance.model.clone());
            out.push(UnitLine {
                unit: p.unit.id.clone(),
                path: p.unit.path.clone(),
                before: p.state,
                came,
                attempts,
                model,
            });
        }
    }
    for s in &run.plan.removals {
        out.push(UnitLine {
            unit: String::new(),
            path: s.path.clone(),
            before: s.state,
            came: Came::Removed,
            attempts: 0,
            model: String::new(),
        });
    }
    out
}

/// Applies an unchanged plan: headers only restamped (FS-GEN-22).
fn unchanged(g: &Generation<'_>, plan: &Plan) -> Result<Outcome, GenerateError> {
    let changes = write::changes(g.root, plan, g.pack, &BTreeMap::new())?;
    if !changes.is_empty() {
        sherpa_store::apply(g.root, &changes).map_err(write::WriteError::from)?;
    }
    let files = frozen_view(g.snapshot)
        .order()
        .into_iter()
        .map(|ir| (ir, IrOutcome::Unchanged))
        .collect();
    Ok(Outcome::Applied(Report {
        target: plan.target.clone(),
        files,
        units: Vec::new(),
        advice: Vec::new(),
    }))
}

/// Runs `generate` on `target` (FS-GEN-20): nothing is applied unless every IR file is complete.
///
/// # Errors
///
/// [`GenerateError`] when the plan is refused or the project cannot be read or written.
pub fn generate(g: &Generation<'_>, target: &str) -> Result<Outcome, GenerateError> {
    // 08 FS-FLOW-39: the files an open code flow holds are `in-change`, left as they are.
    let mut settings = g.settings.clone();
    settings
        .declared
        .extend(crate::flow::code::declared(g.root, target, None));
    let plan = plan(g.root, g.snapshot, target, g.pack, &settings);
    if plan.refused() {
        return Err(GenerateError::Refused(plan.diagnostics));
    }
    // FS-GEN-37: a person unit the plan no longer has escalates with `gone`.
    let gone: Vec<Diagnostic> = plan
        .removals
        .iter()
        .filter_map(|s| {
            let e = plan.lock.as_ref()?.files.get(&s.path)?;
            (e.origin == Origin::Person)
                .then(|| escalation(e.ir.as_deref().unwrap_or_default(), &s.path, "gone"))
        })
        .collect();
    if !gone.is_empty() {
        return Ok(Outcome::Waiting(
            Report {
                target: target.to_owned(),
                files: BTreeMap::new(),
                units: Vec::new(),
                advice: Vec::new(),
            },
            gone,
        ));
    }
    if plan.removals.is_empty()
        && plan
            .units
            .iter()
            .all(|p| matches!(p.state, State::Current | State::Person | State::InChange))
    {
        return unchanged(g, &plan);
    }
    let stage = staging(g.root, target)?;
    let first = first_bodies(g, &plan);
    write::commit(&stage, &plan, g.pack, &first)?;
    let mut run = Run {
        g,
        plan: &plan,
        stage: stage.clone(),
        roots: Roots::of(&stage, target),
        bodies: Bodies {
            written: first,
            came: BTreeMap::new(),
        },
        cold: false,
        previous: BTreeMap::new(),
        advice: Vec::new(),
    };
    let mut report = Report {
        target: target.to_owned(),
        files: BTreeMap::new(),
        units: Vec::new(),
        advice: Vec::new(),
    };
    let stopped = run_files(&mut run, &mut report);
    report.units = unit_lines(&run);
    report.advice = std::mem::take(&mut run.advice);
    // The staging copy is a machine folder: a failed removal is cleaned at the next run.
    let _ = std::fs::remove_dir_all(&stage);
    let Ok(stopped) = stopped else {
        return Ok(Outcome::Cancelled);
    };
    if !stopped.is_empty() {
        let tool = stopped.values().any(|s| matches!(s, Stop::Tool(_)));
        let diagnostics: Vec<Diagnostic> = stopped
            .into_values()
            .map(|s| match s {
                Stop::Waiting(d) | Stop::Tool(d) => d,
            })
            .collect();
        return Ok(if tool {
            Outcome::Failed(report, diagnostics)
        } else {
            Outcome::Waiting(report, diagnostics)
        });
    }
    let (mut changes, lock) = write::changes_and_lock(g.root, &plan, g.pack, &run.bodies.written)?;
    changes.extend(person_changes(g.root, target, &lock)?);
    let value = serde_json::to_value(&report).map_err(|e| GenerateError::Report(e.to_string()))?;
    let yaml = sherpa_text::to_yaml(&value).map_err(|e| GenerateError::Report(e.to_string()))?;
    changes.push(sherpa_store::Change::write(
        report_path(target),
        yaml.into_bytes(),
    ));
    sherpa_store::apply(g.root, &changes).map_err(write::WriteError::from)?;
    Ok(Outcome::Applied(report))
}

/// What a generation that applies changes in the units record (FS-GEN-37): a person unit whose
/// check passed under a new key is renewed, one whose bytes are the engine's now (a seed that gave
/// way) is retired with its canonical copy.
fn person_changes(
    root: &Path,
    target: &str,
    lock: &super::lock::Lock,
) -> Result<Vec<sherpa_store::Change>, GenerateError> {
    let Ok(Some(mut record)) = super::person::read(root, target) else {
        return Ok(Vec::new());
    };
    let before = record.clone();
    let mut out = Vec::new();
    let paths: Vec<String> = record.units.keys().cloned().collect();
    for path in paths {
        let entry = lock.files.get(&path);
        match entry {
            Some(e) if e.origin == Origin::Person => {
                if let Some(u) = record.units.get_mut(&path)
                    && u.key != e.validated_under
                {
                    u.key = e.validated_under;
                    u.renewed.push(e.validated_under);
                    u.version = e.version.clone().unwrap_or_default();
                    "current".clone_into(&mut u.status);
                }
            }
            _ => {
                if let Some(u) = record.units.remove(&path) {
                    record.retired.push(super::person::Retired {
                        path: path.clone(),
                        unit: u.unit,
                        why: "seed".to_owned(),
                        act: None,
                    });
                    out.push(sherpa_store::Change::remove(super::person::canonical_path(
                        target, &path,
                    )));
                }
            }
        }
    }
    if record != before {
        let text =
            super::person::text(&record).map_err(|e| GenerateError::Report(e.to_string()))?;
        out.push(sherpa_store::Change::write(
            super::person::record_path(target),
            text.into_bytes(),
        ));
    }
    Ok(out)
}

/// One IR file's result in cold generation (FS-GEN-39).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColdFile {
    /// Whether its check passed.
    pub passed: bool,
    /// The repair attempts it took.
    pub attempts: u32,
    /// The rule that stopped it, when it did not pass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
}

fn cold_run<'g, 'a>(
    g: &'g Generation<'a>,
    plan: &'g Plan,
    folder: &str,
) -> Result<Run<'g, 'a>, GenerateError> {
    let stage = staging(g.root, folder)?;
    let first = first_bodies(g, plan);
    write::commit(&stage, plan, g.pack, &first)?;
    Ok(Run {
        g,
        plan,
        stage: stage.clone(),
        roots: Roots::of(&stage, &plan.target),
        bodies: Bodies {
            written: first,
            came: BTreeMap::new(),
        },
        cold: true,
        previous: BTreeMap::new(),
        advice: Vec::new(),
    })
}

/// `generate.cold {target}` (FS-GEN-39): every model unit written again from the IR alone in a
/// copy that is thrown away, with no cache, no previous file and no reuse. Nothing of the project
/// changes; `None` when a person cancelled.
///
/// # Errors
///
/// [`GenerateError`] when the plan is refused or the copy cannot be made.
pub fn cold(
    g: &Generation<'_>,
    target: &str,
) -> Result<Option<BTreeMap<String, ColdFile>>, GenerateError> {
    let plan = plan(g.root, g.snapshot, target, g.pack, g.settings);
    if plan.refused() {
        return Err(GenerateError::Refused(plan.diagnostics));
    }
    let mut run = cold_run(g, &plan, &format!("cold-{target}"))?;
    let mut out = BTreeMap::new();
    for ir in frozen_view(g.snapshot).order() {
        let units = run.units_of(&ir);
        let Some(version) = units
            .first()
            .and_then(|p| p.unit.ir.as_ref().map(|(_, v)| v.clone()))
        else {
            continue;
        };
        if !units.iter().any(|p| p.unit.decl.writer == Writer::Model) {
            continue;
        }
        let paths: Vec<String> = units.iter().map(|p| p.unit.path.clone()).collect();
        let stop = match run.generate_ir(&ir, &version) {
            Err(ImplementError::Cancelled) => {
                let _ = std::fs::remove_dir_all(&run.stage);
                return Ok(None);
            }
            Err(ImplementError::Stopped(d)) => Some(d.rule.as_str().to_owned()),
            Ok(stop) => stop.map(|s| match s {
                Stop::Waiting(d) | Stop::Tool(d) => d.rule.as_str().to_owned(),
            }),
        };
        let attempts = paths
            .iter()
            .filter_map(|p| run.bodies.came.get(p).map(|(_, n)| *n))
            .max()
            .unwrap_or(0);
        out.insert(
            ir,
            ColdFile {
                passed: stop.is_none(),
                attempts,
                stopped: stop,
            },
        );
    }
    let _ = std::fs::remove_dir_all(&run.stage);
    Ok(Some(out))
}

/// One unit the cold proof chose, with why (FS-GEN-40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// The unit.
    pub unit: String,
    /// Why: `repairs: <n>`, `slice: <bytes>` or `named`.
    pub reason: String,
}

/// The cold proof's choice of `n` units on `plan` (FS-GEN-40), or the units a person named.
///
/// # Errors
///
/// `gen/cold/not-eligible` for a named unit whose declaration the pack does not mark.
pub fn choose(
    plan: &Plan,
    n: usize,
    named: Option<&[String]>,
) -> Result<Vec<Choice>, Box<Diagnostic>> {
    let eligible: Vec<&Planned> = plan
        .units
        .iter()
        .filter(|p| p.unit.decl.writer == Writer::Model && p.unit.decl.cold)
        .collect();
    if let Some(named) = named {
        return named
            .iter()
            .map(|u| {
                if eligible.iter().any(|p| &p.unit.id == u) {
                    Ok(Choice {
                        unit: u.clone(),
                        reason: "named".to_owned(),
                    })
                } else {
                    Err(Box::new(
                        Diagnostic::error(RuleId::new("gen/cold/not-eligible")).with("unit", u),
                    ))
                }
            })
            .collect();
    }
    let repairs = |p: &Planned| {
        plan.lock
            .as_ref()
            .and_then(|l| l.files.get(&p.unit.path))
            .and_then(|e| e.provenance.as_ref())
            .map_or(0, |pr| pr.repairs)
    };
    let length = |p: &Planned| {
        p.slice
            .as_ref()
            .and_then(|s| sherpa_base::to_canonical_bytes(s).ok())
            .map_or(0, |b| b.len())
    };
    let mut ranked: Vec<(u32, usize, &Planned)> = eligible
        .into_iter()
        .map(|p| (repairs(p), length(p), p))
        .collect();
    ranked.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then(a.2.unit.id.cmp(&b.2.unit.id))
    });
    Ok(ranked
        .into_iter()
        .take(n)
        .map(|(r, l, p)| Choice {
            unit: p.unit.id.clone(),
            reason: if r > 0 {
                format!("repairs: {r}")
            } else {
                format!("slice: {l}")
            },
        })
        .collect())
}

/// One chosen unit's result in one run of the cold proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProofUnit {
    /// The unit.
    pub unit: String,
    /// Whether its IR's check passed.
    pub passed: bool,
    /// The stage that failed, or the rule that stopped it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
}

/// The cold proof's record (FS-GEN-41): no time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proof {
    /// The target.
    pub target: String,
    /// The choice, with its reasons.
    pub choice: Vec<Choice>,
    /// Each run's chosen units.
    pub runs: Vec<Vec<ProofUnit>>,
    /// Whether every run passed for every chosen unit.
    pub holds: bool,
}

/// The cold proof's report path.
#[must_use]
pub fn proof_path(target: &str) -> String {
    format!(".sherpa/reports/cold-proof-{target}.yaml")
}

/// One run of the cold proof: the chosen units written from nothing, one call each, no repair.
fn proof_run(
    g: &Generation<'_>,
    plan: &Plan,
    choice: &[Choice],
    folder: &str,
) -> Result<Option<Vec<ProofUnit>>, GenerateError> {
    let mut run = cold_run(g, plan, folder)?;
    let chosen: Vec<Planned> = plan
        .units
        .iter()
        .filter(|p| choice.iter().any(|c| c.unit == p.unit.id))
        .cloned()
        .collect();
    let mut stops: BTreeMap<String, String> = BTreeMap::new();
    for p in &chosen {
        let (ir, _) = p.unit.ir.clone().unwrap_or_default();
        match run.first_writing(&ir, p, None) {
            Err(ImplementError::Cancelled) => return Ok(None),
            Err(ImplementError::Stopped(d)) => {
                stops.insert(p.unit.id.clone(), d.rule.as_str().to_owned());
            }
            Ok(Some(d)) => {
                stops.insert(p.unit.id.clone(), d.rule.as_str().to_owned());
            }
            Ok(None) => {}
        }
    }
    let mut checked: BTreeMap<String, Option<String>> = BTreeMap::new();
    for p in &chosen {
        let (ir, version) = p.unit.ir.clone().unwrap_or_default();
        if checked.contains_key(&ir) {
            continue;
        }
        let units = run.units_of(&ir);
        let subject = run.subject(&ir, &version, &units);
        let failed = match run.checker().check(&subject) {
            Checked::Passed => None,
            Checked::Cancelled => return Ok(None),
            Checked::Failed(f) => Some(f.stage.name().to_owned()),
            Checked::Tool(d) => Some(d.rule.as_str().to_owned()),
        };
        checked.insert(ir, failed);
    }
    let _ = std::fs::remove_dir_all(&run.stage);
    Ok(Some(
        chosen
            .iter()
            .map(|p| {
                let ir = p.unit.ir.as_ref().map_or("", |(i, _)| i.as_str());
                let failed = stops
                    .get(&p.unit.id)
                    .cloned()
                    .or_else(|| checked.get(ir).cloned().flatten());
                ProofUnit {
                    unit: p.unit.id.clone(),
                    passed: failed.is_none(),
                    failed,
                }
            })
            .collect(),
    ))
}

/// `generate.coldProof {target, k, n | units}` (FS-GEN-41): `k` runs, each on a fresh copy; the
/// record is written to the project and nothing else changes. `None` when a person cancelled.
///
/// # Errors
///
/// [`GenerateError`] when the plan is refused, a named unit is not eligible, or the project
/// cannot be read or written.
pub fn cold_proof(
    g: &Generation<'_>,
    target: &str,
    k: usize,
    n: usize,
    named: Option<&[String]>,
) -> Result<Option<Proof>, GenerateError> {
    let plan = plan(g.root, g.snapshot, target, g.pack, g.settings);
    if plan.refused() {
        return Err(GenerateError::Refused(plan.diagnostics));
    }
    let choice = choose(&plan, n, named).map_err(|d| GenerateError::Refused(vec![*d]))?;
    let mut runs = Vec::new();
    for i in 0..k {
        match proof_run(g, &plan, &choice, &format!("cold-proof-{target}-{i}"))? {
            Some(r) => runs.push(r),
            None => return Ok(None),
        }
    }
    let holds = runs.iter().all(|r| r.iter().all(|u| u.passed));
    let proof = Proof {
        target: target.to_owned(),
        choice,
        runs,
        holds,
    };
    let value = serde_json::to_value(&proof).map_err(|e| GenerateError::Report(e.to_string()))?;
    let yaml = sherpa_text::to_yaml(&value).map_err(|e| GenerateError::Report(e.to_string()))?;
    sherpa_store::apply(
        g.root,
        &[sherpa_store::Change::write(
            proof_path(target),
            yaml.into_bytes(),
        )],
    )
    .map_err(write::WriteError::from)?;
    Ok(Some(proof))
}

/// The regions of `text` by the element their trace mark names: the lines after a mark up to the
/// next one.
fn regions(mark: &regex::Regex, text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    for line in text.lines() {
        if let Some(id) = mark.captures(line).and_then(|c| c.name("id")) {
            if let Some((k, v)) = current.take() {
                out.insert(k, v);
            }
            current = Some((id.as_str().to_owned(), String::new()));
        } else if let Some((_, v)) = current.as_mut() {
            v.push_str(line);
            v.push('\n');
        }
    }
    if let Some((k, v)) = current {
        out.insert(k, v);
    }
    out
}

/// The first object of `data` whose `id` is `id`.
fn element_of<'v>(data: &'v Value, id: &str) -> Option<&'v Value> {
    match data {
        Value::Object(m) => {
            if m.get("id").and_then(Value::as_str) == Some(id) {
                return Some(data);
            }
            m.values().find_map(|v| element_of(v, id))
        }
        Value::Array(a) => a.iter().find_map(|v| element_of(v, id)),
        _ => None,
    }
}
