//! Scenarios proposed for surviving mutants (FS-SEM-49 to FS-SEM-53): the behaviour the written
//! scenarios leave untested, a run that tells each survivor apart, that run cut to its shortest
//! form, and the scenario it becomes. Nothing here is added to a file: a person accepts each
//! proposal.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value as Json;
use sherpa_expr::{Schema, Ty, TypePlace};
use sherpa_ir::model::common::{Args, Meta, Origin};
use sherpa_ir::model::feature::{
    Answer, Expect, FeatureBody, PortAnswer, Scenario, ScenarioStep, ScreenStart, Start,
};
use sherpa_ir::model::machine::Send;

use crate::mutants::{Mutant, Mutator, Outcome, Report, differ, mutants};
use crate::program::Program;
use crate::record::{MessageKind, Record, ViewEntry};
use crate::run::{Answered, Drive, DriveStart, DriveStep, RunResult, ValueSource, run};
use crate::scenarios::run_all;
use crate::values::retype;
use crate::walks::{Walker, seed};

/// How many walk indexes the search tries by default (FS-SEM-50).
pub const SEARCH_INDEXES: usize = 3000;

/// Untested behaviour: one element and its surviving mutants (FS-SEM-49).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    /// The element's path in the file.
    pub element: String,
    /// Its surviving mutants, by ID.
    pub mutants: Vec<String>,
    /// What each changes, in words.
    pub descriptions: Vec<String>,
}

/// A proposed scenario and the survivors it kills (FS-SEM-52).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    /// The scenario, ready to be added to the file.
    pub scenario: Scenario,
    /// The surviving mutants it kills, checked by running it.
    pub kills: Vec<String>,
}

/// What the search proposes for one file (FS-SEM-53).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposals {
    /// The IR ID.
    pub ir: String,
    /// The untested behaviour, by element.
    pub gaps: Vec<Gap>,
    /// The proposed scenarios, in the order they were chosen.
    pub proposals: Vec<Proposal>,
    /// Survivors no run told apart: candidates for an equivalence declaration (FS-SEM-36).
    pub unkilled: Vec<String>,
    /// Distinct runs the search drew.
    pub searched: usize,
}

/// The untested behaviour of a mutation report, grouped by element (FS-SEM-49).
#[must_use]
pub fn gaps(report: &Report) -> Vec<Gap> {
    let mut by: BTreeMap<&str, Gap> = BTreeMap::new();
    for m in &report.mutants {
        if let Outcome::Survived { .. } = m.outcome {
            let gap = by.entry(m.element.as_str()).or_insert_with(|| Gap {
                element: m.element.clone(),
                mutants: Vec::new(),
                descriptions: Vec::new(),
            });
            gap.mutants.push(m.id.clone());
            gap.descriptions.push(m.description.clone());
        }
    }
    by.into_values().collect()
}

/// A drawn run and its result on the file.
struct Candidate {
    drive: Drive<'static>,
    result: RunResult,
}

/// Runs `drive` on `prog`; a script with answers left over is cut to the answers used.
fn settle(prog: &Program<'_>, mut drive: Drive<'static>) -> Option<Candidate> {
    let mut result = run(prog, &drive, None, false);
    if result
        .failure
        .as_ref()
        .is_some_and(|f| f.kind == "sem/answer-unused")
    {
        let used: usize = result.records.iter().map(|r| r.calls.len()).sum();
        drive.answers.truncate(used);
        result = run(prog, &drive, None, false);
    }
    result.passed().then_some(Candidate { drive, result })
}

/// Whether `drive` tells the mutated program apart from the file's result.
fn tells(copy: &Program<'_>, c: &Candidate) -> bool {
    differ(&run(copy, &c.drive, None, false), &c.result)
}

