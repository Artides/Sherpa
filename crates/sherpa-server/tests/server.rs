//! The local server on Lend's IR (14-protocol.md FS-PROTO-03 to -36; 15-diagrams.md FS-UML-19 to
//! -30): its socket, messages, hello, events, replay, back-pressure, guards and the diagram reads.
//! The host's models answer nothing; no flow is run here (see `flows.rs`).

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]
#![allow(
    clippy::many_single_char_names,
    reason = "a test's project, server and clients are p, s, a, b and c throughout"
)]

mod support;

use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sherpa_protocol::event::Event;
use sherpa_protocol::table::{self, Kind, METHODS};
use sherpa_server::events::{Log, Outbound};
use sherpa_server::{Listening, Options, listen, place};
use support::{Client, TestHost, lend, snapshot};

fn options() -> Options {
    Options {
        watch: Duration::from_millis(200),
        ..Options::default()
    }
}

fn serve(root: &Path) -> Listening {
    listen(Arc::new(TestHost::new(root)), options()).unwrap()
}

const FLOW: &str = "CH-01900000-0000-7000-8000-000000000001";

// spec: FS-PROTO-13
#[test]
fn fs_proto_13_server_opens_no_network_socket() {
    let p = lend();
    let s = serve(p.path());
    let pid = std::process::id().to_string();
    let inet = std::process::Command::new("lsof")
        .args(["-nP", "-a", "-p", &pid, "-i"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&inet.stdout).lines().count() <= 1,
        "an internet socket is open: {}",
        String::from_utf8_lossy(&inet.stdout)
    );
    let unix = std::process::Command::new("lsof")
        .args(["-nP", "-a", "-p", &pid, "-U"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&unix.stdout).contains("server.sock"));
    s.stop();
}

// spec: FS-PROTO-13
#[test]
fn fs_proto_13_socket_is_owner_only() {
    let p = lend();
    let s = serve(p.path());
    let sock = std::fs::symlink_metadata(&s.socket).unwrap();
    let dir = std::fs::metadata(s.socket.parent().unwrap()).unwrap();
    assert_eq!(sock.mode() & 0o777, 0o600);
    assert_eq!(dir.mode() & 0o777, 0o700);
    assert_eq!(sock.uid(), place::uid());
    assert_eq!(dir.uid(), place::uid());
    s.stop();
}

// spec: FS-PROTO-13
#[test]
fn fs_proto_13_wide_folder_is_refused() {
    let p = lend();
    let run = p.path().join(place::RUN_DIR);
    std::fs::create_dir_all(&run).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    let e = listen(Arc::new(TestHost::new(p.path())), options()).unwrap_err();
    assert_eq!(e.exit(), (5, "server/folder"));
    assert!(!run.join(place::SOCKET).exists());
}

