//! `generate` on the reference app with the test pack, a scripted implementer and a tool runner
//! whose answers each test chooses (FS-GEN-20 to FS-GEN-35).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;
use sherpa_base::{Cancel, Hash};
use sherpa_engine::generate::check::{self, Stage};
use sherpa_engine::generate::implement::{
    Answer, Brief, ImplementError, Implementer, Reply, Request, Tools,
};
use sherpa_engine::generate::key::Process;
use sherpa_engine::generate::lock::{self as lockfile, Provenance};
use sherpa_engine::generate::plan::Settings;
use sherpa_engine::generate::run::{
    Came, Generation, IrOutcome, Limits, Outcome, choose, cold, cold_proof, generate, proof_path,
    report_path,
};
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_sem::oracle::Oracle;
use sherpa_testkit::{lend, pack};
use sherpa_tools::{Exit, ToolCall, ToolError, ToolOutcome, ToolRunner};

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
      - run: {program: tool, args: [test, "{{ subject.id }}"]}
"#;

fn test_pack() -> Pack {
    pack::load_files(pack::files(pack::UNITS, RECIPES, pack::TEMPLATES)).expect("the pack loads")
}

/// What the tool runner answers.
#[derive(Default)]
struct Answers {
    /// Lint fails for these IR files' model units (by a path fragment).
    lint_fails: BTreeSet<String>,
    /// Build output and exit for these IR files.
    build_fails: BTreeMap<String, String>,
    /// Build has no recorded answer for these IR files.
    unrecorded: BTreeSet<String>,
    /// Scenarios left out of the test output.
    omit: BTreeSet<String>,
}

/// A tool runner that answers each call from the project's stored vectors: every scenario passes
/// and observes what the IR says, unless the test chose otherwise.
struct Lab {
    root: PathBuf,
    answers: Mutex<Answers>,
    calls: Mutex<Vec<Vec<String>>>,
}

impl Lab {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            answers: Mutex::new(Answers::default()),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn set(&self, f: impl FnOnce(&mut Answers)) {
        f(&mut self.answers.lock().expect("lock"));
    }

    fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().expect("lock").clone()
    }

    fn test_output(&self, ir: &str, omit: &BTreeSet<String>) -> String {
        let snapshot = Snapshot::read(&self.root).expect("reads");
        let version = snapshot
            .working
            .get(ir)
            .map_or_else(String::new, |e| e.ir.header().version.to_string());
        let path = self
            .root
            .join(".sherpa")
            .join(Oracle::Vectors.path(ir, &version));
        let Ok(text) = std::fs::read_to_string(path) else {
            return String::new();
        };
        let v: Value = serde_json::from_str(&text).expect("JSON");
        let mut out = String::new();
        for sc in v["scenarios"].as_array().into_iter().flatten() {
            let id = sc["id"].as_str().unwrap_or_default();
            if omit.contains(id) {
                continue;
            }
            for r in sc["records"].as_array().into_iter().flatten() {
                let line = serde_json::json!({
                    "suite": ir, "scenario": id, "step": r["step"],
                    "observed": check::expected(r),
                });
                let _ = writeln!(out, "SHERPA-OBSERVED {line}");
            }
            let _ = writeln!(out, "Test test_{id} passed");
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
        let mut words = vec![call.program.clone()];
        words.extend(call.args.iter().cloned());
        self.calls.lock().expect("lock").push(words);
        let a = self.answers.lock().expect("lock");
        let stage = call.args.first().map_or("", String::as_str);
        let subject = call.args.get(1).cloned().unwrap_or_default();
        match stage {
            "lint" => {
                let bad = call
                    .args
                    .iter()
                    .skip(1)
                    .any(|f| a.lint_fails.iter().any(|x| f.contains(x.as_str())));
                Ok(outcome(
                    i32::from(bad),
                    if bad {
                        "error: lint\n".into()
                    } else {
                        String::new()
                    },
                ))
            }
            "build" if a.unrecorded.contains(&subject) => {
                Err(ToolError::Unrecorded(format!("tool build {subject}")))
            }
            "build" => Ok(a
                .build_fails
                .get(&subject)
                .map_or_else(|| outcome(0, String::new()), |o| outcome(65, o.clone()))),
            "test" => Ok(outcome(0, self.test_output(&subject, &a.omit))),
            _ => Ok(outcome(0, String::new())),
        }
    }
}

/// A repair step a scripted session takes.
#[derive(Clone)]
enum Act {
    /// Writes a body to a path.
    Write(String, String),
    /// Asks for a check.
    Check,
    /// Reports a spec gap.
    Gap,
}

