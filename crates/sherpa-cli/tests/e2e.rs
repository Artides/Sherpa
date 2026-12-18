//! E01 from Verify to `done` through both fronts (14-protocol.md FS-PROTO-42), reads during a long
//! write (FS-PROTO-06), the queue and the lock (FS-PROTO-07), cancel (FS-PROTO-09), and the CLI
//! beside a server (FS-PROTO-33). The engine's own test support builds the starting state fresh in
//! this run (the Verify stage of E01, models scripted, tools stood in by the engine's `Lab`); each
//! test takes private copies. Nothing reaches a model, Xcode or Gradle.

#![expect(clippy::unwrap_used, clippy::panic, reason = "tests fail by panicking")]
#![allow(
    dead_code,
    unused_imports,
    reason = "the engine's support modules are shared whole"
)]

#[path = "../../sherpa-engine/tests/flow_support/mod.rs"]
mod flow_support;
#[path = "../../sherpa-engine/tests/g2_support/mod.rs"]
mod g2_support;
#[path = "../../sherpa-engine/tests/interview_support/mod.rs"]
mod interview_support;
#[path = "../../sherpa-server/tests/support/mod.rs"]
mod support;
#[path = "../../sherpa-engine/tests/write_support/mod.rs"]
mod write_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_support::{Flow, project_files};
use serde_json::{Value, json};
use sherpa_base::{Cancel, Timestamp};
use sherpa_engine::flow::Code;
use sherpa_engine::gate::{evaluator, g4};
use sherpa_engine::generate::run::Limits;
use sherpa_engine::interview::{Env, Settings};
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_server::{Options, listen};
use support::Client;

/// A host on one of the engine's test flows: its world, its packs, its `Lab` and its writer; the
/// call's own cancel signal reaches the code side.
struct FlowHost(Flow);

impl Host for FlowHost {
    fn root(&self) -> &Path {
        self.0.root()
    }
    fn settings(&self) -> &Settings {
        &self.0.w.settings
    }
    fn now(&self) -> Timestamp {
        sherpa_base::Clock::now(&self.0.w.clock)
    }
    fn author(&self) -> String {
        interview_support::AUTHOR.to_owned()
    }
    fn home(&self) -> Option<&Path> {
        None
    }
    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        let f0 = &self.0;
        let code = Code {
            packs: &f0.packs,
            plan: &f0.plan,
            recipe_settings: std::collections::BTreeMap::new(),
            tools: &f0.lab,
            implementer: &f0.writer,
            escalation: &f0.writer,
            limits: Limits::default(),
            cancel,
            person_units: g4::PERSON_UNITS,
        };
        let env = Env {
            code: Some(&code),
            ..f0.w.env()
        };
        f(&env)
    }
}

/// One front: a method with its parameters in, the exit and the JSON out.
trait Front {
    fn call(&mut self, method: &str, params: Value) -> (u8, Value);
}

/// The server, over one connection.
struct Wire(Client);

impl Front for Wire {
    fn call(&mut self, method: &str, params: Value) -> (u8, Value) {
        let a = self.0.call(method, params);
        if let Some(r) = a.get("result") {
            (0, r.clone())
        } else {
            let data = &a["error"]["data"];
            let exit = u8::try_from(data["exit"].as_u64().unwrap()).unwrap();
            (exit, data.clone())
        }
    }
}

/// The command line, run in this process on the same host type.
struct Line {
    host: Arc<FlowHost>,
}

