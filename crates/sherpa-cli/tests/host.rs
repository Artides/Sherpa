//! The process's host composes the code side from the project and the process (14-protocol.md
//! FS-PROTO-23, 10-packs.md FS-PACK-02, 09-generation.md FS-GEN-32): the installed packs, the tool
//! recording of `SHERPA_TOOLS`, the model recording of `SHERPA_RECORDING`, the configuration's
//! repair bounds, and each call's own cancel signal. Nothing reaches a model or a real tool.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use sherpa_base::Cancel;
use sherpa_cli::host::ProcessHost;
use sherpa_engine::generate::implement::{Answer, ImplementError, Request};
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_tools::{Exit, ToolCall, ToolOutcome};

const CONFIG: &str = "sherpa: \"1.0\"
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
limits: {implementerAttempts: 2, escalationAttempts: 1, implementerTurns: 12}
";

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &target);
        } else {
            std::fs::copy(e.path(), target).unwrap();
        }
    }
}

fn call() -> ToolCall {
    ToolCall::new("xcodebuild", ["-version"], Duration::from_secs(10))
}

/// Lend with the engine's iOS pack installed (and no Android pack), a model recording and a tool
/// recording beside it; returns the project and the environment naming them.
fn project() -> (tempfile::TempDir, BTreeMap<String, String>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lend");
    std::fs::create_dir_all(&root).unwrap();
    sherpa_testkit::lend::write(&root).unwrap();
    std::fs::write(root.join(".sherpa/config.yaml"), CONFIG).unwrap();
    copy(
        &sherpa_testkit::pack::engine_folder("ios"),
        &root.join(".sherpa/packs/ios"),
    );
    let models = dir.path().join("models.yaml");
    std::fs::write(
        &models,
        "answers:\n  - {label: 'gen.write:*', output: {body: \"struct A {}\\n\"}, repeat: true}\n",
    )
    .unwrap();
    let tools = dir.path().join("tools.jsonl");
    let line = serde_json::to_string(&sherpa_tools::Recording {
        call: call(),
        outcome: ToolOutcome {
            exit: Exit::Code(0),
            stdout: "Xcode 27.0\n".to_owned(),
            stderr: String::new(),
            files: BTreeMap::new(),
        },
    })
    .unwrap();
    std::fs::write(&tools, format!("{line}\n")).unwrap();
    let env = BTreeMap::from([
        ("SHERPA_RECORDING".to_owned(), models.display().to_string()),
        ("SHERPA_TOOLS".to_owned(), tools.display().to_string()),
        ("SHERPA_SEED".to_owned(), "3".to_owned()),
    ]);
    (dir, env)
}

fn request() -> Request {
    Request {
        unit: "lend.loans/screenModel/AddLoan".to_owned(),
        path: "Sources/A.swift".to_owned(),
        slice: json!({}),
        stub: "struct A {}\n".to_owned(),
        guides: Vec::new(),
        context: BTreeMap::new(),
        previous: None,
        rules: None,
        cold: false,
    }
}

fn globals() -> Globals {
    Globals {
        now: Some("2026-12-24T10:00:00.000Z".to_owned()),
        ..Globals::default()
    }
}

// spec: FS-PACK-02
// spec: FS-PROTO-23
#[test]
fn fs_proto_23_process_host_composes_the_code_side() {
    let (dir, env) = project();
    let root = dir.path().join("lend");
    let host = ProcessHost::with_vars(&root, &globals(), env).unwrap();
    assert_eq!(host.now().to_string(), "2026-12-24T10:00:00Z");
    let mut seen = Vec::new();
    let out = host.with_env(&Cancel::new(), &mut |env| {
        let code = env.code.unwrap();
        // FS-PACK-02: only the installed copy is read; the target with none has no pack.
        seen.push(format!("packs {:?}", code.packs.keys().collect::<Vec<_>>()));
        seen.push(format!(
            "limits {} {} {}",
            code.limits.implementer_attempts, code.limits.escalation_attempts, code.limits.turns
        ));
        seen.push(format!("targets {:?}", code.plan.targets));
        seen.push(format!("model {}", code.plan.process.model));
        // SHERPA_TOOLS: the recorded call answers, any other is unrecorded and nothing runs.
        let cancel = Cancel::new();
        let got = code.tools.run(&call(), &cancel).unwrap();
        seen.push(format!("tool {}", got.stdout.trim()));
        let other = ToolCall::new("rm", ["-rf", "/"], Duration::from_secs(1));
        seen.push(format!(
            "other {}",
            code.tools.run(&other, &cancel).is_err()
        ));
        // SHERPA_RECORDING: the implementer answers from the recording, through the low tier.
        let reply = code.implementer.write(&request()).unwrap();
        assert_eq!(reply.answer, Answer::Body("struct A {}\n".to_owned()));
        seen.push(format!("implementer {}", reply.provenance.model));
        let reply = code.escalation.write(&request()).unwrap();
        seen.push(format!("escalation {}", reply.provenance.model));
        seen.push(format!("now {}", env.clock.now()));
        Outcome::ok(Value::Null)
    });
    assert_eq!(out.exit, 0);
    assert_eq!(
        seen,
        [
            "packs [\"ios\"]",
            "limits 2 1 12",
            "targets [\"ios\", \"android\"]",
            "model m-small",
            "tool Xcode 27.0",
            "other true",
            "implementer m-small",
            "escalation m-mid",
            "now 2026-12-24T10:00:00Z",
        ]
    );
}

// spec: FS-PROTO-09
#[test]
fn fs_proto_09_each_call_cancels_its_own_model_calls() {
    let (dir, env) = project();
    let root = dir.path().join("lend");
    let host = ProcessHost::with_vars(&root, &globals(), env).unwrap();
    let cancelled = Cancel::new();
    cancelled.cancel();
    let mut got = None;
    host.with_env(&cancelled, &mut |env| {
        got = Some(env.code.unwrap().implementer.write(&request()));
        Outcome::ok(Value::Null)
    });
    assert_eq!(got, Some(Err(ImplementError::Cancelled)));
    // Another call of the same host, not cancelled, is answered.
    let mut got = None;
    host.with_env(&Cancel::new(), &mut |env| {
        got = Some(env.code.unwrap().implementer.write(&request()).is_ok());
        Outcome::ok(Value::Null)
    });
    assert_eq!(got, Some(true));
}

// spec: FS-PROTO-23
#[test]
fn fs_proto_23_unreadable_tool_recording_is_refused() {
    let (dir, mut env) = project();
    let root = dir.path().join("lend");
    env.insert(
        "SHERPA_TOOLS".to_owned(),
        dir.path().join("none.jsonl").display().to_string(),
    );
    let err = ProcessHost::with_vars(&root, &globals(), env).unwrap_err();
    assert!(err.starts_with("SHERPA_TOOLS:"), "{err}");
}
