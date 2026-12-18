//! Helpers for the flow tests (08): E01 from Verify to `done`, with the code side given by the
//! test pack for both targets, a stand-in for tool recordings and a scripted implementer. Nothing
//! here reaches a model, Xcode or Gradle.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};
use sherpa_base::{Cancel, Hash, RecordId};
use sherpa_engine::flow::{self, Code};
use sherpa_engine::gate::decide::Decision;
use sherpa_engine::gate::{evaluator, g4};
use sherpa_engine::generate::check;
use sherpa_engine::generate::implement::{
    Answer, Brief, ImplementError, Implementer, Reply, Request, Tools,
};
use sherpa_engine::generate::key::Process;
use sherpa_engine::generate::lock::Provenance as LockProvenance;
use sherpa_engine::generate::plan::Settings as PlanSettings;
use sherpa_engine::generate::run::Limits;
use sherpa_engine::interview::{Act, Env, InterviewError, Ran, Settings, Status};
use sherpa_engine::write::verify;
use sherpa_pack::load::Pack;
use sherpa_testkit::pack;
use sherpa_tools::{Exit, ToolCall, ToolError, ToolOutcome, ToolRunner};

use crate::g2_support::{
    Over, by_prefix, combine, guess_until_said, keyed_judge_answer, saving_patch, world,
};
use crate::interview_support::{AUTHOR, World};

/// The targets of Lend.
pub const TARGETS: [&str; 2] = ["android", "ios"];

const RECIPES: &str = r#"recipes:
  lint:
    role: lint
    steps:
      - run: {program: tool, args: [lint, {spread: files}]}
  build:
    role: build
    steps:
      - run: {program: tool, args: [build, "{{ subject.id }}"]}
  test:
    role: test
    steps:
      - run: {program: tool, args: [test, "{{ subject.id }}", TARGET]}
"#;

/// The test pack for `target`, with the comment syntax of its sources.
pub fn test_pack(target: &str) -> Pack {
    test_pack_with(target, "")
}

/// The test pack for `target` with `more` recipes after its own (`TARGET` names the target).
pub fn test_pack_with(target: &str, more: &str) -> Pack {
    test_pack_files(target, more, &[])
}

/// The test pack for `target` with one checklist statement on use cases (07 FS-GATE-42).
pub fn test_pack_checklist(target: &str) -> Pack {
    test_pack_files(
        target,
        "checklist: checklist.yaml\n",
        &[(
            "checklist.yaml",
            "items:\n  - {id: T-1, topic: idioms, units: [useCase], statement: \"A use case returns only through its result.\"}\n",
        )],
    )
}

fn test_pack_files(target: &str, more: &str, extra: &[(&str, &str)]) -> Pack {
    let recipes = format!("{RECIPES}{more}").replace("TARGET", target);
    let mut files = pack::files(pack::UNITS, &recipes, pack::TEMPLATES);
    for (name, text) in extra {
        files.insert((*name).to_owned(), text.as_bytes().to_vec());
    }
    let manifest = String::from_utf8(files["pack.yaml"].clone()).unwrap();
    let manifest = manifest.replace(
        "  mark: '^// trace:(?<id>\\S+)'\n",
        "  mark: '^// trace:(?<id>\\S+)'\n  comments: {line: '//', blockStart: '/*', blockEnd: '*/'}\n",
    );
    files.insert("pack.yaml".to_owned(), manifest.into_bytes());
    pack::load_for(files, target).unwrap_or_else(|e| panic!("the pack loads: {e:?}"))
}

/// A stand-in for tool recordings: every scenario passes and observes what its stored oracle
/// says, unless a test chose otherwise. It reads oracles from the project or a staging copy.
pub struct Lab {
    root: PathBuf,
    /// For `<ir>@<target>`, the test runs that fail before one passes; `u32::MAX` fails always.
    pub test_fails: Mutex<BTreeMap<String, u32>>,
    /// Every call, as its arguments.
    pub calls: Mutex<Vec<String>>,
    /// Cancel this signal at the first call of this stage, as a person pressing stop.
    pub cancel_at: Mutex<Option<(String, Cancel)>>,
    /// The code under test differs at the first step on this screen, in this observed field,
    /// for every scenario that reaches it, while set.
    /// Only the scenarios named, when any are.
    pub diverge: Mutex<Option<(String, String, Vec<String>)>>,
    /// Cancel this signal at the n-th call (from 1) whose arguments are these, as a person
    /// pressing stop.
    pub cancel_on: Mutex<Option<(String, usize, Cancel)>>,
    /// At the first call of this stage: say so on the sender, then wait on the receiver.
    #[expect(clippy::type_complexity, reason = "a test's rendezvous")]
    pub pause_at: Mutex<
        Option<(
            String,
            std::sync::mpsc::Sender<()>,
            std::sync::mpsc::Receiver<()>,
        )>,
    >,
    /// Runs whose first argument is one of these exit 1.
    pub fail_stages: Mutex<std::collections::BTreeSet<String>>,
}

