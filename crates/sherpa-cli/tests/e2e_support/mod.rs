//! The two fronts on the engine's test flows, shared by the end-to-end tests (14-protocol.md
//! FS-PROTO-42): a host on one of the engine's flows, the command line run in this process and
//! the server over its socket, the person at a front (every act and step a protocol call), and
//! one scenario run through both fronts and compared. Nothing reaches a model, Xcode or Gradle.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use sherpa_base::{Cancel, Hash, RecordId, Timestamp};
use sherpa_brief::model::LinkKind;
use sherpa_engine::flow::{self, Code};
use sherpa_engine::gate::{evaluator, g4};
use sherpa_engine::generate::run::Limits;
use sherpa_engine::interview::status::{Next, Phase};
use sherpa_engine::interview::{Act, Env, Settings, Status, propose};
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_server::{Options, listen};
use sherpa_testkit::developer::{OnBanner, Plan, Script, Then as PlanThen};

use crate::flow_support::{Flow, project_files};
use crate::g2_support::keyed_judge_answer;
use crate::interview_support::{self, AUTHOR};
use crate::support::Client;
use crate::write_support;

// ---------------------------------------------------------------------------------------------
// The two fronts on the engine's test flows.
// ---------------------------------------------------------------------------------------------

/// A host on one of the engine's test flows: its world (models scripted, IDs seeded, the step
/// clock), its packs, its `Lab` and its writer; the call's own cancel signal reaches the code side.
pub struct FlowHost(pub Flow);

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
        AUTHOR.to_owned()
    }
    fn home(&self) -> Option<&Path> {
        None
    }
    fn env_vars(&self) -> BTreeMap<String, String> {
        self.0.vars.lock().unwrap().clone()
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

/// One front: a method with its parameters in, the exit and the JSON out.
pub trait Front {
    fn call(&mut self, method: &str, params: Value) -> (u8, Value);
}

/// The server, over one connection.
pub struct Wire(pub Client);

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

/// The command line, run in this process on the same host type: operands in the table's order,
/// every other parameter an option, a list one comma-joined option.
pub struct Line {
    pub host: Arc<FlowHost>,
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
                Value::Array(items) => args.push(
                    items
                        .iter()
                        .map(|i| i.as_str().unwrap())
                        .collect::<Vec<_>>()
                        .join(","),
                ),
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

pub fn options() -> Options {
    Options {
        watch: Duration::from_millis(200),
        ..Options::default()
    }
}

/// The value a call produced: the result of exit 0, the `result` of the data otherwise.
pub fn produced(exit: u8, v: &Value) -> Value {
    if exit == 0 {
        v.clone()
    } else {
        v["result"].clone()
    }
}

pub fn hash(h: &Hash) -> Value {
    serde_json::to_value(h).unwrap()
}

// ---------------------------------------------------------------------------------------------
// The person at a front: the engine tests' developer, every act and step a protocol call.
// ---------------------------------------------------------------------------------------------

/// A front driven as the engine's tests drive the engine, with the calls it took.
pub struct Dev<'a> {
    pub front: &'a mut dyn Front,
    pub f: &'a Flow,
    pub calls: Vec<(String, u8)>,
    /// Failpoints stop acts and steps: an exit 1 `write/killed` is taken as the engine's tests
    /// take `InterviewError::Killed`.
    pub killing: bool,
    /// The key every act is given with (13 FS-REL-17), when the project signs.
    pub key: Option<String>,
}

impl<'a> Dev<'a> {
    pub fn new(front: &'a mut dyn Front, f: &'a Flow) -> Self {
        Self {
            front,
            f,
            calls: Vec::new(),
            killing: false,
            key: None,
        }
    }

    pub fn call(&mut self, m: &str, mut p: Value) -> (u8, Value) {
        if let Some(key) = &self.key
            && sherpa_protocol::table::method(m).is_some_and(|x| x.act)
        {
            p["key"] = json!(key);
        }
        let (exit, v) = self.front.call(m, p);
        self.calls.push((m.to_owned(), exit));
        (exit, v)
    }

    /// Whether `exit` and `v` are a failpoint's stop.
    pub fn killed(&self, exit: u8, v: &Value) -> bool {
        self.killing && exit == 1 && v["rule"] == "write/killed"
    }

    /// An act or step that must succeed (exit 0, or 3 when a person is asked next), or stop at a
    /// failpoint when failpoints are on.
    pub fn act(&mut self, m: &str, p: Value) -> (u8, Value) {
        let shown = p.to_string();
        let (exit, v) = self.call(m, p);
        assert!(
            exit == 0 || exit == 3 || self.killed(exit, &v),
            "{m} {shown}: exit {exit}: {v}"
        );
        (exit, v)
    }

    pub fn id(&self) -> String {
        self.f.id().to_string()
    }

    /// `flow.start`; the flow the helpers drive from then on.
    pub fn start(&mut self, params: Value) -> Result<RecordId, Value> {
        let shown = params.to_string();
        let (exit, v) = self.call("flow.start", params);
        if exit != 0 && exit != 3 {
            assert!(
                self.killed(exit, &v),
                "flow.start {shown}: exit {exit}: {v}"
            );
            return Err(v);
        }
        let id: RecordId = produced(exit, &v)["id"].as_str().unwrap().parse().unwrap();
        *self.f.chosen.lock().unwrap() = Some(id);
        Ok(id)
    }

    /// `flow.status` through the front: the driver reads its waits there (16-reference-app.md
    /// FS-APP-51). The front's status is the engine's, with the flow's own fields beside it.
    pub fn status(&mut self) -> Status {
        let id = self.id();
        let (exit, v) = self.call("flow.status", json!({"id": id}));
        assert_eq!(exit, 0, "flow.status: {v}");
        let st = self.f.status();
        let mut seen = v;
        if let Value::Object(o) = &mut seen {
            for k in [
                "flow",
                "kind",
                "entry",
                "title",
                "flowState",
                "applyPending",
            ] {
                o.remove(k);
            }
        }
        assert_eq!(
            seen,
            serde_json::to_value(&st).unwrap(),
            "flow.status is not the engine's status"
        );
        st
    }

    pub fn next(&mut self) -> (u8, Value) {
        let id = self.id();
        self.act("flow.next", json!({"id": id}))
    }

    /// `flow.next` until the flow waits or is done (`Flow::run`).
    pub fn run(&mut self) -> Status {
        for _ in 0..300 {
            let st = self.status();
            if st.waiting.is_some() || st.next.is_none() {
                return st;
            }
            self.next();
        }
        panic!("the flow did not settle: {:?}", self.f.status());
    }

    /// `finding.decide` on the question waiting (`Flow::decide`).
    pub fn decide(&mut self, chose: &str, reason: &str) {
        let st = self.status();
        let w = st.waiting.unwrap_or_else(|| panic!("no wait"));
        assert_eq!(w.acts, [Act::Decide], "{w:?}");
        let id = self.id();
        self.act(
            "finding.decide",
            json!({"flow": id, "finding": w.finding.unwrap().to_string(), "chose": chose, "reason": reason}),
        );
    }

    /// A G2 judge's or the evaluator's question answered as the engine's tests answer it.
    pub fn decide_as_tests(&mut self, finding: Option<RecordId>) {
        let open = evaluator::open(self.f.root(), &self.f.id()).unwrap();
        if open.iter().any(|e| Some(e.id) == finding) {
            self.decide(evaluator::YES, "It is intended.");
        } else {
            self.decide("change", &keyed_judge_answer());
        }
    }

    /// To the staged green-light packet (`Flow::to_packet`).
    pub fn reach_packet(&mut self) -> Hash {
        for _ in 0..20 {
            let st = self.run();
            let Some(w) = st.waiting else {
                panic!("no wait: {st:?}");
            };
            if w.acts.contains(&Act::GreenLight) {
                return w.packet.unwrap();
            }
            assert_eq!(w.acts, [Act::Decide], "{w:?}");
            self.decide_as_tests(w.finding);
        }
        panic!("no packet: {:?}", self.f.status());
    }

    pub fn green_light(&mut self, packet: &Hash) {
        let id = self.id();
        self.act("flow.greenLight", json!({"id": id, "packet": hash(packet)}));
    }

    /// The packet, the one green light, the apply (`Flow::to_done`).
    pub fn reach_done(&mut self) -> Hash {
        let packet = self.reach_packet();
        self.green_light(&packet);
        let st = self.run();
        assert_eq!(st.phase, Phase::Done, "{st:?}");
        packet
    }

    /// `flow.confirm` on the scenarios packet waiting (`Flow::confirm`).
    pub fn confirm(&mut self) -> Hash {
        let st = self.status();
        let w = st.waiting.unwrap_or_else(|| panic!("no wait"));
        assert!(w.acts.contains(&Act::Confirm), "{w:?}");
        let packet = w.packet.unwrap();
        let id = self.id();
        self.act("flow.confirm", json!({"id": id, "packet": hash(&packet)}));
        packet
    }

    pub fn answer_question(&mut self, q: &str, text: &str) -> (u8, Value) {
        let id = self.id();
        self.act(
            "flow.answer",
            json!({"id": id, "question": q, "text": text}),
        )
    }

    pub fn intent(&mut self, text: &str, neutral: bool) {
        let id = self.id();
        let mut p = json!({"id": id, "text": text});
        if neutral {
            p["neutral"] = json!(true);
        }
        self.act("flow.intent", p);
    }

    pub fn decide_flow(&mut self, choice: &str) {
        let id = self.id();
        self.act("flow.decide", json!({"id": id, "choice": choice}));
    }

    /// The final `flow.status`, as data.
    pub fn status_value(&mut self) -> Value {
        let id = self.id();
        let (exit, v) = self.call("flow.status", json!({"id": id}));
        produced(exit, &v)
    }
}

// ---------------------------------------------------------------------------------------------
// The interview and the IR phase (interview_support::step, write_support::ir_step).
// ---------------------------------------------------------------------------------------------

/// The developer of a scripted interview: the script, the scenario's plan, the amendments
/// planted so far.
pub struct Developer {
    pub script: Script,
    pub plan: Plan,
    pub amended: usize,
}

impl Developer {
    pub fn of(name: &str) -> Self {
        let script = Script::lend().unwrap();
        let plan = script.plan(name).unwrap().clone();
        Self {
            script,
            plan,
            amended: 0,
        }
    }
}

impl Dev<'_> {
    /// Starts E01's interview with Lend's request; a start cut by a failpoint is started again
    /// until its record exists.
    pub fn start_interview(&mut self) {
        let f = self.f;
        let w = &f.w;
        while flow::read(w.root(), &w.flow()).is_err() {
            w.clock.turn(0);
            let _ = self.start(json!({
                "kind": "create",
                "brief": "lend",
                "request": interview_support::REQUEST,
            }));
        }
        *self.f.chosen.lock().unwrap() = None;
    }

    /// One developer move (`interview_support::step`); `false` when the scenario is over.
    pub fn interview_step(&mut self, dev: &mut Developer) -> bool {
        let f = self.f;
        let w = &f.w;
        let id = w.flow().to_string();
        let record = flow::read(w.root(), &w.flow()).unwrap();
        let st = self.status();
        if let Some(n) = &st.next {
            if *n == Next::Clarify {
                let Some(planted) = dev.plan.amendments.get(dev.amended).cloned() else {
                    return false;
                };
                dev.amended += 1;
                let open = sherpa_engine::interview::view::View::load(w.root(), &record).unwrap();
                w.clock.turn(open.open().unwrap().last() + 1);
                let about: Vec<String> = planted.about.iter().map(ToString::to_string).collect();
                self.act(
                    "flow.amend",
                    json!({"id": id, "text": planted.text, "about": about}),
                );
                return true;
            }
            self.act("flow.next", json!({"id": id}));
            return true;
        }
        let wait = st
            .waiting
            .clone()
            .unwrap_or_else(|| panic!("neither a step nor a wait: {st:?}"));
        assert!(
            wait.flow_question.is_none(),
            "unplanned question to a person: {}",
            wait.why
        );
        let link = w.link(wait.link.clone().unwrap().n);
        w.clock.turn(link.last() + 1);
        let phase = st.interview.map(|p| match p {
            sherpa_brief::Phase::Functional => "functional",
            sherpa_brief::Phase::Architecture => "architecture",
        });
        if wait.acts.contains(&Act::Ready) {
            let mut p =
                json!({"id": id, "phase": phase.unwrap(), "packet": hash(&wait.packet.unwrap())});
            if st.interview == Some(sherpa_brief::Phase::Functional)
                && link.kind == LinkKind::Functional
            {
                p["then"] = json!(match dev.plan.then {
                    PlanThen::Interview => "interview",
                    PlanThen::Propose => "propose",
                    PlanThen::Unchanged => "unchanged",
                });
            }
            self.act("flow.ready", p);
            return true;
        }
        if wait.acts.contains(&Act::Accept) {
            let h = wait.packet.unwrap();
            let packet = propose::read_packet(w.root(), &w.flow(), &h).unwrap();
            let named: Vec<String> = packet.high_risk().map(|p| p.id.to_string()).collect();
            let mut p = json!({"id": id, "packet": hash(&h), "all": true});
            if !named.is_empty() {
                p["named"] = json!(named);
            }
            self.act("flow.accept", p);
            return true;
        }
        if let Some(q) = wait.question {
            let banner = wait.banner.is_some() && !dev.script.unreleased(&link, q);
            if banner {
                if link.kind == LinkKind::Architecture
                    && dev.plan.architecture_banner == OnBanner::Propose
                {
                    self.act("flow.propose", json!({"id": id}));
                } else {
                    self.act("flow.review", json!({"id": id}));
                }
                return true;
            }
            let text = dev.script.answer(&link, q).unwrap();
            self.act("flow.answer", json!({"id": id, "text": text}));
            return true;
        }
        if wait.acts.contains(&Act::Review) {
            self.act("flow.review", json!({"id": id}));
            return true;
        }
        panic!("no act planned for {wait:?}");
    }

    /// Runs the scripted interview until `stop` holds or the scenario is over
    /// (`interview_support::run`).
    pub fn interview(&mut self, dev: &mut Developer, stop: impl Fn(&Status) -> bool) {
        self.start_interview();
        for _ in 0..5000 {
            if stop(&self.status()) {
                return;
            }
            if !self.interview_step(dev) {
                return;
            }
        }
        panic!("the scenario did not end");
    }

    /// The IR phase to Verify (`write_support::run_ir` after the confirmation): `flow.next` when
    /// a step is due, otherwise the keyed answer to the clarify link's question.
    pub fn ir_phase(&mut self) {
        let script = Script::lend().unwrap();
        for _ in 0..1000 {
            let f = self.f;
            let w = &f.w;
            let st = self.status();
            if write_support::at_verify(&st) {
                return;
            }
            let id = w.flow().to_string();
            if st.next.is_some() {
                self.act("flow.next", json!({"id": id}));
                continue;
            }
            let wait = st
                .waiting
                .unwrap_or_else(|| panic!("neither a step nor a wait: {:?}", w.status()));
            if wait.flow_question.is_some() || wait.reviser_question.is_some() {
                return;
            }
            let link = w.link(wait.link.clone().unwrap().n);
            w.clock.turn(link.last() + 1);
            let text = script.keyed_answer(&link, wait.question.unwrap()).unwrap();
            self.act("flow.answer", json!({"id": id, "text": text}));
        }
        panic!("the IR phase did not end: {:?}", self.f.w.status());
    }
}