// spec: FS-PROTO-14
#[test]
fn fs_proto_14_server_file_names_the_socket() {
    let p = lend();
    let s = serve(p.path());
    let path = p.path().join(place::RUN_DIR).join(place::DESCRIPTION);
    assert_eq!(std::fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
    let d = place::read_description(p.path()).unwrap();
    assert!(
        d.socket
            .as_deref()
            .unwrap()
            .ends_with(".sherpa/run/server.sock")
    );
    assert_eq!(d.protocol, "1.0.0");
    assert_eq!(d.pid, std::process::id());
    let mut c = Client::connect(Path::new(d.socket.as_deref().unwrap()));
    let a = c.call(
        "rpc.hello",
        json!({"protocol": "1.0", "client": {"name": "t", "version": "1"}}),
    );
    assert_eq!(a["result"]["epoch"], d.epoch);
    s.stop();
}

// spec: FS-PROTO-14
#[test]
fn fs_proto_14_long_path_uses_the_runtime_folder() {
    let base = tempfile::tempdir().unwrap();
    let deep = base.path().join("a".repeat(60)).join("b".repeat(60));
    std::fs::create_dir_all(&deep).unwrap();
    sherpa_testkit::lend::write(&deep).unwrap();
    let s = serve(&deep);
    assert!(!s.socket.starts_with(&deep), "{}", s.socket.display());
    assert!(s.socket.parent().unwrap().ends_with("sherpa"));
    let d = place::read_description(&deep).unwrap();
    assert_eq!(d.socket.as_deref(), Some(s.socket.to_str().unwrap()));
    let mut c = Client::connect(&s.socket);
    let a = c.call(
        "rpc.hello",
        json!({"protocol": "1.0.0", "client": {"name": "t", "version": "1"}}),
    );
    assert!(a.get("result").is_some());
    let socket = s.socket.clone();
    s.stop();
    assert!(!socket.exists());
}

// spec: FS-PROTO-14
#[test]
fn fs_proto_14_stopped_server_leaves_nothing() {
    let p = lend();
    let s = serve(p.path());
    let socket = s.socket.clone();
    s.stop();
    assert!(!socket.exists());
    assert!(
        !p.path()
            .join(place::RUN_DIR)
            .join(place::DESCRIPTION)
            .exists()
    );
}

// spec: FS-PROTO-15
#[test]
fn fs_proto_15_peer_credentials_are_read() {
    // The refusal of another user needs a second account; this checks that the server reads the
    // peer's user ID from the operating system and that it is this process's own.
    let p = lend();
    let s = serve(p.path());
    let stream = std::os::unix::net::UnixStream::connect(&s.socket).unwrap();
    assert_eq!(sherpa_server::peer_uid(&stream), Some(place::uid()));
    s.stop();
}

// spec: FS-PROTO-16
#[test]
fn fs_proto_16_stdio_ends_after_input() {
    #[derive(Clone, Default)]
    struct Shared(Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Shared {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let p = lend();
    let input = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "rpc.hello", "params": {"protocol": "1.0.0", "client": {"name": "t", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "flow.status", "params": {"id": FLOW}}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "flow.next", "params": {"id": FLOW}}),
    ]
    .iter()
    .fold(String::new(), |mut all, v| {
        all.push_str(&v.to_string());
        all.push('\n');
        all
    });
    let out = Shared::default();
    sherpa_server::serve_stdio(
        Arc::new(TestHost::new(p.path())),
        options(),
        std::io::Cursor::new(input.into_bytes()),
        out.clone(),
    )
    .unwrap();
    let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
    let mut answers: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|v| v.get("id").is_some())
        .collect();
    answers.sort_by_key(|a| a["id"].as_u64());
    let ids: Vec<&Value> = answers.iter().map(|a| &a["id"]).collect();
    assert_eq!(ids, [&json!(1), &json!(2), &json!(3)], "{text}");
    assert!(answers[0].get("result").is_some());
    // The write is answered: cancelled when it was still queued at the input's end (exit 4), or
    // refused for its unknown flow (exit 2) when the worker had already taken it.
    let exit = &answers[2]["error"]["data"]["exit"];
    assert!(exit == 4 || exit == 2, "{text}");
    assert!(
        !p.path()
            .join(place::RUN_DIR)
            .join(place::DESCRIPTION)
            .exists()
    );
}

// spec: FS-PROTO-17
#[test]
fn fs_proto_17_second_server_is_refused() {
    let p = lend();
    let s = serve(p.path());
    let e = listen(Arc::new(TestHost::new(p.path())), options()).unwrap_err();
    assert_eq!(e.exit(), (4, "server/running"));
    assert!(e.to_string().contains(&std::process::id().to_string()));
    s.stop();
}

// spec: FS-PROTO-17
#[test]
fn fs_proto_17_dead_server_is_replaced() {
    let p = lend();
    let s = serve(p.path());
    let socket = s.socket.clone();
    // A server that died leaves its socket and description behind.
    let description =
        std::fs::read(p.path().join(place::RUN_DIR).join(place::DESCRIPTION)).unwrap();
    s.stop();
    std::os::unix::net::UnixListener::bind(&socket)
        .map(drop)
        .unwrap();
    std::fs::write(
        p.path().join(place::RUN_DIR).join(place::DESCRIPTION),
        description,
    )
    .unwrap();
    let again = serve(p.path());
    assert_eq!(again.socket, socket);
    Client::hello(&again.socket);
    again.stop();
}

// spec: FS-PROTO-18
#[test]
fn fs_proto_18_batch_is_answered_in_order() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    c.line(
        &json!([
            {"jsonrpc": "2.0", "id": "a", "method": "flow.status", "params": {"id": FLOW}},
            {"jsonrpc": "2.0", "id": "b", "method": "no.such", "params": {}},
            {"jsonrpc": "2.0", "id": "c", "method": "inbox.list", "params": {}},
        ])
        .to_string(),
    );
    let batch = loop {
        let m = c.next_message(Duration::from_secs(30)).unwrap();
        if m.is_array() {
            break m;
        }
    };
    let ids: Vec<&Value> = batch.as_array().unwrap().iter().map(|a| &a["id"]).collect();
    assert_eq!(ids, [&json!("a"), &json!("b"), &json!("c")]);
    assert_eq!(batch[1]["error"]["code"], -32601);
    s.stop();
}