impl Lab {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            test_fails: Mutex::new(BTreeMap::new()),
            calls: Mutex::new(Vec::new()),
            cancel_at: Mutex::new(None),
            diverge: Mutex::new(None),
            cancel_on: Mutex::new(None),
            pause_at: Mutex::new(None),
            fail_stages: Mutex::new(std::collections::BTreeSet::new()),
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn vectors(&self, ir: &str) -> Option<Value> {
        let mut roots = vec![self.root.clone()];
        if let Ok(dir) = std::fs::read_dir(self.root.join(flow::stage::STAGING)) {
            roots.extend(dir.filter_map(Result::ok).map(|e| e.path()));
        }
        // The latest version's vectors, wherever they are: a staging copy holds the new one.
        let mut found: Vec<(sherpa_ir::version::Version, PathBuf)> = Vec::new();
        for r in roots {
            let tests = r.join(".sherpa/tests").join(ir);
            let Ok(versions) = std::fs::read_dir(&tests) else {
                continue;
            };
            found.extend(versions.filter_map(Result::ok).filter_map(|e| {
                let v = e.file_name().to_string_lossy().parse().ok()?;
                let p = e.path().join("vectors.json");
                p.exists().then_some((v, p))
            }));
        }
        found.sort();
        if let Some((_, p)) = found.last() {
            return serde_json::from_str(&std::fs::read_to_string(p).unwrap()).ok();
        }
        None
    }

    fn test_output(&self, ir: &str, failing: bool) -> String {
        let Some(v) = self.vectors(ir) else {
            return String::new();
        };
        let mut out = String::new();
        let diverge = self.diverge.lock().unwrap().clone();
        for (i, sc) in v["scenarios"].as_array().into_iter().flatten().enumerate() {
            let id = sc["id"].as_str().unwrap_or_default();
            let mut differed = false;
            for r in sc["records"].as_array().into_iter().flatten() {
                let mut observed = check::expected(r);
                if let Some((screen, field, only)) = &diverge
                    && !differed
                    && (only.is_empty() || only.iter().any(|o| o == id))
                    && r["screen"].as_str() == Some(screen.as_str())
                {
                    observed[field.as_str()] = json!("something else");
                    differed = true;
                }
                let line = json!({
                    "suite": ir, "scenario": id, "step": r["step"],
                    "observed": observed,
                });
                let _ = writeln!(out, "SCENARIO-OBSERVED {line}");
            }
            let result = if (failing && i == 0) || differed {
                "failed"
            } else {
                "passed"
            };
            let _ = writeln!(out, "Test test_{id} {result}");
        }
        out
    }
}

fn outcome(code: i32, stdout: String) -> ToolOutcome {
    ToolOutcome {
        exit: Exit::Code(code),
        stdout,
        stderr: String::new(),
        files: BTreeMap::new(),
    }
}

