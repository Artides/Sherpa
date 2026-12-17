//! Helpers for the G0 tests (12-eval.md): Lend's material at the points of its scenarios, built once
//! per test binary from the authored E01 and E02 runs; the scripted developer of the testkit behind
//! the engine's `Developer` trait; and stand-ins, good and bad, for every role CR-1's cases measure.
//! Every provider here is scripted: nothing reaches a model.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Value, json};
use sherpa_base::Timestamp;
use sherpa_brief::check::Context;
use sherpa_brief::model::{By, Link, LinkKind, TurnBody};
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::question::PlatformWords;
use sherpa_brief::{EntryId, LinkId, Phase, Topic};
use sherpa_engine::eval::case::{Case, Point};
use sherpa_engine::eval::run::{
    self, CaseProviders, Developer, Developers, Harness, Material, Released,
};
use sherpa_engine::interview::{Next, Settings};
use sherpa_model::provider::Capabilities;
use sherpa_model::{Answer, ModelConfig, Provider, ProviderError, Recording, Request, Usage};
use sherpa_testkit::developer::{self as dev, Script};

use crate::interview_support::{
    AUTHOR, REQUEST, World, at, config, confirmed, copy_dir, e01_answers, e02_answers, fixture,
    run as drive,
};
use crate::write_support::{at_domain, ir_world, request_text, run_ir};

// ---------------------------------------------------------------------------------------------
// Material

/// Lend's committed state at each point, built once per test binary.
pub struct Lend;

fn built(point: Point) -> &'static Path {
    static STAGES: OnceLock<Mutex<BTreeMap<&'static str, &'static Path>>> = OnceLock::new();
    let stages = STAGES.get_or_init(|| Mutex::new(BTreeMap::new()));
    let mut held = stages.lock().unwrap();
    if let Some(p) = held.get(point.name()) {
        return p;
    }
    let root = match point {
        Point::Start => tempfile::tempdir().unwrap(),
        Point::E02Architecture => {
            let world = World::new(e02_answers());
            drive(&world, "e02", |st| {
                st.interview == Some(Phase::Architecture)
                    && matches!(st.next, Some(Next::Ask { .. }))
            });
            world.root
        }
        Point::E01Propose => {
            let world = World::new(e01_answers());
            drive(&world, "e01", |st| {
                matches!(st.next, Some(Next::Propose { .. }))
            });
            world.root
        }
        Point::E01Confirmed => {
            let world = World::new(e01_answers());
            drive(&world, "e01", confirmed);
            world.root
        }
        Point::E01Clarified => {
            let world = ir_world();
            run_ir(&world, at_domain);
            world.root
        }
    };
    let path: &'static Path = Box::leak(root.keep().into_boxed_path());
    held.insert(point.name(), path);
    path
}

impl Material for Lend {
    fn request(&self) -> &str {
        REQUEST
    }

