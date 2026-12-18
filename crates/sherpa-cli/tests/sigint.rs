//! An interrupt of the command line (14-protocol.md FS-PROTO-09): `sherpa flow next` running
//! E01's long step gets SIGINT and exits 4, leaving the project as before. The interrupt is a
//! real SIGINT of this test process, handled by the binary's own handler
//! (`sherpa_cli::interrupt_cancels`); this file holds only this test, so the signal reaches no
//! other. The starting state is built fresh by the engine's test support; nothing reaches a
//! model, Xcode or Gradle.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]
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
#[path = "../../sherpa-engine/tests/write_support/mod.rs"]
mod write_support;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_support::{Flow, project_files};
use sherpa_base::{Cancel, Timestamp};
use sherpa_engine::flow::Code;
use sherpa_engine::gate::{evaluator, g4};
use sherpa_engine::generate::run::Limits;
use sherpa_engine::interview::{Env, Settings};
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;

/// A host on one of the engine's test flows, as in e2e.rs.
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

/// E01 run to its staging step that builds (as e2e.rs's `at_staging`).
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

// spec: FS-PROTO-09
#[test]
fn fs_proto_09_interrupt_on_the_cli() {
    let host = at_staging();
    let flow = host.0.id().to_string();
    let mut before = project_files(host.root());
    before.retain(|k, _| !k.starts_with(".sherpa/run/"));
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *host.0.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    // The binary's own handler, on the cancel signal its run is given.
    let cancel = Cancel::new();
    assert!(sherpa_cli::interrupt_cancels(&cancel));
    let (exit, out) = std::thread::scope(|s| {
        let line = s.spawn(|| {
            let args: Vec<String> = ["flow", "next", flow.as_str(), "--json"]
                .iter()
                .map(|a| (*a).to_owned())
                .collect();
            let h = Arc::clone(&host);
            let make = move |_: &Path, _: &Globals| -> Result<Arc<dyn Host>, String> {
                Ok(Arc::clone(&h) as Arc<dyn Host>)
            };
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let exit = sherpa_cli::run(&args, host.root(), &make, &cancel, &mut out, &mut err);
            (exit, String::from_utf8(out).unwrap())
        });
        // `sherpa flow next` is in its build when the process gets SIGINT.
        reached.recv_timeout(Duration::from_secs(120)).unwrap();
        signal_hook::low_level::raise(signal_hook::consts::SIGINT).unwrap();
        let started = Instant::now();
        while !cancel.is_cancelled() {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the interrupt did not cancel the call"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        go.send(()).unwrap();
        line.join().unwrap()
    });
    assert_eq!(exit, 4, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["rule"], "call/cancelled", "{v}");
    let mut after = project_files(host.root());
    after.retain(|k, _| !k.starts_with(".sherpa/run/"));
    let changed: Vec<&String> = after
        .keys()
        .chain(before.keys())
        .filter(|k| after.get(*k) != before.get(*k))
        .collect();
    assert!(
        changed.is_empty(),
        "the interrupted step changed {changed:?}"
    );
    // The same `flow next` given again stages from the caches: no model call made before the
    // interrupt is made again (the staging's G3 judges, after its builds, are asked for the
    // first time), as e2e.rs's `fs_proto_09_running_step_stops_with_exit_4` checks over the wire.
    *host.0.lab.pause_at.lock().unwrap() = None;
    let calls = host.0.w.calls();
    let args: Vec<String> = ["flow", "next", flow.as_str(), "--json"]
        .iter()
        .map(|a| (*a).to_owned())
        .collect();
    let h = Arc::clone(&host);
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
    assert!(
        exit == 0 || exit == 3,
        "{exit}: {}",
        String::from_utf8_lossy(&out)
    );
    let now = host.0.w.calls();
    assert!(now.starts_with(&calls));
    let repeated: Vec<&String> = now[calls.len()..]
        .iter()
        .filter(|c| calls.contains(c))
        .collect();
    assert!(
        repeated.is_empty(),
        "a model was called again: {repeated:?}"
    );
}