impl ToolRunner for Lab {
    fn run(&self, call: &ToolCall, cancel: &Cancel) -> Result<ToolOutcome, ToolError> {
        // git and ssh-keygen are the real programs the flows run in tests (08 FS-FLOW-60, 13
        // FS-REL-17: a signature is made by `ssh-keygen` itself).
        if call.program == "git" || call.program == "ssh-keygen" {
            return sherpa_tools::ProcessRunner::new(&self.root).run(call, cancel);
        }
        self.calls.lock().unwrap().push(call.args.join(" "));
        let stage = call.args.first().map_or("", String::as_str);
        if let Some((at, cancel)) = self.cancel_at.lock().unwrap().as_ref()
            && at == stage
        {
            cancel.cancel();
        }
        if let Some((args, n, cancel)) = self.cancel_on.lock().unwrap().as_mut()
            && *args == call.args.join(" ")
        {
            if *n == 1 {
                cancel.cancel();
            }
            *n = n.saturating_sub(1);
        }
        let pause = {
            let mut p = self.pause_at.lock().unwrap();
            if p.as_ref().is_some_and(|(at, _, _)| at == stage) {
                p.take()
            } else {
                None
            }
        };
        if let Some((_, reached, go)) = pause {
            reached.send(()).unwrap();
            go.recv().unwrap();
        }
        if self.fail_stages.lock().unwrap().contains(stage) {
            return Ok(outcome(1, String::new()));
        }
        if stage == "test" {
            let subject = call.args.get(1).cloned().unwrap_or_default();
            let target = call.args.get(2).cloned().unwrap_or_default();
            let key = format!("{subject}@{target}");
            let mut fails = self.test_fails.lock().unwrap();
            let failing = fails.get(&key).copied().unwrap_or(0) > 0;
            if failing
                && let Some(left) = fails.get_mut(&key)
                && *left != u32::MAX
            {
                *left -= 1;
            }
            drop(fails);
            return Ok(outcome(
                i32::from(failing),
                self.test_output(&subject, failing),
            ));
        }
        Ok(outcome(0, String::new()))
    }
}

/// An implementer whose answer is each unit's stub without its marker.
pub struct Writer {
    /// Bodies written, by unit.
    pub written: Mutex<Vec<String>>,
    /// The previous body each request started from, by path.
    pub previous: Mutex<Vec<(String, Option<String>)>>,
}

impl Implementer for Writer {
    fn write(&self, request: &Request) -> Result<Reply, ImplementError> {
        self.written.lock().unwrap().push(request.stub.clone());
        self.previous
            .lock()
            .unwrap()
            .push((request.path.clone(), request.previous.clone()));
        let body = request
            .stub
            .replace("fatalError(\"not implemented: generated stub\")", "");
        Ok(Reply {
            answer: Answer::Body(body),
            provenance: LockProvenance {
                model: "scripted".to_owned(),
                provider: "scripted".to_owned(),
                effort: "medium".to_owned(),
                call: Hash::of_bytes(b"scripted"),
                repairs: 0,
            },
        })
    }

    fn repair(
        &self,
        brief: &Brief,
        _tools: &mut dyn Tools,
    ) -> Result<LockProvenance, ImplementError> {
        panic!("no repair expected, got {}", brief.ir)
    }
}

/// G3's judges and the evaluator find nothing; the judge's guess on `LoanDetail` until the draft
/// says what happens while saving, and the reviser's patch (FS-APP-32).
pub fn e01_over() -> Over {
    combine(
        guess_until_said(),
        by_prefix(vec![
            ("ir.revise:lend.loans:", saving_patch("g2.guess:LoanDetail")),
            ("g3.skill", json!({"findings": []})),
            ("g3.risk", json!({"findings": []})),
        ]),
    )
}

/// E01 at Verify with the code side of both targets.
pub struct Flow {
    pub w: World,
    pub packs: BTreeMap<String, Pack>,
    pub plan: PlanSettings,
    pub lab: Lab,
    pub writer: Writer,
    pub cancel: Cancel,
    /// The flow the helpers drive, when not the world's one flow.
    pub chosen: Mutex<Option<RecordId>>,
    /// The intent a driven code flow gives when it waits for one, and whether it is neutral.
    pub code_intent: Mutex<Option<(String, bool)>>,
    /// The answers a driven flow gives to its own questions, by the question's step, before the
    /// proposed answer.
    pub code_answers: Mutex<BTreeMap<String, String>>,
    /// When a driven flow's question of this step is answered, the failing tests pass from then.
    pub fails_cleared_on: Mutex<Option<String>>,
    /// The process environment a protocol host on this flow gives (`SHERPA_HOME`, …).
    pub vars: Mutex<BTreeMap<String, String>>,
}

static DONE: OnceLock<crate::write_support::Stage> = OnceLock::new();

/// Lend after E01: E01 run to `done`, kept once per test binary.
pub fn done_stage() -> &'static crate::write_support::Stage {
    DONE.get_or_init(|| {
        let f = Flow::e01();
        let packet = f.to_packet();
        f.green_light(&packet);
        let st = f.run();
        assert_eq!(
            st.phase,
            sherpa_engine::interview::status::Phase::Done,
            "{st:?}"
        );
        crate::write_support::Stage {
            root: f.w.root,
            machine: f.w.machine,
        }
    })
}

