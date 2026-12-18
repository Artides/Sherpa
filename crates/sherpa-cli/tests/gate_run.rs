//! `gate.run` on G1 to G4 outside a flow (07-gates.md FS-GATE-05, reading of 2026-12-18 (M10)),
//! through both fronts: on Lend after E01, every judge layer replays from the committed verdict
//! records with no model call (FS-GATE-21), and the run writes nothing. A subject an unfinished
//! flow holds is refused. Models are scripted, tools stood in by the engine's `Lab`.

#![expect(clippy::unwrap_used, clippy::panic, reason = "tests fail by panicking")]
#![allow(
    dead_code,
    unused_imports,
    reason = "the engine's support modules are shared whole"
)]

mod e2e_support;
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

use std::sync::Arc;

use e2e_support::{FlowHost, Front, Line, Wire, options, produced};
use flow_support::{Flow, project_files};
use serde_json::{Value, json};
use sherpa_protocol::dispatch::Host;
use sherpa_server::listen;
use support::Client;

const IRS: [&str; 3] = ["lend.domain", "lend.loans", "lend.friends"];
const TARGETS: [&str; 2] = ["android", "ios"];

/// Every call of the check on the IR files, with its parameters.
fn subjects() -> Vec<Value> {
    let mut out = Vec::new();
    for ir in IRS {
        out.push(json!({"gate": "G2", "subject": ir}));
    }
    for ir in IRS {
        for t in TARGETS {
            out.push(json!({"gate": "G3", "subject": format!("{ir}@{t}")}));
        }
    }
    out.push(json!({"gate": "G4", "subject": "lend.app"}));
    out
}

/// Every judge layer of `result` that had checks to make is `replayed`; one with none (a layer
/// that does not apply, or found nothing to ask) says so as it did in its flow.
fn assert_replayed(p: &Value, result: &Value) {
    let layers = result["layers"].as_array().unwrap();
    let mut replayed = 0;
    for l in layers.iter().filter(|l| l["kind"] == "judge") {
        match l["provenance"].as_str().unwrap() {
            "replayed" => replayed += 1,
            "deterministic" | "sampled (0/0)" => assert!(
                l["findings"].as_array().is_none_or(Vec::is_empty),
                "{p}: {l}"
            ),
            other => panic!("{p}: {} is {other}", l["name"]),
        }
    }
    // G3's judge has nothing to ask of this code, and G4 has no judge.
    if p["gate"] == "G2" || p["gate"] == "G1" {
        assert!(replayed > 0, "{p}: no judge layer replayed: {result}");
    }
}

/// Runs every check through `front`: each passes, every judge layer is `replayed`, no model call is
/// made and no byte of the project changes. Returns each call's result.
fn check_all(front: &mut dyn Front, host: &FlowHost) -> Vec<Value> {
    let before = project_files(host.root());
    let calls = host.0.w.calls().len();
    let mut results = Vec::new();
    for p in subjects() {
        let (exit, v) = front.call("gate.run", p.clone());
        let result = produced(exit, &v);
        assert_eq!(exit, 0, "{p}: {v}");
        assert_replayed(&p, &result);
        results.push(result);
    }
    assert_eq!(host.0.w.calls().len(), calls, "a check called a model");
    // The protocol keeps `.sherpa/.gitignore` of its own (a project's committed one is equal); the
    // server's description lives only while it runs.
    let ours = |k: &String| k.starts_with(".sherpa/run/") || k == ".sherpa/.gitignore";
    let mut after = project_files(host.root());
    after.retain(|k, _| !ours(k));
    let mut before = before;
    before.retain(|k, _| !ours(k));
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );
    for (k, v) in &before {
        assert!(after[k] == *v, "{k} changed");
    }
    results
}

