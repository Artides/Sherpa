//! I1's live checks: the engine of this repository on a copy of the sample, over standard streams and WebSocket. No model
//! is called beyond the sample's recording, and no platform tool runs. Plan, I1: "Proves" and "Negative tests".

use std::time::Duration;

use serde_json::{Value, json};
use sherpa_client::{ClientError, Engine};
use sherpa_protocol::methods::{GateRun, GateRunGate, IrBump, IrBumpLevel, WorkspaceState};
use sherpa_protocol::{ErrorKind, Exit, Signing};
use sherpa_testkit::Sample;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LIMIT: Duration = Duration::from_secs(60);

/// G1 on the sample's brief: a long write that makes recorded model calls, so it reports progress and can be cancelled.
fn g1() -> GateRun {
    GateRun { gate: GateRunGate::G1, artifact: "notes".into(), target: None, base: None }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_handshake_and_its_refusals() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");

    // A call before the handshake (-32002).
    let early = client.invoke(&WorkspaceState {}).await.expect_err("refused before hello");
    assert_eq!(early.rpc().map(|e| e.kind()), Some(ErrorKind::Hello), "{early}; stderr: {:?}", client.stderr_tail());

    let hello = client.hello(VERSION, None).await.unwrap_or_else(|e| panic!("hello failed: {e}"));
    assert_eq!(hello.protocol, "1.1.0");
    assert_eq!(hello.capabilities.signing, Signing::Local, "standard streams are a local connection");

    // An unknown parameter (-32602), exit 2.
    let unknown = client.call("workspace.state", json!({"bogus": 1})).await.expect_err("an unknown parameter");
    assert_eq!(unknown.rpc().map(|e| e.kind()), Some(ErrorKind::Params));
    assert_eq!(unknown.exit(), Some(Exit::Usage));

    let state = client.invoke(&WorkspaceState {}).await.expect("workspace.state");
    assert_eq!(state["irs"].as_array().map(Vec::len), Some(4), "the sample has four IR files");

    let status = client.shutdown().await.expect("the engine ends when its input closes");
    assert!(status.is_some_and(|s| s.success()), "engine exit status {status:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_protocol_of_another_major_is_refused() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");
    let answer = client.call("rpc.hello", json!({"protocol": "2.0", "client": {"name": "sherpa-ide", "version": "0"}})).await;
    let error = answer.expect_err("-32003");
    let rpc = error.rpc().expect("an error of the server");
    assert_eq!(rpc.kind(), ErrorKind::Protocol);
    assert_eq!(rpc.data["server"], json!("1.1.0"), "data.server is shown to the person");
    client.shutdown().await.expect("shutdown");
}

/// The committed snapshot is the live `rpc.describe`: when the engine changes its methods, this fails, and
/// `cargo xtask describe` regenerates the snapshot and the bindings.
#[tokio::test(flavor = "multi_thread")]
async fn the_snapshot_is_the_live_describe() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");
    client.hello(VERSION, None).await.expect("hello");
    let live = client.call("rpc.describe", json!({})).await.expect("rpc.describe");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rpc-describe.json");
    let snapshot: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the snapshot")).expect("JSON");
    assert!(live == snapshot, "ide/fixtures/rpc-describe.json is stale: run cargo xtask describe");
    client.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stale_base_is_refused_with_both_versions() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");
    client.hello(VERSION, None).await.expect("hello");
    let stale = "sha256:0000000000000000000000000000000000000000000000000000000000000000".to_string();
    let bump = IrBump { id: "notes.feature".into(), level: IrBumpLevel::Patch, base: Some(stale.clone()) };
    let error = client.invoke(&bump).await.expect_err("a stale base");
    let conflict = error.conflict().unwrap_or_else(|| panic!("-32001 expected, got {error}"));
    assert_eq!(conflict.artifact, "notes.feature");
    assert_eq!(conflict.base, stale);
    assert!(conflict.live.as_deref().is_some_and(|v| v.starts_with("sha256:") && *v != stale), "the live version: {conflict:?}");
    assert_eq!(error.exit(), Some(Exit::Refused));
    client.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread")]