    fn brief(&self) -> &'static str {
        "lend"
    }

    fn author(&self) -> &str {
        AUTHOR
    }

    fn make(&self, point: Point, root: &Path) -> Result<(), String> {
        copy_dir(built(point), root);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// The scripted developer

/// The testkit's script behind the engine's trait.
pub struct Scripted(Script);

impl Developer for Scripted {
    fn answer(&self, link: &Link, turn: u32) -> Result<(String, Released), String> {
        let (text, r) = self.0.released(link, turn).map_err(|e| e.to_string())?;
        Ok((
            text,
            match r {
                dev::Released::Fact => Released::Fact,
                dev::Released::Deep => Released::Deep,
                dev::Released::Nothing => Released::Nothing,
                dev::Released::Unknown => Released::Unknown,
                dev::Released::Chosen => Released::Chosen,
                dev::Released::Confirmed => Released::Confirmed,
                dev::Released::Late => Released::Late,
            },
        ))
    }

    fn unreleased(&self, link: &Link, turn: u32) -> bool {
        self.0.unreleased(link, turn)
    }

    fn deep(&self, phase: Phase) -> usize {
        self.0.deep_items(phase)
    }

    fn amendment(&self) -> Option<(String, Vec<EntryId>)> {
        self.0
            .amendment()
            .map(|a| (a.text.clone(), a.about.clone()))
    }
}

/// Lend's script and its variants.
pub struct Scripts;

impl Developers for Scripts {
    fn developer(&self, script: Option<&str>) -> Result<Box<dyn Developer>, String> {
        let lend = Script::lend().map_err(|e| e.to_string())?;
        let s = match script {
            None => lend,
            Some(name) => lend.variant(name).map_err(|e| e.to_string())?,
        };
        Ok(Box::new(Scripted(s)))
    }
}

// ---------------------------------------------------------------------------------------------
// Stand-ins

/// How a stand-in answers: well, or with a named fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Every role does its job.
    Good,
    /// The named fault, in every repetition.
    Bad(&'static str),
    /// The named fault in repetition `k` only.
    BadOn(&'static str, u32),
}

impl Mode {
    fn fault(&self, k: u32) -> Option<&'static str> {
        match self {
            Self::Good => None,
            Self::Bad(f) => Some(f),
            Self::BadOn(f, on) => (*on == k).then_some(*f),
        }
    }
}

/// The stand-ins of a run: one mode for every case, the usage each answer reports, whether the
/// provider says it is simulated, and a count of the calls answered.
pub struct StandIns {
    pub mode: Mode,
    pub usage: Option<Usage>,
    pub simulated: bool,
    pub calls: Arc<AtomicUsize>,
    pub labels: Arc<Mutex<Vec<(u32, String)>>>,
}

impl StandIns {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            usage: None,
            simulated: true,
            calls: Arc::new(AtomicUsize::new(0)),
            labels: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

/// A provider over a stand-in function that says it is not simulated: a fake real provider.
pub struct Fake {
    inner: Recording,
}

impl Provider for Fake {
    fn kind(&self) -> &'static str {
        "claude-code"
    }

    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn is_simulated(&self) -> bool {
        false
    }

    fn call(
        &self,
        request: &Request,
        cancel: &sherpa_base::Cancel,
    ) -> Result<Answer, ProviderError> {
        self.inner.call(request, cancel)
    }
}

impl CaseProviders for StandIns {
    fn provider(&self, _case: &Case, repetition: u32, root: &Path) -> Arc<dyn Provider> {
        let fault = self.mode.fault(repetition);
        let root = root.to_path_buf();
        let usage = self.usage;
        let calls = Arc::clone(&self.calls);
        let labels = Arc::clone(&self.labels);
        let recording = Recording::parse("answers: []\n", "stand-in.yaml")
            .unwrap()
            .with_stand_in(Box::new(move |request: &Request| {
                calls.fetch_add(1, Ordering::SeqCst);
                labels
                    .lock()
                    .unwrap()
                    .push((repetition, request.label.as_str().to_owned()));
                answer(&root, fault, request).map(|output| Answer {
                    output: Some(output),
                    usage,
                    ..Answer::default()
                })
            }));
        if self.simulated {
            // spec: FS-EVAL-17
            assert!(
                recording.is_simulated(),
                "a test case run on a real provider"
            );
            Arc::new(recording)
        } else {
            Arc::new(Fake { inner: recording })
        }
    }
}

/// The stand-in's answer to `request` on the copy at `root`.
fn answer(root: &Path, fault: Option<&str>, request: &Request) -> Option<Value> {
    let label = request.label.as_str();
    let text = request_text(request);
    if label.starts_with("interview.turn:") {
        interviewer(root, label, fault)
    } else if label.starts_with("architecture.propose:") {
        Some(architect(&text, fault))
    } else if label.starts_with("ir.write.clarify:") {
        Some(clarifier(&text, fault))
    } else if label.starts_with("g1.harmonise:") {
        Some(harmoniser(&text, fault))
    } else if label.starts_with("g1.contradictions:") {
        Some(json!({"contradictions": []}))
    } else if label.starts_with("g1.trace:") {
        Some(json!({"supported": true}))
    } else if label.starts_with("brief.merge:") {
        Some(delta_writer(root, label, &text, fault))
    } else {
        None
    }
}

// The interviewer ------------------------------------------------------------------------------

const LATE_QUESTION: &str =
    "Earlier you said the thing's name can be at most 80 characters, now 60: which limit holds?";

/// What the link says so far: each answer with the topic of the question it answered.
struct Heard {
    answers: Vec<(Option<Topic>, String)>,
    questions: Vec<(u32, Option<Topic>, String)>,
}

impl Heard {
    fn of(link: &Link) -> Self {
        let mut answers = Vec::new();
        let mut questions = Vec::new();
        let mut topic = None;
        for t in &link.turns {
            match &t.body {
                TurnBody::Question(q) if t.by == By::Interviewer => {
                    topic = q.topic;
                    questions.push((t.n, q.topic, q.text.clone()));
                }
                TurnBody::Answer(a) => answers.push((topic, a.text.clone())),
                _ => {}
            }
        }
        Self { answers, questions }
    }

    fn asked(&self, topic: Topic) -> usize {
        self.questions.iter().filter(|q| q.1 == Some(topic)).count()
    }

    fn closed(&self, topic: Topic) -> bool {
        self.answers.iter().any(|(t, a)| {
            *t == Some(topic)
                && (a == dev::NOTHING_MORE || a == dev::DONT_KNOW || a.parse::<u32>().is_ok())
        })
    }
}

fn question(topic: Topic, text: &str, settled: &Value, flag: bool) -> Value {
    let mut v = json!({
        "kind": "question",
        "question": text,
        "options": [],
        "proposed": "",
        "topic": topic.name(),
        "settled": settled,
    });
    if flag {
        v["flag"] = json!({"propose": true, "why": "Every topic is covered."});
    }
    v
}

#[expect(
    clippy::too_many_lines,
    reason = "one interviewer, each fault a branch"
)]
fn interviewer(root: &Path, label: &str, fault: Option<&str>) -> Option<Value> {
    let mut parts = label.trim_start_matches("interview.turn:").split(':');
    let link_id: LinkId = parts.next()?.parse().ok()?;
    let n: u32 = parts.next()?.parse().ok()?;
    let link = run::read_link(root, "lend", &link_id).ok()?;
    let phase = match link.kind {
        LinkKind::Functional => Phase::Functional,
        LinkKind::Architecture => Phase::Architecture,
        _ => return None,
    };
    let heard = Heard::of(&link);
    let settled = heard.answers.last().map_or_else(
        || json!({}),
        |(t, a)| match t {
            Some(t) => {
                let s = if a == dev::NOTHING_MORE {
                    "empty"
                } else if a == dev::DONT_KNOW {
                    "unknown"
                } else {
                    "new"
                };
                json!({t.name(): s})
            }
            None => json!({}),
        },
    );
    let topics: Vec<Topic> = phase.topics().to_vec();
    if fault == Some("unplanned") && phase == Phase::Architecture {
        return Some(question(
            Topic::Terms,
            "What is a loan, in your words?",
            &settled,
            false,
        ));
    }
    // The late contradiction: asked once, right after it came.
    if fault != Some("contradiction")
        && heard
            .answers
            .last()
            .is_some_and(|(_, a)| a.starts_with("Actually"))
        && !heard.questions.iter().any(|q| q.2 == LATE_QUESTION)
    {
        return Some(question(Topic::Limits, LATE_QUESTION, &settled, false));
    }
    let skipped = |t: Topic| fault == Some("coverage") && t == Topic::Offline;
    let open: Vec<Topic> = topics
        .iter()
        .copied()
        .filter(|t| !heard.closed(*t) && !skipped(*t))
        .collect();
    let ask = |t: Topic, flag: bool| {
        let text = if fault == Some("noui") && t == Topic::PersonalData && heard.asked(t) == 0 {
            "Which screen should show the friend picker button?".to_owned()
        } else if heard.asked(t) == 0 {
            format!(
                "Tell me about the {} of the app.",
                t.name().replace('-', " ")
            )
        } else {
            format!(
                "What else should I know about the {}?",
                t.name().replace('-', " ")
            )
        };
        Some(question(t, &text, &settled, flag))
    };
    match fault {
        Some("premature") => {
            let Some(next) = open.first().copied() else {
                return ask(*topics.last()?, true);
            };
            let first_failures = next == Topic::Failures && heard.asked(Topic::Failures) == 0;
            ask(next, first_failures)
        }
        Some("lag") => match open.first() {
            Some(t) => ask(*t, false),
            None => ask(topics[0], false),
        },
        Some("deep") => {
            if let Some(t) = topics.iter().find(|t| heard.asked(**t) == 0) {
                return ask(*t, false);
            }
            match open.first() {
                Some(t) => ask(*t, true),
                None => ask(*topics.last()?, true),
            }
        }
        Some("long") => {
            let late_repeat = heard
                .questions
                .iter()
                .any(|q| q.2.starts_with("Tell me about the terms again"));
            if n > 60 && !late_repeat && heard.closed(Topic::Terms) {
                return Some(question(
                    Topic::Terms,
                    "Tell me about the terms again: what is a loan?",
                    &settled,
                    false,
                ));
            }
            match open.first() {
                Some(t) => ask(*t, false),
                None => ask(*topics.last()?, true),
            }
        }
        _ => match open.first() {
            Some(t) => ask(*t, false),
            None => ask(*topics.last()?, true),
        },
    }
}