impl Front for Line {
    fn call(&mut self, method: &str, params: Value) -> (u8, Value) {
        let m = sherpa_protocol::table::method(method).unwrap();
        let mut args = m.command();
        let ps = m.params();
        let operands: Vec<&sherpa_protocol::table::Param> =
            ps.iter().filter(|p| p.operand).collect();
        let object = params.as_object().unwrap();
        for p in &operands {
            if let Some(v) = object.get(p.name) {
                args.push(v.as_str().unwrap().to_owned());
            }
        }
        for (k, v) in object {
            if operands.iter().any(|p| p.name == k) {
                continue;
            }
            args.push(format!("--{}", sherpa_protocol::table::kebab(k)));
            match v {
                Value::String(s) => args.push(s.clone()),
                Value::Bool(true) => {}
                other => args.push(other.to_string()),
            }
        }
        args.push("--json".to_owned());
        let host = Arc::clone(&self.host);
        let make = move |_: &Path, _: &Globals| -> Result<Arc<dyn Host>, String> {
            Ok(Arc::clone(&host) as Arc<dyn Host>)
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let exit = sherpa_cli::run(
            &args,
            self.host.root(),
            &make,
            &Cancel::new(),
            &mut out,
            &mut err,
        );
        let text = String::from_utf8(out).unwrap();
        let value = serde_json::from_str(&text).unwrap_or_else(|_| {
            panic!(
                "{args:?}: not JSON: {text}{}",
                String::from_utf8_lossy(&err)
            )
        });
        (exit, value)
    }
}

/// E01 from Verify to `done` through `front`: every G2 question answered as the engine's tests do,
/// the policy's questions `yes`, the green light on the staged packet. Returns each call's method
/// and exit.
fn drive(front: &mut dyn Front, root: &Path, flow: &str) -> Vec<(String, u8)> {
    let mut calls = Vec::new();
    let mut call = |front: &mut dyn Front, m: &str, p: Value| {
        let (exit, v) = front.call(m, p);
        calls.push((m.to_owned(), exit));
        (exit, v)
    };
    for _ in 0..400 {
        let (exit, st) = call(front, "flow.status", json!({"id": flow}));
        assert_eq!(exit, 0, "{st}");
        if st["phase"] == "done" {
            return calls;
        }
        if let Some(w) = st.get("waiting") {
            let acts = &w["acts"];
            if acts.as_array().unwrap().iter().any(|a| a == "greenLight") {
                let (exit, v) = call(
                    front,
                    "flow.greenLight",
                    json!({"id": flow, "packet": w["packet"]}),
                );
                assert!(exit == 0 || exit == 3, "{v}");
                continue;
            }
            assert_eq!(acts, &json!(["decide"]), "{st}");
            let finding = w["finding"].as_str().unwrap();
            let id: sherpa_base::RecordId = flow.parse().unwrap();
            let open = evaluator::open(root, &id).unwrap();
            let (chose, reason) = if open.iter().any(|e| e.id.to_string() == finding) {
                (evaluator::YES.to_owned(), "It is intended.".to_owned())
            } else {
                ("change".to_owned(), g2_support::keyed_judge_answer())
            };
            let (exit, v) = call(
                front,
                "finding.decide",
                json!({"flow": flow, "finding": finding, "chose": chose, "reason": reason}),
            );
            assert!(exit == 0 || exit == 3, "{v}");
            continue;
        }
        let (exit, v) = call(front, "flow.next", json!({"id": flow}));
        assert!(
            exit == 0 || exit == 3,
            "{v} at {st} with {:?}",
            sockets(root)
        );
    }
    panic!("E01 did not reach done");
}

/// Sockets under `root`, for a failure's message.
fn sockets(root: &Path) -> Vec<PathBuf> {
    use std::os::unix::fs::FileTypeExt as _;
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let t = e.file_type().unwrap();
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_socket() {
                out.push(e.path());
            }
        }
    }
    out
}

fn options() -> Options {
    Options {
        watch: Duration::from_millis(200),
        ..Options::default()
    }
}

/// The reads FS-UML-28 and FS-PROTO-37 check on Lend after E01, over the server; they write
/// nothing but the view the test edits by hand.
fn after_e01_reads(wire: &mut Wire, root: &Path) {
    // FS-UML-28: each IR file's Markdown view is kept beside it, byte for byte.
    let before = project_files(root);
    for id in ["lend.domain", "lend.loans", "lend.friends"] {
        let (exit, md) = wire.call("ir.read", json!({"id": id, "view": "markdown"}));
        assert_eq!(exit, 0, "{md}");
        let kept = std::fs::read_to_string(root.join(format!(".sherpa/views/{id}.md"))).unwrap();
        assert_eq!(md["text"].as_str().unwrap(), kept, "{id}");
    }
    // FS-PROTO-37: the G2 verdicts on a draft, newest first, as data.
    let (exit, v) = wire.call(
        "verdict.read",
        json!({"gate": "G2", "subject": "lend.loans"}),
    );
    assert_eq!(exit, 0, "{v}");
    assert!(!v["verdicts"].as_array().unwrap().is_empty(), "{v}");
    // FS-PROTO-37: R-2 reaches `lendThing`, and each target's units generated from its file.
    let (exit, m) = wire.call("trace.matrix", json!({"brief": "lend"}));
    assert_eq!(exit, 0, "{m}");
    let lend = &m["briefs"]["lend"];
    let r2 = lend["entries"]["R-2"].as_array().unwrap();
    let thing = r2
        .iter()
        .find(|e| {
            e["title"] == "Lend a thing" && e["path"].as_str().unwrap().starts_with("/useCases/")
        })
        .unwrap_or_else(|| panic!("R-2 does not reach lendThing: {r2:?}"));
    let ir = thing["ir"].as_str().unwrap();
    for target in ["android", "ios"] {
        let units = lend["units"][ir][target].as_array().unwrap();
        assert!(!units.is_empty(), "{ir} on {target}: {m}");
    }
    assert_eq!(project_files(root), before, "a read wrote");
    // FS-UML-28: a view edited by hand is reported stale by `check`, at the view.
    let view = root.join(".sherpa/views/lend.domain.md");
    let text = std::fs::read_to_string(&view).unwrap();
    std::fs::write(&view, format!("{text}\nA note by hand.\n")).unwrap();
    let (exit, found) = wire.call("check", json!({}));
    assert_eq!(exit, 1, "{found}");
    assert!(
        found["result"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["rule"] == "view/stale" && d["file"] == ".sherpa/views/lend.domain.md"),
        "{found}"
    );
    std::fs::write(&view, text).unwrap();
}