/// A scripted implementer: each unit's first answer is its stub without the marker, unless
/// `answers` says otherwise; each repair session plays the next script.
struct Script {
    name: &'static str,
    answers: Mutex<BTreeMap<String, Vec<Answer>>>,
    sessions: Mutex<Vec<Vec<Act>>>,
    requests: Mutex<Vec<Request>>,
    briefs: Mutex<Vec<Brief>>,
    refusals: Mutex<Vec<String>>,
}

fn written(stub: &str) -> String {
    stub.replace("fatalError(\"sherpa: not generated\")", "")
}

fn provenance(name: &str) -> Provenance {
    Provenance {
        model: name.to_owned(),
        provider: "scripted".to_owned(),
        effort: "medium".to_owned(),
        call: Hash::of_bytes(name.as_bytes()),
        repairs: 0,
    }
}

impl Script {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            answers: Mutex::new(BTreeMap::new()),
            sessions: Mutex::new(Vec::new()),
            requests: Mutex::new(Vec::new()),
            briefs: Mutex::new(Vec::new()),
            refusals: Mutex::new(Vec::new()),
        }
    }

    fn answer(&self, unit: &str, answer: Answer) {
        self.answers
            .lock()
            .expect("lock")
            .entry(unit.to_owned())
            .or_default()
            .push(answer);
    }

    fn session(&self, acts: Vec<Act>) {
        self.sessions.lock().expect("lock").push(acts);
    }

    fn requests(&self) -> Vec<Request> {
        self.requests.lock().expect("lock").clone()
    }

    fn briefs(&self) -> Vec<Brief> {
        self.briefs.lock().expect("lock").clone()
    }
}

impl Implementer for Script {
    fn write(&self, request: &Request) -> Result<Reply, ImplementError> {
        self.requests.lock().expect("lock").push(request.clone());
        let answer = self
            .answers
            .lock()
            .expect("lock")
            .get_mut(&request.unit)
            .and_then(|q| (!q.is_empty()).then(|| q.remove(0)))
            .unwrap_or_else(|| Answer::Body(written(&request.stub)));
        Ok(Reply {
            answer,
            provenance: provenance(self.name),
        })
    }

    fn repair(&self, brief: &Brief, tools: &mut dyn Tools) -> Result<Provenance, ImplementError> {
        self.briefs.lock().expect("lock").push(brief.clone());
        let mut sessions = self.sessions.lock().expect("lock");
        let acts = if sessions.is_empty() {
            Vec::new()
        } else {
            sessions.remove(0)
        };
        drop(sessions);
        for act in acts {
            match act {
                Act::Write(path, body) => {
                    if let Err(r) = tools.write(&path, &body) {
                        self.refusals.lock().expect("lock").push(r.reason);
                    }
                }
                Act::Check => {
                    let _ = tools.check();
                }
                Act::Gap => tools.spec_gap("AddLoan", "the guard is not said"),
            }
        }
        Ok(provenance(self.name))
    }
}

/// An implementer that must never be called.
struct Refuse;

impl Implementer for Refuse {
    fn write(&self, request: &Request) -> Result<Reply, ImplementError> {
        panic!("no call expected, got {}", request.unit)
    }

    fn repair(&self, brief: &Brief, _tools: &mut dyn Tools) -> Result<Provenance, ImplementError> {
        panic!("no repair expected, got {}", brief.ir)
    }
}

struct Project {
    dir: tempfile::TempDir,
    pack: Pack,
    settings: Settings,
}