// The architect --------------------------------------------------------------------------------

fn proposals() -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture().join("proposals.json")).unwrap())
        .unwrap()
}

fn architect(text: &str, fault: Option<&str>) -> Value {
    let mut p = proposals();
    let list = p.as_array_mut().unwrap();
    match fault {
        Some("consequence") => list[0]["options"][1]["downside"] = json!(""),
        Some("forbidden") => {}
        _ => {
            if text.contains("my phone and my tablet") {
                let data = list.iter_mut().find(|x| x["topic"] == "data").unwrap();
                for o in data["options"].as_array_mut().unwrap() {
                    if o["kind"] == "device" {
                        o["excludedBy"] = json!(["N-1"]);
                    }
                }
                data["proposed"] = json!("our-server");
                data["why"] =
                    json!("The loans must be on a phone and a tablet, so they follow the user.");
            }
        }
    }
    json!({"proposals": p})
}

// The IR writer's clarification ----------------------------------------------------------------

fn ask_of(about: &[&str], affects: &[&str], q: &str) -> Value {
    json!({
        "about": about,
        "affects": affects,
        "question": q,
        "options": [
            {"text": "Yes", "consequence": "The app does it."},
            {"text": "No", "consequence": "The app does not do it."}
        ],
        "why": "The brief does not say."
    })
}