// spec: FS-PROTO-42, FS-PRIN-18, FS-UML-28, FS-PROTO-37
#[test]
fn fs_proto_42_e01_over_the_server_equals_the_cli() {
    let by_line = Arc::new(FlowHost(Flow::e01()));
    let by_wire = Arc::new(FlowHost(Flow::e01()));
    let flow = by_line.0.id().to_string();
    assert_eq!(flow, by_wire.0.id().to_string());
    assert_eq!(project_files(by_line.root()), project_files(by_wire.root()));

    let mut line = Line {
        host: Arc::clone(&by_line),
    };
    let line_calls = drive(&mut line, by_line.root(), &flow);

    let server = listen(Arc::clone(&by_wire) as Arc<dyn Host>, options()).unwrap();
    let mut wire = Wire(Client::hello(&server.socket));
    let wire_calls = drive(&mut wire, by_wire.root(), &flow);
    std::thread::sleep(Duration::from_millis(300));
    let events = wire.0.events();
    after_e01_reads(&mut wire, by_wire.root());
    server.stop();

    assert_eq!(wire_calls, line_calls);
    assert!(line_calls.iter().any(|(m, _)| m == "flow.greenLight"));
    let mut a = project_files(by_line.root());
    let mut b = project_files(by_wire.root());
    // The server's description lives only while it runs; it is gone after the stop.
    a.retain(|k, _| !k.starts_with(".sherpa/run/"));
    b.retain(|k, _| !k.starts_with(".sherpa/run/"));
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    for (k, v) in &a {
        assert!(b[k] == *v, "{k} differs");
    }
    // FS-PROTO-25: one epoch, seqs from 1 without a gap; FS-PROTO-26: each write brackets its
    // events between its stage started and its stage ended.
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert_eq!(seqs, (1..=seqs.len() as u64).collect::<Vec<_>>());
    let mut open: Option<String> = None;
    for e in &events {
        if e["type"] == "stage" {
            let call = e["call"].as_str().unwrap().to_owned();
            if e["phase"] == "started" {
                assert!(open.is_none(), "two writes at once");
                open = Some(call);
            } else {
                assert_eq!(open.take(), Some(call));
            }
        } else if e["by"] != "outside" {
            assert!(
                open.is_some() || e["type"] == "log",
                "an event outside a write: {e}"
            );
        }
    }
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "flow" && e["state"] == "done"),
        "no flow event for done"
    );
}

/// E01 run to its staging step that generates, on a fresh copy: the first staging step asks the
/// policy's questions, the second builds.
fn at_staging() -> Arc<FlowHost> {
    let f = Flow::e01();
    let mut staged = false;
    loop {
        let st = f.status();
        if st.next == Some(sherpa_engine::interview::status::Next::Stage) {
            if staged {
                break;
            }
            staged = true;
            f.next().unwrap();
            continue;
        }
        if let Some(w) = st.waiting {
            let open = evaluator::open(f.root(), &f.id()).unwrap();
            if open.iter().any(|e| Some(e.id) == w.finding) {
                f.decide(evaluator::YES, Some("It is intended."));
            } else {
                f.decide("change", Some(&g2_support::keyed_judge_answer()));
            }
            continue;
        }
        f.next().unwrap();
    }
    Arc::new(FlowHost(f))
}

