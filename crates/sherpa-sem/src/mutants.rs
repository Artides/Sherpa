//! Mutants of a feature and its mutation report (FS-SEM-32…37).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_ir::IrFile;
use sherpa_ir::check::{Compiled, compile};
use sherpa_ir::link::Links;
use sherpa_ir::model::feature::{Effect, FeatureBody, Node, RouteKind, Screen, Step, UseCase};
use sherpa_ir::model::machine::Transition;
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_ir::report::join;

use crate::program::Program;
use crate::run::{RunResult, run};
use crate::scenarios::run_all;
use crate::walks::{Walks, drive as walk_drive, walks};

/// The default mutation threshold (FS-SEM-34).
pub const DEFAULT_THRESHOLD: f64 = 0.8;

/// Where in a feature a mutant changes something.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Change {
    RemoveTransition {
        screen: usize,
        t: usize,
    },
    NegateGuard {
        screen: usize,
        t: usize,
    },
    DropGuard {
        screen: usize,
        t: usize,
    },
    Retarget {
        screen: usize,
        t: usize,
        to: String,
    },
    DropAssign {
        screen: usize,
        t: usize,
        field: String,
    },
    DropEffect {
        screen: usize,
        t: usize,
        n: usize,
    },
    NegateDerived {
        screen: usize,
        d: usize,
    },
    NegateVisible {
        screen: usize,
        path: Vec<usize>,
    },
    DropVisible {
        screen: usize,
        path: Vec<usize>,
    },
    NegateEnabled {
        screen: usize,
        path: Vec<usize>,
    },
    DropCheck {
        uc: usize,
        step: usize,
    },
    SwapError {
        uc: usize,
        step: usize,
        port_error: Option<String>,
        to: String,
    },
}

/// The element a mutant changes, by the IDs that lead to it (FS-SEM-35).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Element {
    Transition(String, String),
    Derived(String, String),
    Node(String, String),
    Step(String, String),
}

impl Mutant {
    /// The ID of the element it changes (a transition, derived value, node or step).
    #[must_use]
    pub fn element_id(&self) -> &str {
        match &self.target {
            Element::Transition(_, id)
            | Element::Derived(_, id)
            | Element::Node(_, id)
            | Element::Step(_, id) => id,
        }
    }
}

/// One mutant of a feature (FS-SEM-32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    /// `<operator>:<place>`.
    pub id: String,
    /// The operator.
    pub operator: &'static str,
    /// The pointer of the element it changes.
    pub element: String,
    /// What it changes, in words.
    pub description: String,
    change: Change,
    target: Element,
}

fn negate(e: &str) -> String {
    format!("!({e})")
}

fn node_at<'n>(nodes: &'n mut [Node], path: &[usize]) -> Option<&'n mut Node> {
    let (first, rest) = path.split_first()?;
    let node = nodes.get_mut(*first)?;
    if rest.is_empty() {
        Some(node)
    } else {
        node_at(node.children_mut(), rest)
    }
}

