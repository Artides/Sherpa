//! One run of the reference interpreter (FS-SEM-04…FS-SEM-21): use cases against a script of port
//! answers, screens with their machines, navigation, and the record of every step.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json};
use sherpa_base::Span;
use sherpa_expr::{Ty, TypePlace, Val, to_wire};
use sherpa_ir::IrFile;
use sherpa_ir::check::{Compiled, locate, lower_first};
use sherpa_ir::model::domain::TypeDef;
use sherpa_ir::model::feature::{
    ApplyStep, CallStep, Effect, Expect, FeatureBody, Node, Role, Route, RouteKind, Screen, Step,
};
use sherpa_ir::model::machine::{Protocol, State};
use sherpa_ir::model::port::Operation;
use sherpa_ir::project::Entry;
use sherpa_ir::report::join;

use sherpa_ir::model::composition::{CompositionBody, Scope};

use crate::program::{JourneyProgram, Program};
use crate::record::{
    Action, Call, ExitTaken, Failure, Message, MessageKind, Outcome, Record, ViewEntry,
};
use crate::values::{key_text, retype, text};

/// More events than this handled in one run fail it (FS-SEM-14).
pub const MAX_DISPATCHES: u32 = 1000;

/// Where a value comes from: a constant expression of the root file, by pointer, or a value.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueSource {
    /// The expression at this JSON Pointer of the root file, evaluated with no variables.
    Expr(String),
    /// A value, as the root names its types.
    Value(Val),
}

/// How a scripted call ends.
#[derive(Debug, Clone, PartialEq)]
pub enum Answered {
    /// It returns this value.
    Returns(ValueSource),
    /// It fails with this port error.
    Fails(String),
}

/// One answer of a script (FS-SEM-09).
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptAnswer {
    /// `alias.operation`.
    pub operation: String,
    /// The answer.
    pub answer: Answered,
    /// The pointers of the root's conditions on the call.
    pub expect: Vec<String>,
}

/// Where a run starts (FS-SEM-18).
#[derive(Debug, Clone, PartialEq)]
pub enum DriveStart {
    /// A navigation entry.
    Entry(String),
    /// A screen, with its parameter values.
    Screen {
        /// The screen.
        id: String,
        /// Its parameter values.
        with: Vec<(String, ValueSource)>,
    },
}

/// One step of a run.
#[derive(Debug, Clone, PartialEq)]
pub enum DriveStep<'p> {
    /// The person sends an event to the screen on top.
    Send {
        /// The event.
        event: String,
        /// Its arguments.
        with: Vec<(String, ValueSource)>,
    },
    /// An expectation, with the pointer of the scenario step that states it.
    Expect {
        /// What is expected.
        expect: &'p Expect,
        /// The step's pointer.
        at: String,
    },
    /// The person's system back, in a journey (FS-SEM-59).
    Back,
}

/// A change of a composition applied while its journeys run: the mutants of FS-SEM-61.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rewire {
    /// The link is gone: its exit leads nowhere.
    DropLink(String),
    /// The link leads to another entry (`alias.Entry`).
    RetargetLink(String, String),
    /// The app starts at another entry (`alias.Entry`).
    RetargetEntry(String),
}

/// What a run executes: a written scenario or a walk.
#[derive(Debug, Clone, PartialEq)]
pub struct Drive<'p> {
    /// The scenario's or walk's ID.
    pub name: String,
    /// The pointer of the scenario in the root file (elements of failures are under it).
    pub at: String,
    /// The start.
    pub start: DriveStart,
    /// The steps.
    pub steps: Vec<DriveStep<'p>>,
    /// The script.
    pub answers: Vec<ScriptAnswer>,
}

/// Draws an answer for a call the script has none left for (FS-SEM-30).
pub trait Drawer {
    /// An answer for a call of `operation` with `args` (named as the root names their types), or
    /// `None` when none can be drawn.
    fn draw(
        &mut self,
        prog: &Program<'_>,
        operation: &str,
        args: &[(String, Val)],
    ) -> Option<ScriptAnswer>;
}

/// What a run gives.
#[derive(Debug, Clone, PartialEq)]
pub struct RunResult {
    /// The records of the steps that completed.
    pub records: Vec<Record>,
    /// The failure, when the run failed.
    pub failure: Option<Failure>,
    /// The script, with every drawn answer.
    pub answers: Vec<ScriptAnswer>,
    /// The messages, when sequence data was asked for.
    pub messages: Vec<Message>,
}

impl RunResult {
    /// Whether the run passed.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.failure.is_none()
    }
}

/// Runs `drive` on `prog`, a feature. `drawer` draws answers past the script's end; `trace` asks for
/// the messages of sequence data.
#[must_use]
pub fn run<'p>(
    prog: &Program<'p>,
    drive: &Drive<'p>,
    drawer: Option<&mut dyn Drawer>,
    trace: bool,
) -> RunResult {
    let Some(body) = prog.feature() else {
        return RunResult {
            records: Vec::new(),
            failure: Some(Failure {
                step: 0,
                kind: "sem/internal".into(),
                element: format!("{}#", prog.id()),
                span: None,
            }),
            answers: drive.answers.clone(),
            messages: Vec::new(),
        };
    };
    let runner = Runner {
        prog: *prog,
        body,
        script: *prog,
        journey: None,
        cur: 0,
        segment: 0,
        exits: Vec::new(),
        name: drive.name.clone(),
        stack: Vec::new(),
        next: 0,
        answers: drive.answers.clone(),
        used: 0,
        drawer,
        protocols: BTreeMap::new(),
        calls: Vec::new(),
        dispatches: 0,
        step: 0,
        messages: trace.then(Vec::new),
    };
    runner.finish(drive)
}

/// Runs the journey `drive` on `jp` (FS-SEM-59), with the composition changed by `rewire` when
/// given (FS-SEM-61).
#[must_use]
pub fn run_journey<'p>(
    jp: &JourneyProgram<'p>,
    drive: &Drive<'p>,
    rewire: Option<&Rewire>,
) -> RunResult {
    let internal = |element: String| RunResult {
        records: Vec::new(),
        failure: Some(Failure {
            step: 0,
            kind: "sem/internal".into(),
            element,
            span: None,
        }),
        answers: drive.answers.clone(),
        messages: Vec::new(),
    };
    let Some(comp) = jp.body() else {
        return internal(format!("{}#", jp.composition.id()));
    };
    let mut parts = Vec::new();
    for (alias, prog) in &jp.features {
        let Some(body) = prog.feature() else {
            return internal(format!("{}#", prog.id()));
        };
        parts.push(Part {
            alias: alias.clone(),
            prog: *prog,
            body,
            ports: ports_of(&jp.composition, prog),
        });
    }
    let Some(first) = parts.first() else {
        return internal(format!("{}#", jp.composition.id()));
    };
    let scopes = comp
        .wiring
        .iter()
        .map(|w| (w.port.clone(), w.scope))
        .collect();
    let mut runner = Runner {
        prog: first.prog,
        body: first.body,
        script: jp.composition,
        journey: None,
        cur: 0,
        segment: 0,
        exits: Vec::new(),
        name: drive.name.clone(),
        stack: Vec::new(),
        next: 0,
        answers: drive.answers.clone(),
        used: 0,
        drawer: None,
        protocols: BTreeMap::new(),
        calls: Vec::new(),
        dispatches: 0,
        step: 0,
        messages: None,
    };
    runner.journey = Some(Journey {
        comp,
        parts,
        scopes,
        segments: 0,
        rewire,
    });
    runner.finish(drive)
}

/// For each port alias of the feature `prog`, the composition alias that requires the same port.
fn ports_of(comp: &Program<'_>, prog: &Program<'_>) -> BTreeMap<String, String> {
    let ir_of = |p: &Program<'_>, alias: &str| {
        p.root
            .typing
            .provider(alias)
            .map(|e| e.ir.header().id.clone())
    };
    let mine = &prog.entry().ir.header().requires;
    let theirs = &comp.entry().ir.header().requires;
    mine.iter()
        .filter_map(|r| {
            let id = ir_of(prog, &r.alias)?;
            let other = theirs
                .iter()
                .find(|t| ir_of(comp, &t.alias).as_deref() == Some(id.as_str()))?;
            Some((r.alias.clone(), other.alias.clone()))
        })
        .collect()
}

/// A failure before its step is known.
#[derive(Debug, Clone)]
struct Fault {
    kind: String,
    element: String,
    span: Option<Span>,
}