// spec: FS-PROTO-06
#[test]
fn fs_proto_06_reads_answer_in_200_ms_during_a_long_write() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *host.0.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut writer = Client::hello(&server.socket);
    let mut reader = Client::hello(&server.socket);
    // Warm the reads once before the write: the first read of a process loads what it reads.
    let reads = [
        ("flow.status", json!({"id": flow})),
        ("workspace.state", json!({})),
        ("inbox.list", json!({})),
        ("ir.read", json!({"id": "lend.loans"})),
        ("ir.outline", json!({"id": "lend.loans"})),
        ("ir.diagram", json!({"diagram": "lend.loans#navigation"})),
    ];
    for (m, p) in &reads {
        let a = reader.call(m, p.clone());
        assert!(a.get("result").is_some(), "{m}: {a}");
    }
    let step = writer.send("flow.next", json!({"id": flow}));
    assert!(
        reached.recv_timeout(Duration::from_secs(120)).is_ok(),
        "{:?} {:?}",
        writer.answers.lock().unwrap(),
        host.0.lab.calls()
    );
    // The write holds the writer lock now, paused in its build. Each read's own latency, from its
    // request to its answer, is measured.
    let mut slowest = Duration::ZERO;
    for _ in 0..20 {
        for (m, p) in &reads {
            let started = Instant::now();
            let a = reader.call(m, p.clone());
            let took = started.elapsed();
            assert!(a.get("result").is_some(), "{m}: {a}");
            eprintln!("{m} {took:?}");
            assert!(took < Duration::from_millis(200), "{m} took {took:?}");
            slowest = slowest.max(took);
        }
    }
    assert!(
        writer
            .answers
            .lock()
            .unwrap()
            .get(&step.to_string())
            .is_none(),
        "the write ended early"
    );
    go.send(()).unwrap();
    let a = writer.answer(&step);
    assert!(
        a.get("result").is_some() || a["error"]["data"]["exit"] == 3,
        "{a}"
    );
    server.stop();
    eprintln!("slowest read: {slowest:?}");
}

// spec: FS-PROTO-07
#[test]
fn fs_proto_07_server_write_during_cli_write_is_locked() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *host.0.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut client = Client::hello(&server.socket);
    let answer = std::thread::scope(|s| {
        // The CLI's `flow next` holds the lock, paused in its build…
        let line = s.spawn(|| {
            let mut line = Line {
                host: Arc::clone(&host),
            };
            line.call("flow.next", json!({"id": flow}))
        });
        reached.recv_timeout(Duration::from_secs(120)).unwrap();
        let before = project_files(host.root());
        // …so the server's write does not wait: exit 4, naming the holder.
        let a = client.call("flow.answer", json!({"id": flow, "text": "yes"}));
        let after = project_files(host.root());
        go.send(()).unwrap();
        let (exit, _) = line.join().unwrap();
        assert!(exit == 0 || exit == 3, "{exit}");
        assert_eq!(after, before, "the refused write changed the project");
        a
    });
    assert_eq!(answer["error"]["data"]["exit"], 4, "{answer}");
    assert_eq!(answer["error"]["data"]["rule"], "write/locked");
    assert!(
        answer["error"]["data"]["params"]["doing"]
            .as_str()
            .unwrap()
            .starts_with("flow.next")
    );
    // The next write the server takes after the CLI ends succeeds.
    let st = client.call("flow.status", json!({"id": flow}));
    let packet = st["result"]["waiting"]["packet"].clone();
    let a = client.call("flow.greenLight", json!({"id": flow, "packet": packet}));
    assert!(
        a.get("result").is_some() || a["error"]["data"]["exit"] == 3,
        "{a}"
    );
    server.stop();
}