impl Mutant {
    /// Applies the mutant to a copy of `body`.
    pub(crate) fn apply(&self, body: &FeatureBody) -> FeatureBody {
        let mut b = body.clone();
        match &self.change {
            Change::RemoveTransition { screen, t } => {
                if let Some(s) = b.screens.get_mut(*screen) {
                    s.machine.transitions.remove(*t);
                }
            }
            Change::NegateGuard { screen, t } => {
                if let Some(tr) = transition_mut(&mut b, *screen, *t) {
                    tr.guard = tr.guard.as_deref().map(negate);
                }
            }
            Change::DropGuard { screen, t } => {
                if let Some(tr) = transition_mut(&mut b, *screen, *t) {
                    tr.guard = None;
                }
            }
            Change::Retarget { screen, t, to } => {
                if let Some(tr) = transition_mut(&mut b, *screen, *t) {
                    tr.to.clone_from(to);
                }
            }
            Change::DropAssign { screen, t, field } => {
                if let Some(tr) = transition_mut(&mut b, *screen, *t) {
                    tr.assign.remove(field);
                }
            }
            Change::DropEffect { screen, t, n } => {
                if let Some(tr) = transition_mut(&mut b, *screen, *t) {
                    tr.effects.remove(*n);
                }
            }
            Change::NegateDerived { screen, d } => {
                if let Some(dv) = b
                    .screens
                    .get_mut(*screen)
                    .and_then(|s| s.derived.get_mut(*d))
                {
                    dv.expr = negate(&dv.expr);
                }
            }
            Change::NegateVisible { screen, path } => {
                if let Some(n) = node_mut(&mut b, *screen, path) {
                    let v = n.visible_when_mut();
                    *v = v.as_deref().map(negate);
                }
            }
            Change::DropVisible { screen, path } => {
                if let Some(n) = node_mut(&mut b, *screen, path) {
                    *n.visible_when_mut() = None;
                }
            }
            Change::NegateEnabled { screen, path } => {
                if let Some(e) = node_mut(&mut b, *screen, path).and_then(Node::enabled_when_mut) {
                    *e = e.as_deref().map(negate);
                }
            }
            Change::DropCheck { uc, step } => {
                if let Some(u) = b.use_cases.get_mut(*uc) {
                    u.steps.remove(*step);
                }
            }
            Change::SwapError {
                uc,
                step,
                port_error,
                to,
            } => {
                match b
                    .use_cases
                    .get_mut(*uc)
                    .and_then(|u| u.steps.get_mut(*step))
                {
                    Some(Step::Check(s)) => s.otherwise.clone_from(to),
                    Some(Step::Apply(s)) => s.otherwise.clone_from(to),
                    Some(Step::Call(s)) => {
                        if let Some(slot) = port_error.as_ref().and_then(|e| s.errors.get_mut(e)) {
                            slot.clone_from(to);
                        }
                    }
                    _ => {}
                }
            }
        }
        b
    }
}

fn transition_mut(b: &mut FeatureBody, screen: usize, t: usize) -> Option<&mut Transition> {
    b.screens.get_mut(screen)?.machine.transitions.get_mut(t)
}

fn node_mut<'b>(b: &'b mut FeatureBody, screen: usize, path: &[usize]) -> Option<&'b mut Node> {
    node_at(&mut b.screens.get_mut(screen)?.view.nodes, path)
}

/// The mutants of a feature, in order (FS-SEM-32).
#[must_use]
pub fn mutants(body: &FeatureBody) -> Vec<Mutant> {
    let mut out = Vec::new();
    let leaving: Vec<&str> = body
        .navigation
        .routes
        .iter()
        .filter(|r| r.kind == RouteKind::Back)
        .map(|r| r.meta.id.as_str())
        .chain(body.navigation.exits.iter().map(|x| x.meta.id.as_str()))
        .collect();
    for (si, screen) in body.screens.iter().enumerate() {
        screen_mutants(si, screen, &leaving, &mut out);
    }
    for (ui, u) in body.use_cases.iter().enumerate() {
        use_case_mutants(ui, u, &mut out);
    }
    out
}