// spec: FS-PROTO-18
#[test]
fn fs_proto_18_notification_gets_no_answer() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    c.line(&json!({"jsonrpc": "2.0", "method": "inbox.list", "params": {}}).to_string());
    c.line("{not json");
    let parse = c.next_message(Duration::from_secs(30)).unwrap();
    assert_eq!(
        parse["error"]["code"], -32700,
        "the notification was answered: {parse}"
    );
    s.stop();
}

// spec: FS-PROTO-20
#[test]
fn fs_proto_20_call_before_hello_is_refused() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::connect(&s.socket);
    let a = c.call("flow.status", json!({"id": FLOW}));
    assert_eq!(a["error"]["data"]["rule"], "rpc/no-hello");
    assert_eq!(a["error"]["data"]["exit"], 2);
    s.stop();
}

// spec: FS-PROTO-20
#[test]
fn fs_proto_20_newer_minor_is_refused() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::connect(&s.socket);
    let a = c.call(
        "rpc.hello",
        json!({"protocol": "1.1", "client": {"name": "t", "version": "1"}}),
    );
    assert_eq!(a["error"]["data"]["rule"], "rpc/version");
    assert_eq!(a["error"]["data"]["params"]["speaks"], "1.0.0");
    let a = c.call(
        "rpc.hello",
        json!({"protocol": "1.0", "client": {"name": "t", "version": "1"}}),
    );
    assert_eq!(a["result"]["protocol"], "1.0.0");
    let a = c.call(
        "rpc.hello",
        json!({"protocol": "2.0", "client": {"name": "t", "version": "1"}}),
    );
    assert_eq!(a["error"]["data"]["rule"], "rpc/version");
    s.stop();
}

// spec: FS-PROTO-20, FS-PROTO-21
#[test]
fn fs_proto_20_table_hash_is_checked() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::connect(&s.socket);
    let other = format!("sha256:{}", "0".repeat(64));
    let a = c.call(
        "rpc.hello",
        json!({"protocol": "1.0.0", "client": {"name": "t", "version": "1"}, "table": other}),
    );
    assert_eq!(a["result"]["sameTable"], false);
    let ours = a["result"]["table"].clone();
    let d = c.call("rpc.describe", json!({}));
    assert_eq!(d["result"]["hash"], ours);
    let names: Vec<&str> = d["result"]["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, METHODS.iter().map(|m| m.name).collect::<Vec<_>>());
    s.stop();
}

// spec: FS-PROTO-03
#[test]
fn fs_proto_03_unknown_parameter_over_the_server() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    let a = c.call("flow.status", json!({"id": FLOW, "verbose": true}));
    assert_eq!(a["error"]["code"], -32602);
    assert_eq!(a["error"]["data"]["params"]["param"], "verbose");
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        c.events().iter().all(|e| e["type"] == "log"),
        "{:?}",
        c.events()
    );
    s.stop();
}

// spec: FS-PROTO-36, FS-PROTO-03
#[test]
fn fs_proto_36_cache_is_forbidden() {
    let p = lend();
    std::fs::create_dir_all(p.path().join(".sherpa/cache/calls")).unwrap();
    std::fs::write(p.path().join(".sherpa/cache/calls/x"), "x").unwrap();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    let a = c.call("file.read", json!({"path": ".sherpa/cache/calls/x"}));
    assert_eq!(a["error"]["data"]["rule"], "file/forbidden");
    assert_eq!(a["error"]["data"]["exit"], 2);
    let a = c.call("file.read", json!({"path": "../outside.txt"}));
    assert_eq!(a["error"]["data"]["rule"], "path/outside-root");
    let a = c.call("file.read", json!({"path": ".sherpa/ir/lend.domain.yaml"}));
    let bytes = std::fs::read(p.path().join(".sherpa/ir/lend.domain.yaml")).unwrap();
    assert_eq!(
        a["result"]["text"],
        String::from_utf8(bytes.clone()).unwrap()
    );
    assert_eq!(
        a["result"]["version"],
        sherpa_base::Hash::of_bytes(&bytes).to_string()
    );
    s.stop();
}