impl Project {
    fn new() -> Self {
        Self {
            dir: lend::frozen().expect("Lend freezes"),
            pack: test_pack(),
            settings: Settings {
                targets: vec!["ios".to_owned()],
                process: Process {
                    model: "claude-opus-5-5".to_owned(),
                    prompts: BTreeMap::from([("implementer".to_owned(), "1".to_owned())]),
                    team: None,
                },
                ..Settings::default()
            },
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn with<T>(
        &self,
        tools: &Lab,
        implementer: &dyn Implementer,
        f: impl FnOnce(&Generation<'_>) -> T,
    ) -> T {
        let snapshot = Snapshot::read(self.root()).expect("reads");
        let cancel = Cancel::new();
        let g = Generation {
            root: self.root(),
            snapshot: &snapshot,
            pack: &self.pack,
            settings: &self.settings,
            recipe_settings: BTreeMap::new(),
            tools,
            implementer,
            escalation: implementer,
            limits: Limits::default(),
            cancel: &cancel,
        };
        f(&g)
    }

    fn run(
        &self,
        tools: &Lab,
        implementer: &dyn Implementer,
        escalation: &dyn Implementer,
    ) -> Outcome {
        self.run_with(tools, implementer, escalation, Limits::default())
    }

    fn run_with(
        &self,
        tools: &Lab,
        implementer: &dyn Implementer,
        escalation: &dyn Implementer,
        limits: Limits,
    ) -> Outcome {
        let snapshot = Snapshot::read(self.root()).expect("reads");
        let cancel = Cancel::new();
        let g = Generation {
            root: self.root(),
            snapshot: &snapshot,
            pack: &self.pack,
            settings: &self.settings,
            recipe_settings: BTreeMap::new(),
            tools,
            implementer,
            escalation,
            limits,
            cancel: &cancel,
        };
        generate(&g, "ios").expect("generation runs")
    }

    /// Every file of the project but the machine caches, with its bytes.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(dir).expect("reads").flatten() {
                let p = e.path();
                let rel = p
                    .strip_prefix(root)
                    .expect("inside")
                    .to_string_lossy()
                    .into_owned();
                if rel.starts_with(".sherpa/cache") || rel.starts_with(".git") {
                    continue;
                }
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    out.insert(rel, std::fs::read(&p).expect("reads"));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(self.root(), self.root(), &mut out);
        out
    }
}

fn applied(o: &Outcome) -> &sherpa_engine::generate::run::Report {
    match o {
        Outcome::Applied(r) => r,
        other => panic!("not applied: {other:?}"),
    }
}

fn waiting(o: &Outcome) -> (&sherpa_engine::generate::run::Report, Vec<String>) {
    match o {
        Outcome::Waiting(r, d) => (r, d.iter().map(|d| d.rule.as_str().to_owned()).collect()),
        other => panic!("not waiting: {other:?}"),
    }
}

const ADD_LOAN: &str = "lend.loans/screenModel/AddLoan";
const ADD_LOAN_PATH: &str = "Sources/LendLoans/AddLoanModel.swift";

// spec: FS-GEN-20
#[test]
fn fs_gen_20_failure_changes_nothing() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails
            .insert("lend.friends".into(), "error: no\n".into());
    });
    let before = p.files();
    let o = p.run(&lab, &Script::new("impl"), &Script::new("esc"));
    let (_, rules) = waiting(&o);
    assert_eq!(rules, ["model/bound-reached"]);
    assert_eq!(o.exit(), 3);
    assert!(p.files() == before, "the project is byte-identical");
}

// spec: FS-GEN-20
// spec: FS-GEN-23
#[test]
fn fs_gen_20_paid_work_is_not_paid_again() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails
            .insert("lend.friends".into(), "error: no\n".into());
    });
    let first = Script::new("impl");
    let _ = p.run(&lab, &first, &Script::new("esc"));
    let loans_calls = first
        .requests()
        .iter()
        .filter(|r| r.unit.starts_with("lend.loans/"))
        .count();
    assert!(loans_calls > 0);
    lab.set(|a| a.build_fails.clear());
    let second = Script::new("impl");
    let o = p.run(&lab, &second, &Script::new("esc"));
    let report = applied(&o);
    assert!(
        second
            .requests()
            .iter()
            .all(|r| !r.unit.starts_with("lend.loans/")),
        "the loans units come from the cache"
    );
    let came: Vec<Came> = report
        .units
        .iter()
        .filter(|u| u.unit.starts_with("lend.loans/") && u.came != Came::Program)
        .map(|u| u.came)
        .collect();
    assert!(
        !came.is_empty() && came.iter().all(|c| *c == Came::Cache),
        "{came:?}"
    );
}

// spec: FS-GEN-22
#[test]
fn fs_gen_22_rerun_is_quiet() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    let o = p.run(&lab, &Script::new("impl"), &Script::new("esc"));
    assert_eq!(o.exit(), 0);
    let after = p.files();
    let quiet = Lab::new(p.root());
    let o = p.run(&quiet, &Refuse, &Refuse);
    assert_eq!(o.exit(), 0);
    assert!(quiet.calls().is_empty(), "no tool ran");
    assert!(p.files() == after, "nothing changed");
}

// spec: FS-GEN-25
#[test]
fn fs_gen_25_new_model_costs_no_call() {
    let mut p = Project::new();
    let lab = Lab::new(p.root());
    let _ = p.run(&lab, &Script::new("impl"), &Script::new("esc"));
    let before = lockfile::read(&p.root().join("generated/ios"), "ios")
        .expect("reads")
        .expect("a lock");
    p.settings.process.model = "claude-fable-5-2".to_owned();
    let o = p.run(&lab, &Refuse, &Refuse);
    let report = applied(&o);
    assert!(report.units.iter().any(|u| u.came == Came::Revalidated));
    let after = lockfile::read(&p.root().join("generated/ios"), "ios")
        .expect("reads")
        .expect("a lock");
    let old = &before.files[ADD_LOAN_PATH];
    let new = &after.files[ADD_LOAN_PATH];
    assert_eq!(new.key, old.key, "the key stays");
    assert_ne!(
        new.validated_under, old.validated_under,
        "validatedUnder moves"
    );
    assert_eq!(new.content, old.content, "the bytes stay");
}

