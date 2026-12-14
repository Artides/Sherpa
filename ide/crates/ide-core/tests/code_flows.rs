//! I5's flow B paths to their end, driven from the view-models as a person drives them in the window, against a scripted
//! engine (decision 0004, F-10): a script proves what the IDE sends and in which order, not that the engine answers this way.
//! The parts a spawned engine can do on the sample (start, token route, worktree, Discard, Declare) run against the real
//! engine in `code_live.rs`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ide_core::acts::{ActError, Acts, Observed};
use ide_core::code::{self, CodeMode, CodeStart, Desk, Fate};
use ide_core::flow::{self, Approve, Primary};
use ide_editor::snapshot::Snapshot;
use serde_json::{Value, json};
use sherpa_testkit::{FakeEngine, Reply};

const KEY: &str = "/keys/owner";
const FILE: &str = "Sources/NotesFeature/NoteEditModel.swift";

/// One state of the scripted flow B: what `flow.status` says, and what moves it on.
#[derive(Clone)]
struct State {
    phase: &'static str,
    status: &'static str,
    next: Option<&'static str>,
    waiting: Value,
}

fn machine(phase: &'static str, status: &'static str, next: &'static str) -> State {
    State { phase, status, next: Some(next), waiting: Value::Null }
}

fn person(phase: &'static str, status: &'static str, waiting: Value) -> State {
    State { phase, status, next: None, waiting }
}

fn reader() -> Value {
    json!({"who": "person", "what": "answer", "act": "flow.answer", "subject": "CH-1", "questions": [
        {"id": "Q1", "by": "reader", "question": "After a failed save, should a new title clear the notice?", "options": ["Yes", "No"], "default": "Yes"}]})
}

fn intent() -> Value {
    json!({"who": "owner", "what": "intent", "act": "flow.intent", "subject": "CH-1"})
}

fn divergence() -> Value {
    json!({"who": "person", "what": "resolve", "act": "flow.resolve", "subject": "CH-1", "questions": [
        {"id": "Q2", "by": "divergence", "question": "In this situation the code keeps the notice; by the approved intent it should clear it. Which holds?",
         "options": ["code", "intent", "platform"], "default": "intent"}]})
}

fn sign(what: &str, packet: &str) -> Value {
    json!({"who": "owner", "what": "approve", "act": "flow.approve", "approve": what, "packet": packet, "subject": "CH-1"})
}

fn decide() -> Value {
    json!({"who": "owner", "what": "decide", "act": "flow.decide", "subject": "CH-1"})
}

struct Engine {
    states: Vec<State>,
    at: usize,
    done: bool,
    closed: Option<String>,
    asked: Option<Value>,
    /// The replies of `flow.intent` refused before one is taken.
    copied: usize,
    record_version: u32,
}

impl Engine {
    fn version(&self) -> String {
        format!("sha256:{:064}", self.record_version)
    }

    fn status(&self) -> Value {
        let mut change = json!({"id": "CH-1", "mode": "code", "target": "ios", "files": [FILE], "status": "open"});
        if let Some(a) = &self.asked {
            change["asked"] = a.clone();
        }
        if self.done || self.closed.is_some() {
            change["status"] = json!(if self.done { "done" } else { "closed" });
            if let Some(o) = &self.closed {
                change["outcome"] = json!(o);
            }
            return json!({"id": "CH-1", "mode": "code", "flow": "B", "entry": "diff", "phase": "done", "step": "done", "waiting": null, "next": null, "change": change});
        }
        let s = &self.states[self.at];
        change["status"] = json!(s.status);
        json!({"id": "CH-1", "mode": "code", "flow": "B", "entry": "diff", "phase": s.phase, "step": s.next.unwrap_or("act"),
               "waiting": s.waiting, "next": s.next, "change": change})
    }

    fn advance(&mut self) {
        self.record_version += 1;
        self.at += 1;
        if self.at >= self.states.len() {
            self.done = true;
        }
    }