// ---------------------------------------------------------------------------------------------
// One scenario through both fronts.
// ---------------------------------------------------------------------------------------------

/// A scenario run through both fronts: each front's host, the calls each took, the wire's
/// events and each front's last status.
pub struct Both {
    pub line: Arc<FlowHost>,
    pub wire: Arc<FlowHost>,
    pub events: Vec<Value>,
}

/// Runs `scenario` on a fresh host from `make` through the command line, and on another fresh
/// host from `make` through the server; asserts the same calls with the same exits, the same last
/// status, byte-identical projects, and one epoch of gap-free seqs whose writes bracket their
/// events.
pub fn both(make: impl Fn() -> Flow, scenario: impl Fn(&mut Dev<'_>)) -> Both {
    let line_host = Arc::new(FlowHost(make()));
    let wire_host = Arc::new(FlowHost(make()));
    assert_eq!(
        project_files(line_host.root()),
        project_files(wire_host.root()),
        "the two starting states differ"
    );

    let mut line = Line {
        host: Arc::clone(&line_host),
    };
    let mut d = Dev::new(&mut line, &line_host.0);
    scenario(&mut d);
    let line_last = d.status_value();
    let line_calls = d.calls;

    let server = listen(Arc::clone(&wire_host) as Arc<dyn Host>, options()).unwrap();
    let mut wire = Wire(Client::hello(&server.socket));
    let mut d = Dev::new(&mut wire, &wire_host.0);
    scenario(&mut d);
    let wire_last = d.status_value();
    let wire_calls = d.calls;
    std::thread::sleep(Duration::from_millis(300));
    let events = wire.0.events();
    server.stop();

    assert_eq!(wire_calls, line_calls, "the fronts took different calls");
    assert_eq!(wire_last, line_last);
    let mut a = project_files(line_host.root());
    let mut b = project_files(wire_host.root());
    // The server's description lives only while it runs.
    a.retain(|k, _| !k.starts_with(".sherpa/run/"));
    b.retain(|k, _| !k.starts_with(".sherpa/run/"));
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    for (k, v) in &a {
        assert!(b[k] == *v, "{k} differs");
    }
    // FS-PROTO-25: one epoch, seqs from 1 without a gap; FS-PROTO-26: each write brackets its
    // events between its stage started and its stage ended.
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert!(!seqs.is_empty(), "no event");
    assert_eq!(seqs, (1..=seqs.len() as u64).collect::<Vec<_>>());
    let epochs: BTreeSet<String> = events.iter().map(|e| e["epoch"].to_string()).collect();
    assert_eq!(epochs.len(), 1, "{epochs:?}");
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
    Both {
        line: line_host,
        wire: wire_host,
        events,
    }
}

/// A reference end without failpoints: `scenario` on a fresh host from `make`, through the
/// command line. The protocol keeps files of its own (the IR files' views, FS-UML-28; the
/// `.sherpa/.gitignore`), so an end driven through a front is compared with an end driven through
/// a front.
pub fn reference(make: impl Fn() -> Flow, scenario: impl Fn(&mut Dev<'_>)) -> Arc<FlowHost> {
    let host = Arc::new(FlowHost(make()));
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let mut d = Dev::new(&mut line, &host.0);
    scenario(&mut d);
    host
}

impl Both {
    /// Each front's flow.
    pub fn each(&self) -> [&Flow; 2] {
        [&self.line.0, &self.wire.0]
    }

    /// The wire announced the flow `done`.
    pub fn announced_done(&self) {
        assert!(
            self.events
                .iter()
                .any(|e| e["type"] == "flow" && e["state"] == "done"),
            "no flow event for done"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// FS-PROTO-39 on each scenario's end: `gc` removes exactly what `gc.plan` lists.
// ---------------------------------------------------------------------------------------------

/// A host on a scenario's end whose standing clock is 100 days after the machine's: every cache
/// entry and staging copy written in this run is 100 days old to it.
pub struct Later(pub Arc<FlowHost>);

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

/// Every file under `root`, machine folders included, but `.git/` and the server's
/// description (`.sherpa/run/`, which lives only while a server runs).
fn every_file(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            if rel == ".git" || rel == ".sherpa/run" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else {
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

impl Both {
    /// FS-PROTO-39 on the server run's own end: with the clock 100 days on, `gc.plan` and then
    /// `gc` over the server; `gc` removes exactly the paths the plan listed, in its order, and
    /// no other file changes. Returns how many paths were removed.
    pub fn gc_agrees(&self) -> usize {
        let later = Arc::new(Later(Arc::clone(&self.wire)));
        let server = listen(Arc::clone(&later) as Arc<dyn Host>, options()).unwrap();
        let mut c = Client::hello(&server.socket);
        let plan = c.call("gc.plan", json!({}));
        let plan = &plan["result"];
        let listed: Vec<String> = plan["remove"]
            .as_array()
            .unwrap_or_else(|| panic!("gc.plan: {plan}"))
            .iter()
            .map(|r| r["path"].as_str().unwrap().to_owned())
            .collect();
        // FS-REC-20: while a flow is open nothing of the cache goes; once every flow is done or
        // closed, the machine files 100 days old do.
        if flow::all(self.wire.root())
            .iter()
            .all(flow::FlowRecord::finished)
        {
            assert!(
                !listed.is_empty(),
                "nothing listed at a finished end: {plan}"
            );
        } else {
            assert!(
                !listed.iter().any(|p| p.starts_with(".sherpa/cache/")),
                "a cache entry of an open flow is listed: {plan}"
            );
        }
        let before = every_file(self.wire.root());
        let gone = c.call("gc", json!({}));
        server.stop();
        let gone = &gone["result"];
        let removed: Vec<String> = gone["removed"]
            .as_array()
            .unwrap_or_else(|| panic!("gc: {gone}"))
            .iter()
            .map(|p| p.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(removed, listed, "gc removed other than gc.plan listed");
        let under = |k: &str| {
            listed
                .iter()
                .any(|p| k == p || k.starts_with(&format!("{p}/")))
        };
        let mut want = before;
        want.retain(|k, _| !under(k));
        let got = every_file(self.wire.root());
        assert_eq!(
            got.keys().collect::<Vec<_>>(),
            want.keys().collect::<Vec<_>>()
        );
        assert!(got == want, "a file gc.plan did not list changed");
        for p in &listed {
            assert!(!self.wire.root().join(p).exists(), "{p} is still there");
        }
        eprintln!("gc removed {} paths", removed.len());
        removed.len()
    }
}