impl Fault {
    fn new(kind: &str, element: String) -> Self {
        Self {
            kind: kind.to_owned(),
            element,
            span: None,
        }
    }
}

/// An open screen.
#[derive(Debug, Clone)]
struct Instance {
    id: u32,
    /// The composed feature it belongs to (0 in a feature's own run).
    feature: usize,
    /// The segment it was opened in (FS-SEM-59).
    segment: u32,
    screen: usize,
    params: Vec<(String, Val)>,
    state: String,
    fields: Vec<(String, Val)>,
}

/// How a use case ended.
enum Ended {
    Value(Val),
    Error(String),
}

/// A `run` effect with its arguments computed.
struct RunEffect<'p> {
    index: usize,
    args: Vars,
    on_success: Option<&'p str>,
    on_failure: Option<&'p str>,
    at: String,
}

/// A `navigate` effect with its values computed.
struct Navigation<'p> {
    route: &'p Route,
    index: usize,
    params: Vars,
    arrive: Vars,
}

/// An `exit` effect with its arguments computed.
struct Leaving<'p> {
    exit: &'p sherpa_ir::model::feature::Exit,
    args: Vars,
    at: String,
}

/// An effect with its arguments computed.
enum Resolved<'p> {
    Run(RunEffect<'p>),
    Navigate(Navigation<'p>),
    Exit(Leaving<'p>),
}

/// A composed feature in a journey.
struct Part<'p> {
    alias: String,
    prog: Program<'p>,
    body: &'p FeatureBody,
    /// The composition's alias for each of its port aliases.
    ports: BTreeMap<String, String>,
}

/// What a journey adds to a run (FS-SEM-59).
struct Journey<'p, 'r> {
    comp: &'p CompositionBody,
    parts: Vec<Part<'p>>,
    /// The scope of each wired port, by the composition's alias.
    scopes: BTreeMap<String, Scope>,
    segments: u32,
    rewire: Option<&'r Rewire>,
}

/// The context a runner works in, saved across a switch.
type Saved<'p> = (Program<'p>, &'p FeatureBody, usize, u32);

/// A port operation a call reaches.
struct PortOp<'p, 'o> {
    op: &'p Operation,
    port: &'p Entry,
    file: &'p Compiled<'p>,
    protocol: &'p Protocol,
    alias: &'o str,
    op_at: String,
}

type Vars = Vec<(String, Val)>;

struct Runner<'r, 'p, 'd> {
    /// The feature being worked on.
    prog: Program<'p>,
    body: &'p FeatureBody,
    /// The file whose drive runs: its pointers are read there.
    script: Program<'p>,
    journey: Option<Journey<'p, 'r>>,
    /// The composed feature being worked on, and the segment.
    cur: usize,
    segment: u32,
    exits: Vec<ExitTaken>,
    name: String,
    stack: Vec<Instance>,
    next: u32,
    answers: Vec<ScriptAnswer>,
    used: usize,
    drawer: Option<&'d mut dyn Drawer>,
    /// The state of each required port's protocol machine, by alias (FS-SEM-10).
    protocols: BTreeMap<String, String>,
    calls: Vec<Call>,
    dispatches: u32,
    step: usize,
    messages: Option<Vec<Message>>,
}

fn screen_line(id: &str) -> String {
    format!("screen:{id}")
}

fn use_case_line(id: &str) -> String {
    format!("useCase:{id}")
}

fn names(vars: &[(String, Val)]) -> Vec<&str> {
    let mut out: Vec<&str> = vars.iter().map(|(n, _)| n.as_str()).collect();
    out.sort_unstable();
    out
}

fn declared<'a>(fields: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut out: Vec<&str> = fields.collect();
    out.sort_unstable();
    out
}

fn is_terminal(states: &[State], state: &str) -> bool {
    states.iter().any(|s| s.meta.id == state && s.terminal)
}

impl<'p> Runner<'_, 'p, '_> {
    /// Runs `drive` and gives its result.
    fn finish(mut self, drive: &Drive<'p>) -> RunResult {
        let mut records = Vec::new();
        let failure = self.drive(drive, &mut records).err().map(|f| Failure {
            step: self.step,
            kind: f.kind,
            element: f.element,
            span: f.span,
        });
        RunResult {
            records,
            failure,
            answers: self.answers,
            messages: self.messages.unwrap_or_default(),
        }
    }

    // --- Helpers ---

    fn el(&self, pointer: &str) -> String {
        format!("{}#{pointer}", self.prog.id())
    }

    /// An element of the file whose drive runs.
    fn el_script(&self, pointer: &str) -> String {
        format!("{}#{pointer}", self.script.id())
    }