impl Mutator<'_> {
    /// The scenarios proposed for the survivors of `report` (FS-SEM-50 to FS-SEM-53), drawing
    /// runs from `indexes` walk indexes ([`SEARCH_INDEXES`] by default).
    #[must_use]
    pub fn propose(&self, prog: &Program<'_>, report: &Report, indexes: usize) -> Proposals {
        let ir = report.ir.clone();
        let gaps = gaps(report);
        let survivors: Vec<Mutant> = self.body().map_or_else(Vec::new, |b| {
            mutants(b)
                .into_iter()
                .filter(|m| {
                    report
                        .mutants
                        .iter()
                        .any(|r| r.id == m.id && matches!(r.outcome, Outcome::Survived { .. }))
                })
                .collect()
        });
        let mut pool = pool(prog, indexes);
        let mut kills = self.kill_matrix(&survivors, &pool);
        let missed: Vec<usize> = (0..survivors.len())
            .filter(|k| !kills.iter().any(|set| set.contains(k)))
            .collect();
        if !missed.is_empty() {
            let longer = repeated(prog, &pool);
            for c in longer {
                let hits: BTreeSet<usize> = missed
                    .iter()
                    .copied()
                    .filter(|&k| {
                        self.with_copy(&survivors[k], |copy| tells(copy, &c))
                            .unwrap_or(false)
                    })
                    .collect();
                if !hits.is_empty() {
                    pool.push(c);
                    kills.push(hits);
                }
            }
        }
        let mut uncovered: BTreeSet<usize> = (0..survivors.len()).collect();
        let mut proposals: Vec<Proposal> = Vec::new();
        let mut walker = Walker::new(prog);
        for k in 0..survivors.len() {
            if !uncovered.contains(&k) {
                continue;
            }
            let Some(best) = shortest_run(&pool, &kills, k) else {
                continue;
            };
            let Some(body) = self.body() else { break };
            let shrunk = self.shrink(prog, &pool[best], &survivors, &[k]);
            let plain = match walker.as_mut() {
                Some(w) => self.simplify(prog, w, shrunk, &survivors[k]),
                None => shrunk,
            };
            let id = format!("proposed{}", proposals.len() + 1);
            let Some(scenario) = self.scenario(prog, &plain, &survivors[k], &id) else {
                continue;
            };
            let killed = self.verify(body, &scenario, &survivors, &uncovered);
            if !killed.contains(&k) {
                continue;
            }
            for c in &killed {
                uncovered.remove(c);
            }
            proposals.push(Proposal {
                scenario: described(scenario, &survivors, &killed),
                kills: killed.iter().map(|&c| survivors[c].id.clone()).collect(),
            });
        }
        Proposals {
            ir,
            gaps,
            proposals,
            unkilled: uncovered.iter().map(|&k| survivors[k].id.clone()).collect(),
            searched: pool.len(),
        }
    }

    /// For each run of the pool, the survivors it tells apart (FS-SEM-51).
    fn kill_matrix(&self, survivors: &[Mutant], pool: &[Candidate]) -> Vec<BTreeSet<usize>> {
        let mut kills = vec![BTreeSet::new(); pool.len()];
        for (k, m) in survivors.iter().enumerate() {
            let hits = self
                .with_copy(m, |copy| {
                    pool.iter()
                        .enumerate()
                        .filter(|(_, c)| tells(copy, c))
                        .map(|(i, _)| i)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for i in hits {
                kills[i].insert(k);
            }
        }
        kills
    }

    /// Whether `c` tells every target apart.
    fn kills_all(&self, c: &Candidate, survivors: &[Mutant], targets: &[usize]) -> bool {
        targets.iter().all(|&k| {
            self.with_copy(&survivors[k], |copy| tells(copy, c))
                .unwrap_or(false)
        })
    }

    /// The shortest form of a run that still tells every target apart (FS-SEM-51): the shortest
    /// prefix of its steps, then each step left out in turn.
    fn shrink(
        &self,
        prog: &Program<'_>,
        c: &Candidate,
        survivors: &[Mutant],
        targets: &[usize],
    ) -> Candidate {
        let with_steps = |steps: Vec<DriveStep<'static>>| {
            let mut d = c.drive.clone();
            d.steps = steps;
            settle(prog, d)
        };
        let mut best = Candidate {
            drive: c.drive.clone(),
            result: c.result.clone(),
        };
        for n in 0..best.drive.steps.len() {
            if let Some(cand) = with_steps(best.drive.steps[..n].to_vec())
                && self.kills_all(&cand, survivors, targets)
            {
                best = cand;
                break;
            }
        }
        let mut i = 0;
        while i < best.drive.steps.len() {
            let mut steps = best.drive.steps.clone();
            steps.remove(i);
            match with_steps(steps) {
                Some(cand) if self.kills_all(&cand, survivors, targets) => best = cand,
                _ => i += 1,
            }
        }
        best
    }

    /// A run with plainer values where they still tell `target` apart (FS-SEM-51): each list in
    /// a port answer loses items, then each answer and each event argument is replaced by a plain
    /// value of its type.
    fn simplify(
        &self,
        prog: &Program<'_>,
        walker: &mut Walker<'_, '_>,
        c: Candidate,
        target: &Mutant,
    ) -> Candidate {
        let keeps = |d: Drive<'static>| {
            settle(prog, d).filter(|cand| {
                self.with_copy(target, |copy| tells(copy, cand))
                    .unwrap_or(false)
            })
        };
        let mut best = c;
        for j in 0..best.drive.answers.len() {
            let Answered::Returns(ValueSource::Value(v)) = &best.drive.answers[j].answer else {
                continue;
            };
            let Some(ty) = prog
                .root
                .typing
                .operation(&best.drive.answers[j].operation)
                .and_then(|(op, port)| prog.root.typing.ty(port, &op.output, TypePlace::Output))
            else {
                continue;
            };
            for value in plainer(walker, v, &ty) {
                let mut d = best.drive.clone();
                d.answers[j].answer = Answered::Returns(ValueSource::Value(value));
                if let Some(cand) = keeps(d) {
                    best = cand;
                    break;
                }
            }
        }
        for j in 0..best.drive.steps.len() {
            let DriveStep::Send { event, with } = best.drive.steps[j].clone() else {
                continue;
            };
            let Some(params) = event_params(prog, &best.result.records, j, &event) else {
                continue;
            };
            for a in 0..with.len() {
                let (name, ValueSource::Value(v)) = &with[a] else {
                    continue;
                };
                let Some(ty) = params
                    .iter()
                    .find(|(p, _)| p == name)
                    .and_then(|(_, t)| prog.root.typing.local(t, TypePlace::Value))
                else {
                    continue;
                };
                for value in plainer(walker, v, &ty) {
                    let mut d = best.drive.clone();
                    if let DriveStep::Send { with, .. } = &mut d.steps[j] {
                        with[a].1 = ValueSource::Value(value);
                    }
                    if let Some(cand) = keeps(d) {
                        best = cand;
                        break;
                    }
                }
            }
        }
        best
    }

    /// The survivors `scenario` kills once added to the file, checked by running it (FS-SEM-52).
    fn verify(
        &self,
        body: &FeatureBody,
        scenario: &Scenario,
        survivors: &[Mutant],
        uncovered: &BTreeSet<usize>,
    ) -> Vec<usize> {
        let mut with = body.clone();
        with.scenarios.push(scenario.clone());
        let original = self.with_body(with.clone(), |p| run_all(p).pop());
        let Some(Some((_, own))) = original else {
            return Vec::new();
        };
        if !own.passed() {
            return Vec::new();
        }
        uncovered
            .iter()
            .copied()
            .filter(|&k| {
                self.with_body(survivors[k].apply(&with), |copy| {
                    run_all(copy)
                        .pop()
                        .is_some_and(|(_, r)| !r.passed() || differ(&r, &own))
                })
                .unwrap_or(false)
            })
            .collect()
    }

    /// A shrunk run written as a scenario of the file (FS-SEM-52), or `None` when it cannot be.
    fn scenario(
        &self,
        prog: &Program<'_>,
        c: &Candidate,
        first: &Mutant,
        id: &str,
    ) -> Option<Scenario> {
        let body = prog.feature()?;
        let traced = run(prog, &c.drive, None, true);
        let theirs = self.with_copy(first, |copy| run(copy, &c.drive, None, false))?;
        let apart = c
            .result
            .records
            .iter()
            .zip(
                theirs
                    .records
                    .iter()
                    .map(Some)
                    .chain(std::iter::repeat(None)),
            )
            .position(|(a, b)| b != Some(a));
        let covers = covers_of(&traced);
        if covers.is_empty() {
            return None;
        }
        let start = match &c.drive.start {
            DriveStart::Entry(e) => Start::Entry(e.clone()),
            DriveStart::Screen { id, with } => {
                let screen = body.screens.iter().find(|s| s.meta.id == *id)?;
                let mut args = Args::new();
                for (k, v) in with {
                    let p = screen.params.iter().find(|p| p.meta.id == *k)?;
                    args.insert(k.clone(), source_literal(prog, v, &p.ty)?);
                }
                Start::Screen(ScreenStart {
                    id: id.clone(),
                    with: args,
                })
            }
        };
        let ports = ports_of(prog, &c.drive)?;
        let records = &c.result.records;
        let theirs_at = |j: usize| theirs.records.get(j);
        let mut steps = Vec::new();
        steps.extend(expect_of(prog, &records[0], theirs_at(0), apart == Some(0)));
        for (j, step) in c.drive.steps.iter().enumerate() {
            let DriveStep::Send { event, with } = step else {
                return None;
            };
            let on = records.get(j)?.screen.as_deref()?;
            let screen = body.screens.iter().find(|s| s.meta.id == on)?;
            let ev = screen.machine.events.iter().find(|e| e.meta.id == *event)?;
            let mut args = Args::new();
            for (k, v) in with {
                let p = ev.params.iter().find(|p| p.meta.id == *k)?;
                args.insert(k.clone(), source_literal(prog, v, &p.ty)?);
            }
            steps.push(ScenarioStep::Send(Send {
                event: event.clone(),
                with: args,
            }));
            let last = j + 1 == c.drive.steps.len();
            if last || apart == Some(j + 1) {
                let r = records.get(j + 1)?;
                steps.extend(expect_of(prog, r, theirs_at(j + 1), apart == Some(j + 1)));
            }
        }
        Some(Scenario {
            meta: Meta {
                id: id.to_owned(),
                title: format!("Proposed scenario {}", &id["proposed".len()..]),
                description: "Proposed by the engine.".to_owned(),
                rationale: None,
                origin: Vec::new(),
                annotations: None,
            },
            covers,
            start,
            ports,
            steps,
        })
    }
}