/// Plausible parameters for every read of the table on Lend.
fn read_params(name: &str) -> Value {
    match name {
        "flow.status" | "flow.show" | "flow.cost" | "flow.briefDiff" => json!({"id": FLOW}),
        "flow.packetText" => json!({"id": FLOW, "packet": format!("sha256:{}", "a".repeat(64))}),
        "flow.preview" => json!({"ir": "lend.loans", "element": "LoanList", "to": "Loans"}),
        "brief.read" => json!({"brief": "lend"}),
        "verdict.read" => json!({"gate": "G2", "subject": "lend.loans"}),
        "ir.read" | "ir.vectors" | "ir.views" | "ir.outline" | "ir.storyboard" => {
            json!({"id": "lend.loans"})
        }
        "ir.refs" => json!({"ir": "lend.domain", "element": "Loan"}),
        "ir.diagram" | "diagram.positions" => json!({"diagram": "lend.loans#navigation"}),
        "ir.diagramText" => json!({"diagram": "lend.loans#navigation", "format": "mermaid"}),
        "file.read" | "file.provenance" | "file.engine" => {
            json!({"path": ".sherpa/ir/lend.loans.yaml"})
        }
        "pack.check" => json!({"pack": "ios"}),
        "library.surface" => json!({"target": "ios"}),
        "release.packetText" => json!({"packet": format!("sha256:{}", "a".repeat(64))}),
        _ => json!({}),
    }
}

// spec: FS-PROTO-05, FS-PROTO-26, FS-UML-21
#[test]
fn fs_proto_05_every_read_writes_nothing() {
    let p = lend();
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("settings.yaml"), "gc: {cacheDays: 7}\n").unwrap();
    let mut host = TestHost::new(p.path());
    host.home = Some(home.path().to_path_buf());
    let s = listen(Arc::new(host), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    std::thread::sleep(Duration::from_millis(500));
    let events_before = c.events().len();
    let before = (snapshot(p.path()), snapshot(home.path()));
    for m in METHODS
        .iter()
        .filter(|m| m.kind == Kind::Read && !m.is_rpc())
    {
        let a = c.call(m.name, read_params(m.name));
        assert!(
            a.get("result").is_some() || a.get("error").is_some(),
            "{}",
            m.name
        );
        let mut now = (snapshot(p.path()), snapshot(home.path()));
        // The server's own description is not the project's change.
        now.0.retain(|k, _| !k.starts_with(place::RUN_DIR));
        let mut want = before.clone();
        want.0.retain(|k, _| !k.starts_with(place::RUN_DIR));
        let changed: Vec<&std::path::PathBuf> = now
            .0
            .keys()
            .chain(want.0.keys())
            .filter(|k| now.0.get(*k) != want.0.get(*k))
            .collect();
        assert!(now == want, "{} wrote {changed:?}", m.name);
    }
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        c.events().len(),
        events_before,
        "a read sent an event: {:?}",
        c.events()
    );
    s.stop();
}

// spec: FS-PROTO-25, FS-UML-30
#[test]
fn fs_proto_25_seq_grows_by_one() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    let d = c.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    let nodes: Vec<String> = d["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_owned())
        .collect();
    for (i, n) in nodes.iter().take(3).enumerate() {
        let a = c.call("diagram.layout", json!({"diagram": "lend.loans#navigation", "positions": {n.as_str(): {"x": i, "y": 2}}}));
        assert!(a.get("result").is_some(), "{a}");
    }
    std::thread::sleep(Duration::from_millis(300));
    let events = c.events();
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert_ne!(seqs, [] as [u64; 0]);
    assert_eq!(seqs, (1..=seqs.len() as u64).collect::<Vec<_>>());
    let epochs: std::collections::BTreeSet<String> =
        events.iter().map(|e| e["epoch"].to_string()).collect();
    assert_eq!(epochs.len(), 1);
    // FS-PROTO-26: stage started, workspace, stage finished, per write.
    let kinds: Vec<&str> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(&kinds[..3], ["stage", "workspace", "stage"]);
    s.stop();
}

