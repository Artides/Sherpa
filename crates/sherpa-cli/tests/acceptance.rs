//! Acceptance tests of 14-protocol.md that need an engine-built starting state: E01's apply
//! stopped at its failpoints (FS-PROTO-06), the CLI meeting the server's write (FS-PROTO-07), the
//! standing clock of a server process (FS-PROTO-23), E04's events over the wire and after a dropped
//! connection (FS-PROTO-26, FS-PROTO-27), the frozen copy and a generated file's provenance
//! (FS-PROTO-36), and `gc` against its plan (FS-PROTO-39). Each starting state is built fresh by
//! the engine's test support in this run, a private copy per test; models are scripted, tools
//! stood in by the engine's `Lab`. Nothing reaches a model, Xcode or Gradle.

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

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use flow_support::{E04_INTENT, Flow, project_files};
use serde_json::{Value, json};
use sherpa_base::{Cancel, Hash, Timestamp};
use sherpa_engine::flow::Code;
use sherpa_engine::gate::{evaluator, g4};
use sherpa_engine::generate::run::Limits;
use sherpa_engine::interview::status::Phase;
use sherpa_engine::interview::{Act, Env, Settings, Status};
use sherpa_ir::project::Snapshot;
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_server::{Options, listen};
use support::Client;

/// A host on one of the engine's test flows, with its packs and plan for the reads that plan.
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
    fn packs(&self) -> Option<&BTreeMap<String, sherpa_pack::load::Pack>> {
        Some(&self.0.packs)
    }
    fn plan_settings(&self) -> Option<&sherpa_engine::generate::plan::Settings> {
        Some(&self.0.plan)
    }
    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        let f0 = &self.0;
        let code = Code {
            packs: &f0.packs,
            plan: &f0.plan,
            recipe_settings: BTreeMap::new(),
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

fn options() -> Options {
    Options {
        watch: Duration::from_millis(200),
        ..Options::default()
    }
}

/// A call over the wire: the exit and the result (exit 0) or the error's data.
fn call(c: &mut Client, method: &str, params: Value) -> (u8, Value) {
    let a = c.call(method, params);
    if let Some(r) = a.get("result") {
        (0, r.clone())
    } else {
        let data = &a["error"]["data"];
        let exit = u8::try_from(data["exit"].as_u64().unwrap_or_else(|| panic!("{a}"))).unwrap();
        (exit, data.clone())
    }
}

fn hash(h: &Hash) -> Value {
    serde_json::to_value(h).unwrap()
}

/// A person at the wire, driving `f` as the engine's tests drive it.
struct Person<'a> {
    c: &'a mut Client,
    f: &'a Flow,
}

impl Person<'_> {
    fn id(&self) -> String {
        self.f.id().to_string()
    }

    fn act(&mut self, m: &str, p: Value) -> (u8, Value) {
        let shown = p.to_string();
        let (exit, v) = call(self.c, m, p);
        assert!(exit == 0 || exit == 3, "{m} {shown}: exit {exit}: {v}");
        (exit, v)
    }

    fn next(&mut self) {
        let id = self.id();
        self.act("flow.next", json!({"id": id}));
    }

    /// `flow.next` until the flow waits or is done.
    fn run(&mut self) -> Status {
        for _ in 0..300 {
            let st = self.f.status();
            if st.waiting.is_some() || st.next.is_none() {
                return st;
            }
            self.next();
        }
        panic!("the flow did not settle: {:?}", self.f.status());
    }

    fn start_e04(&mut self) {
        let (exit, v) = self.act(
            "flow.start",
            json!({"kind": "spec", "ir": "lend.loans", "intent": E04_INTENT}),
        );
        let v = if exit == 0 { v } else { v["result"].clone() };
        let id = v["id"].as_str().unwrap().parse().unwrap();
        *self.f.chosen.lock().unwrap() = Some(id);
    }

    fn confirm(&mut self) {
        let st = self.f.status();
        let w = st.waiting.unwrap_or_else(|| panic!("no wait"));
        assert!(w.acts.contains(&Act::Confirm), "{w:?}");
        let id = self.id();
        self.act(
            "flow.confirm",
            json!({"id": id, "packet": hash(&w.packet.unwrap())}),
        );
    }

    /// To the packet, the green light, the apply (`Flow::to_done`).
    fn reach_done(&mut self) {
        for _ in 0..20 {
            let st = self.run();
            let Some(w) = st.waiting else {
                panic!("no wait: {st:?}");
            };
            let id = self.id();
            if w.acts.contains(&Act::GreenLight) {
                self.act(
                    "flow.greenLight",
                    json!({"id": id, "packet": hash(&w.packet.unwrap())}),
                );
                assert_eq!(self.run().phase, Phase::Done);
                return;
            }
            assert_eq!(w.acts, [Act::Decide], "{w:?}");
            let finding = w.finding.unwrap();
            let open = evaluator::open(self.f.root(), &self.f.id()).unwrap();
            let (chose, reason) = if open.iter().any(|e| e.id == finding) {
                (evaluator::YES.to_owned(), "It is intended.".to_owned())
            } else {
                ("change".to_owned(), g2_support::keyed_judge_answer())
            };
            self.act(
                "finding.decide",
                json!({"flow": id, "finding": finding.to_string(), "chose": chose, "reason": reason}),
            );
        }
        panic!("no packet: {:?}", self.f.status());
    }

    /// E04 from its start to `done`, as `fs_proto_42_e04_over_both_fronts` drives it.
    fn e04(&mut self) {
        self.start_e04();
        self.run();
        self.confirm();
        self.reach_done();
    }
}