/// The mutants of one screen: its transitions', then its derived values', then its nodes'.
fn screen_mutants(si: usize, screen: &Screen, leaving: &[&str], out: &mut Vec<Mutant>) {
    let sid = &screen.meta.id;
    let sp = join("/screens", si);
    let states: Vec<&str> = screen
        .machine
        .states
        .iter()
        .map(|s| s.meta.id.as_str())
        .collect();
    let transitions = &screen.machine.transitions;
    for (ti, t) in transitions.iter().enumerate() {
        let shape = Shape {
            leaves: t
                .effects
                .iter()
                .any(|e| matches!(e, Effect::Navigate(r) if leaving.contains(&r.as_str()))),
            fallback: t.guard.is_none()
                && t.assign.is_empty()
                && t.effects.is_empty()
                && t.from.iter().all(|f| *f == t.to)
                && transitions[..ti]
                    .iter()
                    .any(|u| u.event == t.event && u.from.iter().any(|f| t.from.contains(f))),
        };
        transition_mutants(si, sid, &sp, &states, (ti, t, shape), out);
    }
    for (di, d) in screen.derived.iter().enumerate() {
        if d.ty == "bool" {
            let did = &d.meta.id;
            out.push(Mutant {
                id: format!("negateDerived:{sid}.{did}"),
                operator: "negateDerived",
                element: join(&join(&sp, "derived"), di),
                description: format!("Negate the derived value {sid}.{did}"),
                change: Change::NegateDerived { screen: si, d: di },
                target: Element::Derived(sid.clone(), did.clone()),
            });
        }
    }
    let mut nodes = Vec::new();
    walk_nodes(
        &screen.view.nodes,
        &join(&join(&sp, "view"), "nodes"),
        &mut Vec::new(),
        &mut nodes,
    );
    for (path, pointer, node) in &nodes {
        if node.visible_when().is_some() {
            let nid = &node.meta().id;
            for (operator, verb) in [("negateVisible", "Negate"), ("dropVisible", "Remove")] {
                let change = if operator == "negateVisible" {
                    Change::NegateVisible {
                        screen: si,
                        path: path.clone(),
                    }
                } else {
                    Change::DropVisible {
                        screen: si,
                        path: path.clone(),
                    }
                };
                out.push(Mutant {
                    id: format!("{operator}:{sid}.{nid}"),
                    operator,
                    element: pointer.clone(),
                    description: format!("{verb} the visibility condition of {sid}.{nid}"),
                    change,
                    target: Element::Node(sid.clone(), nid.clone()),
                });
            }
        }
    }
    for (path, pointer, node) in &nodes {
        if node.when().and_then(|w| w.enabled_when.as_ref()).is_some() {
            let nid = &node.meta().id;
            out.push(Mutant {
                id: format!("negateEnabled:{sid}.{nid}"),
                operator: "negateEnabled",
                element: pointer.clone(),
                description: format!("Negate the enablement condition of {sid}.{nid}"),
                change: Change::NegateEnabled {
                    screen: si,
                    path: path.clone(),
                },
                target: Element::Node(sid.clone(), nid.clone()),
            });
        }
    }
}

/// The mutants of one transition, in the table's order.
/// What makes a transition's mutant unobservable by construction (FS-SEM-32).
#[derive(Debug, Clone, Copy)]
struct Shape {
    /// Its effects take the screen away (a `back` route or an exit), so its target is never seen.
    leaves: bool,
    /// It changes nothing and an earlier transition handles the same pair, so removing it leaves
    /// the event with no transition taken, which is the same.
    fallback: bool,
}

fn transition_mutants(
    si: usize,
    sid: &str,
    sp: &str,
    states: &[&str],
    (ti, t, shape): (usize, &Transition, Shape),
    out: &mut Vec<Mutant>,
) {
    let tid = &t.meta.id;
    let element = join(&join(&join(sp, "machine"), "transitions"), ti);
    let target = Element::Transition(sid.to_owned(), tid.clone());
    let mut push = |operator: &'static str, id: String, description: String, change: Change| {
        out.push(Mutant {
            id,
            operator,
            element: element.clone(),
            description,
            change,
            target: target.clone(),
        });
    };
    if !shape.fallback {
        push(
            "removeTransition",
            format!("removeTransition:{sid}.{tid}"),
            format!("Remove the transition {tid} of {sid}"),
            Change::RemoveTransition { screen: si, t: ti },
        );
    }
    if t.guard.is_some() {
        push(
            "negateGuard",
            format!("negateGuard:{sid}.{tid}"),
            format!("Negate the guard of {sid}.{tid}"),
            Change::NegateGuard { screen: si, t: ti },
        );
        push(
            "dropGuard",
            format!("dropGuard:{sid}.{tid}"),
            format!("Remove the guard of {sid}.{tid}"),
            Change::DropGuard { screen: si, t: ti },
        );
    }
    if !shape.leaves
        && let Some(other) = states.iter().find(|s| **s != t.to)
    {
        push(
            "retarget",
            format!("retarget:{sid}.{tid}"),
            format!("Send {sid}.{tid} to {other} instead of {}", t.to),
            Change::Retarget {
                screen: si,
                t: ti,
                to: (*other).to_owned(),
            },
        );
    }
    for field in t.assign.keys() {
        push(
            "dropAssign",
            format!("dropAssign:{sid}.{tid}.{field}"),
            format!("Leave {field} unassigned in {sid}.{tid}"),
            Change::DropAssign {
                screen: si,
                t: ti,
                field: field.clone(),
            },
        );
    }
    for n in 0..t.effects.len() {
        push(
            "dropEffect",
            format!("dropEffect:{sid}.{tid}.{n}"),
            format!("Remove effect {n} of {sid}.{tid}"),
            Change::DropEffect {
                screen: si,
                t: ti,
                n,
            },
        );
    }
}