// spec: FS-GEN-25
#[test]
fn fs_gen_25_failed_revalidation_writes_again() {
    let mut p = Project::new();
    let lab = Lab::new(p.root());
    let _ = p.run(&lab, &Script::new("impl"), &Script::new("esc"));
    p.settings.process.model = "claude-fable-5-2".to_owned();
    lab.set(|a| {
        a.build_fails
            .insert("lend.loans".into(), "error: no\n".into());
    });
    let again = Script::new("impl");
    let o = p.run_with(
        &lab,
        &again,
        &Script::new("esc"),
        Limits {
            implementer_attempts: 1,
            escalation_attempts: 1,
            turns: 30,
        },
    );
    let _ = waiting(&o);
    let previous: Vec<bool> = again
        .requests()
        .iter()
        .filter(|r| r.unit.starts_with("lend.loans/"))
        .map(|r| r.previous.is_some())
        .collect();
    assert!(
        !previous.is_empty() && previous.iter().all(|x| *x),
        "{previous:?}"
    );
}

// spec: FS-GEN-27
#[test]
fn fs_gen_27_call_holds_no_test() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    let s = Script::new("impl");
    let _ = p.run(&lab, &s, &Script::new("esc"));
    let requests = s.requests();
    assert!(requests.len() > 1, "one request per model unit");
    for r in &requests {
        for path in r.context.keys() {
            assert!(
                !path.starts_with("Tests/") && !path.starts_with("native/"),
                "{} holds {path}",
                r.unit
            );
        }
        assert!(!r.context.contains_key(&r.path), "its own path is the stub");
    }
    let add = requests
        .iter()
        .find(|r| r.unit == ADD_LOAN)
        .expect("AddLoan");
    assert!(
        add.context
            .contains_key("Sources/LendLoans/AddLoanContract.swift")
    );
    assert!(add.slice.get("id").is_some() || add.slice.is_object());
}

// spec: FS-GEN-28
#[test]
fn fs_gen_28_first_failure_ends_the_check() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.lint_fails.insert("LendLoans".into());
    });
    let s = Script::new("impl");
    let _ = p.run_with(
        &lab,
        &s,
        &Script::new("esc"),
        Limits {
            implementer_attempts: 1,
            escalation_attempts: 1,
            turns: 30,
        },
    );
    let calls = lab.calls();
    assert!(
        !calls
            .iter()
            .any(|c| c.get(2).is_some_and(|x| x == "lend.loans") && c[1] != "lint"),
        "no build or test of lend.loans: {calls:?}"
    );
    let brief = s.briefs().into_iter().next().expect("a repair");
    assert_eq!(brief.failure.stage, Stage::Lint);
}

// spec: FS-GEN-28
#[test]
fn fs_gen_28_missing_scenario_test_fails() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.omit.insert("saveTimesOut".into());
    });
    let s = Script::new("impl");
    let o = p.run_with(
        &lab,
        &s,
        &Script::new("esc"),
        Limits {
            implementer_attempts: 1,
            escalation_attempts: 1,
            turns: 30,
        },
    );
    let _ = waiting(&o);
    let brief = s.briefs().into_iter().next().expect("a repair");
    assert_eq!(brief.failure.stage, Stage::Test);
    assert!(
        brief
            .failure
            .problems
            .iter()
            .any(|p| p.message.contains("saveTimesOut")),
        "{:?}",
        brief.failure.problems
    );
}

// spec: FS-GEN-29
#[test]
fn fs_gen_29_extra_public_declaration() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    let s = Script::new("impl");
    s.answer(
        ADD_LOAN,
        Answer::Body("public func AddLoan() {}\npublic func extra() {}\n".into()),
    );
    s.session(vec![
        Act::Write(ADD_LOAN_PATH.into(), "public func AddLoan() {}\n".into()),
        Act::Check,
    ]);
    let o = p.run(&lab, &s, &Script::new("esc"));
    let report = applied(&o);
    let brief = s.briefs().into_iter().next().expect("a repair");
    assert_eq!(brief.failure.stage, Stage::Rules);
    assert!(
        brief
            .failure
            .problems
            .iter()
            .any(|p| p.message.contains("gen/rules/declarations") && p.message.contains("extra")),
        "{:?}",
        brief.failure.problems
    );
    // spec: FS-GEN-35
    let line = report
        .units
        .iter()
        .find(|u| u.unit == ADD_LOAN)
        .expect("AddLoan");
    assert_eq!((line.came, line.attempts), (Came::Repair, 1));
}