// spec: FS-GATE-05, FS-GATE-21
#[test]
fn fs_gate_05_outside_a_flow_every_judge_replays_with_zero_calls() {
    let by_line = Arc::new(FlowHost(Flow::after_e01(g2_support::none())));
    let by_wire = Arc::new(FlowHost(Flow::after_e01(g2_support::none())));

    let mut line = Line {
        host: Arc::clone(&by_line),
    };
    let a = check_all(&mut line, &by_line);

    let server = listen(Arc::clone(&by_wire) as Arc<dyn Host>, options()).unwrap();
    let mut wire = Wire(Client::hello(&server.socket));
    let b = check_all(&mut wire, &by_wire);
    server.stop();
    assert_eq!(a, b, "the fronts gave different results");
}

// spec: FS-GATE-05, FS-GATE-21
#[test]
fn fs_gate_05_a_check_records_only_the_checks_it_called() {
    // After E01 the write phase's clarify answers changed three brief entries after G1's last
    // review (harmonise ran on them, not the trace checks): the first check calls for those three
    // and records their verdicts; the second replays every judge with no call and writes nothing.
    let host = Arc::new(FlowHost(Flow::after_e01(g2_support::none())));
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let p = json!({"gate": "G1", "subject": "lend"});
    let calls = host.0.w.calls().len();
    let verdicts = |root: &std::path::Path| {
        project_files(root)
            .into_iter()
            .filter(|(k, _)| k.starts_with(".sherpa/verdicts/"))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = verdicts(host.root());
    let findings_before: Vec<(String, Vec<u8>)> = project_files(host.root())
        .into_iter()
        .filter(|(k, _)| k.starts_with(".sherpa/findings/"))
        .collect();
    let (exit, v) = line.call("gate.run", p.clone());
    assert_eq!(exit, 0, "{v}");
    let made = host.0.w.calls().len() - calls;
    assert!(made > 0, "the changed entries were not checked");
    let after = verdicts(host.root());
    for k in before.keys() {
        assert!(after.contains_key(k), "{k} was removed");
    }
    assert_ne!(after, before, "the called checks were not recorded");
    let findings = |root: &std::path::Path| {
        project_files(root)
            .into_iter()
            .filter(|(k, _)| k.starts_with(".sherpa/findings/"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        findings(host.root()),
        findings_before,
        "a check wrote a findings record"
    );
    let files = project_files(host.root());
    let calls = host.0.w.calls().len();
    let (exit, v) = line.call("gate.run", p.clone());
    assert_eq!(exit, 0, "{v}");
    assert_replayed(&p, &v);
    assert_eq!(
        host.0.w.calls().len(),
        calls,
        "the second check called a model"
    );
    assert_eq!(project_files(host.root()), files, "the second check wrote");
}

// spec: FS-GATE-05
#[test]
fn fs_gate_05_every_subject_when_none_is_named() {
    let host = Arc::new(FlowHost(Flow::after_e01(g2_support::none())));
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let calls = host.0.w.calls().len();
    let (exit, v) = line.call("gate.run", json!({"gate": "G2"}));
    assert_eq!(exit, 0, "{v}");
    let named: Vec<&str> = v["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["subject"].as_str().unwrap())
        .collect();
    for ir in IRS {
        assert!(named.contains(&ir), "{ir} not checked: {v}");
    }
    assert_eq!(
        host.0.w.calls()[calls..].to_vec(),
        Vec::<String>::new(),
        "{v}"
    );
}

// spec: FS-GATE-05
#[test]
fn fs_gate_05_a_subject_a_flow_holds_is_refused() {
    let host = Arc::new(FlowHost(Flow::after_e01(g2_support::none())));
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let (exit, v) = line.call(
        "flow.start",
        json!({"kind": "spec", "ir": "lend.loans", "intent": "Loans can be returned early."}),
    );
    assert_eq!(exit, 0, "{v}");
    let before = project_files(host.root());
    let (exit, v) = line.call("gate.run", json!({"gate": "G2", "subject": "lend.loans"}));
    assert_eq!(exit, 5, "{v}");
    assert_eq!(v["rule"], "flow/held", "{v}");
    assert_eq!(project_files(host.root()), before, "a refusal wrote");
}
