//! The events a write sends while it runs (14-protocol.md FS-PROTO-25, FS-PROTO-26, FS-PROTO-28,
//! FS-PROTO-29): `log` and `progress` from the run log the call appends to, `finding` from the
//! findings records it writes; and the worktree a flow lives in (08-flows.md FS-FLOW-61,
//! FS-FLOW-62; FS-PROTO-19). The host's models answer nothing: the "long write" is a host that
//! appends run-log entries and writes a findings record while the call runs, as a step would.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]
#![allow(
    clippy::many_single_char_names,
    reason = "a test's project, server and client are p, s and c throughout"
)]

mod support;

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use sherpa_base::{Cancel, Timestamp};
use sherpa_engine::interview::{Env, Settings};
use sherpa_model::RunLog;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_server::{Options, listen};
use support::{AUTHOR, Client, NOW, TestHost, lend, snapshot};

fn options() -> Options {
    Options {
        watch: Duration::from_secs(60),
        ..Options::default()
    }
}

/// A host whose writes append `entries` run-log entries (one `call` in ten, with usage and cost,
/// every fifth cached) and, when `finding` is set, write a findings record, as a step would.
struct Busy {
    inner: TestHost,
    entries: u64,
    finding: Option<Value>,
    secret_entry: bool,
    /// When set, the write waits after its findings record until this file exists.
    pause: Option<PathBuf>,
}

