//! I3's flow A paths from start to `done`, driven from the view-models as a person drives them in the window, against a
//! scripted engine (decision 0004, owner's option A for F-10): a script proves what the IDE sends and in which order, not
//! that the engine answers this way. The parts the recorded sample covers run against the real engine in `flows_live.rs`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ide_core::acts::{ActError, Acts, Observed};
use ide_core::flow::{self, Approve, History, Numbers, Primary};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sherpa_protocol::Exit;
use sherpa_testkit::{FakeEngine, Reply};

const KEY: &str = "/keys/owner";

/// One step of a scripted flow: a machine step `flow.next` runs, or an act a person must do.
#[derive(Clone)]
enum Step {
    Machine { phase: &'static str, next: &'static str, result: Value },
    Person { phase: &'static str, step: &'static str, waiting: Value },
    Done,
}

fn machine(phase: &'static str, next: &'static str) -> Step {
    Step::Machine { phase, next, result: json!({}) }
}

fn ask(id: &str, question: &str, default: Option<&str>) -> Step {
    let mut q = json!({"id": id, "by": "interviewer", "question": question});
    if let Some(d) = default {
        q["default"] = json!(d);
        q["options"] = json!([d, "Something else"]);
    }
    Step::Person {
        phase: "interview",
        step: "answer",
        waiting: json!({"who": "person", "what": "answer", "act": "flow.answer", "subject": "notes", "questions": [q]}),
    }
}

fn sign(phase: &'static str, what: &str, packet: &str) -> Step {
    Step::Person {
        phase,
        step: "approve",
        waiting: json!({"who": "owner", "what": "approve", "act": "flow.approve", "approve": what, "packet": packet, "subject": "notes"}),
    }
}

/// The engine as a script: one flow, CH-1, whose record file changes with every step (so `base` is real).
struct Engine {
    root: PathBuf,
    mode: &'static str,
    entry: &'static str,
    steps: Vec<Step>,
    at: usize,
    started: bool,
    /// Replies given once, before the script, to the next call of a method.
    overrides: VecDeque<(&'static str, Reply)>,
    behind: Option<String>,
}

impl Engine {
    fn record(&self) -> PathBuf {
        self.root.join(".sherpa/changes/CH-1.yaml")
    }

    fn write_record(&self) {
        std::fs::create_dir_all(self.record().parent().unwrap()).unwrap();
        std::fs::write(self.record(), format!("id: CH-1\nat: {}\n", self.at)).unwrap();
    }

    fn version(&self) -> String {
        format!("sha256:{:x}", Sha256::digest(std::fs::read(self.record()).unwrap()))
    }

    fn advance(&mut self) {
        self.at += 1;
        self.write_record();
    }

    fn status(&self) -> Value {
        let base = json!({"id": "CH-1", "mode": self.mode, "flow": "A", "entry": self.entry, "change": {"id": "CH-1", "status": "open"}});
        let mut s = base.clone();
        match &self.steps[self.at] {
            Step::Machine { phase, next, .. } => {
                s["phase"] = json!(phase);
                s["step"] = json!(next);
                s["next"] = json!(next);
                s["waiting"] = Value::Null;
            }
            Step::Person { phase, step, waiting } => {
                s["phase"] = json!(phase);
                s["step"] = json!(step);
                s["next"] = Value::Null;
                s["waiting"] = waiting.clone();
                if waiting["approve"] == "result" {
                    s["change"]["asked"] = json!({"what": "result", "packet": waiting["packet"], "at": "now"});
                }
            }
            Step::Done => {
                s["phase"] = json!("done");
                s["step"] = json!("done");
                s["waiting"] = Value::Null;
                s["change"]["status"] = json!("done");
            }
        }
        if let Some(b) = &self.behind {
            s["behind"] = json!(b);
            s["waiting"] = json!({"who": "person", "what": "rebase", "act": "flow.rebase", "why": b});
        }
        s
    }