fn e04_host() -> Arc<FlowHost> {
    Arc::new(FlowHost(Flow::after_e01(flow_support::e04_over())))
}

/// The engine's E01 end, as a host of its own (a private copy).
fn after_e01() -> Arc<FlowHost> {
    Arc::new(FlowHost(Flow::after_e01(g2_support::none())))
}

/// The answer of `method` on `c` that must succeed.
fn read(c: &mut Client, method: &str, params: Value) -> Value {
    let (exit, v) = call(c, method, params);
    assert_eq!(exit, 0, "{method}: {v}");
    v
}

/// Every instant written in `text`: an RFC 3339 UTC time.
fn instants(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 20 <= b.len() {
        let looks = b[i..i + 4].iter().all(u8::is_ascii_digit)
            && b[i + 4] == b'-'
            && b[i + 7] == b'-'
            && b[i + 10] == b'T'
            && b[i + 13] == b':';
        if looks {
            let end = b[i..]
                .iter()
                .position(|c| *c == b'Z')
                .map_or(b.len(), |z| i + z + 1);
            out.push(text[i..end].to_owned());
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

/// `sherpa serve --stdio` with `options` and `vars` set: each of `lines` sent once the answer
/// to the one before arrived (the input ending cancels queued calls, FS-PROTO-16); every
/// message it wrote, events included.
fn serve_with(cwd: &Path, options: &[&str], vars: &[(&str, &Path)], lines: &[Value]) -> Vec<Value> {
    use std::io::{BufRead as _, Write as _};
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sherpa"));
    cmd.args(["serve", "--stdio"])
        .args(options)
        .current_dir(cwd)
        .env_remove("SHERPA_RECORDING")
        .env_remove("SHERPA_NOW")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped());
    for (k, v) in vars {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut out = Vec::new();
    for l in lines {
        writeln!(input, "{l}").unwrap();
        loop {
            let mut text = String::new();
            assert_ne!(output.read_line(&mut text).unwrap(), 0, "the server ended");
            let v: Value = serde_json::from_str(&text).unwrap();
            let answered = v.get("id") == l.get("id");
            out.push(v);
            if answered {
                break;
            }
        }
    }
    drop(input);
    for text in output.lines() {
        out.push(serde_json::from_str(&text.unwrap()).unwrap());
    }
    assert!(child.wait().unwrap().success());
    out
}

/// Every regular file under `root` but `.git/`, by path (a socket is not a file).
fn files(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let e = e.unwrap();
            let path = e.path();
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if rel == ".git" {
                continue;
            }
            let kind = e.file_type().unwrap();
            if kind.is_dir() {
                stack.push(path);
            } else if kind.is_file() {
                out.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// FS-PROTO-36: the frozen copy and a generated file's provenance.
// ---------------------------------------------------------------------------------------------

// spec: FS-PROTO-36
#[test]
fn fs_proto_36_frozen_version_is_read() {
    let host = e04_host();
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut c = Client::hello(&server.socket);
    Person {
        c: &mut c,
        f: &host.0,
    }
    .e04();
    let v = read(
        &mut c,
        "ir.read",
        json!({"id": "lend.loans", "version": "0.1.0", "view": "markdown"}),
    );
    server.stop();
    let snapshot = Snapshot::read(host.root()).unwrap();
    let frozen = &snapshot.frozen["lend.loans"][&"0.1.0".parse().unwrap()];
    let working = &snapshot.working["lend.loans"];
    // E04 moved the working file on; the read is of the frozen 0.1.0 copy.
    assert_ne!(working.ir.header().version.to_string(), "0.1.0");
    assert_eq!(v["version"], "0.1.0");
    assert_eq!(v["path"], json!(frozen.path));
    assert_eq!(
        v["text"].as_str().unwrap(),
        sherpa_sem::markdown::markdown(&frozen.ir)
    );
    assert_ne!(
        v["text"].as_str().unwrap(),
        sherpa_sem::markdown::markdown(&working.ir)
    );
}

// spec: FS-PROTO-36
#[test]
fn fs_proto_36_provenance_of_a_generated_file() {
    let host = after_e01();
    let lock: Value =
        serde_json::from_slice(&std::fs::read(host.root().join(".sherpa/locks/ios.json")).unwrap())
            .unwrap();
    // The iOS loan list view: the engine's test pack writes no SwiftUI view, so the loan list's
    // screen model, the model unit of the loan list screen, stands for it (spec note, M9).
    let views: Vec<(&String, &Value)> = lock["files"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(p, e)| {
            e["ir"] == "lend.loans" && p.as_str() == "Sources/LendLoans/LoanListModel.swift"
        })
        .collect();
    assert_eq!(
        views.len(),
        1,
        "{:?}",
        lock["files"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>()
    );
    let (path, entry) = views[0];
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut c = Client::hello(&server.socket);
    let v = read(
        &mut c,
        "file.provenance",
        json!({"path": format!("generated/ios/{path}")}),
    );
    server.stop();
    let p = &v["provenance"];
    assert_eq!(p["unit"], entry["unit"], "{v}");
    assert!(
        p["unit"].as_str().unwrap().starts_with("lend.loans/"),
        "{v}"
    );
    assert_eq!(p["writer"], entry["writer"], "{v}");
    assert!(p["writer"].is_string(), "{v}");
    assert_eq!(p["ir"], "lend.loans", "{v}");
    assert_eq!(p["version"], "0.1.0", "{v}");
    assert_eq!(p["state"], "current", "{v}");
}

// ---------------------------------------------------------------------------------------------
// FS-PROTO-39: `gc` removes exactly what `gc.plan` lists.
// ---------------------------------------------------------------------------------------------

/// A host whose standing clock is 100 days after the machine's: every cache entry, log and
/// staging copy written in this run is 100 days old to it.
struct Later(Arc<FlowHost>);

impl Host for Later {
    fn root(&self) -> &Path {
        self.0.root()
    }
    fn settings(&self) -> &Settings {
        self.0.settings()
    }
    fn now(&self) -> Timestamp {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let days = i64::try_from(secs / 86_400).unwrap() + 100;
        // Civil date of a day count (Howard Hinnant's `civil_from_days`).
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        let rest = secs % 86_400;
        format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
            rest / 3600,
            rest % 3600 / 60,
            rest % 60
        )
        .parse()
        .unwrap()
    }
    fn author(&self) -> String {
        self.0.author()
    }
    fn home(&self) -> Option<&Path> {
        None
    }
    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        self.0.with_env(cancel, f)
    }
}

// spec: FS-PROTO-39
#[test]
fn fs_proto_39_plan_equals_what_gc_removes() {
    // Lend after E01 and then E04 (the flows E01–E09 leave the same kinds of machine files).
    let host = e04_host();
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut c = Client::hello(&server.socket);
    Person {
        c: &mut c,
        f: &host.0,
    }
    .e04();
    server.stop();
    let later = Arc::new(Later(Arc::clone(&host)));
    let server = listen(Arc::clone(&later) as Arc<dyn Host>, options()).unwrap();
    let mut c = Client::hello(&server.socket);
    let plan = read(&mut c, "gc.plan", json!({}));
    let listed: Vec<String> = plan["remove"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["path"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        listed.iter().any(|p| p.starts_with(".sherpa/cache/")),
        "nothing of the cache is listed: {plan}"
    );
    let before = all_files(host.root());
    let gone = read(&mut c, "gc", json!({}));
    server.stop();
    let removed: Vec<String> = gone["removed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(removed, listed);
    // Exactly those paths went; every other file is as it was.
    let after = all_files(host.root());
    let under = |k: &str| {
        listed
            .iter()
            .any(|p| k == p || k.starts_with(&format!("{p}/")))
    };
    let mut want = before;
    want.retain(|k, _| !under(k) && !k.starts_with(".sherpa/run/"));
    let mut got = after;
    got.retain(|k, _| !k.starts_with(".sherpa/run/"));
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        want.keys().collect::<Vec<_>>()
    );
    assert!(got == want, "a file not listed changed");
    for p in &listed {
        assert!(!host.root().join(p).exists(), "{p} is still there");
    }
}

/// Every file under `root`, machine folders included, but `.git/`.
fn all_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    files(root)
}

// ---------------------------------------------------------------------------------------------
// FS-PROTO-06, FS-PROTO-07: reads during E01's apply, the CLI meeting the server's write.
// ---------------------------------------------------------------------------------------------

/// E01 at its green light, given: the next step is the apply.
fn at_apply() -> Arc<FlowHost> {
    let f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    Arc::new(FlowHost(f))
}

// spec: FS-PROTO-06
#[test]
fn fs_proto_06_read_during_apply_is_before_or_pending() {
    let host = at_apply();
    let id = host.0.id().to_string();
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut c = Client::hello(&server.socket);
    let status = json!({"id": id});
    let before_status = read(&mut c, "flow.status", status.clone());
    let before_state = read(&mut c, "workspace.state", json!({}));
    assert_eq!(before_state["applyPending"], false);
    assert!(before_status.get("applyPending").is_none());
    host.0.w.kill.every_site();
    let mut stops = 0;
    let mut pending_seen = 0;
    let done = loop {
        assert!(stops < 100, "the apply never ended");
        let (exit, v) = call(&mut c, "flow.next", status.clone());
        if exit == 1 && v["rule"] == "write/killed" {
            stops += 1;
            let st = read(&mut c, "flow.status", status.clone());
            let state = read(&mut c, "workspace.state", json!({}));
            let pending = state["applyPending"] == true;
            pending_seen += usize::from(pending);
            // Both reads agree on the pending apply…
            assert_eq!(st.get("applyPending").is_some(), pending, "{st}");
            // …and, that aside, each answers the state before the apply.
            let mut st = st;
            st.as_object_mut().unwrap().remove("applyPending");
            assert_eq!(st, before_status, "flow.status at stop {stops}");
            let mut state = state;
            state["applyPending"] = json!(false);
            assert_eq!(state, before_state, "workspace.state at stop {stops}");
            continue;
        }
        assert!(exit == 0 || exit == 3, "exit {exit}: {v}");
        break v;
    };
    host.0.w.kill.off();
    server.stop();
    let points: BTreeSet<String> = host
        .0
        .w
        .kill
        .stopped()
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    for p in ["apply.copy", "apply.checked", "apply.journal"] {
        assert!(points.contains(p), "{p} never stopped: {points:?}");
    }
    assert!(pending_seen > 0, "no stop left an apply pending");
    assert_eq!(host.0.status().phase, Phase::Done, "{done}");
}

/// E01 run to its staging step that builds (e2e.rs's `at_staging`).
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

/// `method` through the command line, in this process, on `host`: operands in the table's
/// order, every other parameter an option.
fn line(host: &Arc<FlowHost>, method: &str, params: &Value) -> (u8, Value) {
    let m = sherpa_protocol::table::method(method).unwrap();
    let mut args = m.command();
    let ps = m.params();
    let operands: Vec<&sherpa_protocol::table::Param> = ps.iter().filter(|p| p.operand).collect();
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
    let h = Arc::clone(host);
    let make = move |_: &Path, _: &Globals| -> Result<Arc<dyn Host>, String> {
        Ok(Arc::clone(&h) as Arc<dyn Host>)
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = sherpa_cli::run(
        &args,
        host.root(),
        &make,
        &Cancel::new(),
        &mut out,
        &mut err,
    );
    let text = String::from_utf8(out).unwrap();
    let value = serde_json::from_str(&text)
        .unwrap_or_else(|_| panic!("{args:?}: {text}{}", String::from_utf8_lossy(&err)));
    (exit, value)
}

/// The project's files but the server's description, which lives only while it runs.
fn kept(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut f = project_files(root);
    f.retain(|k, _| !k.starts_with(".sherpa/run/"));
    f
}

// spec: FS-PROTO-07
#[test]
fn fs_proto_07_cli_write_during_server_write_is_locked() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *host.0.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut client = Client::hello(&server.socket);
    // The server runs E01's `flow.next`, paused in its build…
    let first = client.send("flow.next", json!({"id": flow}));
    reached.recv_timeout(Duration::from_secs(120)).unwrap();
    let before = kept(host.root());
    // …so the CLI's `flow answer` does not wait: exit 4, naming the server's call.
    let (exit, v) = line(&host, "flow.answer", &json!({"id": flow, "text": "yes"}));
    let after = kept(host.root());
    go.send(()).unwrap();
    let ran = client.answer(&first);
    server.stop();
    assert_eq!(exit, 4, "{v}");
    assert_eq!(v["rule"], "write/locked", "{v}");
    let doing = v["params"]["doing"].as_str().unwrap();
    assert!(doing.starts_with("flow.next"), "{v}");
    assert!(after == before, "the refused write changed the project");
    assert!(
        ran.get("result").is_some() || ran["error"]["data"]["exit"] == 3,
        "{ran}"
    );
    // The project shows only the server's changes: it is the end of the same step run alone.
    let alone = at_staging();
    let server = listen(Arc::clone(&alone) as Arc<dyn Host>, options()).unwrap();
    let mut c = Client::hello(&server.socket);
    c.call("flow.next", json!({"id": flow}));
    server.stop();
    let (got, want) = (kept(host.root()), kept(alone.root()));
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        want.keys().collect::<Vec<_>>()
    );
    for (k, v) in &want {
        assert!(got[k] == *v, "{k} differs");
    }
}

// ---------------------------------------------------------------------------------------------
// FS-PROTO-26, FS-PROTO-27: E04's events, and a dropped connection during E04.
// ---------------------------------------------------------------------------------------------

/// An event with its seq, its epoch and every time removed.
fn without_seqs_and_times(e: &Value) -> Value {
    fn strip(v: &mut Value) {
        match v {
            Value::Object(o) => {
                for k in ["at", "time", "started", "ended"] {
                    if o.get(k)
                        .is_some_and(|t| t.as_str().is_some_and(|t| t.parse::<Timestamp>().is_ok()))
                    {
                        o.remove(k);
                    }
                }
                o.values_mut().for_each(strip);
            }
            Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut e = e.clone();
    let o = e.as_object_mut().unwrap();
    o.remove("seq");
    o.remove("epoch");
    strip(&mut e);
    e
}

// spec: FS-PROTO-26
#[test]
fn fs_proto_26_e04_event_sequence() {
    let host = e04_host();
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    let mut c = Client::hello(&server.socket);
    Person {
        c: &mut c,
        f: &host.0,
    }
    .e04();
    std::thread::sleep(Duration::from_millis(300));
    let events = c.events();
    server.stop();
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert_eq!(seqs, (1..=seqs.len() as u64).collect::<Vec<_>>());
    let got: Vec<Value> = events.iter().map(without_seqs_and_times).collect();
    let text = format!("{}\n", serde_json::to_string_pretty(&got).unwrap());
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/e04_events.json");
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "rerun with SHERPA_BLESS=1 and review"
    );
}

impl Person<'_> {
    /// One write, as the flow's state asks: the step, or the act its wait asks for.
    fn advance(&mut self) {
        let st = self.f.status();
        let Some(w) = st.waiting else {
            self.next();
            return;
        };
        let id = self.id();
        if w.acts.contains(&Act::Confirm) {
            self.confirm();
        } else if w.acts.contains(&Act::GreenLight) {
            self.act(
                "flow.greenLight",
                json!({"id": id, "packet": hash(&w.packet.unwrap())}),
            );
        } else {
            assert_eq!(w.acts, [Act::Decide], "{w:?}");
            let finding = w.finding.unwrap();
            let open = evaluator::open(self.f.root(), &self.f.id()).unwrap();
            let (chose, reason) = if open.iter().any(|e| e.id == finding) {
                (evaluator::YES.to_owned(), "It is intended.".to_owned())
            } else {
                ("change".to_owned(), g2_support::keyed_judge_answer())
            };
            self.act(
                "finding.decide",
                json!({"flow": id, "finding": finding.to_string(), "chose": chose, "reason": reason}),
            );
        }
    }

    /// Writes as [`Person::advance`] until the flow is done.
    fn finish(&mut self) {
        for _ in 0..300 {
            if self.f.status().phase == Phase::Done {
                return;
            }
            self.advance();
        }
        panic!("the flow did not end: {:?}", self.f.status());
    }
}

// spec: FS-PROTO-27
#[test]
fn fs_proto_27_dropped_connection_misses_nothing() {
    let host = e04_host();
    let server = listen(Arc::clone(&host) as Arc<dyn Host>, options()).unwrap();
    // The client connected throughout.
    let mut a = Client::hello(&server.socket);
    let epoch = a.call(
        "rpc.hello",
        json!({"protocol": "1.0.0", "client": {"name": "a", "version": "1"}}),
    )["result"]["epoch"]
        .clone();
    let mut p = Person {
        c: &mut a,
        f: &host.0,
    };
    p.start_e04();
    p.advance();
    // The other reads `workspace.state` during E04, at the last seq it has seen…
    let mut b = Client::hello(&server.socket);
    let state = b.call("workspace.state", json!({}));
    assert!(state.get("result").is_some(), "{state}");
    let hello = b.call(
        "rpc.hello",
        json!({"protocol": "1.0.0", "client": {"name": "b", "version": "1"}}),
    );
    let seq = b
        .events()
        .iter()
        .map(|e| e["seq"].as_u64().unwrap())
        .chain([hello["result"]["seq"].as_u64().unwrap()])
        .max()
        .unwrap();
    assert!(seq > 0, "no event before the drop");
    // …and is dropped for three steps.
    b.close();
    for _ in 0..3 {
        p.advance();
    }
    let mut again = Client::connect(&server.socket);
    again.call(
        "rpc.hello",
        json!({"protocol": "1.0.0", "client": {"name": "b", "version": "1"}}),
    );
    let since = again.call("rpc.since", json!({"epoch": epoch, "seq": seq}));
    assert_eq!(since["result"]["gap"], false, "{since}");
    // E04 goes on to its end with both connected.
    p.finish();
    std::thread::sleep(Duration::from_millis(300));
    let want: Vec<Value> = a
        .events()
        .into_iter()
        .filter(|e| e["seq"].as_u64().unwrap() > seq)
        .collect();
    let got = again.events();
    server.stop();
    assert!(want.len() > 3, "{want:?}");
    assert_eq!(got, want);
}

// ---------------------------------------------------------------------------------------------
// FS-PROTO-23: a server process's standing clock.
// ---------------------------------------------------------------------------------------------

const STANDING: &str = "2026-12-24T10:00:00.000Z";

/// A model configuration with providers and tiers, for a recording to answer through.
const MODELS: &str = "sherpa: \"1.0\"
targets:
  ios: {}
  android: {}
providers:
  sub: {kind: claude-code}
models:
  m-big: {inputPerMTok: 4, outputPerMTok: 20}
  m-mid: {inputPerMTok: 2, outputPerMTok: 10}
  m-small: {inputPerMTok: 1, outputPerMTok: 5}
tiers:
  top: {provider: sub, model: m-big, effort: high}
  balanced: {provider: sub, model: m-mid, effort: medium}
  low: {provider: sub, model: m-small, effort: low}
";

fn rpc(id: u64, method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

// spec: FS-PROTO-23
#[test]
fn fs_proto_23_standing_clock_applies_to_calls() {
    // Lend after E01 (a private copy), served by the `sherpa` binary with `--now` and a model
    // recording holding E04's scenario writer: E04 runs through it as far as the recording
    // answers (its G2 judges and code writers are M10's recordings).
    let host = after_e01();
    let root = host.root();
    std::fs::write(root.join(".sherpa/config.yaml"), MODELS).unwrap();
    let recording = tempfile::tempdir().unwrap();
    let models = recording.path().join("models.json");
    let answers = json!({"answers": [{
        "label": "scenario.write:lend.loans:*",
        "output": {"scenarios": [flow_support::e04_scenario()]},
        "repeat": true,
    }]});
    std::fs::write(&models, answers.to_string()).unwrap();
    let vars = [
        ("SHERPA_RECORDING", models.as_path()),
        ("SHERPA_SEED", Path::new("7")),
    ];
    let before = files(root);
    let hello = rpc(
        1,
        "rpc.hello",
        &json!({"protocol": "1.0.0", "client": {"name": "test", "version": "1"}}),
    );
    let start = rpc(
        2,
        "flow.start",
        &json!({"kind": "spec", "ir": "lend.loans", "intent": E04_INTENT}),
    );
    let got = serve_with(root, &["--now", STANDING], &vars, &[hello.clone(), start]);
    let started = got
        .iter()
        .find(|a| a["id"] == 2)
        .unwrap_or_else(|| panic!("{:?}", got.last()));
    let flow = started["result"]["id"]
        .as_str()
        .or_else(|| started["error"]["data"]["result"]["id"].as_str())
        .unwrap_or_else(|| panic!("{started}"))
        .to_owned();
    // E04's intent step, its scenarios packet confirmed, then its steps, through other
    // processes of the same server options, until a model the recording does not hold is wanted.
    let got = serve_with(
        root,
        &["--now", STANDING],
        &vars,
        &[hello.clone(), rpc(3, "flow.next", &json!({"id": flow}))],
    );
    // The intent step: the scenario writer answers from the recording, and the flow waits on
    // its scenarios packet (exit 3).
    let step = got.iter().find(|a| a["id"] == 3).unwrap();
    assert_eq!(step["error"]["data"]["exit"], 3, "{step}");
    let packet = step["error"]["data"]["result"]["waiting"]["packet"].clone();
    assert!(
        packet.is_string(),
        "E04 does not wait on its scenarios: {step}"
    );
    let mut lines = vec![
        hello,
        rpc(4, "flow.confirm", &json!({"id": flow, "packet": packet})),
    ];
    lines.push(rpc(10, "flow.next", &json!({"id": flow})));
    let got = serve_with(root, &["--now", STANDING], &vars, &lines);
    let confirmed = got.iter().find(|a| a["id"] == 4).unwrap();
    assert!(
        confirmed.get("result").is_some() || confirmed["error"]["data"]["exit"] == 3,
        "{confirmed}"
    );
    // G2's judges are the first model calls the recording does not hold: the boundary of what
    // runs without M10's recordings.
    let g2 = got.iter().find(|a| a["id"] == 10).unwrap();
    assert_eq!(g2["error"]["data"]["rule"], "model/unrecorded", "{g2}");
    let after = files(root);
    // The instants the model's recorded answer holds are the scenario's data, carried into the
    // IR and the call cache as given, and an instant the project held before is its data,
    // carried into the files written from it (the IR, its views); every other instant is one
    // the engine wrote.
    let data: BTreeSet<String> = instants(&answers.to_string()).into_iter().collect();
    let held: BTreeSet<String> = before
        .values()
        .flat_map(|b| instants(&String::from_utf8_lossy(b)))
        .collect();
    let mut written = 0;
    for (path, bytes) in &after {
        if before.get(path) == Some(bytes) || path.starts_with(".sherpa/run/") {
            continue;
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            continue;
        };
        for t in instants(text)
            .into_iter()
            .filter(|t| !data.contains(t) && !held.contains(t))
        {
            written += 1;
            let at: Timestamp = t.parse().unwrap_or_else(|_| panic!("{path}: {t}"));
            assert_eq!(at.to_string(), "2026-12-24T10:00:00Z", "{path}: {t}");
        }
    }
    assert!(written > 0, "no time was written");
}