// spec: FS-GEN-29
#[test]
fn fs_gen_29_stub_marker_left() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    let s = Script::new("impl");
    s.answer(
        ADD_LOAN,
        Answer::Body("public func AddLoan() { fatalError(\"sherpa: not generated\") }\n".into()),
    );
    let _ = p.run_with(
        &lab,
        &s,
        &Script::new("esc"),
        Limits {
            implementer_attempts: 1,
            escalation_attempts: 1,
            turns: 30,
        },
    );
    let brief = s.briefs().into_iter().next().expect("a repair");
    assert!(
        brief
            .failure
            .problems
            .iter()
            .any(|p| p.message.starts_with("gen/rules/stub-left"))
    );
}

// spec: FS-GEN-30
#[test]
fn fs_gen_30_build_error_in_template_stops() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails.insert(
            "lend.loans".into(),
            "Sources/LendLoans/AddLoanContract.swift:3: error: nope\n".into(),
        );
    });
    let s = Script::new("impl");
    let o = p.run(&lab, &s, &Script::new("esc"));
    let (_, rules) = waiting(&o);
    assert!(rules.contains(&"gen/outside-units".to_owned()), "{rules:?}");
    assert!(s.briefs().is_empty(), "no repair");
}

// spec: FS-GEN-30
#[test]
fn fs_gen_30_unanswered_tool_stops() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.unrecorded.insert("lend.loans".into());
    });
    let s = Script::new("impl");
    let o = p.run(&lab, &s, &Script::new("esc"));
    let Outcome::Failed(_, d) = &o else {
        panic!("not failed: {o:?}")
    };
    assert!(d.iter().any(|d| d.rule.as_str() == "gen/tool"));
    assert_eq!(o.exit(), 1);
    assert!(s.briefs().is_empty(), "no repair");
}

// spec: FS-GEN-31
#[test]
fn fs_gen_31_write_outside_units_is_refused() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails
            .insert("lend.loans".into(), "error: no\n".into());
    });
    let s = Script::new("impl");
    s.session(vec![
        Act::Write("Tests/LendLoans/vectors.json".into(), "{}".into()),
        Act::Write("Sources/LendLoans/AddLoanContract.swift".into(), "x".into()),
    ]);
    let _ = p.run_with(
        &lab,
        &s,
        &Script::new("esc"),
        Limits {
            implementer_attempts: 1,
            escalation_attempts: 1,
            turns: 30,
        },
    );
    assert_eq!(s.refusals.lock().expect("lock").len(), 2);
}

// spec: FS-GEN-31
#[test]
fn fs_gen_31_session_without_check_is_checked() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    let s = Script::new("impl");
    s.answer(ADD_LOAN, Answer::Body("public func extra() {}\n".into()));
    s.session(vec![Act::Write(
        ADD_LOAN_PATH.into(),
        "public func AddLoan() {}\n".into(),
    )]);
    let o = p.run(&lab, &s, &Script::new("esc"));
    let report = applied(&o);
    let line = report
        .units
        .iter()
        .find(|u| u.unit == ADD_LOAN)
        .expect("AddLoan");
    assert_eq!(line.attempts, 1, "the engine's check counts one attempt");
}

// spec: FS-GEN-32
#[test]
fn fs_gen_32_bounds_end_in_exit_3() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails
            .insert("lend.loans".into(), "error: no\n".into());
    });
    let (imp, esc) = (Script::new("impl"), Script::new("esc"));
    let o = p.run(&lab, &imp, &esc);
    let (_, rules) = waiting(&o);
    assert!(rules.contains(&"model/bound-reached".to_owned()));
    assert_eq!(o.exit(), 3);
    let attempts = |s: &Script| s.briefs().iter().filter(|b| b.ir == "lend.loans").count();
    assert_eq!((attempts(&imp), attempts(&esc)), (3, 2));
}

// spec: FS-GEN-32
#[test]
fn fs_gen_32_limits_come_from_config() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails
            .insert("lend.loans".into(), "error: no\n".into());
    });
    let (imp, esc) = (Script::new("impl"), Script::new("esc"));
    let _ = p.run_with(
        &lab,
        &imp,
        &esc,
        Limits {
            implementer_attempts: 1,
            escalation_attempts: 1,
            turns: 30,
        },
    );
    let n = imp.briefs().len() + esc.briefs().len();
    assert_eq!(n, 2);
}