// spec: FS-PROTO-07
#[test]
fn fs_proto_07_writes_run_in_arrival_order() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *host.0.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut a = Client::hello(&server.socket);
    let mut b = Client::hello(&server.socket);
    let first = a.send("flow.next", json!({"id": flow}));
    reached.recv_timeout(Duration::from_secs(120)).unwrap();
    // Queued behind the running write, from another connection; both run, in order.
    let second = b.send("flow.status", json!({"id": flow}));
    let third = b.send("gc.plan", json!({}));
    let read = b.answer(&second);
    assert!(
        read.get("result").is_some(),
        "a read waited for the queue: {read}"
    );
    let queued = b.send("gc", json!({}));
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        b.answers.lock().unwrap().get(&queued.to_string()).is_none(),
        "a write ran beside another"
    );
    go.send(()).unwrap();
    a.answer(&first);
    b.answer(&third);
    let g = b.answer(&queued);
    assert!(g.get("result").is_some(), "{g}");
    std::thread::sleep(Duration::from_millis(300));
    let stages: Vec<(String, String)> = b
        .events()
        .iter()
        .filter(|e| e["type"] == "stage")
        .map(|e| {
            (
                e["method"].as_str().unwrap().to_owned(),
                e["phase"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let started: Vec<&str> = stages
        .iter()
        .filter(|(_, p)| p == "started")
        .map(|(m, _)| m.as_str())
        .collect();
    assert_eq!(started, ["flow.next", "gc"], "{stages:?}");
    server.stop();
}

// spec: FS-PROTO-09
#[test]
fn fs_proto_09_queued_call_never_starts() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *host.0.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut a = Client::hello(&server.socket);
    let mut b = Client::hello(&server.socket);
    let first = a.send("flow.next", json!({"id": flow}));
    reached.recv_timeout(Duration::from_secs(120)).unwrap();
    let queued = b.send("gc", json!({}));
    std::thread::sleep(Duration::from_millis(100));
    let c = b.call("rpc.cancel", json!({"request": queued}));
    assert_eq!(c["result"]["state"], "queued", "{c}");
    let answer = b.answer(&queued);
    assert_eq!(answer["error"]["data"]["exit"], 4);
    assert_eq!(answer["error"]["data"]["rule"], "call/cancelled");
    assert_eq!(answer["error"]["data"]["params"]["started"], false);
    go.send(()).unwrap();
    a.answer(&first);
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !b.events()
            .iter()
            .any(|e| e["type"] == "stage" && e["method"] == "gc"),
        "the cancelled call started"
    );
    let done = b.call("rpc.cancel", json!({"request": queued}));
    assert_eq!(done["result"]["state"], "done");
    server.stop();
}

// spec: FS-PROTO-09
#[test]
fn fs_proto_09_running_step_stops_with_exit_4() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let before = project_files(host.root());
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *host.0.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut a = Client::hello(&server.socket);
    let step = a.send("flow.next", json!({"id": flow}));
    reached.recv_timeout(Duration::from_secs(120)).unwrap();
    let c = a.call("rpc.cancel", json!({"request": step}));
    assert_eq!(c["result"]["state"], "running", "{c}");
    go.send(()).unwrap();
    let answer = a.answer(&step);
    assert_eq!(answer["error"]["data"]["exit"], 4, "{answer}");
    assert_eq!(answer["error"]["data"]["params"]["started"], true);
    let mut after = project_files(host.root());
    after.retain(|k, _| !k.starts_with(".sherpa/run/"));
    let mut want = before.clone();
    want.retain(|k, _| !k.starts_with(".sherpa/run/"));
    let changed: Vec<&String> = after
        .keys()
        .chain(want.keys())
        .filter(|k| after.get(*k) != want.get(*k))
        .collect();
    assert!(changed.is_empty(), "the cancelled step changed {changed:?}");
    // The same call sent again stages from the caches: no model call made before the cancel is
    // made again (the staging's G3 judges, after its builds, are asked for the first time).
    let calls = host.0.w.calls();
    let again = a.call("flow.next", json!({"id": flow}));
    assert!(
        again.get("result").is_some() || again["error"]["data"]["exit"] == 3,
        "{again}"
    );
    let now = host.0.w.calls();
    assert!(now.starts_with(&calls));
    let again: Vec<&String> = now[calls.len()..]
        .iter()
        .filter(|c| calls.contains(c))
        .collect();
    assert!(again.is_empty(), "a model was called again: {again:?}");
    server.stop();
}

// spec: FS-PROTO-33
#[test]
fn fs_proto_33_cli_works_beside_a_server() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut client = Client::hello(&server.socket);
    let st = client.call("flow.status", json!({"id": flow}));
    assert_ne!(st["result"]["phase"], "done");
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let calls = drive(&mut line, host.root(), &flow);
    assert_eq!(calls.last().map(|(_, e)| *e), Some(0));
    let st = client.call("flow.status", json!({"id": flow}));
    assert_eq!(st["result"]["phase"], "done", "{st}");
    // The server noticed the CLI's changes (FS-PROTO-24).
    let started = Instant::now();
    while !client
        .events()
        .iter()
        .any(|e| e["type"] == "workspace" && e["by"] == "outside")
    {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the server did not notice"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    server.stop();
}