// spec: FS-PROTO-27, FS-PROTO-34
#[test]
fn fs_proto_27_dropped_connection_misses_nothing_across_layout_writes() {
    let p = lend();
    let s = serve(p.path());
    let mut a = Client::hello(&s.socket);
    let mut b = Client::hello(&s.socket);
    let state = b.call("workspace.state", json!({}));
    assert!(state.get("result").is_some(), "{state}");
    let hello = a.call(
        "rpc.hello",
        json!({"protocol": "1.0.0", "client": {"name": "a", "version": "1"}}),
    );
    let epoch = hello["result"]["epoch"].clone();
    let seq = hello["result"]["seq"].as_u64().unwrap();
    b.close();
    let d = a.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    let node = d["result"]["nodes"][0]["id"].as_str().unwrap().to_owned();
    for i in 0..3 {
        a.call("diagram.layout", json!({"diagram": "lend.loans#navigation", "positions": {node.as_str(): {"x": i, "y": 0}}}));
    }
    let mut again = Client::connect(&s.socket);
    again.call(
        "rpc.hello",
        json!({"protocol": "1.0.0", "client": {"name": "b", "version": "1"}}),
    );
    let since = again.call("rpc.since", json!({"epoch": epoch, "seq": seq}));
    assert_eq!(since["result"]["gap"], false, "{since}");
    std::thread::sleep(Duration::from_millis(300));
    let want: Vec<Value> = a
        .events()
        .into_iter()
        .filter(|e| e["seq"].as_u64().unwrap() > seq)
        .collect();
    assert_ne!(want, [] as [serde_json::Value; 0]);
    assert_eq!(again.events(), want);
    s.stop();
}

// spec: FS-PROTO-27
#[test]
fn fs_proto_27_too_old_says_gap() {
    let p = lend();
    let s = serve(p.path());
    for i in 0..10_050 {
        s.core().emit(Event::new("log", json!({"entry": i})));
    }
    let mut c = Client::hello(&s.socket);
    let epoch = s.core().epoch();
    let a = c.call("rpc.since", json!({"epoch": epoch, "seq": 1}));
    assert_eq!(a["result"]["gap"], true);
    assert_eq!(a["result"]["seq"], 10_050);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(c.events(), [] as [serde_json::Value; 0]);
    s.stop();
}

// spec: FS-PROTO-27
#[test]
fn fs_proto_27_other_epoch_says_gap() {
    let p = lend();
    let s = serve(p.path());
    let old = s.core().epoch();
    s.stop();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    let a = c.call("rpc.since", json!({"epoch": old, "seq": 3}));
    assert_eq!(a["result"]["gap"], true);
    assert_eq!(a["result"]["epoch"], s.core().epoch());
    s.stop();
}

// spec: FS-PROTO-28
#[test]
fn fs_proto_28_slow_reader_gets_merged_progress() {
    let mut log = Log::new("e".to_owned());
    let slow = Arc::new(Outbound::default());
    *slow.types.lock().unwrap() = Some(
        ["flow", "stage", "progress", "log", "workspace", "waiting"]
            .iter()
            .map(|t| (*t).to_owned())
            .collect(),
    );
    log.connections.push(Arc::clone(&slow));
    log.emit(Event::new(
        "stage",
        json!({"call": "C-1", "phase": "started"}),
    ));
    for i in 0..1000 {
        log.emit(Event::new("log", json!({"entry": i})));
        if i % 100 == 0 {
            log.emit(Event::new("flow", json!({"flow": FLOW, "n": i})));
        }
        log.emit(Event::new("progress", json!({"call": "C-1", "done": i})));
    }
    log.emit(Event::new(
        "stage",
        json!({"call": "C-1", "phase": "finished"}),
    ));
    let q = slow.queue.lock().unwrap();
    let waiting: Vec<&sherpa_protocol::event::Numbered> = q
        .waiting
        .iter()
        .map(|o| match o {
            sherpa_server::events::Out::Event(e) => e,
            sherpa_server::events::Out::Answer(_) => panic!("an answer"),
        })
        .collect();
    let flows: Vec<u64> = waiting
        .iter()
        .filter(|e| e.event.kind == "flow")
        .map(|e| e.event.get("n").unwrap().as_u64().unwrap())
        .collect();
    assert_eq!(flows, (0..10).map(|i| i * 100).collect::<Vec<_>>());
    let stages = waiting.iter().filter(|e| e.event.kind == "stage").count();
    assert_eq!(stages, 2);
    let logs: u64 = waiting
        .iter()
        .filter(|e| e.event.kind == "log")
        .map(|e| e.event.get("merged").and_then(Value::as_u64).unwrap_or(1))
        .sum();
    assert_eq!(logs, 1000);
    assert!(waiting.len() < 1000, "nothing was merged");
    let seqs: Vec<u64> = waiting.iter().map(|e| e.seq).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]));
}