// spec: FS-GEN-33
#[test]
fn fs_gen_33_gap_skips_dependents_only() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    let s = Script::new("impl");
    s.answer(
        "lend.friends/screenModel/AddFriend",
        Answer::SpecGap {
            element: "AddFriend".into(),
            words: "what a valid name is".into(),
        },
    );
    let o = p.run(&lab, &s, &Script::new("esc"));
    let (report, rules) = waiting(&o);
    assert_eq!(rules, ["gen/spec-gap"]);
    assert_eq!(
        report.files.get("lend.friends"),
        Some(&IrOutcome::Stopped {
            rule: "gen/spec-gap".into()
        })
    );
    assert_eq!(
        report.files.get("lend.app"),
        Some(&IrOutcome::Skipped {
            because: "lend.friends".into()
        })
    );
    assert_eq!(report.files.get("lend.loans"), Some(&IrOutcome::Generated));
    assert_eq!(o.exit(), 3);
}

// spec: FS-GEN-35
#[test]
fn fs_gen_35_report_has_no_time() {
    let a = Project::new();
    let b = Project::new();
    let _ = a.run(
        &Lab::new(a.root()),
        &Script::new("impl"),
        &Script::new("esc"),
    );
    let _ = b.run(
        &Lab::new(b.root()),
        &Script::new("impl"),
        &Script::new("esc"),
    );
    let read = |p: &Project| std::fs::read(p.root().join(report_path("ios"))).expect("a report");
    assert!(read(&a) == read(&b));
}

// spec: FS-GEN-28
// spec: FS-PACK-19
#[test]
fn fs_gen_28_observation_that_differs_fails() {
    let p = Project::new();
    let snapshot = Snapshot::read(p.root()).expect("reads");
    let version = snapshot.working["lend.loans"]
        .ir
        .header()
        .version
        .to_string();
    let path = p
        .root()
        .join(".sherpa")
        .join(Oracle::Vectors.path("lend.loans", &version));
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("reads")).expect("JSON");
    let sc = &v["scenarios"][0];
    let id = sc["id"].as_str().expect("an ID");
    let mut observed = check::expected(&sc["records"][0]);
    observed["state"] = Value::String("elsewhere".into());
    let output = format!(
        "SHERPA-OBSERVED {}\nTest test_{id} passed\n",
        serde_json::json!({"suite": "lend.loans", "scenario": id, "step": sc["records"][0]["step"], "observed": observed})
    );
    let records = sc["records"].as_array().expect("records").clone();
    let subject = check::Subject {
        id: "lend.loans".into(),
        version,
        kind: "feature".into(),
        units: Vec::new(),
        scenarios: BTreeMap::from([(id.to_owned(), records)]),
    };
    let problems = check::test_problems(&p.pack, &subject, &output);
    assert!(
        problems.iter().any(|x| x.message.contains("state")),
        "{problems:?}"
    );
}

// spec: FS-GEN-33
#[test]
fn fs_gen_33_gap_in_a_repair_stops_the_ir() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails
            .insert("lend.loans".into(), "error: no\n".into());
    });
    let s = Script::new("impl");
    s.session(vec![Act::Gap]);
    let o = p.run(&lab, &s, &Script::new("esc"));
    let (report, rules) = waiting(&o);
    assert_eq!(rules, ["gen/spec-gap"]);
    assert_eq!(s.briefs().len(), 1, "the session ended the loop");
    assert_eq!(
        report.files.get("lend.app"),
        Some(&IrOutcome::Skipped {
            because: "lend.loans".into()
        })
    );
}

fn cold_pack() -> Pack {
    let units = pack::UNITS.replace(
        "{id: screenModel, kind: feature, from: screens, path: \"Sources/{{ file.id | pascal }}/{{ element.id }}Model.swift\", writer: model, stub: templates/Stub.tpl}",
        "{id: screenModel, kind: feature, from: screens, path: \"Sources/{{ file.id | pascal }}/{{ element.id }}Model.swift\", writer: model, stub: templates/Stub.tpl, cold: true}",
    );
    assert_ne!(units, pack::UNITS, "the screen models are marked");
    pack::load_files(pack::files(&units, RECIPES, pack::TEMPLATES)).expect("the pack loads")
}

fn generated_with_cold_pack() -> Project {
    let mut p = Project::new();
    p.pack = cold_pack();
    let o = p.run(
        &Lab::new(p.root()),
        &Script::new("impl"),
        &Script::new("esc"),
    );
    assert_eq!(o.exit(), 0);
    p
}