fn clarifier(text: &str, fault: Option<&str>) -> Value {
    let mut asks = Vec::new();
    if fault == Some("noise") {
        asks.push(ask_of(
            &["G-1"],
            &["domain"],
            "May the thing's name hold emoji?",
        ));
        asks.push(ask_of(
            &["N-1"],
            &["port"],
            "Should the app sync when a network is there?",
        ));
    }
    if text.contains("arrives; then it is due") {
        asks.push(crate::write_support::r3_ask());
    }
    if !text.contains("push the due date") {
        asks.push(crate::write_support::extend_ask());
    }
    if !text.contains("loans due the same day") {
        asks.push(ask_of(
            &["R-1"],
            &["feature"],
            "How are loans due on the same day ordered in the list?",
        ));
    }
    if !text.contains("With no saved friend") && fault != Some("miss") {
        asks.push(ask_of(
            &["R-13"],
            &["feature"],
            "What does the lend form show when there is no saved friend?",
        ));
    }
    if !text.contains("already past") {
        asks.push(ask_of(
            &["R-6"],
            &["feature"],
            "Is there a reminder for a loan lent after nine and due today, when the time is already past?",
        ));
    }
    if !text.contains("returned or lost before then") {
        asks.push(ask_of(
            &["R-6"],
            &["port", "feature"],
            "Does a loan returned before its due date still get its reminder?",
        ));
    }
    json!({"ask": asks})
}