    fn waiting(&self) -> Value {
        match &self.steps[self.at] {
            Step::Person { waiting, .. } => waiting.clone(),
            _ => Value::Null,
        }
    }

    fn refuse(message: &str, exit: i64) -> Reply {
        Reply::error(-32000, message, json!({"exit": exit}))
    }

    fn answer(&mut self, method: &str, p: &Value) -> Reply {
        if let Some(i) = self.overrides.iter().position(|(m, _)| *m == method) {
            return self.overrides.remove(i).unwrap().1;
        }
        // Every write with a base is refused when the record moved, as the server does.
        if let Some(base) = p.get("base").and_then(Value::as_str)
            && base != self.version()
        {
            return Reply::error(-32001, "CH-1 changed", json!({"artifact": "CH-1", "base": base, "live": self.version(), "exit": 1}));
        }
        let w = self.waiting();
        match method {
            "rpc.hello" => Reply::Result(FakeEngine::hello("local")),
            "flow.start" => {
                self.started = true;
                self.write_record();
                Reply::Result(json!({"id": "CH-1", "mode": self.mode, "status": "open"}))
            }
            "flow.status" => Reply::Result(self.status()),
            "flow.cost" => Reply::Result(
                json!({"change": "CH-1", "costUsd": 0.42, "machineMinutes": 3.5, "people": {"decisions": 2, "interactions": 9, "humanMinutes": 12}}),
            ),
            "flow.count" => Reply::Result(json!({"decisions": 2, "interactions": 9, "humanMinutes": 12, "items": []})),
            "flow.rebase" => {
                self.behind = None;
                self.advance_rebase();
                Reply::Result(json!({}))
            }
            "flow.next" => match self.steps[self.at].clone() {
                Step::Machine { next, result, .. } => {
                    self.advance();
                    Reply::Result(json!({"ran": next, "result": result, "status": self.status()}))
                }
                _ => Reply::Result(json!({"ran": null, "status": self.status()})),
            },
            "flow.answer" | "flow.intent" | "flow.resolve" | "flow.decide" if w["act"] == method => {
                if method == "flow.answer" && !w["questions"].as_array().unwrap().iter().any(|q| q["id"] == p["question"]) {
                    return Self::refuse("that question is not asked", 1);
                }
                self.advance();
                Reply::Result(json!({}))
            }
            "flow.approve" if w["act"] == "flow.approve" => {
                if p["packet"] != w["packet"] {
                    return Self::refuse("the packet is not what waits for a signature", 1);
                }
                self.advance();
                Reply::Result(self.status())
            }
            "gate.packet" => Reply::Result(json!({"result": {}, "packetHash": w["packet"], "packet": {
                "brief": "notes", "title": "Notes", "hash": "sha256:brief", "statements": 22,
                "openQuestions": [{"id": "Q-1", "question": "Archived?", "owner": "the product owner", "closesAt": "G4", "default": "No."}], "findings": []}})),
            "flow.packet" => {
                Reply::Result(json!({"text": "# Behavior\n\nNew scenario: a notice clears.\n", "hash": w["packet"], "problems": []}))
            }
            "flow.resultPacket" => {
                Reply::Result(json!({"text": "# Result\n\nFreeze notes.feature 0.3.0.\n", "hash": w["packet"], "problems": []}))
            }
            other => Self::refuse(&format!("{other} is not what CH-1 asks for"), 1),
        }
    }

    fn advance_rebase(&mut self) {
        self.write_record();
    }
}

struct Fixture {
    acts: Arc<Acts>,
    fake: FakeEngine,
    engine: Arc<Mutex<Engine>>,
    _dir: tempfile::TempDir,
}

async fn fixture(mode: &'static str, entry: &'static str, steps: Vec<Step>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Mutex::new(Engine {
        root: dir.path().to_path_buf(),
        mode,
        entry,
        steps,
        at: 0,
        started: false,
        overrides: VecDeque::new(),
        behind: None,
    }));
    // The record exists as if the flow had been started before the window opened.
    engine.lock().unwrap().write_record();
    let e = engine.clone();
    let (client, fake) = FakeEngine::start(move |m, p| e.lock().unwrap().answer(m, p));
    client.hello("test", None).await.expect("hello");
    let acts = Arc::new(Acts::new(Arc::new(client), dir.path(), Some(PathBuf::from(KEY))));
    Fixture { acts, fake, engine, _dir: dir }
}

