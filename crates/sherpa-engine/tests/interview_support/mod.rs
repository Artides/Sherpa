//! Helpers for the interview tests: a world (a project, a machine folder, a runner answering from
//! authored answers keyed by call label, a clock the scenario moves, failpoints), the authored
//! answers of E01 read from Lend's brief fixture, and the scripted developer's loop that drives a
//! scenario through `flow next` and the acts (16-reference-app.md FS-APP-16…24). Nothing here
//! reaches a model.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sherpa_base::{Clock, FixedClock, IdSource, RecordId, SeededIds, Timestamp};
use sherpa_brief::check::Context;
use sherpa_brief::model::{By, Link, Then, TurnBody};
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::question::PlatformWords;
use sherpa_brief::{Brief, LinkId, Phase, load};
use sherpa_engine::flow::{self, Kind};
use sherpa_engine::interview::acts::{self, Accept, Amend, Ready, Start};
use sherpa_engine::interview::propose;
use sherpa_engine::interview::{
    Act, Env, Failpoints, InterviewError, Next, Ran, Settings, Status, next, status,
};
use sherpa_model::{Answer, CallCache, ModelConfig, Providers, Recording, Request, RunLog, Runner};
use sherpa_testkit::authored::Authored;
use sherpa_testkit::developer::{OnBanner, Plan, Script, Then as PlanThen};

pub const AUTHOR: &str = "Lend Developer <developer@lend.example>";
pub const FLOW: &str = "CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f";
pub const REQUEST: &str = "I want a small app to keep track of the things I lend to friends: what I lent, to whom, and when it should come back. Remind me when something is due, and let me pick the friend from my phone's contacts. It's for iPhone and Android.";

/// The base configuration: three tiers on the subscription.
pub const BASE: &str = "
providers:
  sub: {kind: claude-code}
models:
  m-big: {inputPerMTok: 4, outputPerMTok: 20}
  m-mid: {inputPerMTok: 2, outputPerMTok: 10}
  m-small: {inputPerMTok: 1, outputPerMTok: 5}
tiers:
  top: {provider: sub, model: m-big, effort: high}
  balanced: {provider: sub, model: m-mid, effort: medium}
  low: {provider: sub, model: m-small, effort: low}
";

/// Lend's brief fixture: the expected records of E01 from its request to architectural ready.
pub fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sherpa-brief/tests/fixtures/lend")
}

pub fn fixture_text(name: &str) -> String {
    std::fs::read_to_string(fixture().join(".sherpa/briefs").join(name)).unwrap()
}

pub fn yaml(text: &str) -> Value {
    let source = sherpa_text::read(text, "x.yaml");
    assert!(source.is_clean(), "{:?}", source.diagnostics);
    source.root.map_or(Value::Null, |n| n.to_json())
}

pub fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A clock the scenario sets before each act.
pub struct StepClock(Mutex<Timestamp>);

impl StepClock {
    pub fn new() -> Self {
        Self(Mutex::new(at("2027-01-04T09:00:00Z")))
    }

    /// The clock at 09:00 plus `n` minutes on 2027-01-04: the time of a developer turn `n`.
    pub fn turn(&self, n: u32) {
        let t = at(&format!("2027-01-04T{:02}:{:02}:00Z", 9 + n / 60, n % 60));
        *self.0.lock().unwrap() = t;
    }
}

impl Clock for StepClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().unwrap()
    }
}

/// The flow ID of Lend's fixture first, then seeded IDs.
pub struct Ids {
    first: Mutex<bool>,
    seeded: SeededIds<FixedClock>,
}

impl IdSource for Ids {
    fn next(&self) -> uuid::Uuid {
        let mut first = self.first.lock().unwrap();
        if *first {
            *first = false;
            return FLOW.parse::<RecordId>().unwrap().uuid();
        }
        self.seeded.next()
    }
}

/// Failpoints for the tests. Off by default; `every_site` stops once at every site: the `k`-th
/// time a point is passed without stopping is a site, so after a stop the resumed run passes
/// the same site and goes on (FS-BRIEF-42).
#[derive(Default)]
pub struct Kill {
    every: Mutex<bool>,
    passed: Mutex<BTreeMap<String, usize>>,
    stopped: Mutex<Vec<(String, usize)>>,
}