/// The mutants of one use case's steps.
fn use_case_mutants(ui: usize, u: &UseCase, out: &mut Vec<Mutant>) {
    let uid = &u.meta.id;
    let other = |current: &str| u.errors.iter().find(|e| *e != current).cloned();
    for (j, step) in u.steps.iter().enumerate() {
        let element = join(&join(&join("/useCases", ui), "steps"), j);
        let sid = step.meta().id.clone();
        let target = Element::Step(uid.clone(), sid.clone());
        let mut push = |operator: &'static str, id: String, description: String, change: Change| {
            out.push(Mutant {
                id,
                operator,
                element: element.clone(),
                description,
                change,
                target: target.clone(),
            });
        };
        match step {
            Step::Check(c) => {
                push(
                    "dropCheck",
                    format!("dropCheck:{uid}.{sid}"),
                    format!("Remove the check {uid}.{sid}"),
                    Change::DropCheck { uc: ui, step: j },
                );
                if let Some(to) = other(&c.otherwise) {
                    push(
                        "swapError",
                        format!("swapError:{uid}.{sid}"),
                        format!("End {uid}.{sid} with {to} instead of {}", c.otherwise),
                        Change::SwapError {
                            uc: ui,
                            step: j,
                            port_error: None,
                            to,
                        },
                    );
                }
            }
            Step::Apply(a) => {
                if let Some(to) = other(&a.otherwise) {
                    push(
                        "swapError",
                        format!("swapError:{uid}.{sid}"),
                        format!("End {uid}.{sid} with {to} instead of {}", a.otherwise),
                        Change::SwapError {
                            uc: ui,
                            step: j,
                            port_error: None,
                            to,
                        },
                    );
                }
            }
            Step::Call(c) => {
                for (port_error, mapped) in &c.errors {
                    if let Some(to) = other(mapped) {
                        push(
                            "swapError",
                            format!("swapError:{uid}.{sid}.{port_error}"),
                            format!("Map {port_error} of {uid}.{sid} to {to} instead of {mapped}"),
                            Change::SwapError {
                                uc: ui,
                                step: j,
                                port_error: Some(port_error.clone()),
                                to,
                            },
                        );
                    }
                }
            }
            Step::Let(_) | Step::Return(_) => {}
        }
    }
}

/// Every node, depth first: its index path, its pointer and the node.
fn walk_nodes<'n>(
    nodes: &'n [Node],
    base: &str,
    path: &mut Vec<usize>,
    out: &mut Vec<(Vec<usize>, String, &'n Node)>,
) {
    for (j, n) in nodes.iter().enumerate() {
        let at = join(&join(base, j), n.tag());
        path.push(j);
        out.push((path.clone(), at.clone(), n));
        walk_nodes(n.children(), &join(&at, "children"), path, out);
        path.pop();
    }
}

fn find_node<'n>(nodes: &'n [Node], id: &str) -> Option<&'n Node> {
    nodes.iter().find_map(|n| {
        if n.meta().id == id {
            Some(n)
        } else {
            find_node(n.children(), id)
        }
    })
}