/// What the person does in the window, in order: types these answers, reads each packet to its end and signs it.
struct Person {
    answers: VecDeque<String>,
    intents: VecDeque<String>,
    signed: Vec<Approve>,
}

/// The loop of docs/sherpa.md 6.2 as the panel runs it: read the status, show the one primary action, do it.
async fn drive(acts: &Acts, person: &mut Person) -> Vec<String> {
    let mut phases = Vec::new();
    let mut prepared: Option<Value> = None;
    for _ in 0..100 {
        let observed = acts.observe("CH-1").await.expect("status");
        if phases.last() != Some(&observed.status.phase) {
            phases.push(observed.status.phase.clone());
        }
        let view = flow::view(&observed.status, None, None);
        match view.primary {
            Primary::Done => return phases,
            Primary::RunNext { .. } => {
                let ran = acts.next(&observed, None, None).await.expect("next");
                prepared = (ran["ran"] == "result-packet").then(|| ran["result"].clone());
            }
            Primary::Answer { questions } => {
                let text = person.answers.pop_front().expect("an answer the person typed");
                acts.answer(&observed, &questions[0].id, &text).await.expect("answer");
            }
            Primary::Intent => {
                let text = person.intents.pop_front().expect("an intent");
                acts.intent(&observed, &text, false).await.expect("intent");
            }
            Primary::Approve { what, .. } => {
                let mut shown = acts.packet(&observed, prepared.as_ref()).await.expect("packet");
                assert!(shown.cannot_sign(observed.status.waiting.as_ref().unwrap().packet.as_deref()).is_some(), "not before reading");
                shown.read_to_end = true;
                acts.approve(&observed, &shown).await.expect("approve");
                person.signed.push(what);
            }
            other => panic!("unexpected act {other:?}"),
        }
    }
    panic!("the flow did not end");
}

fn person(answers: &[&str]) -> Person {
    Person { answers: answers.iter().map(|s| s.to_string()).collect(), intents: VecDeque::new(), signed: Vec::new() }
}

fn sent(f: &Fixture, method: &str) -> Vec<Value> {
    f.fake.log.lock().unwrap().iter().filter(|(m, _)| m == method).map(|(_, p)| p.clone()).collect()
}

