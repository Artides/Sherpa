//! I1's checks that the real engine cannot be made to give on demand, against `FakeEngine` (plan 8.1). They prove what the
//! client does and refuses; they do not prove that the engine answers this way (decision 0004).

use serde_json::{Value, json};
use sherpa_client::reference::{FlowOptions, flow_sequence};
use sherpa_client::{CancelState, ClientError};
use sherpa_protocol::Exit;
use sherpa_protocol::methods::{FlowApprove, FlowStart, FlowStartMode, WorkspaceState};
use sherpa_testkit::{FakeEngine, Reply};

const VERSION: &str = "test";

#[tokio::test]
async fn key_material_never_leaves_the_client() {
    let (client, fake) =
        FakeEngine::start(
            |method, _| if method == "rpc.hello" { Reply::Result(FakeEngine::hello("local")) } else { Reply::Result(json!({})) },
        );
    client.hello(VERSION, None).await.expect("hello");
    let private = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQ\n-----END OPENSSH PRIVATE KEY-----\n";
    let approve = FlowApprove { id: "CH-1".into(), packet: "sha256:1".into(), key: Some(private.into()), ..Default::default() };
    assert!(matches!(client.invoke(&approve).await, Err(ClientError::KeyMaterial)));
    let public = FlowApprove { key: Some("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIK0 someone@host".into()), ..approve.clone() };
    assert!(matches!(client.invoke(&public).await, Err(ClientError::KeyMaterial)));
    assert_eq!(fake.methods(), vec!["rpc.hello"], "nothing was sent");
    // A path is sent as it is.
    let path = FlowApprove { key: Some("/home/someone/.ssh/id_ed25519".into()), ..approve };
    client.invoke(&path).await.expect("a path goes");
    assert_eq!(fake.methods(), vec!["rpc.hello", "flow.approve"]);
}

#[tokio::test]
async fn a_connection_that_cannot_sign_sends_no_signing_act() {
    let (client, fake) =
        FakeEngine::start(
            |method, _| if method == "rpc.hello" { Reply::Result(FakeEngine::hello("none")) } else { Reply::Result(json!({"irs": []})) },
        );
    let hello = client.hello(VERSION, None).await.expect("hello");
    assert_eq!(hello.capabilities.signing, sherpa_protocol::Signing::None);
    let approve = FlowApprove { id: "CH-1".into(), packet: "sha256:1".into(), ..Default::default() };
    let refused = client.invoke(&approve).await.expect_err("refused by the client");
    assert!(matches!(refused, ClientError::CannotSign(ref m) if m == "flow.approve"), "{refused}");
    // flow.start is a signing method today (follow-up F-09): refused too.
    let start = FlowStart {
        mode: Some(FlowStartMode::Code),
        target: Some("ios".into()),
        diff: Some("--- a\n+++ b\n".into()),
        ..Default::default()
    };
    assert!(matches!(client.invoke(&start).await, Err(ClientError::CannotSign(_))));
    client.invoke(&WorkspaceState {}).await.expect("a read goes");
    assert_eq!(fake.methods(), vec!["rpc.hello", "workspace.state"]);
}

#[tokio::test]
async fn methods_the_ide_does_not_bind_are_not_sent() {
    let (client, fake) = FakeEngine::start(|_, _| Reply::Result(FakeEngine::hello("local")));
    client.hello(VERSION, None).await.expect("hello");
    for name in ["change.start", "change.status", "flow.verify", "flow.result", "flow.ready", "no.such"] {
        assert!(matches!(client.call(name, json!({})).await, Err(ClientError::NotBound(ref m)) if m == name), "{name}");
    }
    assert_eq!(fake.methods(), vec!["rpc.hello"]);
}

#[tokio::test]
async fn a_message_over_16_mib_is_not_sent() {
    let (client, fake) = FakeEngine::start(|_, _| Reply::Result(FakeEngine::hello("local")));
    client.hello(VERSION, None).await.expect("hello");
    let huge = "x".repeat(sherpa_protocol::MAX_FRAME);
    let refused = client.call("file.read", json!({"path": huge})).await.expect_err("too large");
    assert!(matches!(refused, ClientError::FrameTooLarge(n) if n > sherpa_protocol::MAX_FRAME));
    client.call("file.read", json!({"path": "app/notes.brief.yaml"})).await.expect("the next call goes");
    assert_eq!(fake.methods(), vec!["rpc.hello", "file.read"]);
}