    /// Works on the composed feature `feature`, in `segment`; gives what to restore.
    fn switch(&mut self, feature: usize, segment: u32) -> Saved<'p> {
        let saved = (self.prog, self.body, self.cur, self.segment);
        if let Some(part) = self.journey.as_ref().and_then(|j| j.parts.get(feature)) {
            self.prog = part.prog;
            self.body = part.body;
        }
        self.cur = feature;
        self.segment = segment;
        saved
    }

    fn restore(&mut self, saved: Saved<'p>) {
        (self.prog, self.body, self.cur, self.segment) = saved;
    }

    /// `alias.operation` as the script names it: in a journey, the composition's alias.
    fn script_operation(&self, operation: &str) -> String {
        let Some(part) = self.journey.as_ref().and_then(|j| j.parts.get(self.cur)) else {
            return operation.to_owned();
        };
        match operation.split_once('.') {
            Some((alias, op)) => match part.ports.get(alias) {
                Some(theirs) => format!("{theirs}.{op}"),
                None => operation.to_owned(),
            },
            None => operation.to_owned(),
        }
    }

    /// Whose protocol state a call of the port `alias` moves (FS-SEM-10, FS-SEM-60).
    fn protocol_key(&self, alias: &str) -> String {
        let Some(j) = &self.journey else {
            return alias.to_owned();
        };
        let Some(theirs) = j.parts.get(self.cur).and_then(|p| p.ports.get(alias)) else {
            return alias.to_owned();
        };
        match j.scopes.get(theirs) {
            Some(Scope::Feature) => format!("{theirs}@{}", self.segment),
            _ => theirs.clone(),
        }
    }

    /// A screen's name in records: `alias.Screen` in a journey.
    fn screen_name(&self, inst: &Instance) -> String {
        match &self.journey {
            Some(j) => j.parts.get(inst.feature).map_or_else(String::new, |p| {
                format!("{}.{}", p.alias, p.body.screens[inst.screen].meta.id)
            }),
            None => self.screen(inst.screen).meta.id.clone(),
        }
    }

    fn internal(&self, pointer: &str) -> Fault {
        Fault::new("sem/internal", self.el(pointer))
    }

    /// Evaluates the expression at `pointer` of `file` with `vars`.
    fn eval_in(file: &Compiled<'_>, pointer: &str, vars: &[(String, Val)]) -> Result<Val, Fault> {
        let entry = file.typing.root();
        let element = format!("{}#{pointer}", entry.ir.header().id);
        let Some(checked) = file.exprs.get(pointer) else {
            return Err(Fault::new("sem/internal", element));
        };
        file.env.eval(checked, vars.iter().cloned()).map_err(|e| {
            let source = entry.data.pointer(pointer).and_then(Json::as_str);
            Fault {
                kind: e.kind.rule().to_owned(),
                element,
                span: source.and_then(|s| locate(entry, pointer, s, &e.span)),
            }
        })
    }

    fn eval(&self, pointer: &str, vars: &[(String, Val)]) -> Result<Val, Fault> {
        Self::eval_in(self.prog.root, pointer, vars)
    }

    fn holds_in(file: &Compiled<'_>, pointer: &str, vars: &[(String, Val)]) -> Result<bool, Fault> {
        match Self::eval_in(file, pointer, vars)? {
            Val::Bool(b) => Ok(b),
            _ => Err(Fault::new(
                "sem/internal",
                format!("{}#{pointer}", file.typing.root().ir.header().id),
            )),
        }
    }

    fn holds(&self, pointer: &str, vars: &[(String, Val)]) -> Result<bool, Fault> {
        Self::holds_in(self.prog.root, pointer, vars)
    }

    fn source(&self, source: &ValueSource) -> Result<Val, Fault> {
        match source {
            ValueSource::Expr(pointer) => Self::eval_in(self.script.root, pointer, &[]),
            ValueSource::Value(v) => Ok(v.clone()),
        }
    }

    fn local(&self, text: &str, place: TypePlace, pointer: &str) -> Result<Ty, Fault> {
        self.prog
            .root
            .typing
            .local(text, place)
            .ok_or_else(|| self.internal(pointer))
    }

    fn wire(&self, value: &Val, ty: &Ty, pointer: &str) -> Result<Json, Fault> {
        to_wire(value, ty, self.prog.root.env.schema())
            .map_err(|e| Fault::new(e.rule, self.el(pointer)))
    }

    fn message(
        &mut self,
        from: String,
        to: String,
        kind: MessageKind,
        label: Map<String, Json>,
        element: String,
    ) {
        let step = self.step;
        if let Some(messages) = &mut self.messages {
            let n = messages.len() + 1;
            messages.push(Message {
                id: format!("{}#{n}", self.name),
                n,
                from,
                to,
                kind,
                label,
                step,
                element,
            });
        }
    }

    fn tracing(&self) -> bool {
        self.messages.is_some()
    }

    /// Argument values in wire form, by the types of `fields` (feature texts).
    fn wired(
        &self,
        args: &[(String, Val)],
        fields: &[(String, &str)],
        owner: Option<&'p sherpa_ir::project::Entry>,
        pointer: &str,
    ) -> Result<Map<String, Json>, Fault> {
        let mut out = Map::new();
        for (name, value) in args {
            let Some((_, text)) = fields.iter().find(|(n, _)| n == name) else {
                return Err(self.internal(pointer));
            };
            let ty = match owner {
                Some(o) => self.prog.root.typing.ty(o, text, TypePlace::Value),
                None => self.prog.root.typing.local(text, TypePlace::Value),
            }
            .ok_or_else(|| self.internal(pointer))?;
            out.insert(name.clone(), self.wire(value, &ty, pointer)?);
        }
        Ok(out)
    }

    fn screen(&self, index: usize) -> &'p Screen {
        &self.body.screens[index]
    }

    fn screen_index(&self, id: &str) -> Option<usize> {
        self.body.screens.iter().position(|s| s.meta.id == id)
    }

    fn find(&self, id: u32) -> Option<usize> {
        self.stack.iter().position(|i| i.id == id)
    }

    // --- Screens ---

    /// The values a screen's derived values see: `state`, parameters and fields.
    fn derived_vars(inst: &Instance) -> Vars {
        std::iter::once(("state".to_owned(), Val::String(inst.state.clone())))
            .chain(inst.params.iter().cloned())
            .chain(inst.fields.iter().cloned())
            .collect()
    }

    /// Every derived value, computed now (FS-SEM-12).
    fn derived(&self, inst: &Instance) -> Result<Vars, Fault> {
        let s = self.screen(inst.screen);
        let vars = Self::derived_vars(inst);
        let base = join(&join("/screens", inst.screen), "derived");
        s.derived
            .iter()
            .enumerate()
            .map(|(j, d)| {
                Ok((
                    d.meta.id.clone(),
                    self.eval(&join(&join(&base, j), "expr"), &vars)?,
                ))
            })
            .collect()
    }

    /// What a node, an effect or a guard sees: `state`, parameters, fields and derived values.
    fn full_vars(&self, inst: &Instance) -> Result<Vars, Fault> {
        let mut vars = Self::derived_vars(inst);
        vars.extend(self.derived(inst)?);
        Ok(vars)
    }

    /// Opens screen `id` with `params` (FS-SEM-11); returns the instance's ID.
    fn open(&mut self, id: &str, params: Vars, element: String) -> Result<u32, Fault> {
        let Some(index) = self.screen_index(id) else {
            return Err(Fault::new("sem/internal", element));
        };
        let s = self.screen(index);
        if names(&params) != declared(s.params.iter().map(|p| p.meta.id.as_str())) {
            return Err(Fault::new("sem/arguments", element));
        }
        let mut fields = Vec::new();
        let base = join(&join("/screens", index), "fields");
        for (j, f) in s.fields.iter().enumerate() {
            let v = self.eval(&join(&join(&base, j), "initial"), &params)?;
            fields.push((f.meta.id.clone(), v));
        }
        self.next += 1;
        let inst = Instance {
            id: self.next,
            feature: self.cur,
            segment: self.segment,
            screen: index,
            params,
            state: s.machine.initial.clone(),
            fields,
        };
        let inst_id = inst.id;
        self.stack.push(inst);
        self.entry(inst_id)?;
        Ok(inst_id)
    }

    /// Runs the entry effects of the current state of an instance.
    fn entry(&mut self, inst_id: u32) -> Result<(), Fault> {
        let Some(pos) = self.find(inst_id) else {
            return Ok(());
        };
        let inst = self.stack[pos].clone();
        let s = self.screen(inst.screen);
        let Some((k, state)) = s
            .machine
            .states
            .iter()
            .enumerate()
            .find(|(_, st)| st.meta.id == inst.state)
        else {
            return Err(self.internal(&join("/screens", inst.screen)));
        };
        if state.entry.is_empty() {
            return Ok(());
        }
        let vars = self.full_vars(&inst)?;
        let base = join(
            &join(
                &join(&join(&join("/screens", inst.screen), "machine"), "states"),
                k,
            ),
            "entry",
        );
        let resolved = self.resolve(&state.entry, &base, &vars)?;
        for r in resolved {
            self.perform(inst_id, inst.screen, r)?;
        }
        Ok(())
    }

    /// Computes the arguments of effects from `vars` (FS-SEM-13).
    fn resolve(
        &self,
        effects: &'p [Effect],
        base: &str,
        vars: &[(String, Val)],
    ) -> Result<Vec<Resolved<'p>>, Fault> {
        let mut out = Vec::new();
        for (m, effect) in effects.iter().enumerate() {
            let at = join(base, m);
            match effect {
                Effect::Run(run) => {
                    let Some(index) = self
                        .body
                        .use_cases
                        .iter()
                        .position(|u| u.meta.id == run.use_case)
                    else {
                        return Err(self.internal(&at));
                    };
                    let with = join(&join(&at, "run"), "with");
                    let mut args = Vec::new();
                    for k in run.with.keys() {
                        args.push((k.clone(), self.eval(&join(&with, k), vars)?));
                    }
                    out.push(Resolved::Run(RunEffect {
                        index,
                        args,
                        on_success: run.on_success.as_deref(),
                        on_failure: run.on_failure.as_deref(),
                        at,
                    }));
                }
                Effect::Navigate(route) => {
                    let Some((index, route)) = self
                        .body
                        .navigation
                        .routes
                        .iter()
                        .enumerate()
                        .find(|(_, r)| &r.meta.id == route)
                    else {
                        return Err(self.internal(&at));
                    };
                    let rp = join("/navigation/routes", index);
                    let mut params = Vec::new();
                    for k in route.params.keys() {
                        params.push((k.clone(), self.eval(&join(&join(&rp, "params"), k), vars)?));
                    }
                    let mut arrive = Vec::new();
                    if let Some(send) = &route.on_arrive {
                        for k in send.with.keys() {
                            let p = join(&join(&join(&rp, "onArrive"), "with"), k);
                            arrive.push((k.clone(), self.eval(&p, vars)?));
                        }
                    }
                    out.push(Resolved::Navigate(Navigation {
                        route,
                        index,
                        params,
                        arrive,
                    }));
                }
                Effect::Exit(x) => {
                    let Some(exit) = self
                        .body
                        .navigation
                        .exits
                        .iter()
                        .find(|e| e.meta.id == x.id)
                    else {
                        return Err(self.internal(&at));
                    };
                    let with = join(&join(&at, "exit"), "with");
                    let mut args = Vec::new();
                    for k in x.with.keys() {
                        args.push((k.clone(), self.eval(&join(&with, k), vars)?));
                    }
                    out.push(Resolved::Exit(Leaving { exit, args, at }));
                }
            }
        }
        Ok(out)
    }

    /// Runs one effect for the instance that asked for it (FS-SEM-14, FS-SEM-16, FS-SEM-17).
    fn perform(&mut self, inst_id: u32, screen: usize, effect: Resolved<'p>) -> Result<(), Fault> {
        match effect {
            Resolved::Run(run) => self.run_effect(inst_id, screen, run),
            Resolved::Navigate(nav) => match nav.route.kind {
                RouteKind::Push | RouteKind::Modal => self.push(screen, nav),
                RouteKind::Back => self.back(inst_id, screen, nav),
            },
            Resolved::Exit(leaving) => self.leave(leaving),
        }
    }

    /// An `exit` effect: recorded; in a journey, the link from it opens its target (FS-SEM-59).
    fn leave(&mut self, leaving: Leaving<'p>) -> Result<(), Fault> {
        let Leaving { exit, args, at } = leaving;
        let fields: Vec<(String, &str)> = exit
            .params
            .iter()
            .map(|f| (f.meta.id.clone(), f.ty.as_str()))
            .collect();
        let with = self.wired(&args, &fields, None, &at)?;
        self.exits.push(ExitTaken {
            exit: exit.meta.id.clone(),
            with,
        });
        let Some(j) = &self.journey else {
            return Ok(());
        };
        let Some(part) = j.parts.get(self.cur) else {
            return Err(self.internal(&at));
        };
        let from = format!("{}.{}", part.alias, exit.meta.id);
        let Some((li, link)) = j
            .comp
            .navigation
            .iter()
            .enumerate()
            .find(|(_, l)| l.from == from)
        else {
            return Ok(());
        };
        let to = match j.rewire {
            Some(Rewire::DropLink(id)) if *id == link.meta.id => return Ok(()),
            Some(Rewire::RetargetLink(id, to)) if *id == link.meta.id => to.clone(),
            _ => link.to.clone(),
        };
        let base = join(&join("/navigation", li), "with");
        let mut params = Vec::new();
        for k in link.with.keys() {
            params.push((
                k.clone(),
                Self::eval_in(self.script.root, &join(&base, k), &args)?,
            ));
        }
        self.enter(&to, params, self.el(&at))
    }

    /// Opens the entry `alias.Entry` of a composed feature on top, as a new segment.
    fn enter(&mut self, to: &str, params: Vars, element: String) -> Result<(), Fault> {
        let found = self.journey.as_ref().and_then(|j| {
            let (alias, entry) = to.split_once('.')?;
            let k = j.parts.iter().position(|p| p.alias == alias)?;
            let screen = j.parts[k]
                .body
                .navigation
                .entries
                .iter()
                .find(|e| e.meta.id == entry)?
                .screen
                .clone();
            Some((k, screen))
        });
        let Some((k, screen)) = found else {
            return Err(Fault::new("sem/internal", element));
        };
        let segment = match &mut self.journey {
            Some(j) => {
                j.segments += 1;
                j.segments
            }
            None => 0,
        };
        let saved = self.switch(k, segment);
        let opened = self.open(&screen, params, element);
        self.restore(saved);
        opened.map(|_| ())
    }

    /// A `run` effect: the use case runs to its end, then its outcome event goes back to the screen.
    fn run_effect(&mut self, inst_id: u32, screen: usize, run: RunEffect<'p>) -> Result<(), Fault> {
        let RunEffect {
            index,
            args,
            on_success,
            on_failure,
            at,
        } = run;
        let screen_id = self.screen(screen).meta.id.clone();
        let u = &self.body.use_cases[index];
        if self.tracing() {
            let mut label = Map::new();
            label.insert("useCase".into(), Json::String(u.meta.id.clone()));
            let fields: Vec<(String, &str)> = u
                .input
                .iter()
                .map(|f| (f.meta.id.clone(), f.ty.as_str()))
                .collect();
            label.insert(
                "with".into(),
                Json::Object(self.wired(&args, &fields, None, &at)?),
            );
            self.message(
                screen_line(&screen_id),
                use_case_line(&u.meta.id),
                MessageKind::Run,
                label,
                self.el(&at),
            );
        }
        let ended = self.use_case(index, &args, &at)?;
        let (event, outcome) = match ended {
            Ended::Value(v) => (on_success, ("result", v)),
            Ended::Error(e) => (on_failure, ("error", Val::String(e))),
        };
        if self.tracing() {
            let mut label = Map::new();
            if let Some(event) = event {
                label.insert("event".into(), Json::String(event.to_owned()));
            }
            match (outcome.0, &outcome.1) {
                ("error", Val::String(e)) => {
                    label.insert("error".into(), Json::String(e.clone()));
                }
                ("result", v) if u.output != "unit" => {
                    let ty = self.local(&u.output, TypePlace::Output, &at)?;
                    label.insert("result".into(), self.wire(v, &ty, &at)?);
                }
                _ => {}
            }
            self.message(
                use_case_line(&u.meta.id),
                screen_line(&screen_id),
                MessageKind::Return,
                label,
                self.el(&join("/useCases", index)),
            );
        }
        let Some(event) = event else {
            return Ok(());
        };
        let takes = self
            .screen(screen)
            .machine
            .events
            .iter()
            .find(|e| e.meta.id == event)
            .is_some_and(|e| e.params.iter().any(|p| p.meta.id == outcome.0));
        let given = if takes {
            vec![(outcome.0.to_owned(), outcome.1)]
        } else {
            Vec::new()
        };
        self.send(inst_id, event, given, self.el(&at))
    }

    /// A push or modal route: the target screen opens on top (FS-SEM-16).
    fn push(&mut self, screen: usize, nav: Navigation<'p>) -> Result<(), Fault> {
        let Navigation {
            route,
            index,
            params,
            ..
        } = nav;
        let at = join("/navigation/routes", index);
        if self.tracing() {
            let mut label = Map::new();
            label.insert("screen".into(), Json::String(route.to.clone()));
            label.insert("route".into(), Json::String(route.meta.id.clone()));
            if let Some(to) = self.screen_index(&route.to) {
                let fields: Vec<(String, &str)> = self
                    .screen(to)
                    .params
                    .iter()
                    .map(|f| (f.meta.id.clone(), f.ty.as_str()))
                    .collect();
                label.insert(
                    "with".into(),
                    Json::Object(self.wired(&params, &fields, None, &at)?),
                );
            }
            let from = screen_line(&self.screen(screen).meta.id);
            self.message(
                from,
                screen_line(&route.to),
                MessageKind::Open,
                label,
                self.el(&at),
            );
        }
        self.open(&route.to, params, self.el(&at))?;
        Ok(())
    }

    /// A back route: the screen on top closes; the one below gets the arrival event (FS-SEM-17).
    fn back(&mut self, inst_id: u32, screen: usize, nav: Navigation<'p>) -> Result<(), Fault> {
        let Navigation {
            route,
            index,
            arrive,
            ..
        } = nav;
        let at = join("/navigation/routes", index);
        if self.stack.last().map(|i| i.id) != Some(inst_id) {
            return Err(Fault::new("sem/back-not-top", self.el(&at)));
        }
        let closed = self.stack.pop().map(|i| i.segment);
        let below = self
            .stack
            .last()
            .filter(|i| Some(i.segment) == closed)
            .map(|i| (i.id, i.screen));
        if self.tracing() {
            let mut label = Map::new();
            label.insert("route".into(), Json::String(route.meta.id.clone()));
            if let Some(send) = &route.on_arrive {
                label.insert("onArrive".into(), Json::String(send.event.clone()));
            }
            let to = below.map_or_else(
                || "person".to_owned(),
                |(_, s)| screen_line(&self.screen(s).meta.id),
            );
            let from = screen_line(&self.screen(screen).meta.id);
            self.message(from, to, MessageKind::Back, label, self.el(&at));
        }
        let Some((below_id, below_screen)) = below else {
            return Ok(());
        };
        if self.screen(below_screen).meta.id != route.to {
            return Err(Fault::new("sem/back-target", self.el(&at)));
        }
        if let Some(send) = &route.on_arrive {
            self.send(below_id, &send.event, arrive, self.el(&at))?;
        }
        Ok(())
    }

    /// Sends `event` with `args` to an instance (FS-SEM-13), working in its feature.
    fn send(
        &mut self,
        inst_id: u32,
        event: &str,
        args: Vars,
        element: String,
    ) -> Result<(), Fault> {
        let Some((feature, segment)) = self
            .find(inst_id)
            .map(|pos| (self.stack[pos].feature, self.stack[pos].segment))
        else {
            return Ok(());
        };
        let saved = self.switch(feature, segment);
        let handled = self.handle(inst_id, event, args, element);
        self.restore(saved);
        handled
    }

    /// Handles `event` on an instance of the feature being worked on (FS-SEM-13).
    fn handle(
        &mut self,
        inst_id: u32,
        event: &str,
        args: Vars,
        element: String,
    ) -> Result<(), Fault> {
        self.dispatches += 1;
        if self.dispatches > MAX_DISPATCHES {
            return Err(Fault::new("sem/no-settle", element));
        }
        let Some(pos) = self.find(inst_id) else {
            return Ok(());
        };
        let inst = self.stack[pos].clone();
        let si = inst.screen;
        let s = self.screen(si);
        let mp = join(&join("/screens", si), "machine");
        let Some(def) = s.machine.events.iter().find(|e| e.meta.id == event) else {
            return Err(Fault::new("sem/unhandled", element));
        };
        if names(&args) != declared(def.params.iter().map(|p| p.meta.id.as_str())) {
            return Err(Fault::new("sem/arguments", element));
        }
        if is_terminal(&s.machine.states, &inst.state) {
            return Ok(());
        }
        let candidates: Vec<usize> = s
            .machine
            .transitions
            .iter()
            .enumerate()
            .filter(|(_, t)| t.event == event && t.from.contains(&inst.state))
            .map(|(i, _)| i)
            .collect();
        if candidates.is_empty() {
            let ignored = s
                .machine
                .ignored
                .iter()
                .any(|g| g.states.contains(&inst.state) && g.events.iter().any(|e| e == event));
            return if ignored {
                Ok(())
            } else {
                Err(Fault::new("sem/unhandled", self.el(&mp)))
            };
        }
        let mut vars = self.full_vars(&inst)?;
        vars.extend(args);
        let mut taken = None;
        for ti in candidates {
            let t = &s.machine.transitions[ti];
            let tp = join(&join(&mp, "transitions"), ti);
            let pass = match &t.guard {
                Some(_) => self.holds(&join(&tp, "guard"), &vars)?,
                None => true,
            };
            if pass {
                taken = Some((ti, t, tp));
                break;
            }
        }
        let Some((_, t, tp)) = taken else {
            return Ok(());
        };
        let mut assigned = Vec::new();
        for k in t.assign.keys() {
            assigned.push((k.clone(), self.eval(&join(&join(&tp, "assign"), k), &vars)?));
        }
        let resolved = self.resolve(&t.effects, &join(&tp, "effects"), &vars)?;
        let from = inst.state.clone();
        if let Some(current) = self.stack.get_mut(pos) {
            for (k, v) in assigned {
                if let Some(slot) = current.fields.iter_mut().find(|(n, _)| *n == k) {
                    slot.1 = v;
                }
            }
            current.state.clone_from(&t.to);
        }
        if self.tracing() {
            let mut label = Map::new();
            label.insert("transition".into(), Json::String(t.meta.id.clone()));
            label.insert("event".into(), Json::String(event.to_owned()));
            if let Some(g) = &t.guard {
                label.insert("guard".into(), Json::String(g.clone()));
            }
            label.insert("from".into(), Json::String(from.clone()));
            label.insert("to".into(), Json::String(t.to.clone()));
            let line = screen_line(&s.meta.id);
            self.message(
                line.clone(),
                line,
                MessageKind::Transition,
                label,
                self.el(&tp),
            );
        }
        for r in resolved {
            self.perform(inst_id, si, r)?;
        }
        if t.to != from {
            self.entry(inst_id)?;
        }
        Ok(())
    }

    // --- Use cases ---

    /// Runs use case `index` with `args` to its end (FS-SEM-07, FS-SEM-08).
    fn use_case(&mut self, index: usize, args: &[(String, Val)], at: &str) -> Result<Ended, Fault> {
        let u = &self.body.use_cases[index];
        let up = join("/useCases", index);
        if names(args) != declared(u.input.iter().map(|f| f.meta.id.as_str())) {
            return Err(Fault::new("sem/arguments", self.el(at)));
        }
        let mut vars: Vars = u
            .input
            .iter()
            .filter_map(|f| args.iter().find(|(n, _)| *n == f.meta.id).cloned())
            .collect();
        let inputs = vars.clone();
        for j in 0..u.preconditions.len() {
            let p = join(&join(&join(&up, "preconditions"), j), "expr");
            if !self.holds(&p, &vars)? {
                return Err(Fault::new("sem/precondition", self.el(&p)));
            }
        }
        let end = |this: &Self, error: &str, sp: &str| -> Result<Ended, Fault> {
            if u.errors.iter().any(|e| e == error) {
                Ok(Ended::Error(error.to_owned()))
            } else {
                Err(Fault::new("sem/undeclared-error", this.el(sp)))
            }
        };
        for (j, step) in u.steps.iter().enumerate() {
            let sp = join(&join(&join(&up, "steps"), j), step.tag());
            match step {
                Step::Check(s) => {
                    let ok = if s.expr.is_some() {
                        self.holds(&join(&sp, "expr"), &vars)?
                    } else if let Some(ty) = &s.ty {
                        let v = self.eval(&join(&sp, "value"), &vars)?;
                        self.invariants(&v, ty, &sp)?
                    } else {
                        return Err(self.internal(&sp));
                    };
                    self.outcome(
                        MessageKind::Check,
                        &u.meta.id,
                        &s.meta.id,
                        ok.then_some(()).ok_or(&s.otherwise),
                        &sp,
                    );
                    if !ok {
                        return end(self, &s.otherwise, &sp);
                    }
                }
                Step::Let(s) => {
                    let v = self.eval(&join(&sp, "value"), &vars)?;
                    vars.push((s.name.clone(), v));
                }
                Step::Call(s) => match self.call(&u.meta.id, s, &sp, &vars)? {
                    Ok(value) => {
                        if let (Some(bind), Some(v)) = (&s.bind, value) {
                            vars.push((bind.clone(), v));
                        }
                    }
                    Err(error) => return end(self, &error, &sp),
                },
                Step::Apply(s) => {
                    let Some(v) = self.apply(s, &sp, &vars)? else {
                        self.outcome(
                            MessageKind::Apply,
                            &u.meta.id,
                            &s.meta.id,
                            Err(&s.otherwise),
                            &sp,
                        );
                        return end(self, &s.otherwise, &sp);
                    };
                    self.outcome(MessageKind::Apply, &u.meta.id, &s.meta.id, Ok(()), &sp);
                    vars.push((s.bind.clone(), v));
                }
                Step::Return(s) => {
                    let value = match &s.value {
                        Some(_) => self.eval(&join(&sp, "value"), &vars)?,
                        None => Val::Unit,
                    };
                    let mut post = inputs;
                    if s.value.is_some() {
                        post.push(("result".to_owned(), value.clone()));
                    }
                    for k in 0..u.postconditions.len() {
                        let p = join(&join(&join(&up, "postconditions"), k), "expr");
                        if !self.holds(&p, &post)? {
                            return Err(Fault::new("sem/postcondition", self.el(&p)));
                        }
                    }
                    return Ok(Ended::Value(value));
                }
            }
        }
        Err(Fault::new("sem/no-return", self.el(&up)))
    }

    fn outcome(
        &mut self,
        kind: MessageKind,
        use_case: &str,
        step: &str,
        outcome: Result<(), &String>,
        sp: &str,
    ) {
        if self.tracing() {
            let mut label = Map::new();
            label.insert("step".into(), Json::String(step.to_owned()));
            label.insert(
                "outcome".into(),
                Json::String(outcome.map_or_else(Clone::clone, |()| "passed".to_owned())),
            );
            let line = use_case_line(use_case);
            self.message(line.clone(), line, kind, label, self.el(sp));
        }
    }

    /// Whether `value` keeps the invariants of the type `ty` names (FS-SEM-06).
    fn invariants(&self, value: &Val, ty: &str, sp: &str) -> Result<bool, Fault> {
        let Some((i, def, owner)) = self.prog.root.typing.declaration(ty) else {
            return Err(self.internal(sp));
        };
        let Some(file) = self.prog.file(&owner.ir.header().id) else {
            return Err(self.internal(sp));
        };
        let tag = match def {
            TypeDef::Entity(_) => "entity",
            TypeDef::Value(_) => "value",
            TypeDef::Enum(_) => return Ok(true),
        };
        let Some(own) = file.typing.local(&def.meta().id, TypePlace::Value) else {
            return Err(self.internal(sp));
        };
        let vars = vec![(
            lower_first(&def.meta().id),
            retype(value, &own, file.env.schema()),
        )];
        let base = join(&join(&join("/types", i), tag), "invariants");
        for j in 0..def.invariants().len() {
            if !Self::holds_in(file, &join(&join(&base, j), "expr"), &vars)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The next answer of the script for `operation`, or a drawn one (FS-SEM-09, FS-SEM-30).
    fn answer(
        &mut self,
        operation: &str,
        args: &[(String, Val)],
        sp: &str,
    ) -> Result<ScriptAnswer, Fault> {
        let named = self.script_operation(operation);
        if self.used < self.answers.len() {
            let a = self.answers[self.used].clone();
            self.used += 1;
            if a.operation != named {
                return Err(Fault::new("sem/answer-mismatch", self.el(sp)));
            }
            return Ok(a);
        }
        let prog = self.prog;
        let drawn = self
            .drawer
            .as_mut()
            .and_then(|d| d.draw(&prog, operation, args));
        match drawn {
            Some(a) => {
                self.answers.push(a.clone());
                self.used += 1;
                Ok(a)
            }
            None => Err(Fault::new("sem/answer-missing", self.el(sp))),
        }
    }

    /// Checks the conditions under `base` of a port file (`count` of them) with `vars`.
    fn port_conditions(
        file: &Compiled<'_>,
        base: &str,
        count: usize,
        vars: &[(String, Val)],
        kind: &str,
    ) -> Result<(), Fault> {
        for j in 0..count {
            let p = join(&join(base, j), "expr");
            if !Self::holds_in(file, &p, vars)? {
                let id = &file.typing.root().ir.header().id;
                return Err(Fault::new(kind, format!("{id}#{p}")));
            }
        }
        Ok(())
    }

    /// The protocol state a call of `operation` moves the port `alias` to, when the protocol allows
    /// the call now (FS-SEM-10).
    fn protocol_target(
        &self,
        alias: &str,
        protocol: &'p Protocol,
        operation: &str,
    ) -> Option<String> {
        let state = self
            .protocols
            .get(&self.protocol_key(alias))
            .map_or(protocol.initial.as_str(), String::as_str);
        if is_terminal(&protocol.states, state) {
            return None;
        }
        protocol
            .transitions
            .iter()
            .find(|t| t.event == operation && t.from.iter().any(|f| f == state))
            .map(|t| t.to.clone())
    }

    /// The message of a port's answer.
    fn reply(&mut self, port_line: String, use_case: &str, key: &str, value: Json, sp: &str) {
        if self.tracing() {
            let mut label = Map::new();
            label.insert(key.to_owned(), value);
            self.message(
                port_line,
                use_case_line(use_case),
                MessageKind::Reply,
                label,
                self.el(sp),
            );
        }
    }

    /// A call's arguments as the port file names their types.
    fn port_inputs(
        &self,
        file: &Compiled<'_>,
        op: &Operation,
        args: &[(String, Val)],
        sp: &str,
    ) -> Result<Vars, Fault> {
        let schema = file.env.schema();
        op.input
            .iter()
            .zip(args)
            .map(|(f, (name, v))| {
                let ty = file
                    .typing
                    .local(&f.ty, TypePlace::Value)
                    .ok_or_else(|| self.internal(sp))?;
                Ok((name.clone(), retype(v, &ty, schema)))
            })
            .collect()
    }

    /// What a call of `alias.operation` reaches.
    fn port_op<'o>(&self, operation: &'o str) -> Option<PortOp<'p, 'o>> {
        let (op, port) = self.prog.root.typing.operation(operation)?;
        let (alias, _) = operation.split_once('.')?;
        let file = self.prog.file(&port.ir.header().id)?;
        let IrFile::Port(doc) = &port.ir else {
            return None;
        };
        let index = doc
            .body
            .operations
            .iter()
            .position(|o| o.meta.id == op.meta.id)?;
        Some(PortOp {
            op,
            port,
            file,
            protocol: &doc.body.protocol,
            alias,
            op_at: join("/operations", index),
        })
    }

    /// A call step against the script (FS-SEM-09, FS-SEM-10): the value it binds, or the feature
    /// error the use case ends with.
    fn call(
        &mut self,
        use_case: &str,
        s: &'p CallStep,
        sp: &str,
        vars: &[(String, Val)],
    ) -> Result<Result<Option<Val>, String>, Fault> {
        let Some(pc) = self.port_op(&s.operation) else {
            return Err(self.internal(sp));
        };
        let mut args = Vec::new();
        for f in &pc.op.input {
            let p = join(&join(sp, "with"), &f.meta.id);
            args.push((f.meta.id.clone(), self.eval(&p, vars)?));
        }
        let port_vars = self.port_inputs(pc.file, pc.op, &args, sp)?;
        Self::port_conditions(
            pc.file,
            &join(&pc.op_at, "preconditions"),
            pc.op.preconditions.len(),
            &port_vars,
            "sem/port-precondition",
        )?;
        let Some(target) = self.protocol_target(pc.alias, pc.protocol, &pc.op.meta.id) else {
            return Err(Fault::new("sem/port-protocol", self.el(sp)));
        };
        let answer = self.answer(&s.operation, &args, sp)?;
        for p in &answer.expect {
            if !Self::holds_in(self.script.root, p, &args)? {
                return Err(Fault::new("sem/answer-condition", self.el_script(p)));
            }
        }
        let inputs: Vec<(String, &str)> = pc
            .op
            .input
            .iter()
            .map(|f| (f.meta.id.clone(), f.ty.as_str()))
            .collect();
        let with = self.wired(&args, &inputs, Some(pc.port), sp)?;
        let port_line = format!("port:{}", pc.alias);
        if self.tracing() {
            let mut label = Map::new();
            label.insert("operation".into(), Json::String(s.operation.clone()));
            label.insert("with".into(), Json::Object(with.clone()));
            let from = use_case_line(use_case);
            self.message(
                from,
                port_line.clone(),
                MessageKind::Call,
                label,
                self.el(sp),
            );
        }
        let operation = self.script_operation(&s.operation);
        match &answer.answer {
            Answered::Fails(error) => {
                let raised = pc.op.raises.iter().any(|r| r.error == *error);
                let Some(mapped) = s.errors.get(error).filter(|_| raised) else {
                    return Err(Fault::new("sem/answer-contract", self.el(sp)));
                };
                let outcome = Outcome::Fails(error.clone());
                self.calls.push(Call {
                    operation,
                    with,
                    outcome,
                });
                self.reply(
                    port_line,
                    use_case,
                    "error",
                    Json::String(error.clone()),
                    sp,
                );
                Ok(Err(mapped.clone()))
            }
            Answered::Returns(source) => {
                let (returned, value) = self.returned(&pc, source, port_vars, target, sp)?;
                self.reply(port_line, use_case, "returns", returned.clone(), sp);
                let outcome = Outcome::Returns(returned);
                self.calls.push(Call {
                    operation,
                    with,
                    outcome,
                });
                Ok(Ok(value))
            }
        }
    }

    /// A call's returned value checked against the operation's postconditions; the protocol moves
    /// (FS-SEM-09, FS-SEM-10). Gives the value in wire form and the value bound, unless `unit`.
    fn returned(
        &mut self,
        pc: &PortOp<'p, '_>,
        source: &ValueSource,
        mut after: Vars,
        target: String,
        sp: &str,
    ) -> Result<(Json, Option<Val>), Fault> {
        let value = self.source(source)?;
        let out = self
            .prog
            .root
            .typing
            .ty(pc.port, &pc.op.output, TypePlace::Output)
            .ok_or_else(|| self.internal(sp))?;
        if out != Ty::Unit {
            let own = pc
                .file
                .typing
                .local(&pc.op.output, TypePlace::Output)
                .ok_or_else(|| self.internal(sp))?;
            after.push((
                "result".to_owned(),
                retype(&value, &own, pc.file.env.schema()),
            ));
        }
        Self::port_conditions(
            pc.file,
            &join(&pc.op_at, "postconditions"),
            pc.op.postconditions.len(),
            &after,
            "sem/answer-contract",
        )?;
        self.protocols.insert(self.protocol_key(pc.alias), target);
        if out == Ty::Unit {
            return Ok((Json::Null, None));
        }
        Ok((self.wire(&value, &out, sp)?, Some(value)))
    }

    /// An apply step (FS-SEM-05): the value with its subject field moved, or `None` when no
    /// transition is taken.
    fn apply(&self, s: &ApplyStep, sp: &str, vars: &[(String, Val)]) -> Result<Option<Val>, Fault> {
        let Some((li, lifecycle, domain)) = self.prog.root.typing.lifecycle(&s.machine) else {
            return Err(self.internal(sp));
        };
        let Some(file) = self.prog.file(&domain.ir.header().id) else {
            return Err(self.internal(sp));
        };
        let value = self.eval(&join(sp, "to"), vars)?;
        let Some(own) = file.typing.local(&lifecycle.subject.ty, TypePlace::Value) else {
            return Err(self.internal(sp));
        };
        let subject = retype(&value, &own, file.env.schema());
        let Val::Record(record) = &subject else {
            return Err(self.internal(sp));
        };
        let Some(Val::String(state)) = record.fields.get(&lifecycle.subject.field) else {
            return Err(self.internal(sp));
        };
        let machine = &lifecycle.machine;
        if is_terminal(&machine.states, state) {
            return Ok(None);
        }
        let vars = vec![(lower_first(&lifecycle.subject.ty), subject.clone())];
        let lp = join(&join("/lifecycles", li), "transitions");
        for (ti, t) in machine.transitions.iter().enumerate() {
            if t.event != s.event || !t.from.iter().any(|f| f == state) {
                continue;
            }
            let pass = match &t.guard {
                Some(_) => Self::holds_in(file, &join(&join(&lp, ti), "guard"), &vars)?,
                None => true,
            };
            if pass {
                let Val::Record(mut moved) = value else {
                    return Err(self.internal(sp));
                };
                moved
                    .fields
                    .insert(lifecycle.subject.field.clone(), Val::String(t.to.clone()));
                return Ok(Some(Val::Record(moved)));
            }
        }
        Ok(None)
    }

    // --- Records and view trees ---

    fn catalogue_text(
        &self,
        key: &str,
        args: &BTreeMap<String, String>,
        at: &str,
    ) -> Result<String, Fault> {
        let language = self.body.strings.as_ref().map(|s| s.language.as_str());
        let found = self
            .prog
            .catalogue
            .zip(language)
            .and_then(|(c, l)| c.text(key, l));
        found
            .map(|t| sherpa_ir::catalogue::fill(t, args))
            .ok_or_else(|| Fault::new("sem/text-missing", self.el(at)))
    }

    fn text_args(
        &self,
        args: &sherpa_ir::model::common::Args,
        base: &str,
        vars: &[(String, Val)],
    ) -> Result<BTreeMap<String, String>, Fault> {
        let mut out = BTreeMap::new();
        for k in args.keys() {
            let p = join(base, k);
            match self.eval(&p, vars)? {
                Val::String(s) => {
                    out.insert(k.clone(), s);
                }
                _ => return Err(self.internal(&p)),
            }
        }
        Ok(out)
    }

    /// The view tree of an instance (FS-SEM-21).
    fn view(&self, inst: &Instance) -> Result<Vec<ViewEntry>, Fault> {
        let vars = self.full_vars(inst)?;
        let base = join(&join(&join("/screens", inst.screen), "view"), "nodes");
        self.nodes(&self.screen(inst.screen).view.nodes, &base, &vars, None)
    }

    fn nodes(
        &self,
        nodes: &'p [Node],
        base: &str,
        vars: &[(String, Val)],
        item: Option<&str>,
    ) -> Result<Vec<ViewEntry>, Fault> {
        let mut out = Vec::new();
        for (j, n) in nodes.iter().enumerate() {
            let at = join(&join(base, j), n.tag());
            let visible_when = match n {
                Node::Progress(p) => p.visible_when.as_ref(),
                _ => n.when().and_then(|w| w.visible_when.as_ref()),
            };
            if visible_when.is_some() && !self.holds(&join(&at, "visibleWhen"), vars)? {
                continue;
            }
            let enabled = match n {
                Node::Action(_) | Node::Input(_) => {
                    Some(match n.when().and_then(|w| w.enabled_when.as_ref()) {
                        Some(_) => self.holds(&join(&at, "enabledWhen"), vars)?,
                        None => true,
                    })
                }
                _ => None,
            };
            let label = self.label(n, &at, vars)?;
            let children = self.children(n, &at, vars, item)?;
            let role = match n {
                Node::Action(a) => Some(
                    match a.role {
                        Role::Primary => "primary",
                        Role::Secondary => "secondary",
                        Role::Destructive => "destructive",
                        Role::Navigation => "navigation",
                    }
                    .to_owned(),
                ),
                _ => None,
            };
            out.push(ViewEntry {
                id: n.meta().id.clone(),
                item: item.map(str::to_owned),
                kind: n.tag().to_owned(),
                role,
                label,
                enabled,
                children,
            });
        }
        Ok(out)
    }

    /// The text a node reads aloud (FS-SEM-21).
    fn label(&self, n: &Node, at: &str, vars: &[(String, Val)]) -> Result<Option<String>, Fault> {
        let accessibility = match n {
            Node::Progress(p) => Some(&p.accessibility),
            _ => n.when().and_then(|w| w.accessibility.as_ref()),
        };
        Ok(
            if let Some(key) = accessibility.and_then(|a| a.label.as_ref()) {
                let args = accessibility.map_or_else(Default::default, |a| a.label_args.clone());
                let args =
                    self.text_args(&args, &join(&join(at, "accessibility"), "labelArgs"), vars)?;
                Some(self.catalogue_text(key, &args, at)?)
            } else {
                match n {
                    Node::Text(t) => match (&t.text, &t.value) {
                        (Some(key), _) => {
                            let args = self.text_args(&t.args, &join(at, "args"), vars)?;
                            Some(self.catalogue_text(key, &args, at)?)
                        }
                        (None, Some(_)) => {
                            let p = join(at, "value");
                            let v = self.eval(&p, vars)?;
                            let ty = self
                                .prog
                                .root
                                .exprs
                                .get(&p)
                                .map(|c| c.ty.clone())
                                .ok_or_else(|| self.internal(&p))?;
                            Some(
                                text(&v, &ty, self.prog.root.env.schema())
                                    .map_err(|e| Fault::new(e.rule, self.el(&p)))?,
                            )
                        }
                        (None, None) => None,
                    },
                    Node::Input(i) => Some(self.catalogue_text(&i.text, &BTreeMap::new(), at)?),
                    Node::Action(a) => Some(self.catalogue_text(&a.text, &BTreeMap::new(), at)?),
                    Node::Message(m) => {
                        let args = self.text_args(&m.args, &join(at, "args"), vars)?;
                        Some(self.catalogue_text(&m.text, &args, at)?)
                    }
                    Node::List(_) | Node::Group(_) | Node::Progress(_) => None,
                }
            },
        )
    }

    /// The entries of a node's visible children; a list's, item by item (FS-SEM-21).
    fn children(
        &self,
        n: &'p Node,
        at: &str,
        vars: &[(String, Val)],
        item: Option<&str>,
    ) -> Result<Vec<ViewEntry>, Fault> {
        Ok(match n {
            Node::List(l) => {
                let p = join(&join(at, "items"), "in");
                let Val::List(items) = self.eval(&p, vars)? else {
                    return Err(self.internal(&p));
                };
                let mut children = Vec::new();
                for value in items {
                    let mut inner = vars.to_vec();
                    inner.push((l.items.name.clone(), value));
                    let key = key_text(&self.eval(&join(&join(at, "items"), "key"), &inner)?);
                    children.extend(self.nodes(
                        &l.children,
                        &join(at, "children"),
                        &inner,
                        Some(&key),
                    )?);
                }
                children
            }
            Node::Group(_) | Node::Message(_) => {
                self.nodes(n.children(), &join(at, "children"), vars, item)?
            }
            _ => Vec::new(),
        })
    }

    /// The record of the step just done (FS-SEM-20).
    fn record(&mut self, action: Action) -> Result<Record, Fault> {
        let stack = self.stack.iter().map(|i| self.screen_name(i)).collect();
        let mut record = Record {
            step: self.step,
            action,
            stack,
            screen: None,
            state: None,
            view_state: Map::new(),
            derived: Map::new(),
            view: Vec::new(),
            calls: std::mem::take(&mut self.calls),
            exits: std::mem::take(&mut self.exits),
        };
        if let Some(top) = self.stack.last().cloned() {
            record.screen = Some(self.screen_name(&top));
            let saved = self.switch(top.feature, top.segment);
            let s = self.screen(top.screen);
            let sp = join("/screens", top.screen);
            record.state = Some(top.state.clone());
            for (f, (name, value)) in s.fields.iter().zip(&top.fields) {
                let ty = self.local(&f.ty, TypePlace::Value, &sp)?;
                record
                    .view_state
                    .insert(name.clone(), self.wire(value, &ty, &sp)?);
            }
            for (d, (name, value)) in s.derived.iter().zip(self.derived(&top)?) {
                let ty = self.local(&d.ty, TypePlace::Value, &sp)?;
                record.derived.insert(name, self.wire(&value, &ty, &sp)?);
            }
            record.view = self.view(&top)?;
            self.restore(saved);
        }
        Ok(record)
    }

    /// Compares the record of an `expect` step (FS-SEM-18).
    fn expect(&mut self, expect: &Expect, at: &str, record: &Record) -> Result<(), Fault> {
        let element = self.el_script(at);
        let Some(top) = self.stack.last().cloned() else {
            return Err(Fault::new("sem/expect-screen", element));
        };
        if self.screen_name(&top) != expect.screen {
            return Err(Fault::new("sem/expect-screen", element));
        }
        let saved = self.switch(top.feature, top.segment);
        let checked = self.expect_on(&top, expect, at, record);
        self.restore(saved);
        checked
    }

    /// The rest of an `expect` on the top instance, in its feature.
    fn expect_on(
        &self,
        top: &Instance,
        expect: &Expect,
        at: &str,
        record: &Record,
    ) -> Result<(), Fault> {
        let element = self.el_script(at);
        if top.state != expect.state {
            return Err(Fault::new("sem/expect-state", element));
        }
        if expect.condition.is_some() {
            let mut vars: Vars =
                std::iter::once(("state".to_owned(), Val::String(top.state.clone())))
                    .chain(top.fields.iter().cloned())
                    .collect();
            vars.extend(self.derived(top)?);
            let p = join(&join(at, "expect"), "where");
            if !Self::holds_in(self.script.root, &p, &vars)? {
                return Err(Fault::new("sem/expect-condition", self.el_script(&p)));
            }
        }
        if expect.visible.iter().any(|id| !record.shows(id)) {
            return Err(Fault::new("sem/expect-visible", element));
        }
        if expect.hidden.iter().any(|id| record.shows(id)) {
            return Err(Fault::new("sem/expect-hidden", element));
        }
        Ok(())
    }

    // --- The run ---

    fn drive(&mut self, drive: &Drive<'p>, records: &mut Vec<Record>) -> Result<(), Fault> {
        records.push(self.start(drive)?);
        for (j, step) in drive.steps.iter().enumerate() {
            self.step = j + 1;
            let sp = join(&join(&drive.at, "steps"), j);
            match step {
                DriveStep::Send { event, with } => {
                    records.push(self.person_sends(event, with, &sp)?);
                }
                DriveStep::Expect { expect, at } => {
                    let record = self.record(Action::Expect)?;
                    self.expect(expect, at, &record)?;
                    records.push(record);
                }
                DriveStep::Back => records.push(self.person_backs(&sp)?),
            }
        }
        if self.used < self.answers.len() {
            self.step = drive.steps.len();
            let p = join(&join(&drive.at, "ports"), self.used);
            return Err(Fault::new("sem/answer-unused", self.el_script(&p)));
        }
        Ok(())
    }

    /// The person's system back (FS-SEM-59): closes the first screen of a segment a link opened.
    fn person_backs(&mut self, sp: &str) -> Result<Record, Fault> {
        let Some(top) = self.stack.last() else {
            return Err(Fault::new("sem/no-screen", self.el_script(sp)));
        };
        let segment = top.segment;
        let first = self.stack[..self.stack.len() - 1]
            .iter()
            .all(|i| i.segment != segment);
        let linked = self.stack.first().is_some_and(|b| b.segment != segment);
        if self.journey.is_none() || !first || !linked {
            return Err(Fault::new("sem/back-root", self.el_script(sp)));
        }
        self.stack.pop();
        self.record(Action::Back)
    }

    /// Opens the start screen and records it (FS-SEM-18).
    fn start(&mut self, drive: &Drive<'p>) -> Result<Record, Fault> {
        if self.journey.is_some() {
            return self.journey_start(drive);
        }
        let start_at = join(&drive.at, "start");
        let (screen, params) = match &drive.start {
            DriveStart::Entry(entry) => {
                let Some(e) = self
                    .body
                    .navigation
                    .entries
                    .iter()
                    .find(|e| e.meta.id == *entry)
                else {
                    return Err(self.internal(&start_at));
                };
                (e.screen.clone(), Vec::new())
            }
            DriveStart::Screen { id, with } => {
                let mut params = Vec::new();
                for (k, v) in with {
                    params.push((k.clone(), self.source(v)?));
                }
                (id.clone(), params)
            }
        };
        let Some(index) = self.screen_index(&screen) else {
            return Err(self.internal(&start_at));
        };
        let fields: Vec<(String, &str)> = self
            .screen(index)
            .params
            .iter()
            .map(|f| (f.meta.id.clone(), f.ty.as_str()))
            .collect();
        let wired = self.wired(&params, &fields, None, &start_at)?;
        if self.tracing() {
            let mut label = Map::new();
            label.insert("screen".into(), Json::String(screen.clone()));
            label.insert("with".into(), Json::Object(wired.clone()));
            self.message(
                "person".into(),
                screen_line(&screen),
                MessageKind::Open,
                label,
                self.el(&start_at),
            );
        }
        self.open(&screen, params, self.el(&start_at))?;
        self.record(Action::Start {
            screen,
            with: wired,
        })
    }

    /// Opens the composition's entry (FS-SEM-59), or the one a mutant moves it to, and records it.
    fn journey_start(&mut self, drive: &Drive<'p>) -> Result<Record, Fault> {
        let start_at = self.el_script(&join(&drive.at, "start"));
        let Some(j) = &self.journey else {
            return Err(Fault::new("sem/internal", start_at));
        };
        let to = match j.rewire {
            Some(Rewire::RetargetEntry(to)) => to.clone(),
            _ => j.comp.entry.to.clone(),
        };
        let keys: Vec<String> = j.comp.entry.with.keys().cloned().collect();
        let mut params = Vec::new();
        for k in keys {
            let v = Self::eval_in(self.script.root, &join("/entry/with", &k), &[])?;
            params.push((k, v));
        }
        self.enter(&to, params, start_at)?;
        let Some(top) = self.stack.last().cloned() else {
            return Err(Fault::new("sem/internal", self.el_script(&drive.at)));
        };
        let screen = self.screen_name(&top);
        let saved = self.switch(top.feature, top.segment);
        let fields: Vec<(String, &str)> = self
            .screen(top.screen)
            .params
            .iter()
            .map(|f| (f.meta.id.clone(), f.ty.as_str()))
            .collect();
        let wired = self.wired(&top.params, &fields, None, &drive.at)?;
        self.restore(saved);
        self.record(Action::Start {
            screen,
            with: wired,
        })
    }

    /// The person sends `event` to the screen on top; the step's record.
    fn person_sends(
        &mut self,
        event: &str,
        with: &[(String, ValueSource)],
        sp: &str,
    ) -> Result<Record, Fault> {
        let mut args = Vec::new();
        for (k, v) in with {
            args.push((k.clone(), self.source(v)?));
        }
        let Some((top, index, feature, segment)) = self
            .stack
            .last()
            .map(|i| (i.id, i.screen, i.feature, i.segment))
        else {
            return Err(Fault::new("sem/no-screen", self.el_script(sp)));
        };
        let saved = self.switch(feature, segment);
        let s = self.screen(index);
        let fields: Vec<(String, &str)> = s
            .machine
            .events
            .iter()
            .find(|e| e.meta.id == event)
            .map_or_else(Vec::new, |e| {
                e.params
                    .iter()
                    .map(|f| (f.meta.id.clone(), f.ty.as_str()))
                    .collect()
            });
        let wired = if args.iter().all(|(n, _)| fields.iter().any(|(f, _)| f == n)) {
            self.wired(&args, &fields, None, sp)?
        } else {
            Map::new()
        };
        if self.tracing() {
            let mut label = Map::new();
            label.insert("event".into(), Json::String(event.to_owned()));
            label.insert("with".into(), Json::Object(wired.clone()));
            self.message(
                "person".into(),
                screen_line(&s.meta.id),
                MessageKind::Send,
                label,
                self.el(sp),
            );
        }
        self.restore(saved);
        self.send(top, event, args, self.el_script(sp))?;
        self.record(Action::Send {
            event: event.to_owned(),
            with: wired,
        })
    }
}