/// A value as a literal of the type the file writes as `ty`.
fn source_literal(prog: &Program<'_>, v: &ValueSource, ty: &str) -> Option<String> {
    let ValueSource::Value(v) = v else {
        return None;
    };
    let t = prog.root.typing.local(ty, TypePlace::Value)?;
    literal(v, &t, prog.root.env.schema())
}

/// The use cases a traced run runs and the feature errors they end with, in order (FS-SEM-52).
fn covers_of(traced: &RunResult) -> Vec<String> {
    let mut covers: Vec<String> = Vec::new();
    for m in &traced.messages {
        let key = match m.kind {
            MessageKind::Run => "useCase",
            MessageKind::Return => "error",
            _ => continue,
        };
        if let Some(Json::String(v)) = m.label.get(key)
            && !covers.contains(v)
        {
            covers.push(v.clone());
        }
    }
    covers
}

/// The port answers of a drive as a scenario writes them.
fn ports_of(prog: &Program<'_>, drive: &Drive) -> Option<Vec<PortAnswer>> {
    let schema = prog.root.env.schema();
    let mut ports = Vec::new();
    for a in &drive.answers {
        let answer = match &a.answer {
            Answered::Fails(e) => Answer::Fails(e.clone()),
            Answered::Returns(ValueSource::Value(v)) => {
                let (op, port) = prog.root.typing.operation(&a.operation)?;
                let ty = prog.root.typing.ty(port, &op.output, TypePlace::Output)?;
                Answer::Returns(literal(v, &ty, schema)?)
            }
            Answered::Returns(ValueSource::Expr(_)) => return None,
        };
        ports.push(PortAnswer {
            operation: a.operation.clone(),
            expect: Vec::new(),
            answer,
        });
    }
    Some(ports)
}