impl Busy {
    fn append(&self) {
        let log = RunLog::open(
            self.inner.run_log.clone(),
            "R1",
            Box::new(sherpa_base::FixedClock::new(
                NOW.parse::<Timestamp>().unwrap(),
            )),
        );
        for i in 0..self.entries {
            let mut f = Map::new();
            let kind = if i % 10 == 0 {
                f.insert("usage".into(), json!({"input": 100, "output": 10}));
                f.insert("costUsd".into(), json!(0.5));
                f.insert("cached".into(), json!(i % 50 == 0));
                "call"
            } else {
                "tool"
            };
            if self.secret_entry && i == 3 {
                f.insert("note".into(), json!("token s3cret-token-value"));
            }
            log.append(kind, f).unwrap();
            if i % 100 == 0 {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        if let Some(record) = &self.finding {
            let text = sherpa_text::to_yaml(record).unwrap();
            let path = self.inner.root.join(".sherpa/findings/G2-lend.loans.yaml");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            sherpa_store::write_atomic(&path, text.as_bytes()).unwrap();
        }
        if let Some(gate) = &self.pause {
            for _ in 0..2000 {
                if gate.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

impl Host for Busy {
    fn root(&self) -> &Path {
        self.inner.root()
    }
    fn settings(&self) -> &Settings {
        self.inner.settings()
    }
    fn now(&self) -> Timestamp {
        self.inner.now()
    }
    fn author(&self) -> String {
        self.inner.author()
    }
    fn home(&self) -> Option<&Path> {
        self.inner.home()
    }
    fn secrets(&self) -> Vec<String> {
        self.inner.secrets()
    }
    fn run_log(&self) -> Option<PathBuf> {
        self.inner.run_log()
    }
    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        self.append();
        self.inner.with_env(cancel, f)
    }
}

fn record(state: &str) -> Value {
    json!({
        "record": "findings",
        "gate": "G2",
        "subject": "lend.loans",
        "subjectHash": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
        "findings": [{
            "id": "FI-01900000-0000-7000-8000-0000000000a1",
            "title": "A due date",
            "finding": {"key": "g2.rule:TR-1:dueBadge", "severity": "blocking"},
            "state": state,
        }],
    })
}

fn layout(c: &mut Client, x: u32) -> Value {
    let d = c.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    let node = d["result"]["nodes"][0]["id"].as_str().unwrap().to_owned();
    c.call(
        "diagram.layout",
        json!({"diagram": "lend.loans#navigation", "positions": {node: {"x": x, "y": 1}}}),
    )
}

fn kinds(events: &[Value]) -> Vec<String> {
    events
        .iter()
        .map(|e| e["type"].as_str().unwrap().to_owned())
        .collect()
}

// spec: FS-PROTO-25, FS-PROTO-26, FS-MODEL-38
#[test]
fn fs_proto_26_long_write_sends_log_and_progress() {
    let p = lend();
    let host = Busy {
        inner: TestHost::new(p.path()),
        entries: 300,
        finding: None,
        secret_entry: false,
        pause: None,
    };
    let s = listen(Arc::new(host), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    let a = layout(&mut c, 1);
    assert!(a.get("result").is_some(), "{a}");
    std::thread::sleep(Duration::from_millis(200));
    let events = c.events();
    let k = kinds(&events);
    // stage started, then log and progress as the run log grows, then workspace, stage finished.
    assert_eq!(k.first().map(String::as_str), Some("stage"));
    assert_eq!(k.last().map(String::as_str), Some("stage"));
    let logs = k.iter().filter(|t| *t == "log").count();
    let progress: Vec<&Value> = events.iter().filter(|e| e["type"] == "progress").collect();
    assert_eq!(logs, 300);
    assert_eq!(progress.len(), 300);
    let workspace = k.iter().position(|t| t == "workspace").unwrap();
    let last_progress = k.iter().rposition(|t| t == "progress").unwrap();
    assert!(last_progress < workspace, "{k:?}");
    let last = progress.last().unwrap();
    assert_eq!(last["method"], "diagram.layout");
    assert_eq!(last["step"], "diagram.layout");
    assert_eq!(last["done"], 300);
    assert_eq!(last["calls"], 30);
    // Six of the thirty calls are cached: they count for nothing (FS-MODEL-38).
    assert_eq!(last["inputTokens"], 2400);
    assert_eq!(last["outputTokens"], 240);
    assert_eq!(last["costUsd"], 12.0);
    let dones: Vec<u64> = progress
        .iter()
        .map(|e| e["done"].as_u64().unwrap())
        .collect();
    assert_eq!(dones, (1..=300).collect::<Vec<_>>());
    let call = &events[0]["call"];
    assert!(progress.iter().all(|e| e["call"] == *call));
    let first_log = events.iter().find(|e| e["type"] == "log").unwrap();
    assert_eq!(first_log["entry"]["kind"], "call");
    assert_eq!(first_log["entry"]["run"], "R1");
    s.stop();
}

// spec: FS-PROTO-26
#[test]
fn fs_proto_26_read_sends_no_event_while_the_log_grows() {
    let p = lend();
    let host = Busy {
        inner: TestHost::new(p.path()),
        entries: 20,
        finding: None,
        secret_entry: false,
        pause: None,
    };
    let s = listen(Arc::new(host), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    for (m, params) in [
        ("ir.read", json!({"id": "lend.loans"})),
        ("workspace.state", json!({})),
        ("inbox.list", json!({})),
    ] {
        let a = c.call(m, params);
        assert!(a.get("result").is_some(), "{m}: {a}");
    }
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(c.events(), Vec::<Value>::new());
    s.stop();
}

// spec: FS-PROTO-25, FS-PROTO-26, FS-GATE-07
#[test]
fn fs_proto_25_finding_events_follow_the_record() {
    let p = lend();
    let s = listen(
        Arc::new(Busy {
            inner: TestHost::new(p.path()),
            entries: 0,
            finding: Some(record("open")),
            secret_entry: false,
            pause: None,
        }),
        options(),
    )
    .unwrap();
    let mut c = Client::hello(&s.socket);
    assert!(layout(&mut c, 1).get("result").is_some());
    std::thread::sleep(Duration::from_millis(200));
    let events = c.events();
    let k = kinds(&events);
    let finding = events.iter().find(|e| e["type"] == "finding").unwrap();
    assert_eq!(finding["gate"], "G2");
    assert_eq!(finding["subject"], "lend.loans");
    assert_eq!(finding["id"], "FI-01900000-0000-7000-8000-0000000000a1");
    assert_eq!(finding["key"], "g2.rule:TR-1:dueBadge");
    assert_eq!(finding["severity"], "blocking");
    assert_eq!(finding["status"], "open");
    // Recorded during the call: before `workspace`.
    let f = k.iter().position(|t| t == "finding").unwrap();
    let w = k.iter().position(|t| t == "workspace").unwrap();
    assert!(f < w, "{k:?}");
    assert_eq!(k.iter().filter(|t| *t == "finding").count(), 1);
    s.stop();

    // The same record written again changes no finding: no event; a new state is one event.
    let s = listen(
        Arc::new(Busy {
            inner: TestHost::new(p.path()),
            entries: 0,
            finding: Some(record("toChange")),
            secret_entry: false,
            pause: None,
        }),
        options(),
    )
    .unwrap();
    let mut c = Client::hello(&s.socket);
    assert!(layout(&mut c, 2).get("result").is_some());
    std::thread::sleep(Duration::from_millis(200));
    let found: Vec<Value> = c
        .events()
        .into_iter()
        .filter(|e| e["type"] == "finding")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["status"], "toChange");
    s.stop();
}

// spec: FS-PROTO-26, FS-PROTO-25
#[test]
fn fs_proto_26_finding_is_sent_when_it_is_raised() {
    let p = lend();
    let gate = p.path().join("go-on");
    let s = listen(
        Arc::new(Busy {
            inner: TestHost::new(p.path()),
            entries: 0,
            finding: Some(record("open")),
            secret_entry: false,
            pause: Some(gate.clone()),
        }),
        options(),
    )
    .unwrap();
    let mut c = Client::hello(&s.socket);
    let d = c.call("ir.diagram", json!({"diagram": "lend.loans#navigation"}));
    let node = d["result"]["nodes"][0]["id"].as_str().unwrap().to_owned();
    let id = c.send(
        "diagram.layout",
        json!({"diagram": "lend.loans#navigation", "positions": {node: {"x": 1, "y": 1}}}),
    );
    // The write is still running, held after it wrote its findings record: the finding is sent.
    let mut seen = false;
    for _ in 0..500 {
        if c.events().iter().any(|e| e["type"] == "finding") {
            seen = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(seen, "no finding while the write ran: {:?}", c.events());
    let k = kinds(&c.events());
    assert_eq!(k.first().map(String::as_str), Some("stage"), "{k:?}");
    assert_eq!(k.iter().filter(|t| *t == "stage").count(), 1, "{k:?}");
    assert!(!k.contains(&"workspace".to_owned()), "{k:?}");
    assert!(c.answers.lock().unwrap().get(&id.to_string()).is_none());
    std::fs::write(&gate, b"").unwrap();
    assert!(c.answer(&id).get("result").is_some());
    std::thread::sleep(Duration::from_millis(200));
    // Sent once: the events after the call leave it out; then workspace and stage finished.
    let events = c.events();
    let k = kinds(&events);
    assert_eq!(k.iter().filter(|t| *t == "finding").count(), 1, "{k:?}");
    let f = k.iter().position(|t| t == "finding").unwrap();
    let w = k.iter().position(|t| t == "workspace").unwrap();
    assert!(f < w, "{k:?}");
    assert_eq!(k.last().map(String::as_str), Some("stage"));
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1), "{seqs:?}");
    s.stop();
}

// spec: FS-PROTO-29, FS-PROTO-25
#[test]
fn fs_proto_29_secret_in_a_log_entry_is_withheld() {
    let p = lend();
    let mut inner = TestHost::new(p.path());
    inner.secrets = vec!["s3cret-token-value".to_owned()];
    let s = listen(
        Arc::new(Busy {
            inner,
            entries: 5,
            finding: None,
            secret_entry: true,
            pause: None,
        }),
        options(),
    )
    .unwrap();
    let mut c = Client::hello(&s.socket);
    assert!(layout(&mut c, 1).get("result").is_some());
    std::thread::sleep(Duration::from_millis(200));
    let events = c.events();
    assert!(
        !serde_json::to_string(&events)
            .unwrap()
            .contains("s3cret-token-value")
    );
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "log" && e["entry"]["withheld"] == "log")
    );
    // The other entries still arrive.
    assert_eq!(
        events
            .iter()
            .filter(|e| e["type"] == "log" && e["entry"].get("withheld").is_none())
            .count(),
        4
    );
    s.stop();
}

// spec: FS-PROTO-28, FS-PROTO-26
#[test]
fn fs_proto_28_slow_reader_gets_merged_run_log() {
    let p = lend();
    let s = listen(
        Arc::new(Busy {
            inner: TestHost::new(p.path()),
            entries: 1000,
            finding: None,
            secret_entry: false,
            pause: None,
        }),
        options(),
    )
    .unwrap();
    // A raw connection that says hello and then reads nothing until the write has ended.
    let mut slow = std::os::unix::net::UnixStream::connect(&s.socket).unwrap();
    writeln!(
        slow,
        "{}",
        json!({"jsonrpc": "2.0", "id": 1, "method": "rpc.hello", "params": {"protocol": "1.0.0", "client": {"name": "slow", "version": "1"}}})
    )
    .unwrap();
    let mut writer = Client::hello(&s.socket);
    assert!(layout(&mut writer, 1).get("result").is_some());
    std::thread::sleep(Duration::from_millis(300));
    slow.set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    let mut events = Vec::new();
    for line in BufReader::new(slow).lines() {
        let Ok(line) = line else { break };
        let v: Value = serde_json::from_str(&line).unwrap();
        if v["method"] == "event" {
            events.push(v["params"].clone());
        }
    }
    let k = kinds(&events);
    for t in ["stage", "workspace"] {
        assert!(k.contains(&t.to_owned()), "{t}: {k:?}");
    }
    assert_eq!(k.iter().filter(|t| *t == "stage").count(), 2);
    let logs: u64 = events
        .iter()
        .filter(|e| e["type"] == "log")
        .map(|e| e["merged"].as_u64().unwrap_or(1))
        .sum();
    assert_eq!(logs, 1000);
    let last = events
        .iter()
        .rev()
        .find(|e| e["type"] == "progress")
        .unwrap();
    assert_eq!(last["done"], 1000);
    assert!(events.len() < 2000, "nothing was merged: {}", events.len());
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]));
    s.stop();
}

/// `git` in `dir` with a fixed identity.
fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "Ada")
        .env("GIT_AUTHOR_EMAIL", "ada@example.com")
        .env("GIT_COMMITTER_NAME", "Ada")
        .env("GIT_COMMITTER_EMAIL", "ada@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

const FLOW: &str = "CH-01900000-0000-7000-8000-00000000f10e";

fn flow_record(state: &str, worktree: Option<&str>) -> sherpa_engine::flow::FlowRecord {
    let mut v = json!({
        "sherpa": "1.0", "record": "flow", "id": FLOW, "title": "Rename a field",
        "kind": "code", "entry": "diff", "opened": NOW, "author": AUTHOR,
        "state": state, "brief": "lend",
    });
    if let Some(w) = worktree {
        v["worktree"] = json!(w);
    }
    serde_json::from_value(v).unwrap()
}

/// Lend in git, with a worktree at `<tmp>/wt` on `flow/<id>` holding the flow, and the main
/// tree holding its stub `elsewhere` naming `stub_names` (the worktree unless given).
fn with_worktree(stub_names: Option<&Path>) -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
    let p = lend();
    std::fs::create_dir_all(p.path().join(".sherpa")).unwrap();
    git(p.path(), &["init", "-q"]);
    git(p.path(), &["add", "-A"]);
    git(p.path(), &["commit", "-q", "-m", "lend"]);
    let outside = tempfile::tempdir().unwrap();
    let wt = outside.path().join("wt");
    let branch = format!("flow/{FLOW}");
    git(
        p.path(),
        &["worktree", "add", "-q", "-b", &branch, wt.to_str().unwrap()],
    );
    let wt = wt.canonicalize().unwrap();
    sherpa_engine::flow::write(&wt, &flow_record("open", None)).unwrap();
    let named = stub_names.map_or_else(|| wt.clone(), Path::to_path_buf);
    sherpa_engine::flow::write(
        p.path(),
        &flow_record("elsewhere", Some(named.to_str().unwrap())),
    )
    .unwrap();
    (p, outside, wt)
}