/// The content of an element in a feature body, by its IDs.
fn element_content(body: &FeatureBody, element: &Element) -> Option<Json> {
    let screen = |id: &str| body.screens.iter().find(|s| s.meta.id == id);
    match element {
        Element::Transition(s, t) => {
            let found = screen(s)?
                .machine
                .transitions
                .iter()
                .find(|x| x.meta.id == *t)?;
            serde_json::to_value(found).ok()
        }
        Element::Derived(s, d) => {
            let found = screen(s)?.derived.iter().find(|x| x.meta.id == *d)?;
            serde_json::to_value(found).ok()
        }
        Element::Node(s, n) => serde_json::to_value(find_node(&screen(s)?.view.nodes, n)?).ok(),
        Element::Step(u, st) => {
            let uc = body.use_cases.iter().find(|x| x.meta.id == *u)?;
            serde_json::to_value(uc.steps.iter().find(|x| x.meta().id == *st)?).ok()
        }
    }
}

/// A person's declaration that a mutant is equivalent (FS-SEM-36).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Declaration {
    /// The mutant.
    pub mutant: String,
    /// The version of the file it is declared for.
    pub version: String,
    /// Why.
    pub reason: String,
    /// Who.
    pub by: String,
}

/// What happened to a mutant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
pub enum Outcome {
    /// A scenario told it apart.
    Killed,
    /// Nothing told it apart.
    Survived {
        /// The walk that refutes a declaration of equivalence.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counterexample: Option<String>,
    },
    /// The changed copy does not check.
    Invalid,
    /// Declared equivalent, and no walk tells it apart.
    Equivalent {
        /// Why.
        reason: String,
        /// Who.
        by: String,
    },
}

/// A mutant in the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutantResult {
    /// The mutant.
    pub id: String,
    /// Its operator.
    pub operator: String,
    /// The pointer of the element it changes.
    pub element: String,
    /// What it changes.
    pub description: String,
    /// Whether this version changed that element.
    pub changed: bool,
    /// What happened.
    #[serde(flatten)]
    pub outcome: Outcome,
}

/// A feature's mutation report (FS-SEM-34).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// The IR ID.
    pub ir: String,
    /// Its version.
    pub version: String,
    /// The mutants.
    pub mutants: Vec<MutantResult>,
    /// Killed over countable.
    pub score: f64,
    /// The threshold it is held to.
    pub threshold: f64,
}

/// The walks' own measure (FS-SEM-37).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfTest {
    /// Valid mutants.
    pub valid: usize,
    /// Valid mutants the walks kill.
    pub walks_kill: usize,
    /// Valid mutants the written scenarios kill.
    pub scenarios_kill: usize,
    /// Mutants only the scenarios kill.
    pub only_scenarios: Vec<String>,
}

/// What reads a feature and its mutated copies.
pub struct Mutator<'s> {
    snapshot: &'s Snapshot,
    links: &'s Links<'s>,
    entry: &'s Entry,
    files: &'s BTreeMap<String, Compiled<'s>>,
    catalogue: Option<&'s sherpa_ir::catalogue::Catalogue>,
}

/// The result of every written scenario of a program.
type Runs = Vec<(String, RunResult)>;

pub(crate) fn differ(a: &RunResult, b: &RunResult) -> bool {
    a.passed() != b.passed() || a.records != b.records
}

impl<'s> Mutator<'s> {
    /// A mutator for `entry`, a feature, with its providers compiled in `files`.
    #[must_use]
    pub const fn new(
        snapshot: &'s Snapshot,
        links: &'s Links<'s>,
        entry: &'s Entry,
        files: &'s BTreeMap<String, Compiled<'s>>,
        catalogue: Option<&'s sherpa_ir::catalogue::Catalogue>,
    ) -> Self {
        Self {
            snapshot,
            links,
            entry,
            files,
            catalogue,
        }
    }