    fn answer(&mut self, method: &str, p: &Value) -> Reply {
        if let Some(base) = p.get("base").and_then(Value::as_str)
            && base != self.version()
        {
            return Reply::error(-32001, "CH-1 changed", json!({"artifact": "CH-1", "base": base, "live": self.version(), "exit": 1}));
        }
        let w = if self.done || self.closed.is_some() { Value::Null } else { self.states[self.at].waiting.clone() };
        match method {
            "rpc.hello" => Reply::Result(FakeEngine::hello("local")),
            "flow.start" => Reply::Result(json!({"id": "CH-1", "mode": "code", "status": "open"})),
            "flow.status" => Reply::Result(self.status()),
            "flow.show" => Reply::Result(json!({"id": "CH-1", "status": "exception", "exception": {
                "reasons": ["the code changed belongs to more than one feature"],
                "packet": "# Exception: CH-1\n\nThe edit touches two features. What stays open: Q2.\n\n- freeze\n- close\n- park\n",
                "hash": "sha256:exception"}})),
            "flow.next" => {
                let Some(next) = (!self.done && self.closed.is_none()).then(|| self.states[self.at].next).flatten() else {
                    return Reply::Result(json!({"ran": null, "status": self.status()}));
                };
                let mut result = json!({});
                if next == "result-packet" {
                    let packet = self.states[self.at + 1].waiting["packet"].clone();
                    let mut asked = json!({"what": "result", "packet": packet, "at": "now"});
                    if let Some(f) = p.get("fate") {
                        asked["fate"] = f.clone();
                    }
                    if let Some(r) = p.get("reason") {
                        asked["reason"] = r.clone();
                    }
                    self.asked = Some(asked);
                    result = json!({"text": "# Result of CH-1\n\n- Freeze notes.feature 0.3.0 (minor)\n- Generate ios\n- Generate android\n- G3 on both targets\n", "hash": packet, "problems": []});
                }
                self.advance();
                Reply::Result(json!({"ran": next, "result": result, "status": self.status()}))
            }
            "flow.intent" if w["act"] == "flow.intent" => {
                if self.copied > 0 {
                    self.copied -= 1;
                    return Reply::error(
                        -32000,
                        "intent/copied: the intent repeats the diff reader's words (\"should a new title clear the notice\"); say it in your own words, or quote the question you answer",
                        json!({"exit": 1}),
                    );
                }
                self.advance();
                Reply::Result(json!({}))
            }
            "flow.answer" | "flow.resolve" if w["act"] == method => {
                self.advance();
                Reply::Result(json!({}))
            }
            "flow.decide" if w["act"] == "flow.decide" => {
                match p["choice"].as_str() {
                    Some("freeze") => self.advance(),
                    Some("close") => self.closed = Some("closed by the owner".into()),
                    Some("park") => self.closed = Some("parked".into()),
                    _ => return Reply::error(-32602, "choice", json!({"exit": 2})),
                }
                self.record_version += 1;
                Reply::Result(json!({}))
            }
            "flow.approve" if w["act"] == "flow.approve" => {
                if p["packet"] != w["packet"] {
                    return Reply::error(-32000, "the packet is not what waits for a signature", json!({"exit": 1}));
                }
                if w["approve"] == "result"
                    && self.asked.as_ref().map(|a| (a.get("fate"), a.get("reason"))) != Some((p.get("fate"), p.get("reason")))
                {
                    return Reply::error(-32000, "another fate is another packet", json!({"exit": 5}));
                }
                self.advance();
                Reply::Result(self.status())
            }
            "flow.packet" => Reply::Result(
                json!({"text": "# Behavior\n\nA new title after a failed save clears the notice.\n", "hash": w["packet"], "problems": []}),
            ),
            "flow.resultPacket" => Reply::Result(json!({"text": "# Result\n", "hash": w["packet"], "problems": []})),
            other => Reply::error(-32000, &format!("{other} is not what CH-1 asks for"), json!({"exit": 1})),
        }
    }
}

struct Fixture {
    acts: Arc<Acts>,
    fake: FakeEngine,
    engine: Arc<Mutex<Engine>>,
    dir: tempfile::TempDir,
    data: tempfile::TempDir,
}

async fn fixture(states: Vec<State>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let engine = Arc::new(Mutex::new(Engine { states, at: 0, done: false, closed: None, asked: None, copied: 0, record_version: 1 }));
    let e = engine.clone();
    let (client, fake) = FakeEngine::start(move |m, p| e.lock().unwrap().answer(m, p));
    client.hello("test", None).await.expect("hello");
    let acts = Arc::new(Acts::new(Arc::new(client), dir.path(), Some(PathBuf::from(KEY))));
    Fixture { acts, fake, engine, dir, data }
}

impl Fixture {
    /// The person's saved edit and the snapshot the IDE kept when it was unlocked.
    fn edited(&self) -> Desk {
        let desk = Desk::new(self.dir.path(), self.data.path());
        let project_path = format!("generated/ios/{FILE}");
        let file = self.dir.path().join(&project_path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "title = value\nfailure = \"\"\n").unwrap();
        let snap = Snapshot {
            path: FILE.into(),
            project_path,
            version: "sha256:engine".into(),
            state: "current".into(),
            text: "title = value\n".into(),
        };
        desk.snapshots.take("ios", &snap).unwrap();
        desk
    }