#[tokio::test]
async fn a_new_app_from_an_interview_to_done_with_two_signatures() {
    let steps = vec![
        machine("interview", "interview"),
        ask("T-2", "What can a user do?", Some("Keep notes")),
        machine("interview", "interview"),
        ask("T-4", "What is a note made of?", None),
        machine("interview", "interview"),
        machine("g1", "g1"),
        sign("g1", "brief", "sha256:g1packet"),
        machine("ir", "write"),
        machine("ir", "scenarios"),
        machine("g2", "verify"),
        Step::Machine {
            phase: "g2",
            next: "result-packet",
            result: json!({"text": "# Result\n\nFreeze four IR files.\n", "hash": "sha256:result", "problems": []}),
        },
        sign("g2", "result", "sha256:result"),
        machine("g4", "ready"),
        Step::Done,
    ];
    let f = fixture("create", "interview", steps).await;
    f.acts.start(json!({"mode": "create", "brief": "notes", "request": "A notes app."})).await.expect("start");
    let mut p = person(&["They list, add and archive notes.", "A title and a body."]);
    let phases = drive(&f.acts, &mut p).await;
    assert_eq!(phases, vec!["interview", "g1", "ir", "g2", "g4", "done"]);
    assert_eq!(p.signed, vec![Approve::Brief, Approve::Result]);
    // Two signatures, each over the packet shown, with the key as a path and the base read just before.
    let approvals = sent(&f, "flow.approve");
    assert_eq!(approvals.iter().map(|a| a["packet"].clone()).collect::<Vec<_>>(), vec![json!("sha256:g1packet"), json!("sha256:result")]);
    assert!(approvals.iter().all(|a| a["key"] == KEY && a["base"].as_str().is_some_and(|b| b.starts_with("sha256:"))));
    // The Result shown is the one `flow.next` prepared: not staged a second time.
    assert!(sent(&f, "flow.resultPacket").is_empty());
    // The brief's packet is staged by gate.packet.
    assert_eq!(sent(&f, "gate.packet"), vec![json!({"gate": "G1", "artifact": "notes"})]);
    // No default was sent for the person: T-2 had one ("Keep notes"), the person typed their own words.
    let answers = sent(&f, "flow.answer");
    assert_eq!(
        answers.iter().map(|a| a["answer"].clone()).collect::<Vec<_>>(),
        vec![json!("They list, add and archive notes."), json!("A title and a body.")]
    );
    assert!(answers.iter().all(|a| a.get("key").is_none()), "an answer is not a signing act");
    // Machine steps were only ever flow.next.
    let writes: Vec<String> = f.acts.sent().iter().map(|s| s.method.clone()).filter(|m| m != "flow.status").collect();
    assert!(
        writes.iter().all(|m| ["flow.start", "flow.next", "flow.answer", "gate.packet", "flow.approve"].contains(&m.as_str())),
        "{writes:?}"
    );
}

#[tokio::test]
async fn a_typed_intent_on_a_frozen_feature_to_done_intent_behavior_result() {
    let steps = vec![
        machine("ir", "scenarios"),
        sign("ir", "behavior", "sha256:behavior"),
        machine("ir", "revise"),
        machine("g2", "verify"),
        machine("g2", "result-packet"),
        sign("g2", "result", "sha256:result"),
        machine("g4", "ready"),
        Step::Done,
    ];
    let f = fixture("spec", "intent", steps).await;
    // The intent is signed at the start: flow.start is a signing act, and carries the key as a path.
    f.acts
        .start(json!({"mode": "spec", "ir": "notes.feature", "intent": "A failed save's notice clears.", "key": KEY}))
        .await
        .expect("start");
    let mut p = person(&[]);
    let phases = drive(&f.acts, &mut p).await;
    assert_eq!(phases, vec!["ir", "g2", "g4", "done"]);
    assert_eq!(p.signed, vec![Approve::Behavior, Approve::Result]);
    assert_eq!(sent(&f, "flow.start")[0]["key"], KEY);
    // Behavior is read with flow.packet; the Result whose text the run lost is asked for again with flow.resultPacket.
    assert_eq!(sent(&f, "flow.packet").len(), 1);
    assert_eq!(sent(&f, "flow.resultPacket"), vec![json!({"id": "CH-1"})]);
    // The three numbers are what flow.cost and flow.count give.
    let cost = f.acts.cost("CH-1").await.unwrap();
    let count = f.acts.count("CH-1").await.unwrap();
    let n = Numbers::of(&cost, Some(&count));
    assert_eq!((n.dollars, n.machine_minutes, n.decisions, n.interactions, n.human_minutes), (0.42, 3.5, 2, 9, 12.0));
}

#[tokio::test]
async fn a_new_feature_by_incremental_interview() {
    let steps = vec![
        machine("interview", "interview"),
        ask("T-20", "What does the new feature do?", None),
        machine("interview", "interview"),
        machine("g1", "g1"),
        sign("g1", "brief", "sha256:g1"),
        machine("ir", "write"),
        machine("ir", "scenarios"),
        machine("g2", "verify"),
        machine("g2", "result-packet"),
        sign("g2", "result", "sha256:r"),
        machine("g4", "ready"),
        Step::Done,
    ];
    let f = fixture("spec", "interview-delta", steps).await;
    f.acts.start(json!({"mode": "spec", "brief": "notes", "request": "Archived notes can be looked at."})).await.expect("start");
    let mut p = person(&["A list of archived notes, read only."]);
    let phases = drive(&f.acts, &mut p).await;
    assert_eq!(phases, vec!["interview", "g1", "ir", "g2", "g4", "done"]);
    assert_eq!(p.signed, vec![Approve::Brief, Approve::Result]);
}