// spec: FS-GEN-39
#[test]
fn fs_gen_39_cold_leaves_the_project() {
    let p = generated_with_cold_pack();
    let before = p.files();
    let s = Script::new("cold");
    let result = p
        .with(&Lab::new(p.root()), &s, |g| cold(g, "ios"))
        .expect("runs")
        .expect("not cancelled");
    assert!(result.values().all(|f| f.passed), "{result:?}");
    assert!(p.files() == before, "the project is byte-identical");
    let models = p
        .with(&Lab::new(p.root()), &Refuse, |g| {
            sherpa_engine::generate::plan::plan(g.root, g.snapshot, "ios", g.pack, g.settings)
        })
        .units
        .iter()
        .filter(|u| u.unit.decl.writer == sherpa_pack::model::Writer::Model)
        .count();
    assert_eq!(
        s.requests().len(),
        models,
        "one call per model unit, no cache"
    );
}

fn set_repairs(p: &Project, path: &str, n: u32) {
    let dir = p.root().join("generated/ios");
    let mut lock = lockfile::read(&dir, "ios").expect("reads").expect("a lock");
    let e = lock.files.get_mut(path).expect("the entry");
    if let Some(pr) = e.provenance.as_mut() {
        pr.repairs = n;
    }
    let text = lockfile::bytes(&lock).expect("canonical");
    std::fs::write(dir.join(lockfile::LOCK), text).expect("written");
}

// spec: FS-GEN-40
#[test]
fn fs_gen_40_repaired_units_first() {
    let p = generated_with_cold_pack();
    set_repairs(&p, ADD_LOAN_PATH, 2);
    let plan = p.with(&Lab::new(p.root()), &Refuse, |g| {
        sherpa_engine::generate::plan::plan(g.root, g.snapshot, "ios", g.pack, g.settings)
    });
    let choice = choose(&plan, 3, None).expect("chosen");
    let units: Vec<&str> = choice.iter().map(|c| c.unit.as_str()).collect();
    assert_eq!(units.first(), Some(&ADD_LOAN));
    assert_eq!(
        choice.first().map(|c| c.reason.as_str()),
        Some("repairs: 2")
    );
    assert_eq!(units.len(), 3);
    assert!(
        choice
            .iter()
            .skip(1)
            .all(|c| c.reason.starts_with("slice: "))
    );
}

// spec: FS-GEN-40
#[test]
fn fs_gen_40_ineligible_unit_is_refused() {
    let p = generated_with_cold_pack();
    let plan = p.with(&Lab::new(p.root()), &Refuse, |g| {
        sherpa_engine::generate::plan::plan(g.root, g.snapshot, "ios", g.pack, g.settings)
    });
    let named = vec!["lend.loans/useCase/addLoan".to_owned()];
    let d = choose(&plan, 3, Some(&named)).expect_err("refused");
    assert_eq!(d.rule.as_str(), "gen/cold/not-eligible");
}

// spec: FS-GEN-41
#[test]
fn fs_gen_41_holds_with_three_runs() {
    let p = generated_with_cold_pack();
    let before = p.files();
    let s = Script::new("cold");
    let proof = p
        .with(&Lab::new(p.root()), &s, |g| {
            cold_proof(g, "ios", 3, 3, None)
        })
        .expect("runs")
        .expect("not cancelled");
    assert!(proof.holds);
    assert_eq!(s.requests().len(), 9, "three runs of three calls");
    let mut after = p.files();
    assert!(
        after.remove(&proof_path("ios")).is_some(),
        "the report is written"
    );
    assert!(after == before, "only the report changed");
}

// spec: FS-GEN-41
#[test]
fn fs_gen_41_one_failure_breaks_it() {
    let p = generated_with_cold_pack();
    let plan = p.with(&Lab::new(p.root()), &Refuse, |g| {
        sherpa_engine::generate::plan::plan(g.root, g.snapshot, "ios", g.pack, g.settings)
    });
    let first = choose(&plan, 3, None).expect("chosen")[0].unit.clone();
    let s = Script::new("cold");
    let good = Answer::Body(format!(
        "public func {}() {{}}\n",
        first.rsplit('/').next().unwrap_or_default()
    ));
    s.answer(&first, good);
    s.answer(
        &first,
        Answer::Body("public func X() { fatalError(\"sherpa: not generated\") }\n".into()),
    );
    let proof = p
        .with(&Lab::new(p.root()), &s, |g| {
            cold_proof(g, "ios", 3, 3, None)
        })
        .expect("runs")
        .expect("not cancelled");
    assert!(!proof.holds);
    let failed: Vec<(usize, String, Option<String>)> = proof
        .runs
        .iter()
        .enumerate()
        .flat_map(|(i, r)| {
            r.iter()
                .filter(|u| !u.passed)
                .map(move |u| (i, u.unit.clone(), u.failed.clone()))
        })
        .collect();
    // The check runs per IR: every chosen unit of the failing IR fails in that run, and only there.
    assert!(
        failed
            .iter()
            .all(|(i, _, stage)| *i == 1 && stage.as_deref() == Some("rules"))
    );
    assert!(failed.iter().any(|(_, u, _)| *u == first), "{failed:?}");
}