// spec: FS-FLOW-62, FS-FLOW-61, FS-PROTO-19
#[test]
fn fs_flow_62_one_server_serves_the_worktree_flow() {
    let (p, _outside, wt) = with_worktree(None);
    // The worktree's own draft differs from the main tree's.
    let s = listen(Arc::new(TestHost::new(p.path())), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    let main = c.call("ir.read", json!({"id": "lend.loans"}));
    let rel = main["result"]["path"].as_str().unwrap().to_owned();
    let mut text = std::fs::read_to_string(wt.join(&rel)).unwrap();
    text.push_str("# the worktree's draft\n");
    std::fs::write(wt.join(&rel), &text).unwrap();
    s.stop();
    let s = listen(Arc::new(TestHost::new(p.path())), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    // A flow method resolves the flow by its ID and reads the worktree's record.
    let shown = c.call("flow.show", json!({"id": FLOW}));
    assert_eq!(shown["result"]["record"]["state"], "open", "{shown}");
    // A scoped read reads the worktree.
    let read = c.call("ir.read", json!({"id": "lend.loans", "flow": FLOW}));
    assert_eq!(read["result"]["text"], json!(text), "{read}");
    let main = c.call("ir.read", json!({"id": "lend.loans"}));
    assert_ne!(main["result"]["text"], json!(text));
    // A scoped write lands in the worktree; the main tree is unchanged; events carry the flow.
    let before_main = snapshot(p.path());
    let d = c.call(
        "ir.diagram",
        json!({"diagram": "lend.loans#navigation", "flow": FLOW}),
    );
    let node = d["result"]["nodes"][0]["id"].as_str().unwrap().to_owned();
    let a = c.call(
        "diagram.layout",
        json!({"diagram": "lend.loans#navigation", "positions": {node: {"x": 3, "y": 4}}, "flow": FLOW}),
    );
    assert!(a.get("result").is_some(), "{a}");
    let changed: Vec<PathBuf> = snapshot(p.path())
        .into_iter()
        .filter(|(k, v)| before_main.get(k) != Some(v))
        .map(|(k, _)| k)
        .filter(|k| !k.starts_with(".sherpa/run") && !k.starts_with(".git"))
        .collect();
    assert_eq!(changed, Vec::<PathBuf>::new());
    std::thread::sleep(Duration::from_millis(200));
    let events = c.events();
    let ws = events
        .iter()
        .find(|e| e["type"] == "workspace")
        .unwrap_or_else(|| panic!("{events:?}"));
    assert_eq!(ws["flow"], FLOW);
    let paths: Vec<&str> = ws["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["path"].as_str().unwrap())
        .collect();
    assert!(paths.iter().all(|p| !p.starts_with('/')), "{paths:?}");
    assert!(paths.iter().all(|p| wt.join(p).exists()), "{paths:?}");
    s.stop();
}

// spec: FS-FLOW-62
#[test]
fn fs_flow_62_foreign_folder_is_refused() {
    let foreign = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(foreign.path().join(".sherpa")).unwrap();
    let (p, _outside, _wt) = with_worktree(Some(foreign.path()));
    let s = listen(Arc::new(TestHost::new(p.path())), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    for (m, params) in [
        ("flow.show", json!({"id": FLOW})),
        ("ir.read", json!({"id": "lend.loans", "flow": FLOW})),
    ] {
        let a = c.call(m, params);
        assert_eq!(a["error"]["data"]["exit"], 5, "{m}: {a}");
        assert_eq!(a["error"]["data"]["rule"], "flow/not-mine", "{m}: {a}");
    }
    s.stop();
}

// spec: FS-PROTO-19, FS-FLOW-62
#[test]
fn fs_proto_19_scope_naming_no_flow_is_refused() {
    let p = lend();
    let s = listen(Arc::new(TestHost::new(p.path())), options()).unwrap();
    let mut c = Client::hello(&s.socket);
    let a = c.call("ir.read", json!({"id": "lend.loans", "flow": FLOW}));
    assert_eq!(a["error"]["data"]["exit"], 2, "{a}");
    assert_eq!(a["error"]["data"]["rule"], "flow/unknown", "{a}");
    s.stop();
}