impl Flow {
    /// The project this flow's world holds, kept as a stage for copies (its world is consumed).
    pub fn into_stage(self) -> crate::write_support::Stage {
        crate::write_support::Stage {
            root: self.w.root,
            machine: self.w.machine,
        }
    }

    /// E01 at Verify, answering `over` first.
    pub fn new(over: Over) -> Self {
        let w = world(combine(over, e01_over()), Settings::default());
        Self::from_world(w)
    }

    /// Lend after E01 (a copy of [`done_stage`]), answering `over` first, then E01's answers,
    /// then "nothing found" for every judge; new IDs drawn from their own seed.
    pub fn after_e01(over: Over) -> Self {
        Self::after(done_stage(), 8, over)
    }

    /// A private copy of `stage` (a project an earlier flow of this test run left), answering as
    /// [`Flow::after_e01`] does; new IDs drawn from `seed`.
    pub fn after(stage: &crate::write_support::Stage, seed: u64, over: Over) -> Self {
        let base = crate::write_support::answerer(crate::write_support::e01_ir_answers());
        let over = combine(over, e01_over());
        let mut w = crate::write_support::from_stage_with(
            stage,
            Box::new(move |r: &sherpa_model::Request| {
                over(r)
                    .or_else(|| base(r))
                    .or_else(|| crate::g2_support::nothing(r.label.as_str()))
            }),
            Settings::default(),
        );
        w.reseed(seed);
        Self::from_world(w)
    }

    /// The helpers on a world.
    pub fn from_world(w: World) -> Self {
        let lab = Lab::new(w.root());
        Self {
            packs: TARGETS
                .iter()
                .map(|t| ((*t).to_owned(), test_pack(t)))
                .collect(),
            plan: PlanSettings {
                targets: TARGETS.iter().map(|t| (*t).to_owned()).collect(),
                process: Process {
                    model: "claude-opus-5-5".to_owned(),
                    prompts: BTreeMap::from([("implementer".to_owned(), "1".to_owned())]),
                    team: None,
                },
                ..PlanSettings::default()
            },
            lab,
            writer: Writer {
                written: Mutex::new(Vec::new()),
                previous: Mutex::new(Vec::new()),
            },
            cancel: Cancel::new(),
            chosen: Mutex::new(None),
            code_intent: Mutex::new(None),
            code_answers: Mutex::new(BTreeMap::new()),
            fails_cleared_on: Mutex::new(None),
            vars: Mutex::new(BTreeMap::new()),
            w,
        }
    }

    /// Starts a flow with `request` (the test's author) and drives it from then on.
    pub fn start(&self, request: flow::start::Request) -> Result<RecordId, InterviewError> {
        let r = flow::start::Request {
            author: AUTHOR.to_owned(),
            ..request
        };
        let id = self.with_env(|env| flow::start::start(env, &r))?;
        *self.chosen.lock().unwrap() = Some(id);
        Ok(id)
    }

    /// E01 at Verify with nothing of a test's own.
    pub fn e01() -> Self {
        Self::new(crate::g2_support::none())
    }

    pub fn root(&self) -> &Path {
        self.w.root()
    }

    pub fn id(&self) -> RecordId {
        self.chosen.lock().unwrap().unwrap_or_else(|| self.w.flow())
    }