async fn reads_answer_while_a_long_write_runs() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");
    client.hello(VERSION, None).await.expect("hello");
    // The write and the read leave together: the read is not queued behind the write, it answers first.
    let write = client.request(&g1()).expect("send G1");
    let read = client.request(&WorkspaceState {}).expect("send a read");
    let (read_id, write_id) = (read.id, write.id);
    let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let (o1, o2) = (order.clone(), order.clone());
    let read_done = tokio::spawn(async move {
        let answer = read.answer().await;
        o1.lock().unwrap().push(read_id);
        answer
    });
    let write_done = tokio::spawn(async move {
        let answer = write.answer().await;
        o2.lock().unwrap().push(write_id);
        answer
    });
    let state = tokio::time::timeout(LIMIT, read_done).await.expect("the read answers").expect("join").expect("workspace.state");
    assert!(state["irs"].is_array());
    let _ = tokio::time::timeout(LIMIT, write_done).await.expect("the write ends").expect("join");
    assert_eq!(*order.lock().unwrap(), vec![read_id, write_id], "the read answered before the write");
    client.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_gets_only_the_events_it_asked_for() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");
    client.hello(VERSION, Some(&["stage"])).await.expect("hello");
    let mut events = client.events();
    let _ = tokio::time::timeout(LIMIT, client.invoke(&g1())).await.expect("G1 ends");
    let mut kinds = Vec::new();
    while let Ok(event) = events.try_recv() {
        kinds.push(event["type"].as_str().unwrap_or_default().to_string());
    }
    assert!(kinds.contains(&"stage".to_string()), "stage events arrive: {kinds:?}");
    assert!(kinds.iter().all(|k| k == "stage"), "only stage events: {kinds:?}");
    client.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_of_a_running_and_of_a_queued_call() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");
    client.hello(VERSION, None).await.expect("hello");
    // A recorded G1 lasts tens of milliseconds: both cancels leave right behind the two calls, in one burst.
    let running = client.request(&g1()).expect("send G1");
    let queued = client.request(&g1()).expect("send a second G1, queued behind the first");
    let cancel_queued = client.send("rpc.cancel", json!({"id": queued.id})).expect("cancel the queued call");
    let cancel_running = client.send("rpc.cancel", json!({"id": running.id})).expect("cancel the running call");
    assert_eq!(cancel_queued.answer().await.expect("rpc.cancel")["state"], json!("queued"));
    assert_eq!(cancel_running.answer().await.expect("rpc.cancel")["state"], json!("running"));
    for call in [running, queued] {
        let error = tokio::time::timeout(LIMIT, call.answer()).await.expect("answered").expect_err("-32800");
        let rpc = error.rpc().expect("an error of the server");
        assert_eq!(rpc.kind(), ErrorKind::Cancelled);
        assert_eq!(error.exit(), Some(Exit::Paused), "a cancel is a pause: Run again is offered");
        assert_eq!(rpc.data["cancelled"], json!(true));
    }
    client.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_engine_killed_mid_call_is_reported_and_restarted_on_request() {
    let sample = Sample::copy().expect("copy the sample");
    let mut engine = Engine::start(sample.spawn(0).expect("spawn"), VERSION).await.expect("start the engine");
    let client = engine.client();
    let pid = client.pid().expect("a spawned engine has a process ID");
    // A recorded G1 lasts milliseconds: a queue of them makes sure calls are still waiting when the engine dies.
    let calls: Vec<_> = (0..30).map(|_| client.request(&g1()).expect("send G1")).collect();
    client.kill().await.expect("kill the engine while the calls run");

    let mut exited = 0;
    for call in calls {
        match tokio::time::timeout(LIMIT, call.answer()).await.expect("no hang: every call is answered") {
            Err(ClientError::Exited(_)) => exited += 1,
            Ok(_) => assert_eq!(exited, 0, "no call answers after the engine exited"),
            Err(other) => panic!("{other}"),
        }
    }
    assert!(exited > 0, "the calls still waiting learn that the engine exited");
    // The engine ran in a process group of its own, and nothing of it is left (no orphaned server).
    #[cfg(unix)]
    {
        let alive = std::process::Command::new("kill")
            .args(["-0", &format!("-{pid}")])
            .stderr(std::process::Stdio::null())
            .status()
            .expect("kill -0");
        assert!(!alive.success(), "a process of the engine's group {pid} is still running");
    }
    #[cfg(not(unix))]
    let _ = pid;
    // Nothing is restarted on its own; the person asks for it.
    assert!(matches!(client.invoke(&WorkspaceState {}).await, Err(ClientError::Exited(_))));

    engine.restart().await.expect("restart");
    let state = engine.client().invoke(&WorkspaceState {}).await.expect("the restarted engine answers");
    assert!(state["irs"].is_array());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_over_a_websocket_on_loopback() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve_websocket().await.expect("start sherpa serve --port 0 and connect");
    let hello = client.hello(VERSION, None).await.expect("hello");
    assert_eq!(hello.capabilities.signing, Signing::Local, "loopback is local");
    let state = client.invoke(&WorkspaceState {}).await.expect("workspace.state");
    assert_eq!(state["irs"].as_array().map(Vec::len), Some(4));
    client.kill().await.expect("stop the server");
}