/// The shortest run of the pool that tells survivor `k` apart; ties go to the earlier run.
fn shortest_run(pool: &[Candidate], kills: &[BTreeSet<usize>], k: usize) -> Option<usize> {
    (0..pool.len())
        .filter(|&i| kills[i].contains(&k))
        .min_by_key(|&i| (pool[i].drive.steps.len(), i))
}

/// The distinct runs drawn for the search (FS-SEM-50), from a seed of their own.
fn pool(prog: &Program<'_>, indexes: usize) -> Vec<Candidate> {
    let Some(mut walker) = Walker::new(prog) else {
        return Vec::new();
    };
    let Ok(base) = seed(&prog.entry().data) else {
        return Vec::new();
    };
    let seed = format!("{base}:propose");
    let mut out: Vec<Candidate> = Vec::new();
    for index in 0..indexes {
        let Some((draft, records)) = walker.walk(&seed, index) else {
            continue;
        };
        if out.iter().any(|c| c.result.records == records) {
            continue;
        }
        if let Some(c) = settle(prog, draft.drive("search")) {
            out.push(c);
        }
    }
    out
}

/// Plainer values than `v` of `ty`, plainest first: a list without each of its items, then the
/// first plain values of the type.
fn plainer(walker: &mut Walker<'_, '_>, v: &sherpa_expr::Val, ty: &Ty) -> Vec<sherpa_expr::Val> {
    use sherpa_expr::Val;
    let mut out = Vec::new();
    if let Val::List(items) = v {
        if !items.is_empty() {
            out.push(Val::List(items[..1].to_vec()));
        }
        for i in 0..items.len() {
            let mut fewer = items.clone();
            fewer.remove(i);
            out.push(Val::List(fewer));
        }
    }
    out.extend(walker.plain(ty).into_iter().take(3));
    out.retain(|x| x != v);
    out
}