// spec: FS-PROTO-28
#[test]
fn fs_proto_28_stalled_reader_is_closed_and_replays() {
    let mut log = Log::new("e".to_owned());
    let stalled = Arc::new(Outbound::default());
    *stalled.types.lock().unwrap() = Some(vec!["flow".to_owned()]);
    log.connections.push(Arc::clone(&stalled));
    for i in 0..10_001 {
        log.emit(Event::new("flow", json!({"n": i})));
    }
    assert!(stalled.queue.lock().unwrap().closed);
    let fresh = Outbound::default();
    *fresh.types.lock().unwrap() = Some(vec!["flow".to_owned()]);
    let a = log.since(&fresh, "e", 5);
    assert_eq!(a["gap"], false);
    let q = fresh.queue.lock().unwrap();
    assert_eq!(q.waiting.len(), 10_001 - 5);
}

// spec: FS-PROTO-29
#[test]
fn fs_proto_29_secret_in_an_answer_is_withheld() {
    let p = lend();
    std::fs::write(p.path().join("notes.txt"), "the password is hunter2-xyz\n").unwrap();
    let mut host = TestHost::new(p.path());
    host.secrets = vec!["hunter2-xyz".to_owned()];
    let s = listen(Arc::new(host), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    let a = c.call("file.read", json!({"path": "notes.txt"}));
    assert_eq!(a["error"]["data"]["rule"], "rpc/secret");
    assert_eq!(a["error"]["data"]["exit"], 5);
    assert!(!a.to_string().contains("hunter2-xyz"));
    s.stop();
}

// spec: FS-PROTO-22
#[test]
fn fs_proto_22_idle_server_writes_nothing() {
    let p = lend();
    let home = tempfile::tempdir().unwrap();
    let marker = home.path().join("notified");
    std::fs::write(
        home.path().join("settings.yaml"),
        format!("notify: {{command: \"touch {}\"}}\n", marker.display()),
    )
    .unwrap();
    let before = (snapshot(p.path()), snapshot(home.path()));
    let mut host = TestHost::new(p.path());
    host.home = Some(home.path().to_path_buf());
    let s = listen(Arc::new(host), options()).unwrap();
    std::thread::sleep(Duration::from_millis(2_100));
    s.stop();
    assert_eq!((snapshot(p.path()), snapshot(home.path())), before);
    assert!(!marker.exists());
}

// spec: FS-PROTO-24
#[test]
fn fs_proto_24_outside_change_is_seen() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    c.call("workspace.state", json!({}));
    std::thread::sleep(Duration::from_millis(300));
    std::fs::write(p.path().join("strings/extra.txt"), "x").unwrap();
    let start = Instant::now();
    loop {
        if c.events().iter().any(|e| {
            e["type"] == "workspace"
                && e["by"] == "outside"
                && e["changed"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|ch| ch["path"] == "strings/extra.txt")
        }) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", c.events());
        std::thread::sleep(Duration::from_millis(20));
    }
    s.stop();
}