impl Kill {
    pub fn every_site(&self) {
        *self.every.lock().unwrap() = true;
    }

    pub fn off(&self) {
        *self.every.lock().unwrap() = false;
    }

    /// The sites stopped at, in order.
    pub fn stopped(&self) -> Vec<(String, usize)> {
        self.stopped.lock().unwrap().clone()
    }
}

impl Failpoints for Kill {
    fn reached(&self, point: &'static str) -> bool {
        if !*self.every.lock().unwrap() {
            return false;
        }
        let mut passed = self.passed.lock().unwrap();
        let k = passed.get(point).copied().unwrap_or(0);
        let mut stopped = self.stopped.lock().unwrap();
        if stopped.iter().any(|(p, n)| p == point && *n == k) {
            *passed.entry(point.to_owned()).or_default() += 1;
            false
        } else {
            stopped.push((point.to_owned(), k));
            true
        }
    }
}

/// The labels of the calls the provider answered.
pub type Calls = Arc<Mutex<Vec<String>>>;

/// A runner whose provider answers from `authored`, recording each label; an unplanned label
/// gets no answer (`model/unrecorded`).
pub fn runner(machine: &Path, config: ModelConfig, authored: Authored) -> (Runner, Calls) {
    runner_from(
        machine,
        config,
        Box::new(move |request: &Request| authored.get(request.label.as_str()).cloned()),
    )
}

/// What a scripted provider answers a request with: its output, or none (`model/unrecorded`).
pub type Answerer = Box<dyn Fn(&Request) -> Option<Value> + Send + Sync>;

/// A runner whose provider answers with `answer`, recording each label.
pub fn runner_from(machine: &Path, config: ModelConfig, answer: Answerer) -> (Runner, Calls) {
    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&calls);
    let recording = Recording::parse("answers: []\n", "authored.yaml")
        .unwrap()
        .with_stand_in(Box::new(move |request: &Request| {
            let label = request.label.as_str().to_owned();
            seen.lock().unwrap().push(label);
            answer(request).map(|output| Answer {
                output: Some(output),
                ..Answer::default()
            })
        }));
    let runner = Runner::new(
        config,
        Providers::Every(Arc::new(recording)),
        CallCache::new(machine.join("cache/calls")),
        RunLog::open(
            machine.join("runs/R1.jsonl"),
            "R1",
            Box::new(FixedClock::new(at("2027-01-05T10:00:00Z"))),
        ),
    )
    .with_capture(Some(machine.join("capture.jsonl")));
    (runner, calls)
}

pub fn config(extra: &str) -> ModelConfig {
    let text = format!("{BASE}{extra}");
    let (c, d) = ModelConfig::load(&yaml(&text), ".sherpa/config.yaml");
    c.unwrap_or_else(|| panic!("the configuration does not load: {d:?}"))
}