#[tokio::test]
async fn exits_are_read_from_the_error() {
    let (client, _fake) = FakeEngine::start(|method, params| match method {
        "rpc.hello" => Reply::Result(FakeEngine::hello("local")),
        _ => match params["path"].as_str() {
            Some("waits") => Reply::error(-32000, "a person must act", json!({"exit": 3, "waiting": {"who": "owner"}})),
            Some("paused") => Reply::error(-32000, "budget of the call", json!({"exit": 4, "paused": true, "stop": "budget"})),
            Some("refused") => Reply::error(-32000, "rename refused", json!({"exit": 5, "rule": "rename/frozen"})),
            _ => Reply::error(-32000, "failed", json!({"exit": 1})),
        },
    });
    client.hello(VERSION, None).await.expect("hello");
    for (path, exit) in [("waits", Exit::WaitsForPerson), ("paused", Exit::Paused), ("refused", Exit::Refused), ("other", Exit::Failed)] {
        let error = client.call("file.read", json!({"path": path})).await.expect_err("an error");
        assert_eq!(error.exit(), Some(exit), "{path}");
    }
}

#[tokio::test]
async fn cancel_states() {
    let (client, _fake) = FakeEngine::start(|method, params| match method {
        "rpc.hello" => Reply::Result(FakeEngine::hello("local")),
        _ => {
            let state = ["queued", "running", "done"][params["id"].as_u64().unwrap_or(0) as usize % 3];
            Reply::Result(json!({"call": "c1", "state": state}))
        }
    });
    client.hello(VERSION, None).await.expect("hello");
    assert_eq!(client.cancel(3).await.expect("cancel"), CancelState::Queued);
    assert_eq!(client.cancel(4).await.expect("cancel"), CancelState::Running);
    assert_eq!(client.cancel(5).await.expect("cancel"), CancelState::Done);
}

/// The engine's answers along flow B as `test/ide-client.test.ts` drives it (phases diff, backport, g2, g4, done; the
/// reader's question, the intent, Behavior and the Result signed), scripted.
fn flow_b_script() -> impl FnMut(&str, &Value) -> Reply + Send {
    let mut stage = 0;
    move |method, params| {
        let status = |phase: &str, waiting: Value| {
            json!({"id": "CH-1", "mode": "code", "flow": "B", "entry": "diff", "phase": phase, "step": "", "waiting": waiting, "next": null,
                   "change": {"status": "open"}, "count": {"decisions": 2, "interactions": 4}})
        };
        let refused = |why: &str| Reply::error(-32000, why, json!({"exit": 5}));
        match (method, stage) {
            ("rpc.hello", _) => Reply::Result(FakeEngine::hello("local")),
            ("flow.start", 0) => {
                stage = 1;
                Reply::Result(json!({"id": "CH-1", "status": "open"}))
            }
            ("flow.status", 1) => Reply::Result(status("diff", Value::Null)),
            ("flow.next", 1) => {
                stage = 2;
                Reply::Result(json!({"ran": "read"}))
            }
            ("flow.status", 2) => Reply::Result(status(
                "diff",
                json!({"who": "person", "what": "answer", "act": "flow.answer",
                "questions": [{"id": "Q1", "by": "reader", "question": "Does the notice go away when the title changes?", "options": ["Yes", "No"], "default": "Yes"}]}),
            )),
            ("flow.answer", 2) if params["question"] == "Q1" => {
                stage = 3;
                Reply::Result(status("backport", Value::Null))
            }
            ("flow.status", 3) => Reply::Result(status("backport", json!({"who": "person", "what": "intent", "act": "flow.intent"}))),
            ("flow.intent", 3) => {
                stage = 4;
                Reply::Result(json!({}))
            }
            ("flow.status", 4) => Reply::Result(status("backport", Value::Null)),
            ("flow.next", 4) => {
                stage = 5;
                Reply::Result(json!({"ran": "scenarios"}))
            }
            ("flow.status", 5) => Reply::Result(status(
                "backport",
                json!({"who": "owner", "what": "approve", "act": "flow.approve", "approve": "behavior", "packet": "sha256:b1"}),
            )),
            ("flow.approve", 5) if params["packet"] == "sha256:b1" => {
                stage = 6;
                Reply::Result(json!({}))
            }
            ("flow.status", 6) => Reply::Result(status("g2", Value::Null)),
            ("flow.next", 6) => {
                stage = 7;
                Reply::Result(json!({"ran": "resultPacket", "result": {"text": "# Result packet", "hash": "sha256:r1"}}))
            }
            ("flow.status", 7) => Reply::Result(status(
                "g2",
                json!({"who": "owner", "what": "approve", "act": "flow.approve", "approve": "result", "packet": "sha256:r1"}),
            )),
            ("flow.approve", 7) if params["packet"] == "sha256:r1" => {
                stage = 8;
                Reply::Result(json!({}))
            }
            ("flow.status", 8) => Reply::Result(status("g4", Value::Null)),
            ("flow.next", 8) => {
                stage = 9;
                Reply::Result(json!({"ran": "ready"}))
            }
            ("flow.status", 9) => Reply::Result(status("done", Value::Null)),
            ("flow.approve", _) => refused("another packet than the one shown"),
            _ => refused("not what the flow waits for"),
        }
    }
}