    pub fn code(&self) -> Code<'_> {
        Code {
            packs: &self.packs,
            plan: &self.plan,
            recipe_settings: BTreeMap::new(),
            tools: &self.lab,
            implementer: &self.writer,
            escalation: &self.writer,
            limits: Limits::default(),
            cancel: &self.cancel,
            person_units: g4::PERSON_UNITS,
        }
    }

    /// Runs `f` with the world's environment, the code side given.
    pub fn with_env<T>(&self, f: impl FnOnce(&Env<'_>) -> T) -> T {
        let code = self.code();
        let env = Env {
            code: Some(&code),
            ..self.w.env()
        };
        f(&env)
    }

    /// `flow.next`, once.
    pub fn next(&self) -> Result<(Ran, Status), InterviewError> {
        let id = self.id();
        self.with_env(|env| flow::drive::next(env, &id))
    }

    pub fn status(&self) -> Status {
        let record = flow::read(self.root(), &self.id()).unwrap();
        flow::drive::status(self.root(), &record, &self.w.settings).unwrap()
    }

    /// Runs `flow.next` until the flow waits or is done.
    pub fn run(&self) -> Status {
        for _ in 0..300 {
            let st = self.status();
            if st.waiting.is_some() || st.next.is_none() {
                return st;
            }
            match self.next() {
                Ok((Ran::Waits, st)) => return st,
                Ok(_) => {}
                Err(e) => panic!("{e:?} at {st:?}"),
            }
        }
        panic!("the flow did not settle: {:?}", self.status());
    }

    /// Answers the question waiting by `finding.decide`.
    pub fn decide(&self, chose: &str, reason: Option<&str>) {
        let st = self.status();
        let w = st.waiting.unwrap_or_else(|| panic!("no wait"));
        assert_eq!(w.acts, [Act::Decide], "{w:?}");
        let id = w.finding.unwrap();
        verify::decide(
            &self.w.env(),
            &self.id(),
            &Decision {
                finding: id.to_string(),
                chose: chose.to_owned(),
                reason: reason.map(str::to_owned),
                author: AUTHOR.to_owned(),
            },
        )
        .unwrap();
    }

    /// Runs E01 from Verify to its staged green-light packet: the judge's question answered with
    /// the keyed answer, the policy's questions answered `yes`. Returns the packet's hash.
    pub fn to_packet(&self) -> Hash {
        for _ in 0..20 {
            let st = self.run();
            let Some(w) = st.waiting else {
                panic!("no wait: {st:?}");
            };
            if w.acts.contains(&Act::GreenLight) {
                return w.packet.unwrap();
            }
            assert_eq!(w.acts, [Act::Decide], "{w:?}");
            let open = evaluator::open(self.root(), &self.id()).unwrap();
            if open.iter().any(|e| Some(e.id) == w.finding) {
                self.decide(evaluator::YES, Some("It is intended."));
            } else {
                self.decide("change", Some(&keyed_judge_answer()));
            }
        }
        panic!("no packet: {:?}", self.status());
    }

    /// Runs E01 from Verify as [`Flow::to_packet`] does, but returns at the first wait that is
    /// not a G2 judge's or the evaluator's question: a packet, a flow question, a G3 question.
    pub fn to_wait(&self) -> Status {
        for _ in 0..20 {
            let st = self.run();
            let Some(w) = &st.waiting else {
                return st;
            };
            if w.acts != [Act::Decide] {
                return st;
            }
            let g3 = sherpa_engine::gate::g3::open_of_flow(self.root(), &self.id()).unwrap();
            if g3.iter().any(|(_, e)| Some(e.id) == w.finding) {
                return st;
            }
            let open = evaluator::open(self.root(), &self.id()).unwrap();
            if open.iter().any(|e| Some(e.id) == w.finding) {
                self.decide(evaluator::YES, Some("It is intended."));
            } else {
                self.decide("change", Some(&keyed_judge_answer()));
            }
        }
        panic!("no wait: {:?}", self.status());
    }

    /// The green light on `packet`.
    pub fn green_light(&self, packet: &Hash) {
        let id = self.id();
        self.with_env(|env| flow::green::give(env, &id, packet, AUTHOR))
            .unwrap();
    }

    /// The flow's record.
    pub fn record(&self) -> flow::FlowRecord {
        flow::read(self.root(), &self.id()).unwrap()
    }
}

/// Every file of the project except the machine folders, by path.
pub fn project_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    flow::stage::files(root)
        .unwrap()
        .into_iter()
        .map(|(rel, p)| (rel, std::fs::read(p).unwrap()))
        .collect()
}

/// E04's intent on `lend.loans`, in the person's words.
pub const E04_INTENT: &str =
    "Lending a drill to Bo should work just as lending a ladder to Ada does.";

/// The working data of `ir` in Lend after E01.
pub fn after_e01_data(ir: &str) -> Value {
    let snapshot = sherpa_ir::project::Snapshot::read(done_stage().root.path()).unwrap();
    snapshot.working[ir].data.clone()
}