async fn at_brief(f: &Fixture) -> Observed {
    loop {
        let o = f.acts.observe("CH-1").await.unwrap();
        if o.status.waiting.as_ref().is_some_and(|w| w.approve.as_deref() == Some("brief")) {
            return o;
        }
        f.acts.next(&o, None, None).await.unwrap();
    }
}

fn brief_steps() -> Vec<Step> {
    vec![machine("g1", "g1"), sign("g1", "brief", "sha256:g1"), machine("ir", "write"), Step::Done]
}

#[tokio::test]
async fn a_signature_over_a_hash_that_is_not_waiting_packet_is_impossible() {
    let f = fixture("create", "interview", brief_steps()).await;
    f.acts.start(json!({"mode": "create", "brief": "notes", "request": "x"})).await.unwrap();
    let o = at_brief(&f).await;
    let mut shown = f.acts.packet(&o, None).await.unwrap();
    // Not read to its end: refused before sending.
    assert!(matches!(f.acts.approve(&o, &shown).await, Err(ActError::Refused(ref m)) if m.contains("end")));
    shown.read_to_end = true;
    // Forced: a hash the flow does not wait on.
    let mut forged = shown.clone();
    forged.hash = "sha256:other".into();
    assert_eq!(forged.cannot_sign(Some("sha256:g1")).as_deref(), Some("this is not the packet the flow waits for: read it again"));
    assert!(matches!(f.acts.approve(&o, &forged).await, Err(ActError::Refused(_))));
    // A packet with problems is shown, never signed.
    let mut broken = shown.clone();
    broken.problems = vec!["a scenario is not in words".into()];
    assert!(matches!(f.acts.approve(&o, &broken).await, Err(ActError::Refused(_))));
    assert!(sent(&f, "flow.approve").is_empty(), "nothing reached the engine");
    // The packet changed after it was shown (another window, the terminal): it is not signed, it is shown again.
    f.engine.lock().unwrap().steps[1] = sign("g1", "brief", "sha256:newer");
    assert!(matches!(f.acts.approve(&o, &shown).await, Err(ActError::Moved(_))));
    assert!(sent(&f, "flow.approve").is_empty());
}

#[tokio::test]
async fn a_second_window_answers_first() {
    let steps = vec![ask("T-2", "What?", None), machine("interview", "interview"), Step::Done];
    let f = fixture("create", "interview", steps).await;
    let o = f.acts.observe("CH-1").await.unwrap();
    // The other window answers: the record moves.
    f.engine.lock().unwrap().advance();
    let mut drafts = ide_core::inbox::Drafts::default();
    drafts.set("CH-1/T-2", "my typed words".into());
    let err = f.acts.answer(&o, "T-2", "my typed words").await.expect_err("stale");
    let ActError::Conflict(c) = err else { panic!("{err:?}") };
    assert_eq!(c.artifact, "CH-1");
    assert_ne!(c.live.as_deref(), Some(c.base.as_str()));
    // Not retried: one flow.answer only. Read again, the question is gone, and the typed text is still there, unsent.
    assert_eq!(sent(&f, "flow.answer").len(), 1);
    let again = f.acts.observe("CH-1").await.unwrap();
    assert_eq!(flow::primary(&again.status).method(), Some("flow.next"));
    assert_eq!(drafts.get("CH-1/T-2"), "my typed words");
    // Answering the old question from the new status is refused here, before sending.
    assert!(f.acts.answer(&again, "T-2", "my typed words").await.is_err());
    assert_eq!(sent(&f, "flow.answer").len(), 1);
}