    fn sent(&self, method: &str) -> Vec<Value> {
        self.fake.log.lock().unwrap().iter().filter(|(m, _)| m == method).map(|(_, p)| p.clone()).collect()
    }

    async fn observe(&self) -> Observed {
        self.acts.observe("CH-1").await.expect("status")
    }
}

/// What the person does: the answers and intent they type, the fate they pick, the decision, signing each packet after
/// reading it to its end.
#[derive(Default)]
struct Person {
    answers: Vec<&'static str>,
    resolves: Vec<&'static str>,
    intent: Option<&'static str>,
    fate: Option<Fate>,
    decide: Option<&'static str>,
    signed: Vec<Approve>,
}

async fn drive(f: &Fixture, person: &mut Person) -> Vec<String> {
    let mut phases = Vec::new();
    let mut prepared: Option<Value> = None;
    for _ in 0..60 {
        let observed = f.observe().await;
        if phases.last() != Some(&observed.status.phase) {
            phases.push(observed.status.phase.clone());
        }
        match flow::view(&observed.status, None, None).primary {
            Primary::Done => return phases,
            Primary::RunNext { .. } => {
                let fate = code::asks_fate(&observed.status).then(|| person.fate.expect("the panel asks the fate first").params());
                let ran = f.acts.next(&observed, fate.map(|x| x.0), fate.and_then(|x| x.1)).await.expect("next");
                prepared = (ran["ran"] == "result-packet").then(|| ran["result"].clone());
            }
            Primary::Answer { questions } => {
                f.acts.answer(&observed, &questions[0].id, person.answers.remove(0)).await.expect("answer");
            }
            Primary::Resolve { questions } => {
                f.acts.resolve(&observed, &questions[0].id, person.resolves.remove(0)).await.expect("resolve");
            }
            Primary::Intent => {
                f.acts.intent(&observed, person.intent.expect("an intent"), false).await.expect("intent");
            }
            Primary::Decide => {
                let record = f.acts.show("CH-1").await.unwrap();
                let packet = code::exception_packet(&record).expect("the exception packet is shown");
                assert!(packet.text.starts_with("# Exception"));
                f.acts.decide(&observed, person.decide.expect("a decision")).await.expect("decide");
            }
            Primary::Approve { what, .. } => {
                let mut shown = f.acts.packet(&observed, prepared.as_ref()).await.expect("packet");
                shown.read_to_end = true;
                f.acts.approve(&observed, &shown).await.expect("approve");
                person.signed.push(what);
            }
            other => panic!("unexpected act {other:?}"),
        }
    }
    panic!("no end in 60 steps");
}