/// The scenario E04's scenario writer proposes: E01's `lendOne`, with a drill lent to Bo.
pub fn e04_scenario() -> Value {
    let data = after_e01_data("lend.loans");
    let one = data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "lendOne")
        .unwrap()
        .clone();
    let text = serde_json::to_string(&one)
        .unwrap()
        .replace("Ladder", "Drill")
        .replace("Ada", "Bo")
        .replace("\\\"f1\\\"", "\\\"f2\\\"")
        .replace("\\\"l1\\\"", "\\\"l2\\\"");
    let mut s: Value = serde_json::from_str(&text).unwrap();
    let o = s.as_object_mut().unwrap();
    o.remove("locked");
    o.insert("id".into(), json!("lendDrill"));
    o.insert("title".into(), json!("Lending a drill adds it to the list"));
    o.insert(
        "description".into(),
        json!("The user lends a drill to Bo; the form closes and the list reloads."),
    );
    s
}

/// E04's scenario writer: the one scenario of [`e04_scenario`].
pub fn e04_over() -> Over {
    let scenario = e04_scenario();
    std::sync::Arc::new(move |r: &sherpa_model::Request| {
        r.label
            .as_str()
            .starts_with("scenario.write:lend.loans:")
            .then(|| json!({"scenarios": [scenario.clone()]}))
    })
}

impl Flow {
    /// Starts E04's intent flow on `lend.loans`.
    pub fn start_e04(&self) -> RecordId {
        self.start(flow::start::Request {
            kind: Some(flow::Kind::Spec),
            ir: Some("lend.loans".to_owned()),
            intent: Some(E04_INTENT.to_owned()),
            ..flow::start::Request::default()
        })
        .unwrap()
    }

    /// Confirms the scenarios packet the flow waits on.
    pub fn confirm(&self) -> Hash {
        let st = self.status();
        let w = st.waiting.unwrap_or_else(|| panic!("no wait"));
        assert!(w.acts.contains(&Act::Confirm), "{w:?}");
        let packet = w.packet.unwrap();
        let id = self.id();
        self.with_env(|env| flow::spec::confirm(env, &id, &packet, AUTHOR))
            .unwrap();
        packet
    }

    /// Runs the flow from where it is to `done`: the packet, the one green light, the apply.
    pub fn to_done(&self) -> Hash {
        let packet = self.to_packet();
        self.green_light(&packet);
        let st = self.run();
        assert_eq!(
            st.phase,
            sherpa_engine::interview::status::Phase::Done,
            "{st:?}"
        );
        packet
    }
}

impl Flow {
    /// Starts E05's rename of `LoanLifecycle` to `LoanLife` in `lend.domain`.
    pub fn start_e05(&self) -> Result<RecordId, InterviewError> {
        self.start(flow::start::Request {
            kind: Some(flow::Kind::Spec),
            ir: Some("lend.domain".to_owned()),
            element: Some("LoanLifecycle".to_owned()),
            to: Some("LoanLife".to_owned()),
            ..flow::start::Request::default()
        })
    }

    /// `flow.decide` with `choice`.
    pub fn decide_flow(
        &self,
        choice: &str,
    ) -> Result<sherpa_engine::interview::acts::Acted, InterviewError> {
        let id = self.id();
        let choice: flow::life::Choice = choice.parse()?;
        self.with_env(|env| flow::life::decide(env, &id, choice, None, AUTHOR))
    }
}

impl Flow {
    /// Starts a flow with `start` and drives it to `done` with every failpoint stopping once:
    /// a stopped start is taken up from the record it wrote; each wait is answered as the
    /// reference run answers it. Returns the failpoints stopped at.
    pub fn drive_killed(
        &self,
        start: impl Fn(&Self) -> Result<RecordId, InterviewError>,
    ) -> Vec<String> {
        self.drive_with(start, true)
    }

    /// Drives a flow from its start to `done` as [`Flow::drive_killed`] does, with no failpoint:
    /// the reference end.
    pub fn drive_clean(&self, start: impl Fn(&Self) -> Result<RecordId, InterviewError>) {
        self.drive_with(start, false);
    }