fn failure_of(e: ActError) -> flow::Failure {
    e.failure().cloned().unwrap_or_else(|| panic!("{e:?}"))
}

#[tokio::test]
async fn exits_3_4_5_and_a_stall() {
    let steps = vec![machine("ir", "write"), Step::Done];
    let f = fixture("create", "interview", steps).await;
    let mut history = History::default();
    {
        let mut e = f.engine.lock().unwrap();
        e.overrides.push_back((
            "flow.next",
            Reply::error(-32000, "the budget of CH-1 is spent: an owner raises it", json!({"exit": 3, "stop": "budget"})),
        ));
        e.overrides.push_back(("flow.next", Reply::error(-32800, "cancelled while it ran; what it finished stays", json!({"exit": 4}))));
        e.overrides.push_back(("flow.next", Reply::error(-32000, "refused by the policy", json!({"exit": 5, "rule": "policy/no-model"}))));
        e.overrides.push_back(("flow.next", Reply::error(-32000, "no draft to revise", json!({"exit": 1}))));
        e.overrides.push_back(("flow.next", Reply::error(-32000, "no draft to revise", json!({"exit": 1}))));
    }
    let o = f.acts.observe("CH-1").await.unwrap();
    let budget = failure_of(f.acts.next(&o, None, None).await.unwrap_err());
    assert_eq!((budget.exit, budget.rule.as_deref()), (Some(Exit::WaitsForPerson), Some("budget")));
    assert_eq!(budget.headline(), "A person must act first");
    let paused = failure_of(f.acts.next(&o, None, None).await.unwrap_err());
    assert!(paused.offers_run_again());
    let refused = failure_of(f.acts.next(&o, None, None).await.unwrap_err());
    assert!(refused.refused() && !refused.offers_run_again());
    assert_eq!(refused.rule.as_deref(), Some("policy/no-model"));
    history.push(failure_of(f.acts.next(&o, None, None).await.unwrap_err()));
    assert_eq!(flow::view(&o.status, Some(&history), None).stalled, None);
    history.push(failure_of(f.acts.next(&o, None, None).await.unwrap_err()));
    let view = flow::view(&o.status, Some(&history), None);
    assert_eq!(view.stalled.as_deref(), Some("no draft to revise"));
    assert_eq!(view.failure.as_ref().and_then(|f| f.step.clone()).as_deref(), Some("write"));
}

#[tokio::test]
async fn behind_offers_only_rebase() {
    let steps = vec![machine("g2", "verify"), Step::Done];
    let f = fixture("spec", "intent", steps).await;
    f.engine.lock().unwrap().behind = Some("notes.domain moved to 0.2.0".into());
    let o = f.acts.observe("CH-1").await.unwrap();
    let view = flow::view(&o.status, None, None);
    assert_eq!(view.primary, Primary::Rebase { why: "notes.domain moved to 0.2.0".into() });
    assert!(matches!(f.acts.next(&o, None, None).await, Err(ActError::Refused(_))));
    assert!(sent(&f, "flow.next").is_empty());
    f.acts.rebase(&o).await.expect("rebase");
    let o = f.acts.observe("CH-1").await.unwrap();
    assert_eq!(flow::primary(&o.status).method(), Some("flow.next"));
}

#[tokio::test]
async fn nothing_is_sent_without_an_act() {
    let f = fixture("create", "interview", vec![ask("T-2", "What?", Some("the default")), Step::Done]).await;
    let o = f.acts.observe("CH-1").await.unwrap();
    // An empty answer is never sent; the default is only marked.
    assert!(matches!(f.acts.answer(&o, "T-2", "  ").await, Err(ActError::Refused(_))));
    let Primary::Answer { questions } = flow::primary(&o.status) else { panic!() };
    assert_eq!(questions[0].default.as_deref(), Some("the default"));
    // Reading the status, the cost and the count writes nothing.
    f.acts.cost("CH-1").await.unwrap();
    assert!(f.fake.methods().iter().all(|m| ["rpc.hello", "flow.status", "flow.cost"].contains(&m.as_str())), "{:?}", f.fake.methods());
    // Picking the default is a click: it is then the person's answer, sent as text.
    f.acts.answer(&o, "T-2", "the default").await.unwrap();
    assert_eq!(sent(&f, "flow.answer")[0]["answer"], "the default");
}