// spec: FS-PROTO-08, FS-UML-30
#[test]
fn fs_proto_08_stale_base_is_refused() {
    let p = lend();
    let s = serve(p.path());
    let mut a = Client::hello(&s.socket);
    let mut b = Client::hello(&s.socket);
    let d = a.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    let hash = d["result"]["hash"].clone();
    let nodes: Vec<String> = d["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_owned())
        .collect();
    let first = a.call("diagram.layout", json!({"diagram": "lend.loans#navigation", "positions": {nodes[0].as_str(): {"x": 1, "y": 2}, nodes[1].as_str(): {"x": 3, "y": 4}}}));
    let base = first["result"]["version"].clone();
    let layout = std::fs::read_to_string(p.path().join(".sherpa/views/layout.yaml")).unwrap();
    assert!(layout.contains(&nodes[0]) && layout.contains(&nodes[1]));
    let again = a.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    assert_eq!(
        again["result"]["hash"], hash,
        "positions changed the diagram's hash"
    );
    let one = a.call("diagram.layout", json!({"diagram": "lend.loans#navigation", "positions": {nodes[0].as_str(): {"x": 9, "y": 9}}, "base": base}));
    assert!(one.get("result").is_some(), "{one}");
    let two = b.call("diagram.layout", json!({"diagram": "lend.loans#navigation", "positions": {nodes[1].as_str(): {"x": 0, "y": 0}}, "base": base}));
    assert_eq!(two["error"]["data"]["rule"], "base/stale");
    assert_eq!(two["error"]["data"]["exit"], 5);
    assert_eq!(
        two["error"]["data"]["params"]["file"],
        ".sherpa/views/layout.yaml"
    );
    let unknown = a.call("diagram.layout", json!({"diagram": "lend.loans#navigation", "positions": {"lend.loans#/nowhere": {"x": 0, "y": 0}}}));
    assert_eq!(unknown["error"]["data"]["rule"], "diagram/unknown-node");
    assert_eq!(unknown["error"]["data"]["exit"], 2);
    s.stop();
}

// spec: FS-UML-19, FS-UML-29
#[test]
fn fs_uml_19_known_hash_is_unchanged() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    let list = c.call("ir.diagrams", json!({}));
    let nav = list["result"]["diagrams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == "lend.loans#navigation")
        .unwrap()
        .clone();
    let a = c.call(
        "ir.diagram",
        json!({"diagram": "lend.loans#navigation", "known": nav["hash"]}),
    );
    assert_eq!(a["result"], json!({"unchanged": true, "hash": nav["hash"]}));
    let u = c.call("ir.diagram", json!({"diagram": "lend.loans#state/Nowhere"}));
    assert_eq!(u["error"]["data"]["rule"], "diagram/unknown");
    assert_eq!(u["error"]["data"]["exit"], 2);
    // A position kept for a node the diagram no longer has is an orphan.
    std::fs::create_dir_all(p.path().join(".sherpa/views")).unwrap();
    std::fs::write(
        p.path().join(".sherpa/views/layout.yaml"),
        "sherpa: \"1.0\"\nrecord: layout\ndiagrams:\n  lend.loans#navigation:\n    lend.loans#/screens/Gone: {x: 1, y: 1}\n",
    )
    .unwrap();
    let pos = c.call(
        "diagram.positions",
        json!({"diagram": "lend.loans#navigation"}),
    );
    assert_eq!(
        pos["result"]["orphans"],
        json!(["lend.loans#/screens/Gone"])
    );
    s.stop();
}

// spec: FS-PROTO-11
#[test]
fn fs_proto_11_json_output_equals_the_server() {
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    for (method, params) in [
        ("workspace.state", json!({})),
        ("inbox.list", json!({})),
        ("ir.diagrams", json!({})),
        ("flow.status", json!({"id": FLOW})),
    ] {
        let a = c.call(method, params.clone());
        let wire = a
            .get("result")
            .cloned()
            .unwrap_or_else(|| a["error"]["data"].clone());
        let host = TestHost::new(p.path());
        let m = table::method(method).unwrap();
        let checked = sherpa_protocol::params::check(m, Some(&params)).unwrap();
        let local =
            sherpa_protocol::dispatch::call(&host, m, &checked, &sherpa_base::Cancel::new());
        assert_eq!(
            sherpa_protocol::rpc::line_of(&local.json()),
            sherpa_protocol::rpc::line_of(&wire),
            "{method}"
        );
    }
    s.stop();
}

/// Writes a cache entry `days` old by its modification time, against the host's standing clock.
fn aged(root: &Path, rel: &str, days: u64) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "cached").unwrap();
    let now: sherpa_base::Timestamp = support::NOW.parse().unwrap();
    let at = std::time::UNIX_EPOCH + Duration::from_millis(u64::try_from(now.millis()).unwrap())
        - Duration::from_secs(days * 24 * 60 * 60);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