    fn drive_with(
        &self,
        start: impl Fn(&Self) -> Result<RecordId, InterviewError>,
        kill: bool,
    ) -> Vec<String> {
        let known: Vec<RecordId> = flow::all(self.root()).iter().map(|r| r.id).collect();
        if kill {
            self.w.kill.every_site();
        }
        loop {
            match start(self) {
                Ok(_) => break,
                Err(InterviewError::Killed(_)) => {
                    if let Some(r) = flow::all(self.root())
                        .into_iter()
                        .find(|r| !known.contains(&r.id))
                    {
                        *self.chosen.lock().unwrap() = Some(r.id);
                        break;
                    }
                }
                Err(e) => panic!("{e:?}"),
            }
        }
        for _ in 0..3000 {
            let st = self.status();
            if st.phase == sherpa_engine::interview::status::Phase::Done {
                break;
            }
            let id = self.id();
            let r: Result<(), InterviewError> = match st.waiting {
                Some(w) if w.acts.contains(&Act::GreenLight) => self
                    .with_env(|env| flow::green::give(env, &id, &w.packet.unwrap(), AUTHOR))
                    .map(|_| ()),
                Some(w) if w.acts.contains(&Act::Confirm) => self
                    .with_env(|env| flow::spec::confirm(env, &id, &w.packet.unwrap(), AUTHOR))
                    .map(|_| ()),
                // A code flow's own questions take their proposed answer, else the first option.
                Some(w) if w.flow_question.is_some() => {
                    let record = flow::read(self.root(), &id).unwrap();
                    let q = record
                        .questions
                        .iter()
                        .find(|q| Some(q.id) == w.flow_question)
                        .unwrap();
                    let text = self
                        .code_answers
                        .lock()
                        .unwrap()
                        .get(&q.step)
                        .cloned()
                        .or_else(|| q.proposed.clone())
                        .unwrap_or_else(|| q.options[0].text.clone());
                    let step = q.step.clone();
                    let answered = self
                        .with_env(|env| {
                            flow::acts::answer(
                                env,
                                &id,
                                &flow::acts::Answer {
                                    question: Some(q.id.to_string()),
                                    text,
                                    author: AUTHOR.to_owned(),
                                },
                            )
                        })
                        .map(|_| ());
                    // The person changes what made the tests fail once they answered (an
                    // answer cut by a failpoint may already be recorded).
                    let given = matches!(answered, Ok(()) | Err(InterviewError::Killed(_)));
                    if given && *self.fails_cleared_on.lock().unwrap() == Some(step) {
                        self.lab.test_fails.lock().unwrap().clear();
                    }
                    answered
                }
                Some(w) if w.acts.contains(&Act::Intent) => {
                    let (text, neutral) = self.code_intent.lock().unwrap().clone().unwrap();
                    self.with_env(|env| flow::spec::intent(env, &id, &text, neutral, AUTHOR))
                        .map(|_| ())
                }
                Some(w) => {
                    assert_eq!(w.acts, [Act::Decide], "{w:?}");
                    let open = evaluator::open(self.root(), &id).unwrap();
                    if open.iter().any(|e| Some(e.id) == w.finding) {
                        self.decide(evaluator::YES, Some("It is intended."));
                    } else {
                        self.decide("change", Some(&keyed_judge_answer()));
                    }
                    Ok(())
                }
                None => self.next().map(|_| ()),
            };
            match r {
                Ok(()) | Err(InterviewError::Killed(_)) => {}
                Err(e) => panic!("{e:?}"),
            }
        }
        self.w.kill.off();
        assert_eq!(
            self.status().phase,
            sherpa_engine::interview::status::Phase::Done
        );
        self.w.kill.stopped().into_iter().map(|(p, _)| p).collect()
    }
}

/// The files of two ends that must be equal: every path but the approvals', and the bytes of
/// the generated trees (IDs a resumed step draws again may differ elsewhere).
pub fn same_end(got: &Path, want: &Path) {
    let a = project_files(got);
    let b = project_files(want);
    let names = |m: &BTreeMap<String, Vec<u8>>| {
        m.keys()
            .filter(|p| !p.starts_with(".sherpa/approvals/"))
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
    };
    let (x, y) = (names(&a), names(&b));
    assert_eq!(
        x.symmetric_difference(&y).collect::<Vec<_>>(),
        Vec::<&String>::new()
    );
    for (p, bytes) in a.iter().filter(|(p, _)| p.starts_with("generated/")) {
        assert_eq!(Some(bytes), b.get(p), "{p}");
    }
}

/// Runs git in `root` with a fixed test identity; its output.
pub fn git(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=Test Person",
            "-c",
            "user.email=test@example.org",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// Makes the project at `root` a git repository with everything committed; the commit.
pub fn committed(root: &Path) -> String {
    git(root, &["init", "-q", "-b", "main"]);
    std::fs::write(
        root.join(".gitignore"),
        ".sherpa/cache/\n.sherpa/lock\n.sherpa/runs/\n",
    )
    .unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "Lend after E01"]);
    git(root, &["rev-parse", "HEAD"]).trim().to_owned()
}
