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
use std::sync::Mutex;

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
    let recipes = RECIPES.replace("TARGET", target);
    let mut files = pack::files(pack::UNITS, &recipes, pack::TEMPLATES);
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
}

impl Lab {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            test_fails: Mutex::new(BTreeMap::new()),
            calls: Mutex::new(Vec::new()),
            cancel_at: Mutex::new(None),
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
        for r in roots {
            let tests = r.join(".sherpa/tests").join(ir);
            let Ok(versions) = std::fs::read_dir(&tests) else {
                continue;
            };
            let mut found: Vec<PathBuf> = versions
                .filter_map(Result::ok)
                .map(|e| e.path().join("vectors.json"))
                .filter(|p| p.exists())
                .collect();
            found.sort();
            if let Some(p) = found.last() {
                return serde_json::from_str(&std::fs::read_to_string(p).unwrap()).ok();
            }
        }
        None
    }

    fn test_output(&self, ir: &str, failing: bool) -> String {
        let Some(v) = self.vectors(ir) else {
            return String::new();
        };
        let mut out = String::new();
        for (i, sc) in v["scenarios"].as_array().into_iter().flatten().enumerate() {
            let id = sc["id"].as_str().unwrap_or_default();
            for r in sc["records"].as_array().into_iter().flatten() {
                let line = json!({
                    "suite": ir, "scenario": id, "step": r["step"],
                    "observed": check::expected(r),
                });
                let _ = writeln!(out, "SCENARIO-OBSERVED {line}");
            }
            let result = if failing && i == 0 {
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
    fn run(&self, call: &ToolCall, _cancel: &Cancel) -> Result<ToolOutcome, ToolError> {
        self.calls.lock().unwrap().push(call.args.join(" "));
        let stage = call.args.first().map_or("", String::as_str);
        if let Some((at, cancel)) = self.cancel_at.lock().unwrap().as_ref()
            && at == stage
        {
            cancel.cancel();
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
}

impl Implementer for Writer {
    fn write(&self, request: &Request) -> Result<Reply, ImplementError> {
        self.written.lock().unwrap().push(request.stub.clone());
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
}

impl Flow {
    /// E01 at Verify, answering `over` first.
    pub fn new(over: Over) -> Self {
        let w = world(combine(over, e01_over()), Settings::default());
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
            },
            cancel: Cancel::new(),
            w,
        }
    }

    /// E01 at Verify with nothing of a test's own.
    pub fn e01() -> Self {
        Self::new(crate::g2_support::none())
    }

    pub fn root(&self) -> &Path {
        self.w.root()
    }

    pub fn id(&self) -> RecordId {
        self.w.flow()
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
        self.w.status()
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