/// I4: flow A from a person's edit of a draft, from G2 to `done`, with one signature (the Result).
#[tokio::test]
async fn a_flow_from_an_ir_edit_runs_from_g2_to_done_with_one_signature() {
    use ide_core::ir::{IrDoc, IrRead};
    let steps = vec![
        machine("g2", "verify"),
        Step::Machine {
            phase: "g2",
            next: "result-packet",
            result: json!({"text": "# Result\n\nFreeze notes.feature 0.3.0.\n", "hash": "sha256:result", "problems": []}),
        },
        sign("g2", "result", "sha256:result"),
        machine("g4", "ready"),
        Step::Done,
    ];
    let f = fixture("spec", "ir-edit", steps).await;
    let draft = IrDoc::new(IrRead {
        id: "notes.feature".into(),
        version: "0.3.0".into(),
        status: "draft".into(),
        path: ".sherpa/ir/notes.feature.yaml".into(),
        text: "id: notes.feature\n".into(),
        ..Default::default()
    });
    f.acts.start_from_edit(&draft).await.expect("start");
    let mut p = person(&[]);
    let phases = drive(&f.acts, &mut p).await;
    assert_eq!(phases, vec!["g2", "g4", "done"]);
    assert_eq!(p.signed, vec![Approve::Result]);
    assert_eq!(sent(&f, "flow.start"), vec![json!({"mode": "spec", "ir": "notes.feature", "key": KEY})]);
    let approvals = sent(&f, "flow.approve");
    assert_eq!(approvals.len(), 1);
    assert_eq!(approvals[0]["packet"], "sha256:result");
    // A frozen IR is not a start for an edit flow: refused before sending.
    let frozen = IrDoc::new(IrRead { status: "frozen".into(), ..draft.read.clone() });
    assert!(matches!(f.acts.start_from_edit(&frozen).await, Err(ActError::Refused(_))));
    assert_eq!(sent(&f, "flow.start").len(), 1);
}

/// I4: `rename/ambiguous`, which the sample cannot produce, keeps its own message and next act.
#[tokio::test]
async fn a_rename_refused_as_ambiguous_says_so_and_offers_an_element_edit() {
    use ide_core::ir::{IrDoc, IrRead, RenameError, RenameNext};
    let (client, fake) = FakeEngine::start(|m, _| match m {
        "rpc.hello" => Reply::Result(FakeEngine::hello("local")),
        "ir.rename" => Reply::error(
            -32000,
            "rename/ambiguous: loading also names something below the top level of notes.feature",
            json!({"exit": 5, "rule": "rename/ambiguous"}),
        ),
        other => Reply::error(-32601, &format!("{other}?"), json!({})),
    });
    client.hello("test", None).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let acts = Acts::new(Arc::new(client), dir.path(), None);
    let draft = IrDoc::new(IrRead {
        id: "notes.feature".into(),
        status: "draft".into(),
        file_version: Some("sha256:v1".into()),
        ..Default::default()
    });
    match acts.ir_rename(&draft, "loading", "starting").await {
        Err(RenameError::Refused(r)) => {
            assert_eq!(r.rule, "rename/ambiguous");
            assert_eq!(r.next, RenameNext::EditElement);
            assert!(r.engine.contains("below the top level"));
        }
        other => panic!("{other:?}"),
    }
    let log = fake.log.lock().unwrap().clone();
    let (_, params) = log.iter().find(|(m, _)| m == "ir.rename").unwrap();
    assert_eq!(params, &json!({"id": "notes.feature", "element": "loading", "to": "starting", "base": "sha256:v1"}));
}