/// The parameters `(name, type text)` of `event` on the screen on top before step `j`.
fn event_params(
    prog: &Program<'_>,
    records: &[Record],
    j: usize,
    event: &str,
) -> Option<Vec<(String, String)>> {
    let on = records.get(j)?.screen.as_deref()?;
    let screen = prog.feature()?.screens.iter().find(|s| s.meta.id == on)?;
    let ev = screen.machine.events.iter().find(|e| e.meta.id == event)?;
    Some(
        ev.params
            .iter()
            .map(|p| (p.meta.id.clone(), p.ty.clone()))
            .collect(),
    )
}

/// How many times the search repeats a run's last event to reach a limit (FS-SEM-50).
pub const REPEATS: [usize; 4] = [8, 16, 32, 64];

/// Runs that repeat the last event of a run of the pool, once per screen, state and event the
/// pool ends a run with (FS-SEM-50): limits a short run cannot reach.
fn repeated(prog: &Program<'_>, pool: &[Candidate]) -> Vec<Candidate> {
    let mut seen: BTreeSet<(Option<String>, Option<String>, String)> = BTreeSet::new();
    let mut out = Vec::new();
    for c in pool {
        let Some(DriveStep::Send { event, .. }) = c.drive.steps.last() else {
            continue;
        };
        let n = c.drive.steps.len();
        let Some(before) = c.result.records.get(n - 1) else {
            continue;
        };
        if !seen.insert((before.screen.clone(), before.state.clone(), event.clone())) {
            continue;
        }
        for times in REPEATS {
            let mut d = c.drive.clone();
            let last = d.steps[n - 1].clone();
            d.steps.extend(std::iter::repeat_n(last, times));
            if let Some(longer) = settle(prog, d) {
                out.push(longer);
            }
        }
    }
    out
}

/// The expectation after a record: its screen and state and, where the mutant's record differs,
/// the fields and nodes that tell them apart.
fn expect_of(
    prog: &Program<'_>,
    record: &Record,
    theirs: Option<&Record>,
    apart: bool,
) -> Option<ScenarioStep> {
    let screen = record.screen.clone()?;
    let state = record.state.clone()?;
    let mut expect = Expect {
        screen,
        state,
        condition: None,
        visible: Vec::new(),
        hidden: Vec::new(),
    };
    if apart && let Some(theirs) = theirs {
        let body = prog.feature()?;
        let screen = body.screens.iter().find(|x| x.meta.id == expect.screen)?;
        let schema = prog.root.env.schema();
        let mut parts = Vec::new();
        let typed = screen
            .fields
            .iter()
            .map(|f| (&f.meta.id, &f.ty, &record.view_state, &theirs.view_state))
            .chain(
                screen
                    .derived
                    .iter()
                    .map(|d| (&d.meta.id, &d.ty, &record.derived, &theirs.derived)),
            );
        for (name, ty, ours, other) in typed {
            let (Some(mine), theirs_value) = (ours.get(name), other.get(name)) else {
                continue;
            };
            if theirs_value == Some(mine) {
                continue;
            }
            let typ = prog.root.typing.local(ty, TypePlace::Value)?;
            let value = sherpa_expr::from_wire(mine, &typ, schema).ok()?;
            parts.push(format!("{name} == {}", literal(&value, &typ, schema)?));
        }
        if !parts.is_empty() {
            expect.condition = Some(parts.join(" && "));
        }
        let ours = ids(&record.view);
        let other = ids(&theirs.view);
        expect.visible = ours.difference(&other).cloned().collect();
        expect.hidden = other.difference(&ours).cloned().collect();
    }
    Some(ScenarioStep::Expect(expect))
}