fn backport() -> Vec<State> {
    vec![
        machine("diff", "open", "read"),
        person("diff", "open", reader()),
        person("backport", "intent", intent()),
        machine("backport", "intent", "scenarios"),
        person("backport", "behavior", sign("behavior", "sha256:behavior")),
        machine("backport", "behavior", "revise"),
        machine("backport", "revised", "check"),
        person("backport", "diverged", divergence()),
        machine("g2", "ready", "result-packet"),
        person("g2", "ready", sign("result", "sha256:result")),
        machine("g4", "result", "ready"),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hand_edit_to_done_by_start_code_flow_both_targets_regenerated() {
    let f = fixture(backport()).await;
    let desk = f.edited();
    let shown = desk.diff("ios");
    let start = CodeStart { target: "ios".into(), intent: Some("A new title clears the failure notice.".into()), mode: CodeMode::InPlace };
    f.acts.start_code_flow(&desk, "generated/ios", &shown, &start).await.expect("start");
    let sent = &f.sent("flow.start")[0];
    assert_eq!(sent["diff"].as_str().unwrap(), shown.text, "the diff sent is the diff shown");
    assert_eq!((sent["mode"].as_str(), sent["target"].as_str()), (Some("code"), Some("ios")));
    assert_eq!(sent["key"], json!(KEY), "flow.start signs: the key's path only");

    let mut p = Person {
        answers: vec!["Yes"],
        resolves: vec!["intent"],
        intent: Some("After a failed save, a new title clears the notice."),
        ..Default::default()
    };
    let phases = drive(&f, &mut p).await;
    assert_eq!(phases, vec!["diff", "backport", "g2", "g4", "done"]);
    assert_eq!(p.signed, vec![Approve::Behavior, Approve::Result], "two signatures: Behavior and the Result");
    let methods = f.fake.methods();
    assert!(!methods.iter().any(|m| m.starts_with("change.") || ["flow.read", "flow.check", "flow.result"].contains(&m.as_str())));
    // The Result shown named both targets' regeneration; the backport's fate is the engine's (absorbed): none is sent.
    let next = f.sent("flow.next");
    assert!(next.iter().all(|n| n.get("fate").is_none()));
    assert_eq!(f.sent("flow.resolve")[0]["answer"], json!("intent"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_neutral_edit_kept_on_this_platform_only() {
    let f = fixture(vec![
        machine("diff", "open", "read"),
        person("backport", "intent", intent()),
        machine("backport", "intent", "check"),
        machine("g2", "neutral", "result-packet"),
        person("g2", "neutral", sign("result", "sha256:neutral")),
        machine("g4", "result", "ready"),
    ])
    .await;
    let mut p =
        Person { intent: Some("No change of behaviour: spacing only."), fate: Some(Fate::PlatformOnlyNeutral), ..Default::default() };
    drive(&f, &mut p).await;
    let staged = f.sent("flow.next").into_iter().find(|n| n.get("fate").is_some()).expect("the fate went with the packet's step");
    assert_eq!((staged["fate"].as_str(), staged["reason"].as_str()), (Some("platform-only"), Some("neutral")));
    let approve = &f.sent("flow.approve")[0];
    assert_eq!(
        (approve["fate"].as_str(), approve["reason"].as_str()),
        (Some("platform-only"), Some("neutral")),
        "signed with the fate it was staged with"
    );
    assert_eq!(p.signed, vec![Approve::Result]);
}

async fn exception(choice: &'static str) -> (Fixture, Vec<String>) {
    let f = fixture(vec![
        machine("diff", "open", "read"),
        person("backport", "exception", decide()),
        machine("g2", "ready", "result-packet"),
        person("g2", "ready", sign("result", "sha256:r")),
        machine("g4", "result", "ready"),
    ])
    .await;
    let mut p = Person { decide: Some(choice), ..Default::default() };
    let phases = drive(&f, &mut p).await;
    (f, phases)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_exception_packet_with_each_choice() {
    let (f, phases) = exception("freeze").await;
    assert_eq!(f.sent("flow.decide")[0]["choice"], json!("freeze"));
    assert!(phases.contains(&"g4".to_string()), "freeze goes on to the Result: {phases:?}");
    for choice in ["close", "park"] {
        let (f, _) = exception(choice).await;
        assert_eq!(f.sent("flow.decide")[0]["choice"], json!(choice));
        let s = f.observe().await.status;
        assert_eq!(s.phase, "done");
        assert_eq!(s.change["status"], json!("closed"), "{choice} closes the flow today (plan 5.3)");
        assert!(f.sent("flow.approve").is_empty());
    }
    assert_eq!(code::DECISIONS.map(|d| d.0), ["freeze", "close", "park"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_intent_copied_from_the_reader_is_refused_explained_and_kept() {
    let f =
        fixture(vec![machine("diff", "open", "read"), person("backport", "intent", intent()), machine("backport", "intent", "scenarios")])
            .await;
    f.engine.lock().unwrap().copied = 1;
    let o = f.observe().await;
    f.acts.next(&o, None, None).await.unwrap();
    let o = f.observe().await;
    let typed = "After a failed save, should a new title clear the notice? Yes.";
    let e = f.acts.intent(&o, typed, false).await.expect_err("intent/copied");
    let failure = match &e {
        ActError::Failed(f) => f.clone(),
        other => panic!("{other:?}"),
    };
    assert!(code::explain(&failure).is_some_and(|w| w.contains("own words")), "{failure:?}");
    // Nothing moved: the same act is offered again, and the person rewrites their words.
    let again = f.observe().await;
    assert!(matches!(flow::view(&again.status, None, None).primary, Primary::Intent));
    f.acts.intent(&again, "A new title after a failed save makes the notice go away.", false).await.expect("in their own words");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_diff_whose_bytes_moved_is_not_sent() {
    let f = fixture(backport()).await;
    let desk = f.edited();
    let shown = desk.diff("ios");
    std::fs::write(f.dir.path().join(format!("generated/ios/{FILE}")), "something else\n").unwrap();
    let start = CodeStart { target: "ios".into(), intent: None, mode: CodeMode::InPlace };
    let e = f.acts.start_code_flow(&desk, "generated/ios", &shown, &start).await.expect_err("moved");
    assert!(matches!(e, ActError::Refused(ref w) if w.contains("show the diff again")));
    assert!(f.sent("flow.start").is_empty());
}