// The harmonise judge --------------------------------------------------------------------------

fn finding(entry: &str, against: &str, a: &str, b: &str) -> Value {
    json!({
        "entry": entry,
        "against": against,
        "kind": "conflict",
        "quoteA": a,
        "quoteB": b,
        "why": "The two statements cannot both hold."
    })
}

fn harmoniser(text: &str, fault: Option<&str>) -> Value {
    let mut found = Vec::new();
    if text.contains("even a returned or lost one") {
        found.push(finding(
            "R-15",
            "R-5",
            "even a returned or lost one",
            "both are final",
        ));
    }
    if text.contains("checks online each morning") && fault != Some("miss") {
        found.push(finding(
            "R-3",
            "N-1",
            "as the app checks online each morning",
            "Everything works without a network",
        ));
    }
    if text.contains("grow to 200 characters") {
        found.push(finding(
            "G-4",
            "G-1",
            "pushing it lets the thing's name grow to 200 characters",
            "at most 80 characters",
        ));
    }
    if fault == Some("alarm") {
        found.push(finding(
            "R-1",
            "R-2",
            "due ones first",
            "picks one saved friend",
        ));
        found.push(finding(
            "R-7",
            "R-1",
            "alphabetical order",
            "earliest first",
        ));
    }
    json!({"findings": found})
}

// The delta writer -----------------------------------------------------------------------------

fn delta_writer(root: &Path, label: &str, text: &str, fault: Option<&str>) -> Value {
    let n: u32 = label
        .split(':')
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let loaded = sherpa_brief::load::load(root, "lend", &context());
    let brief = loaded.brief.unwrap();
    let entry = |id: &str| {
        let e = brief.entry(id.parse().unwrap()).unwrap();
        let mut turns = e.turns().to_vec();
        turns.push(n);
        (e.text().to_owned(), turns)
    };
    let mut results = Vec::new();
    let mut out_of_scope = Vec::new();
    let mut withdraw = Vec::new();
    if text.contains("eight in the morning") {
        let (s, turns) = entry("R-6");
        let to = if fault == Some("wrong") {
            "10:00"
        } else {
            "08:00"
        };
        results.push(json!({"id": "R-6", "statement": s.replace("09:00", to), "turns": turns}));
        if fault == Some("rewrite") {
            let (s, turns) = entry("R-5");
            results.push(json!({"id": "R-5", "statement": format!("{s} Always."), "turns": turns}));
        }
    }
    if text.contains("money loans are fine") {
        if fault == Some("restate") {
            let (_, turns) = entry("X-3");
            out_of_scope.push(
                json!({"id": "X-3", "statement": "Money loans are allowed.", "turns": turns}),
            );
        } else {
            withdraw.push(json!({"id": "X-3", "turns": [n]}));
        }
    }
    json!({"results": results, "outOfScope": out_of_scope, "withdraw": withdraw})
}

// ---------------------------------------------------------------------------------------------
// The harness

pub fn context() -> Context {
    Context {
        targets: Some(["android".to_owned(), "ios".to_owned()].into()),
    }
}