    /// The feature's body.
    pub(crate) const fn body(&self) -> Option<&'s FeatureBody> {
        match &self.entry.ir {
            IrFile::Feature(doc) => Some(&doc.body),
            _ => None,
        }
    }

    /// A copy of the file with `body`, or `None` when it cannot be written.
    fn copied(&self, body: FeatureBody) -> Option<Entry> {
        let IrFile::Feature(doc) = &self.entry.ir else {
            return None;
        };
        let mut copy = doc.clone();
        copy.body = body;
        let ir = IrFile::Feature(copy);
        let data = ir.to_json().ok()?;
        Some(Entry {
            path: self.entry.path.clone(),
            text: String::new(),
            tree: None,
            ir,
            data,
        })
    }

    /// Runs `f` on the program of a mutated copy; `None` when the copy is invalid.
    pub(crate) fn with_copy<T>(
        &self,
        mutant: &Mutant,
        f: impl FnOnce(&Program<'_>) -> T,
    ) -> Option<T> {
        let body = mutant.apply(self.body()?);
        self.with_body(body, f)
    }

    /// Runs `f` on the program of a copy of the file with `body`; `None` when the copy is invalid.
    pub(crate) fn with_body<T>(
        &self,
        body: FeatureBody,
        f: impl FnOnce(&Program<'_>) -> T,
    ) -> Option<T> {
        let entry = self.copied(body)?;
        let compiled = compile(self.snapshot, self.links, &entry);
        if !compiled.errors.is_empty() {
            return None;
        }
        let prog = Program {
            root: &compiled,
            files: self.files,
            catalogue: self.catalogue,
        };
        Some(f(&prog))
    }

    /// Whether a mutant's copy tells it apart from the file on the written scenarios: `None` when
    /// it is invalid.
    fn killed(&self, mutant: &Mutant, original: &Runs) -> Option<bool> {
        self.with_copy(mutant, |prog| {
            run_all(prog)
                .iter()
                .zip(original)
                .any(|((_, m), (_, o))| !m.passed() || differ(m, o))
        })
    }

    /// The first walk whose result differs between the file and the copy (FS-SEM-36).
    fn counterexample(
        &self,
        prog: &Program<'_>,
        own: Option<&Walks>,
        mutant: &Mutant,
    ) -> Option<String> {
        self.with_copy(mutant, |copy| {
            let theirs = walks(copy);
            let sets = [("file", own), ("mutant", theirs.as_ref())];
            for (label, set) in sets {
                for w in set.map_or(&[][..], |s| s.walks.as_slice()) {
                    let a = walk_drive(prog, w).map(|d| run(prog, &d, None, false));
                    let b = walk_drive(copy, w).map(|d| run(copy, &d, None, false));
                    let apart = match (&a, &b) {
                        (Some(a), Some(b)) => differ(a, b),
                        (None, None) => false,
                        _ => true,
                    };
                    if apart {
                        return Some(format!("{label}:{}", w.id));
                    }
                }
            }
            None
        })
        .flatten()
    }

    /// The mutation report of the file and its diagnostics (FS-SEM-34, FS-SEM-35, FS-SEM-36).
    /// `previous` is the previous frozen version of the file, when there is one.
    #[must_use]
    pub fn report(
        &self,
        prog: &Program<'_>,
        previous: Option<&Entry>,
        declarations: &[Declaration],
        threshold: f64,
    ) -> (Report, Vec<Diagnostic>) {
        let header = self.entry.ir.header();
        let version = header.version.to_string();
        let IrFile::Feature(doc) = &self.entry.ir else {
            let report = Report {
                ir: header.id.clone(),
                version,
                mutants: Vec::new(),
                score: 1.0,
                threshold,
            };
            return (report, Vec::new());
        };
        let before = previous.and_then(|e| match &e.ir {
            IrFile::Feature(d) => Some(&d.body),
            _ => None,
        });
        let original = run_all(prog);
        let mut own_walks = None;
        let mut results = Vec::new();
        for m in mutants(&doc.body) {
            let changed = before.is_none_or(|b| {
                element_content(b, &m.target) != element_content(&doc.body, &m.target)
            });
            let outcome = match self.killed(&m, &original) {
                None => Outcome::Invalid,
                Some(true) => Outcome::Killed,
                Some(false) => {
                    match declarations
                        .iter()
                        .find(|d| d.mutant == m.id && d.version == version)
                    {
                        None => Outcome::Survived {
                            counterexample: None,
                        },
                        Some(d) => {
                            let own = own_walks.get_or_insert_with(|| walks(prog));
                            match self.counterexample(prog, own.as_ref(), &m) {
                                Some(walk) => Outcome::Survived {
                                    counterexample: Some(walk),
                                },
                                None => Outcome::Equivalent {
                                    reason: d.reason.clone(),
                                    by: d.by.clone(),
                                },
                            }
                        }
                    }
                }
            };
            results.push(MutantResult {
                id: m.id,
                operator: m.operator.to_owned(),
                element: m.element,
                description: m.description,
                changed,
                outcome,
            });
        }
        let killed = results
            .iter()
            .filter(|r| r.outcome == Outcome::Killed)
            .count();
        let countable = results
            .iter()
            .filter(|r| matches!(r.outcome, Outcome::Killed | Outcome::Survived { .. }))
            .count();
        #[expect(
            clippy::cast_precision_loss,
            reason = "mutant counts are far below 2^52"
        )]
        let score = if countable == 0 {
            1.0
        } else {
            killed as f64 / countable as f64
        };
        let diagnostics = findings(&self.entry.path, &results, score, threshold);
        let report = Report {
            ir: header.id.clone(),
            version,
            mutants: results,
            score,
            threshold,
        };
        (report, diagnostics)
    }

    /// How many valid mutants the walks and the written scenarios kill (FS-SEM-37).
    #[must_use]
    pub fn self_test(&self, prog: &Program<'_>, stored: &Walks) -> SelfTest {
        let IrFile::Feature(doc) = &self.entry.ir else {
            return SelfTest {
                valid: 0,
                walks_kill: 0,
                scenarios_kill: 0,
                only_scenarios: Vec::new(),
            };
        };
        let original = run_all(prog);
        let mut out = SelfTest {
            valid: 0,
            walks_kill: 0,
            scenarios_kill: 0,
            only_scenarios: Vec::new(),
        };
        for m in mutants(&doc.body) {
            let Some((by_scenarios, by_walks)) = self.with_copy(&m, |copy| {
                let scenarios = run_all(copy)
                    .iter()
                    .zip(&original)
                    .any(|((_, a), (_, o))| !a.passed() || differ(a, o));
                let walks = stored.walks.iter().any(|w| {
                    walk_drive(copy, w).is_none_or(|d| {
                        let r = run(copy, &d, None, false);
                        !r.passed() || r.records != w.records
                    })
                });
                (scenarios, walks)
            }) else {
                continue;
            };
            out.valid += 1;
            out.scenarios_kill += usize::from(by_scenarios);
            out.walks_kill += usize::from(by_walks);
            if by_scenarios && !by_walks {
                out.only_scenarios.push(m.id);
            }
        }
        out
    }
}

/// The diagnostics of a mutation report (FS-SEM-34, FS-SEM-35).
fn findings(path: &str, results: &[MutantResult], score: f64, threshold: f64) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if score < threshold {
        diagnostics.push(
            Diagnostic::error(RuleId::new("ir/scenario/mutation"))
                .at(path, None)
                .with("score", format!("{score:.2}"))
                .with("threshold", format!("{threshold:.2}")),
        );
    }
    for r in results {
        if let Outcome::Survived { .. } = r.outcome {
            let d = if r.changed {
                Diagnostic::error(RuleId::new("ir/scenario/mutation-survivor-changed"))
            } else {
                Diagnostic::warning(RuleId::new("ir/scenario/mutation-survivor"))
            };
            diagnostics.push(
                d.at(path, None)
                    .pointer(r.element.clone())
                    .with("mutant", r.id.clone()),
            );
        }
    }
    diagnostics
}
