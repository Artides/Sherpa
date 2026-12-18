//! The implementer on the model layer (09-generation.md FS-GEN-27, FS-GEN-31, FS-GEN-33): what a
//! first writing sends and reads back, and how a repair session reaches the engine's tools. Every
//! answer comes from a recording; no model is called.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use sherpa_base::{Cancel, FixedClock};
use sherpa_engine::generate::check::{Checked, Failure, Stage};
use sherpa_engine::generate::implement::{
    Answer, Brief, ImplementError, Implementer, Refused, Request, Tools,
};
use sherpa_engine::generate::installed;
use sherpa_engine::generate::model::{ModelImplementer, prompt_versions};
use sherpa_model::{CallCache, ModelConfig, Providers, Recording, Role, RunLog, Runner, Unbound};

const CONFIG: &str = "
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
limits: {implementerAttempts: 1, escalationAttempts: 4}
";

fn yaml(text: &str) -> Value {
    sherpa_text::read(text, "x.yaml")
        .root
        .map_or(Value::Null, |n| n.to_json())
}

fn config() -> ModelConfig {
    ModelConfig::load(&yaml(CONFIG), ".sherpa/config.yaml")
        .0
        .unwrap()
}

fn runner(machine: &Path, recording: &str, cancel: &Cancel) -> Runner {
    Runner::new(
        config(),
        Providers::Every(Arc::new(Recording::parse(recording, "r.yaml").unwrap())),
        CallCache::new(machine.join("cache")),
        RunLog::open(
            machine.join("runs/R1.jsonl"),
            "R1",
            Box::new(FixedClock::new("2027-01-05T10:00:00Z".parse().unwrap())),
        ),
    )
    .with_g0(Box::new(Unbound))
    .with_cancel(cancel.clone())
    .with_capture(Some(machine.join("capture.jsonl")))
}

fn request() -> Request {
    Request {
        unit: "lend.loans/screenModel/AddLoan".to_owned(),
        path: "Sources/Loans/AddLoanModel.swift".to_owned(),
        slice: json!({"screen": "AddLoan", "events": ["save"]}),
        stub: "// trace:lend.loans/AddLoan\nfinal class AddLoanModel { /* stub */ }\n".to_owned(),
        guides: vec![(
            "guides/screen-model.md".to_owned(),
            "Keep state private.".to_owned(),
        )],
        context: BTreeMap::from([(
            "Sources/Loans/LoanStore.swift".to_owned(),
            "protocol LoanStore {}\n".to_owned(),
        )]),
        previous: None,
        rules: Some("No force unwraps.".to_owned()),
        cold: false,
    }
}