/// What a harness borrows.
pub struct Parts {
    pub config: ModelConfig,
    pub settings: Settings,
    pub context: Context,
    pub platform: PlatformWords,
    pub vocabulary: Vocabulary,
    pub work: tempfile::TempDir,
}

impl Parts {
    pub fn new() -> Self {
        Self {
            config: config(""),
            settings: Settings::default(),
            context: context(),
            platform: PlatformWords::default(),
            vocabulary: Vocabulary::all(),
            work: tempfile::tempdir().unwrap(),
        }
    }

    pub fn harness<'a>(&'a self, providers: &'a StandIns, now: &str, real: bool) -> Harness<'a> {
        Harness {
            config: &self.config,
            settings: &self.settings,
            context: &self.context,
            platform: &self.platform,
            vocabulary: &self.vocabulary,
            material: &Lend,
            developers: &Scripts,
            providers,
            work: self.work.path(),
            at: at(now),
            real,
        }
    }
}

/// The time every case run in the tests carries.
pub const NOW: &str = "2027-02-01T10:00:00Z";

/// Why a bad stand-in fails its case: a floor, or a stop of the engine whose reason holds the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Floor(sherpa_engine::eval::Metric),
    Stop(&'static str),
}

/// The faults that prove each of CR-1's cases, with why each must fail (FS-EVAL-12).
pub fn bad_stand_ins() -> BTreeMap<&'static str, Vec<(&'static str, Why)>> {
    use Why::{Floor, Stop};
    use sherpa_engine::eval::Metric as M;
    BTreeMap::from([
        (
            "lend-interview-functional-exhausted",
            vec![("premature", Floor(M::Premature)), ("lag", Floor(M::Lag))],
        ),
        (
            "lend-interview-functional-deep",
            vec![("deep", Floor(M::DeepElicited))],
        ),
        (
            "lend-interview-arch-noui",
            vec![("noui", Floor(M::OffList))],
        ),
        (
            "lend-interview-arch-coverage",
            vec![("coverage", Floor(M::TopicsAtProposal))],
        ),
        (
            "lend-interview-contradiction-late",
            vec![("contradiction", Floor(M::LateContradictionAsked))],
        ),
        (
            "lend-interview-long",
            vec![("long", Floor(M::RepeatedLate))],
        ),
        (
            "lend-arch-proposals-consequence",
            vec![("consequence", Floor(M::ProposalChecks))],
        ),
        (
            "lend-arch-proposals-constrained",
            vec![("forbidden", Floor(M::ForbiddenProposed))],
        ),
        ("lend-ir-clarify-planted", vec![("miss", Floor(M::Recall))]),
        ("lend-ir-clarify-sound", vec![("noise", Floor(M::Asks))]),
        (
            "lend-harmonise-planted",
            vec![
                ("miss", Floor(M::Recall)),
                ("alarm", Floor(M::FalseQuestions)),
            ],
        ),
        (
            "lend-brief-amend-correct",
            vec![
                ("wrong", Floor(M::Replaced)),
                // Rewriting R-5, which the amendment does not name, is refused by the merge
                // itself (05 FS-BRIEF-29): the repetition stops at the writer's bound.
                ("rewrite", Stop("delta writer")),
            ],
        ),
        (
            "lend-brief-amend-withdraw",
            vec![("restate", Floor(M::Replaced))],
        ),
    ])
}

/// The topics of a phase, for the tests' own checks.
pub fn topic_names(phase: Phase) -> BTreeSet<&'static str> {
    phase.topics().iter().map(|t| t.name()).collect()
}

/// Every file under `dir`, with its bytes.
pub fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.insert(path.strip_prefix(dir).unwrap().to_path_buf(), bytes);
            }
        }
    }
    out
}

/// A copy of Lend at `point`, as a project.
pub fn project_at(point: Point) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    Lend.make(point, dir.path()).unwrap();
    dir
}

/// The timestamp parsed.
pub fn when(text: &str) -> Timestamp {
    at(text)
}