/// The captured prompts, one JSON object per call.
pub fn captured(machine: &Path) -> Vec<Value> {
    std::fs::read_to_string(machine.join("capture.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Everything a scenario runs in.
pub struct World {
    pub root: tempfile::TempDir,
    pub machine: tempfile::TempDir,
    pub runner: Runner,
    pub calls: Calls,
    pub ids: Ids,
    pub clock: StepClock,
    pub settings: Settings,
    pub context: Context,
    pub platform: PlatformWords,
    pub vocabulary: Vocabulary,
    pub kill: Kill,
}

impl World {
    pub fn new(authored: Authored) -> Self {
        Self::with(authored, "", Settings::default())
    }

    pub fn with(authored: Authored, extra: &str, settings: Settings) -> Self {
        Self::with_answerer(
            Box::new(move |request: &Request| authored.get(request.label.as_str()).cloned()),
            extra,
            settings,
        )
    }

    pub fn with_answerer(answer: Answerer, extra: &str, settings: Settings) -> Self {
        let root = tempfile::tempdir().unwrap();
        let machine = tempfile::tempdir().unwrap();
        let (runner, calls) = runner_from(machine.path(), config(extra), answer);
        Self {
            root,
            machine,
            runner,
            calls,
            ids: Ids {
                first: Mutex::new(true),
                seeded: SeededIds::new(FixedClock::new(at("2027-01-04T09:00:00Z")), 7),
            },
            clock: StepClock::new(),
            settings,
            context: Context {
                targets: Some(["android".to_owned(), "ios".to_owned()].into()),
            },
            platform: PlatformWords::default(),
            vocabulary: Vocabulary::all(),
            kill: Kill::default(),
        }
    }

    /// Draws further IDs from `seed`, with no fixed first ID: for a world copied from a stage
    /// whose flows already drew theirs.
    pub fn reseed(&mut self, seed: u64) {
        self.ids = Ids {
            first: Mutex::new(false),
            seeded: SeededIds::new(FixedClock::new(at("2027-02-01T09:00:00Z")), seed),
        };
    }

    pub fn env(&self) -> Env<'_> {
        Env {
            root: self.root.path(),
            runner: &self.runner,
            ids: &self.ids,
            clock: &self.clock,
            settings: &self.settings,
            context: &self.context,
            platform: &self.platform,
            vocabulary: &self.vocabulary,
            failpoints: &self.kill,
            code: None,
            acts: None,
        }
    }

    pub fn root(&self) -> &Path {
        self.root.path()
    }

    /// The world's flow: the one record in its project, or E01's ID before it is started.
    pub fn flow(&self) -> RecordId {
        let records = flow::all(self.root());
        match records.as_slice() {
            [one] => one.id,
            _ => FLOW.parse().unwrap(),
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    pub fn status(&self) -> Status {
        let record = flow::read(self.root(), &self.flow()).unwrap();
        status(self.root(), &record, &self.settings).unwrap()
    }

    /// Starts E01's flow with Lend's request.
    pub fn start(&self) -> RecordId {
        self.clock.turn(0);
        acts::start(
            &self.env(),
            &Start {
                brief: "lend".into(),
                request: REQUEST.into(),
                author: AUTHOR.into(),
                kind: Kind::Create,
            },
        )
        .unwrap()
    }

    pub fn link(&self, n: u32) -> Link {
        let files = load::link_files(self.root(), "lend").unwrap();
        let id = LinkId::new("lend", n);
        let kind = files[&id];
        let path = sherpa_brief::write::link_path(&id, kind);
        let text = std::fs::read_to_string(self.root().join(path)).unwrap();
        load::read_link(&text, "x").value.unwrap()
    }

    pub fn brief(&self) -> Brief {
        let loaded = load::load(self.root(), "lend", &self.context);
        loaded.brief.unwrap()
    }

    pub fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.root().join(".sherpa/briefs").join(name)).unwrap()
    }
}

/// The interviewer's answer that wrote question turn `t` (FS-BRIEF-12): the bare question, its
/// options and proposed one, and the labels.
pub fn interviewer_answer(turn: &sherpa_brief::Turn) -> Option<Value> {
    let TurnBody::Question(q) = &turn.body else {
        return None;
    };
    let question = if q.options.is_empty() {
        q.text.clone()
    } else {
        q.text.split("\n\n").next().unwrap().to_owned()
    };
    let mut v = json!({
        "kind": "question",
        "question": question,
        "options": q.options,
        "proposed": q.proposed.clone().unwrap_or_default(),
        "topic": q.topic,
        "settled": q.settled,
    });
    if let Some(flag) = &q.flag {
        v["flag"] = json!({"propose": flag.propose, "why": flag.why});
    }
    Some(v)
}

fn writer_entries(section: &Value, turns: Option<u32>) -> Value {
    Value::Array(
        section
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let mut e = e.clone();
                let o = e.as_object_mut().unwrap();
                o.insert("id".into(), json!("new"));
                o.remove("added");
                o.remove("link");
                o.remove("proposal");
                if let Some(n) = turns {
                    o.insert("turns".into(), json!([n]));
                }
                e
            })
            .collect(),
    )
}