// spec: FS-PROTO-39
#[test]
fn fs_proto_39_limits_come_from_the_settings_folder() {
    let p = lend();
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("settings.yaml"), "gc: {cacheDays: 7}\n").unwrap();
    aged(p.path(), ".sherpa/cache/calls/old", 10);
    aged(p.path(), ".sherpa/cache/calls/new", 2);
    let mut host = TestHost::new(p.path());
    host.home = Some(home.path().to_path_buf());
    let s = listen(Arc::new(host), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    let before = snapshot(p.path());
    let plan = c.call("gc.plan", json!({}));
    let listed = plan["result"]["remove"].as_array().unwrap().clone();
    assert_eq!(listed.len(), 1, "{plan}");
    assert_eq!(listed[0]["path"], ".sherpa/cache/calls/old");
    assert_eq!(listed[0]["limit"], "gc.cacheDays");
    assert_eq!(plan["result"]["limits"]["cacheDays"], 7);
    let mut now = snapshot(p.path());
    now.retain(|k, _| !k.starts_with(place::RUN_DIR));
    let mut want = before.clone();
    want.retain(|k, _| !k.starts_with(place::RUN_DIR));
    assert!(now == want, "gc.plan wrote");
    // `gc` removes exactly what the plan listed.
    let gone = c.call("gc", json!({}));
    assert_eq!(
        gone["result"]["removed"],
        json!([".sherpa/cache/calls/old"]),
        "{gone}"
    );
    assert!(!p.path().join(".sherpa/cache/calls/old").exists());
    assert!(p.path().join(".sherpa/cache/calls/new").exists());
    s.stop();
}

// spec: FS-PROTO-39
#[test]
fn fs_proto_39_project_limit_is_out_of_scope() {
    let p = lend();
    let config = p.path().join(".sherpa/config.yaml");
    let text = std::fs::read_to_string(&config).unwrap_or_default();
    std::fs::write(&config, format!("{text}gc: {{cacheDays: 1}}\n")).unwrap();
    aged(p.path(), ".sherpa/cache/calls/old", 10);
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    // When the project is loaded (`check`), the project's `gc` is reported at its key…
    let checked = c.call("check", json!({}));
    let found = checked["error"]["data"]["result"]["diagnostics"].clone();
    let scope: Vec<&Value> = found
        .as_array()
        .unwrap_or_else(|| panic!("{checked}"))
        .iter()
        .filter(|d| d["rule"] == "settings/out-of-scope")
        .collect();
    assert_eq!(scope.len(), 1, "{checked}");
    assert_eq!(scope[0]["file"], ".sherpa/config.yaml");
    assert_eq!(scope[0]["pointer"], "/gc");
    // …and never used: the limits stay the settings folder's (none here, the defaults).
    let plan = c.call("gc.plan", json!({}));
    assert_eq!(
        plan["result"]["diagnostics"][0]["rule"], "settings/out-of-scope",
        "{plan}"
    );
    assert_ne!(plan["result"]["limits"]["cacheDays"], 1, "{plan}");
    assert!(
        !plan["result"]["remove"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["path"] == ".sherpa/cache/calls/old"),
        "{plan}"
    );
    s.stop();
}

// spec: FS-UML-30
#[test]
fn fs_uml_30_layout_is_written_canonically() {
    use std::fmt::Write as _;
    let p = lend();
    let s = serve(p.path());
    let mut c = Client::hello(&s.socket);
    let d = c.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    let hash = d["result"]["hash"].clone();
    assert!(hash.is_string(), "{d}");
    let nodes: Vec<String> = d["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(nodes.len() >= 2, "{d}");
    // Given in the order opposite to the canonical one, with integers and a fraction.
    let (a, b) = (nodes[1].as_str(), nodes[0].as_str());
    let set = c.call(
        "diagram.layout",
        json!({"diagram": "lend.loans#navigation", "positions": {a: {"x": 120, "y": 40.5}, b: {"x": 0, "y": -8}}}),
    );
    assert!(set.get("result").is_some(), "{set}");
    let file = p.path().join(".sherpa/views/layout.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut first = [a, b];
    first.sort_unstable();
    let pos = |n: &str| if n == a { ("120", "40.5") } else { ("0", "-8") };
    let mut want =
        String::from("sherpa: \"1.0\"\nrecord: layout\ndiagrams:\n  lend.loans#navigation:\n");
    for n in first {
        let (x, y) = pos(n);
        writeln!(want, "    {n}:\n      x: {x}\n      y: {y}").unwrap();
    }
    assert_eq!(text, want);
    // The file holds exactly them, and the diagram's hash is unchanged by its layout.
    let kept = c.call(
        "diagram.positions",
        json!({"diagram": "lend.loans#navigation"}),
    );
    assert_eq!(
        kept["result"]["positions"]
            .as_object()
            .map(serde_json::Map::len),
        Some(2),
        "{kept}"
    );
    let again = c.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    assert_eq!(again["result"]["hash"], hash);
    s.stop();
}