fn captured(machine: &Path) -> Vec<Value> {
    std::fs::read_to_string(machine.join("capture.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

// spec: FS-GEN-27
#[test]
fn fs_gen_27_model_first_writing_is_one_structured_call_without_tools() {
    let dir = tempfile::tempdir().unwrap();
    let runner = runner(
        dir.path(),
        "answers:\n  - {label: 'gen.write:*', output: {body: \"final class AddLoanModel {}\\n\"}}\n",
        &Cancel::new(),
    );
    let config = config();
    let implementer = ModelImplementer::new(&runner, &config, Role::Implementer);
    let reply = implementer.write(&request()).unwrap();
    assert_eq!(
        reply.answer,
        Answer::Body("final class AddLoanModel {}\n".to_owned())
    );
    // The implementer resolves through the low tier (11-models.md): its provenance says so.
    assert_eq!(reply.provenance.model, "m-small");
    assert_eq!(reply.provenance.provider, "sub");
    assert_eq!(reply.provenance.effort, "low");
    assert_eq!(reply.provenance.repairs, 0);
    let calls = captured(dir.path());
    assert_eq!(calls.len(), 1, "{calls:?}");
    let call = calls[0].to_string();
    assert!(
        calls[0]["label"]
            .as_str()
            .unwrap()
            .starts_with("gen.write:lend.loans-screenModel-AddLoan:")
    );
    assert!(
        calls[0]
            .get("tools")
            .is_none_or(|t| t.as_array().is_none_or(Vec::is_empty)),
        "{call}"
    );
    for part in [
        "final class AddLoanModel { /* stub */ }",
        "Keep state private.",
        "protocol LoanStore {}",
        "No force unwraps.",
        "\\\"screen\\\"",
    ] {
        assert!(call.contains(part), "the call holds {part}: {call}");
    }
}

// spec: FS-GEN-33
#[test]
fn fs_gen_33_model_spec_gap_names_the_element() {
    let dir = tempfile::tempdir().unwrap();
    let runner = runner(
        dir.path(),
        "answers:\n  - {label: 'gen.write:*', output: {specGap: {element: AddLoan, words: 'What is saved when the name is empty?'}}}\n",
        &Cancel::new(),
    );
    let config = config();
    let reply = ModelImplementer::new(&runner, &config, Role::EscalationImplementer)
        .write(&request())
        .unwrap();
    assert_eq!(
        reply.answer,
        Answer::SpecGap {
            element: "AddLoan".to_owned(),
            words: "What is saved when the name is empty?".to_owned()
        }
    );
    // The escalation implementer resolves through its own tier, above the implementer's.
    assert_eq!(reply.provenance.model, "m-mid");
}

// spec: FS-GEN-27
#[test]
fn fs_gen_27_model_cancelled_call_is_a_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let cancel = Cancel::new();
    cancel.cancel();
    let runner = runner(
        dir.path(),
        "answers:\n  - {label: 'gen.write:*', output: {body: x}}\n",
        &cancel,
    );
    let config = config();
    let got = ModelImplementer::new(&runner, &config, Role::Implementer).write(&request());
    assert_eq!(got, Err(ImplementError::Cancelled));
}

/// The engine's side of a session, as a script: it records every tool call.
#[derive(Default)]
struct Session {
    seen: Vec<String>,
}

impl Tools for Session {
    fn read(&mut self, path: &str) -> Result<String, Refused> {
        self.seen.push(format!("read {path}"));
        Ok("final class AddLoanModel {}\n".to_owned())
    }
    fn write(&mut self, path: &str, body: &str) -> Result<(), Refused> {
        self.seen.push(format!("write {path}"));
        if path.starts_with("Tests/") {
            return Err(Refused {
                reason: format!("{path} is a test"),
            });
        }
        assert_ne!(body, "");
        Ok(())
    }
    fn check(&mut self) -> Result<Checked, Refused> {
        self.seen.push("check".to_owned());
        Ok(Checked::Passed)
    }
    fn spec_gap(&mut self, element: &str, _: &str) {
        self.seen.push(format!("gap {element}"));
    }
    fn test_defect(&mut self, test: &str, _: &str) {
        self.seen.push(format!("defect {test}"));
    }
}

fn brief() -> Brief {
    Brief {
        ir: "lend.loans".to_owned(),
        failure: Failure {
            stage: Stage::Build,
            problems: Vec::new(),
        },
        writable: vec!["Sources/Loans/AddLoanModel.swift".to_owned()],
        attempt: 1,
        cold: false,
    }
}

// spec: FS-GEN-31
#[test]
fn fs_gen_31_model_repair_reaches_only_the_engine_tools() {
    let dir = tempfile::tempdir().unwrap();
    let runner = runner(
        dir.path(),
        "answers:
  - label: 'gen.repair:*'
    toolCalls:
      - {name: read, input: {path: Sources/Loans/AddLoanModel.swift}}
      - {name: write, input: {path: Tests/LoansTests.swift, body: 'x'}}
      - {name: shell, input: {command: ls}}
      - {name: write, input: {path: Sources/Loans/AddLoanModel.swift, body: 'final class AddLoanModel {}'}}
  - label: 'gen.repair:*'
    toolCalls:
      - {name: check, input: {}}
",
        &Cancel::new(),
    );
    let config = config();
    let mut session = Session::default();
    let provenance = ModelImplementer::new(&runner, &config, Role::Implementer)
        .repair(&brief(), &mut session)
        .unwrap();
    assert_eq!(
        session.seen,
        [
            "read Sources/Loans/AddLoanModel.swift",
            "write Tests/LoansTests.swift",
            "write Sources/Loans/AddLoanModel.swift",
            "check"
        ]
    );
    assert_eq!(provenance.model, "m-small");
    // A passing check ends the session: no third turn was asked.
    let calls = captured(dir.path());
    assert_eq!(calls.len(), 2);
    // The refusal went back to the model as a failed tool result; a tool not declared never
    // reached the engine.
    let second = calls[1].to_string();
    assert!(
        second.contains("gen/repair/refused: Tests/LoansTests.swift is a test"),
        "{second}"
    );
    assert!(second.contains("there is no tool named shell"), "{second}");
}

// spec: FS-GEN-33
#[test]
fn fs_gen_33_model_repair_reports_a_test_defect() {
    let dir = tempfile::tempdir().unwrap();
    let runner = runner(
        dir.path(),
        "answers:\n  - label: 'gen.repair:*'\n    toolCalls:\n      - {name: testDefect, input: {test: testSaveEmpty, words: 'It expects a save the brief forbids.'}}\n",
        &Cancel::new(),
    );
    let config = config();
    let mut session = Session::default();
    ModelImplementer::new(&runner, &config, Role::Implementer)
        .repair(&brief(), &mut session)
        .unwrap();
    assert_eq!(session.seen, ["defect testSaveEmpty"]);
}

// spec: FS-GEN-32
#[test]
fn fs_gen_32_bounds_and_process_come_from_the_configuration() {
    let value = yaml(CONFIG);
    let limits = installed::limits(&value);
    assert_eq!(limits.implementer_attempts, 1);
    assert_eq!(limits.escalation_attempts, 4);
    assert_eq!(limits.turns, 30);
    // A bound below 1 is not taken.
    let zero = yaml("limits: {implementerAttempts: 0}\n");
    assert_eq!(installed::limits(&zero).implementer_attempts, 3);
    let settings = installed::settings(&value, Some(&config()));
    assert_eq!(settings.targets, ["ios", "android"]);
    assert_eq!(settings.process.model, "m-small");
    assert_eq!(settings.process.prompts, prompt_versions());
    assert_eq!(
        prompt_versions().keys().collect::<Vec<_>>(),
        ["implementer-repair.md", "implementer.md"]
    );
}

/// The files under `dir`, recursively.
fn files_under(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(read) = std::fs::read_dir(dir) {
        for e in read.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_under(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

// spec: FS-GEN-39
#[test]
fn fs_gen_39_cold_writing_neither_reads_nor_writes_the_call_cache() {
    let dir = tempfile::tempdir().unwrap();
    let runner = runner(
        dir.path(),
        "answers:\n  - {label: 'gen.write:*', output: {body: \"final class AddLoanModel {}\\n\"}}\n  - {label: 'gen.write:*', output: {body: \"final class AddLoanModel {}\\n\"}}\n  - {label: 'gen.write:*', output: {body: \"final class AddLoanModel {}\\n\"}}\n",
        &Cancel::new(),
    );
    let config = config();
    let implementer = ModelImplementer::new(&runner, &config, Role::Implementer);
    let cold = Request {
        cold: true,
        ..request()
    };
    implementer.write(&cold).unwrap();
    assert!(
        files_under(&dir.path().join("cache")).is_empty(),
        "a cold call wrote the call cache"
    );
    // A warm call fills the cache and the next warm call is answered from it; the same call
    // made cold again still reaches the provider.
    implementer.write(&request()).unwrap();
    assert_ne!(
        files_under(&dir.path().join("cache")).len(),
        0,
        "a warm call fills the cache"
    );
    implementer.write(&request()).unwrap();
    implementer.write(&cold).unwrap();
    let cached: Vec<bool> = std::fs::read_to_string(dir.path().join("runs/R1.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|e| e.get("label").is_some())
        .map(|e| e["cached"].as_bool().unwrap_or(false))
        .collect();
    assert_eq!(cached, vec![false, false, true, false]);
}