/// E01's authored answers (FS-APP-43…45), read from Lend's fixture: the interviewer's questions
/// of `lend.1`, the brief writer's functional sections, the architect's proposals of
/// `proposals.json`, the delta writer's architecture entries citing the accept turn, and G1
/// finding nothing.
pub fn e01_answers() -> Authored {
    let mut a = Authored::new();
    let link = load::read_link(&fixture_text("lend.1.functional.yaml"), "x")
        .value
        .unwrap();
    for t in &link.turns {
        if t.by == By::Interviewer
            && let Some(v) = interviewer_answer(t)
        {
            a.insert(format!("interview.turn:lend.1:{}", t.n), v);
        }
    }
    let brief = yaml(&fixture_text("lend.brief.yaml"));
    let review = link
        .turns
        .iter()
        .find(|t| matches!(t.body, TurnBody::Review(_)))
        .unwrap()
        .n;
    let mut write = json!({
        "title": brief["title"],
        "summary": brief["domain"]["summary"],
        "terms": brief["domain"]["terms"],
    });
    for key in [
        "results",
        "guardrails",
        "outOfScope",
        "nonFunctional",
        "openQuestions",
    ] {
        write[key] = writer_entries(&brief[key], None);
    }
    a.insert(format!("brief.write:lend.1:{review}:1"), write);
    let proposals: Value =
        serde_json::from_str(&std::fs::read_to_string(fixture().join("proposals.json")).unwrap())
            .unwrap();
    a.insert(
        "architecture.propose:lend:*",
        json!({"proposals": proposals}),
    );
    let accept = link.last() + 1;
    a.insert(
        format!("brief.merge:lend.2:{accept}:1"),
        json!({"architecture": writer_entries(&brief["architecture"], Some(accept))}),
    );
    a.insert("g1.contradictions:*", json!({"contradictions": []}));
    a.insert("g1.trace:*", json!({"supported": true}));
    a
}

/// E02's authored answers: E01's functional phase, then `data/lend/e02.yaml`.
pub fn e02_answers() -> Authored {
    let mut a = e01_answers();
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../sherpa-testkit/data/lend/e02.yaml"),
    )
    .unwrap();
    a.extend(Authored::parse(&text, "e02.yaml").unwrap());
    a
}

/// The phase packet or proposals packet a wait is bound to.
pub fn packet_of(status: &Status) -> Option<sherpa_base::Hash> {
    status.waiting.as_ref().and_then(|w| w.packet)
}

/// One step of the scripted developer's loop: `flow next` when a machine step is due, otherwise
/// the developer's act. Returns `false` when the scenario is over.
pub fn step(
    world: &World,
    script: &Script,
    plan: &Plan,
    amended: &mut usize,
) -> Result<bool, InterviewError> {
    let env = world.env();
    let id = world.flow();
    let record = flow::read(world.root(), &id).unwrap();
    let st = status(world.root(), &record, &world.settings)?;
    if let Some(n) = &st.next {
        if *n == Next::Clarify {
            let Some(planted) = plan.amendments.get(*amended) else {
                return Ok(false);
            };
            *amended += 1;
            let open = sherpa_engine::interview::view::View::load(world.root(), &record)?;
            world.clock.turn(open.open().unwrap().last() + 1);
            acts::amend(
                &env,
                &id,
                &Amend {
                    text: planted.text.clone(),
                    about: planted.about.clone(),
                    packet: None,
                    author: AUTHOR.into(),
                },
            )?;
            return Ok(true);
        }
        let (ran, _) = next(&env, &id)?;
        assert!(!matches!(ran, Ran::Waits | Ran::Elsewhere(_)), "{ran:?}");
        return Ok(true);
    }
    let w = st
        .waiting
        .clone()
        .unwrap_or_else(|| panic!("neither a step nor a wait: {st:?}"));
    assert!(
        w.flow_question.is_none(),
        "unplanned question to a person: {}",
        w.why
    );
    let link_id = w.link.clone().unwrap();
    let link = world.link(link_id.n);
    world.clock.turn(link.last() + 1);
    let has = |a: sherpa_engine::interview::Act| w.acts.contains(&a);
    if has(Act::Ready) {
        let phase = st.interview.unwrap();
        let then = (phase == Phase::Functional
            && link.kind == sherpa_brief::model::LinkKind::Functional)
            .then_some(match plan.then {
                PlanThen::Interview => Then::Interview,
                PlanThen::Propose => Then::Propose,
                PlanThen::Unchanged => Then::Unchanged,
            });
        acts::ready(
            &env,
            &id,
            &Ready {
                phase,
                packet: w.packet.unwrap(),
                then,
                author: AUTHOR.into(),
            },
        )?;
        return Ok(true);
    }
    if has(Act::Accept) {
        let hash = w.packet.unwrap();
        let packet = propose::read_packet(world.root(), &id, &hash)?;
        acts::accept(
            &env,
            &id,
            &Accept {
                packet: hash,
                all: true,
                named: packet.high_risk().map(|p| p.id).collect(),
                change: Vec::new(),
                author: AUTHOR.into(),
            },
        )?;
        return Ok(true);
    }
    if let Some(q) = w.question {
        let banner = w.banner.is_some() && !script.unreleased(&link, q);
        if banner {
            if link.kind == sherpa_brief::model::LinkKind::Architecture
                && plan.architecture_banner == OnBanner::Propose
            {
                acts::propose(&env, &id, AUTHOR)?;
            } else {
                acts::review(&env, &id, st.interview.unwrap(), AUTHOR)?;
            }
            return Ok(true);
        }
        let text = script.answer(&link, q).unwrap();
        acts::answer(&env, &id, &text, AUTHOR)?;
        return Ok(true);
    }
    if has(Act::Review) {
        acts::review(&env, &id, st.interview.unwrap(), AUTHOR)?;
        return Ok(true);
    }
    panic!("no act planned for {w:?}");
}