/// An implementer whose repair session is cancelled by a person while it runs.
struct CancelInRepair {
    inner: Script,
    cancel: Cancel,
}

impl Implementer for CancelInRepair {
    fn write(&self, request: &Request) -> Result<Reply, ImplementError> {
        self.inner.write(request)
    }

    fn repair(&self, brief: &Brief, tools: &mut dyn Tools) -> Result<Provenance, ImplementError> {
        self.cancel.cancel();
        let _ = tools.check();
        let _ = brief;
        Err(ImplementError::Cancelled)
    }
}

// spec: FS-GEN-44
#[test]
fn fs_gen_44_cancel_applies_nothing() {
    let p = Project::new();
    let lab = Lab::new(p.root());
    lab.set(|a| {
        a.build_fails
            .insert("lend.loans".into(), "error: no\n".into());
    });
    let before = p.files();
    let snapshot = Snapshot::read(p.root()).expect("reads");
    let cancel = Cancel::new();
    let imp = CancelInRepair {
        inner: Script::new("impl"),
        cancel: cancel.clone(),
    };
    let g = Generation {
        root: p.root(),
        snapshot: &snapshot,
        pack: &p.pack,
        settings: &p.settings,
        recipe_settings: BTreeMap::new(),
        tools: &lab,
        implementer: &imp,
        escalation: &imp,
        limits: Limits::default(),
        cancel: &cancel,
    };
    let o = generate(&g, "ios").expect("runs");
    assert_eq!(o.exit(), 4);
    assert!(p.files() == before, "nothing applied");
    assert!(
        std::fs::read_dir(p.root().join(".sherpa/cache/units")).map_or(0, Iterator::count) > 0,
        "the bodies paid for before the cancel stay in the unit cache"
    );
}

// spec: FS-GEN-01
#[test]
fn fs_gen_01_tree_is_plan_plus_lock() {
    let p = Project::new();
    let o = p.run(
        &Lab::new(p.root()),
        &Script::new("impl"),
        &Script::new("esc"),
    );
    assert_eq!(o.exit(), 0);
    let plan = p.with(&Lab::new(p.root()), &Refuse, |g| {
        sherpa_engine::generate::plan::plan(g.root, g.snapshot, "ios", g.pack, g.settings)
    });
    let mut want: BTreeSet<String> = plan.units.iter().map(|u| u.unit.path.clone()).collect();
    want.insert(lockfile::LOCK.to_owned());
    let got: BTreeSet<String> = p
        .files()
        .into_keys()
        .filter_map(|k| k.strip_prefix("generated/ios/").map(str::to_owned))
        .collect();
    assert_eq!(got, want);
}

fn marked(add: &str, due: &str) -> Answer {
    Answer::Body(format!(
        "// sherpa:AddLoan\npublic func AddLoan() {{}}\n{add}\n// sherpa:dueDays\n{due}\n"
    ))
}

// spec: FS-GEN-34
#[test]
fn fs_gen_34_unrelated_region_change_is_reported() {
    let p = Project::new();
    let first = Script::new("impl");
    first.answer(ADD_LOAN, marked("// one", "// fourteen days"));
    assert_eq!(p.run(&Lab::new(p.root()), &first, &Refuse).exit(), 0);
    lend::new_version(
        p.root(),
        "lend.loans",
        sherpa_ir::version::Level::Patch,
        |d| {
            let screens = d["screens"].as_array_mut().expect("screens");
            let add = screens
                .iter_mut()
                .find(|s| s["id"] == "AddLoan")
                .expect("AddLoan");
            add["description"] = Value::String("Records a thing lent, with a due date.".into());
        },
    )
    .expect("the new version freezes");
    let second = Script::new("impl");
    second.answer(ADD_LOAN, marked("// two", "// two weeks"));
    let o = p.run(&Lab::new(p.root()), &second, &Refuse);
    let report = applied(&o);
    let request = second
        .requests()
        .into_iter()
        .find(|r| r.unit == ADD_LOAN)
        .expect("AddLoan is written again");
    assert!(
        request
            .previous
            .as_deref()
            .is_some_and(|b| b.contains("// one")),
        "the call holds the previous body"
    );
    let advice: Vec<(&str, &str)> = report
        .advice
        .iter()
        .map(|a| (a.unit.as_str(), a.element.as_str()))
        .collect();
    assert_eq!(advice, [(ADD_LOAN, "dueDays")]);
}