#[tokio::test]
async fn the_reference_client_drives_flow_b_to_done() {
    let (client, fake) = FakeEngine::start(flow_b_script());
    client.hello(VERSION, None).await.expect("hello");
    let start = FlowStart {
        mode: Some(FlowStartMode::Code),
        target: Some("ios".into()),
        diff: Some("--- a/x.swift\n+++ b/x.swift\n".into()),
        ..Default::default()
    };
    let answer = |q: &Value| -> Option<String> { (q["id"] == "Q1").then(|| "Yes, keep it".to_string()) };
    let run = flow_sequence(
        &client,
        FlowOptions { start, key: "/keys/owner".into(), answer: &answer, intent: Some("The notice goes away.".into()) },
    )
    .await
    .expect("the flow runs");
    assert_eq!(run.phase, "done");
    assert_eq!(run.phases, vec!["diff", "backport", "g2", "g4", "done"]);
    let sent: Vec<String> = fake.methods().into_iter().filter(|m| m != "rpc.hello" && m != "flow.status").collect();
    assert_eq!(
        sent,
        vec![
            "flow.start",
            "flow.next",
            "flow.answer",
            "flow.intent",
            "flow.next",
            "flow.approve",
            "flow.next",
            "flow.approve",
            "flow.next"
        ]
    );
    // Every signature is over the packet the status showed, with a key named by its path.
    let log = fake.log.lock().unwrap();
    let approvals: Vec<&Value> = log.iter().filter(|(m, _)| m == "flow.approve").map(|(_, p)| p).collect();
    assert_eq!(approvals.iter().map(|p| p["packet"].clone()).collect::<Vec<_>>(), vec![json!("sha256:b1"), json!("sha256:r1")]);
    assert!(approvals.iter().all(|p| p["key"] == "/keys/owner"));
}

#[tokio::test]
async fn no_answer_is_taken_for_a_person() {
    let (client, fake) = FakeEngine::start(flow_b_script());
    client.hello(VERSION, None).await.expect("hello");
    let start = FlowStart {
        mode: Some(FlowStartMode::Code),
        target: Some("ios".into()),
        diff: Some("--- a\n+++ b\n".into()),
        ..Default::default()
    };
    let nobody = |_: &Value| -> Option<String> { None };
    let run = flow_sequence(&client, FlowOptions { start, key: "/keys/owner".into(), answer: &nobody, intent: None })
        .await
        .expect("the flow runs");
    assert_eq!(run.phase, "diff", "it stops where the person must answer");
    assert_eq!(run.waiting.as_ref().map(|w| w["act"].clone()), Some(json!("flow.answer")));
    assert!(!fake.methods().contains(&"flow.answer".to_string()), "the default was not sent");
}