/// Runs scenario `name` from the start until `stop` holds of the status, or the scenario is over.
pub fn run(world: &World, name: &str, stop: impl Fn(&Status) -> bool) {
    let script = Script::lend().unwrap();
    let plan = script.plan(name).unwrap().clone();
    while flow::read(world.root(), &world.flow()).is_err() {
        world.clock.turn(0);
        let started = acts::start(
            &world.env(),
            &Start {
                brief: "lend".into(),
                request: REQUEST.into(),
                author: AUTHOR.into(),
                kind: Kind::Create,
            },
        );
        match started {
            Ok(_) | Err(InterviewError::Killed(_)) => {}
            Err(e) => panic!("{e}"),
        }
    }
    let mut amended = 0;
    for _ in 0..5000 {
        if stop(&world.status()) {
            return;
        }
        match step(world, &script, &plan, &mut amended) {
            Ok(true) | Err(InterviewError::Killed(_)) => {}
            Ok(false) => return,
            Err(e) => panic!("{e}: {:?}", e.rule()),
        }
    }
    panic!("the scenario did not end");
}

/// Whether the flow's brief is confirmed (the next step is the clarification).
pub fn confirmed(st: &Status) -> bool {
    st.next == Some(Next::Clarify)
}

/// Whether the flow waits on a ready of `phase`.
pub fn at_packet(phase: Phase) -> impl Fn(&Status) -> bool {
    move |st: &Status| {
        st.interview == Some(phase)
            && st
                .waiting
                .as_ref()
                .is_some_and(|w| w.acts.contains(&sherpa_engine::interview::Act::Ready))
    }
}

/// Whether the flow waits on the accept act.
pub fn at_proposals(st: &Status) -> bool {
    st.waiting
        .as_ref()
        .is_some_and(|w| w.acts.contains(&sherpa_engine::interview::Act::Accept))
}

/// Every file under `dir`'s `.sherpa/`, with its bytes.
pub fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.join(".sherpa")];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            // The writer lock is a machine file every write takes (08 FS-FLOW-63).
            if path.ends_with(".sherpa/lock") {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.push((path.strip_prefix(dir).unwrap().to_path_buf(), bytes));
            }
        }
    }
    out.sort();
    out
}

/// Copies `.sherpa/` of `from` into a new folder.
pub fn clone(from: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&from.join(".sherpa"), &dir.path().join(".sherpa"));
    dir
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}