/// Every node ID of a view tree.
fn ids(view: &[ViewEntry]) -> BTreeSet<String> {
    fn add(e: &ViewEntry, out: &mut BTreeSet<String>) {
        out.insert(e.id.clone());
        for c in &e.children {
            add(c, out);
        }
    }
    let mut out = BTreeSet::new();
    for e in view {
        add(e, &mut out);
    }
    out
}

/// A proposal's description: what it tells apart, in at most 240 characters.
fn described(mut scenario: Scenario, survivors: &[Mutant], killed: &[usize]) -> Scenario {
    let mut from: Vec<String> = Vec::new();
    for &k in killed {
        let id = survivors[k].element_id().to_owned();
        if !from.contains(&id) {
            from.push(id);
        }
    }
    scenario.meta.origin = vec![Origin::Inference(from)];
    let mut text = String::from("Tells apart: ");
    for (n, &k) in killed.iter().enumerate() {
        let part = if n == 0 {
            survivors[k].description.clone()
        } else {
            format!("; {}", survivors[k].description)
        };
        if text.chars().count() + part.chars().count() > 236 {
            text.push_str(" …");
            break;
        }
        text.push_str(&part);
    }
    scenario.meta.description = text;
    scenario
}

/// A CEL string literal.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A value as a CEL literal of `ty`, as the file names its types; `None` for values with no
/// literal (bytes).
#[must_use]
pub fn literal(v: &sherpa_expr::Val, ty: &Ty, schema: &Schema) -> Option<String> {
    use sherpa_expr::Val;
    let v = retype(v, ty, schema);
    Some(match (&v, ty) {
        (Val::Unit, _) => "null".to_owned(),
        (Val::Optional(None), _) => "optional.none()".to_owned(),
        (Val::Optional(Some(inner)), Ty::Optional(t)) => {
            format!("optional.of({})", literal(inner, t, schema)?)
        }
        (Val::Bool(b), _) => b.to_string(),
        (Val::Int(i), _) => i.to_string(),
        (Val::Double(d), _) => {
            let t = d.to_string();
            if t.contains(['.', 'e', 'E', 'N', 'i']) {
                t
            } else {
                format!("{t}.0")
            }
        }
        (Val::String(s), _) => quoted(s),
        (Val::Timestamp(t), _) => {
            format!(
                "timestamp({})",
                quoted(&sherpa_expr::time::write_instant(*t).ok()?)
            )
        }
        (Val::Duration(d), _) => {
            format!(
                "duration({})",
                quoted(&sherpa_expr::time::write_span(*d).ok()?)
            )
        }
        (Val::List(items), Ty::List(item)) => {
            let parts: Option<Vec<String>> =
                items.iter().map(|x| literal(x, item, schema)).collect();
            format!("[{}]", parts?.join(", "))
        }
        (Val::Map(m), Ty::Map(kt, vt)) => {
            let mut parts = Vec::new();
            for (k, x) in m {
                parts.push(format!(
                    "{}: {}",
                    literal(&k.to_val(), kt, schema)?,
                    literal(x, vt, schema)?
                ));
            }
            format!("{{{}}}", parts.join(", "))
        }
        (Val::Record(r), Ty::Record(name)) => {
            let record = schema.records.get(name)?;
            let mut parts = Vec::new();
            for (field, fty) in &record.fields {
                let Some(x) = r.fields.get(field) else {
                    continue;
                };
                let text = match fty {
                    Ty::Optional(inner) => match x {
                        Val::Optional(Some(y)) => {
                            format!("optional.of({})", literal(y, inner, schema)?)
                        }
                        Val::Optional(None) => continue,
                        y => format!("optional.of({})", literal(y, inner, schema)?),
                    },
                    other => literal(x, other, schema)?,
                };
                parts.push(format!("{field}: {text}"));
            }
            format!("{name}{{{}}}", parts.join(", "))
        }
        _ => return None,
    })
}
