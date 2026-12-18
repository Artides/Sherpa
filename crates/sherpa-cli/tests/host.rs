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
targets: [ios, android]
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
        skipped: Vec::new(),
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

/// A machine: its home and settings folders, a simulator's name in its machine settings and an
/// SDK path, as the environment of a host names them.
fn machine(dir: &Path, simulator: &str, developer: &str) -> BTreeMap<String, String> {
    let home = dir.join("home");
    let settings = dir.join("settings");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(
        settings.join("machine.yaml"),
        format!("targets:\n  ios:\n    simulator: \"{simulator}\"\n"),
    )
    .unwrap();
    BTreeMap::from([
        ("HOME".to_owned(), home.display().to_string()),
        ("SHERPA_HOME".to_owned(), settings.display().to_string()),
        ("DEVELOPER_DIR".to_owned(), developer.to_owned()),
    ])
}

/// A recipe's call as the engine makes it: portable, naming the work folder by placeholder; it
/// prints a simulator's name, a tool path, a path in the home folder and one in the project, and
/// writes a file in the work folder.
fn printing(root: &Path, simulator: &str, developer: &str, home: &str) -> ToolCall {
    let work = root.join(".sherpa/cache/build/ios");
    let places = sherpa_tools::Places::default()
        .with(sherpa_tools::Places::ROOT, root)
        .with(sherpa_tools::Places::WORK, &work);
    let script = format!(
        "printf '%s|%s|%s|%s' \"$1\" \"$2\" \"$3\" \"$4\"; mkdir -p {w}; printf plist > {w}/Info.plist",
        w = work.display()
    );
    places.portable_call(&ToolCall::new(
        "sh",
        [
            "-c".to_owned(),
            script,
            "x".to_owned(),
            simulator.to_owned(),
            format!("{developer}/usr/bin/simctl"),
            format!("{home}/.gradle"),
            root.join("generated").display().to_string(),
        ],
        Duration::from_secs(20),
    ))
}

// spec: FS-PACK-37
#[test]
fn fs_pack_37_record_mode_keeps_no_machine_value() {
    // Recorded on one machine, by running the real program.
    let (dir, mut env) = project();
    let root = dir.path().join("lend");
    let recording = dir.path().join("recorded.jsonl");
    env.remove("SHERPA_TOOLS");
    env.insert(
        "SHERPA_TOOLS_RECORD".to_owned(),
        recording.display().to_string(),
    );
    let developer = dir.path().join("Xcode-27.app/Contents/Developer");
    let developer = developer.display().to_string();
    env.extend(machine(dir.path(), "iPhone 99 Pro", &developer));
    let home = env["HOME"].clone();
    let host = ProcessHost::with_vars(&root, &globals(), env.clone()).unwrap();
    let call = printing(&root, "iPhone 99 Pro", &developer, &home);
    let mut printed = String::new();
    host.with_env(&Cancel::new(), &mut |e| {
        let got = e.code.unwrap().tools.run(&call, &Cancel::new()).unwrap();
        assert_eq!(got.exit, Exit::Code(0), "{got:?}");
        printed = got.stdout;
        Outcome::ok(Value::Null)
    });
    // The real run answered with this machine's values.
    assert_eq!(
        printed,
        format!(
            "iPhone 99 Pro|{developer}/usr/bin/simctl|{home}/.gradle|{}",
            root.join("generated").display()
        )
    );
    let text = std::fs::read_to_string(&recording).unwrap();
    for value in [
        "iPhone 99 Pro",
        developer.as_str(),
        home.as_str(),
        env["SHERPA_HOME"].as_str(),
        root.display().to_string().as_str(),
    ] {
        assert!(!text.contains(value), "{value} in {text}");
    }
    let recorded: sherpa_tools::Recording = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(
        recorded.outcome.stdout,
        "{machine:ios.simulator}|{env:DEVELOPER_DIR}/usr/bin/simctl|{home}/.gradle|{root}/generated"
    );
    assert!(
        recorded
            .call
            .args
            .contains(&"{machine:ios.simulator}".to_owned())
    );
    assert!(
        recorded.call.args[1].contains("{work}/Info.plist"),
        "{:?}",
        recorded.call.args
    );
    // The file the program wrote in the work folder is kept, for a replay to put back.
    assert_eq!(
        recorded
            .outcome
            .files
            .get("{work}/Info.plist")
            .map(Vec::as_slice),
        Some(&b"plist"[..])
    );

    // Replayed on another machine, in another copy: the same call with that machine's values is
    // answered with them, and nothing runs.
    let (other_dir, mut other_env) = project();
    let other_root = other_dir.path().join("lend");
    let other_developer = other_dir.path().join("Xcode-28.app").display().to_string();
    other_env.extend(machine(
        other_dir.path(),
        "Pixel Phone 42",
        &other_developer,
    ));
    other_env.insert("SHERPA_TOOLS".to_owned(), recording.display().to_string());
    let other_home = other_env["HOME"].clone();
    let host = ProcessHost::with_vars(&other_root, &globals(), other_env).unwrap();
    let mut answers = Vec::new();
    host.with_env(&Cancel::new(), &mut |e| {
        let tools = e.code.unwrap().tools;
        // Another machine's simulator is unrecorded here: replay matches this machine's value.
        let foreign = printing(&other_root, "iPhone 99 Pro", &other_developer, &other_home);
        answers.push(tools.run(&foreign, &Cancel::new()).map(|o| o.stdout));
        let own = printing(&other_root, "Pixel Phone 42", &other_developer, &other_home);
        answers.push(tools.run(&own, &Cancel::new()).map(|o| o.stdout));
        Outcome::ok(Value::Null)
    });
    assert!(answers[0].is_err(), "{answers:?}");
    assert_eq!(
        answers[1].as_ref().unwrap(),
        &format!(
            "Pixel Phone 42|{other_developer}/usr/bin/simctl|{other_home}/.gradle|{}",
            other_root.join("generated").display()
        )
    );
    assert!(
        !other_root
            .join(".sherpa/cache/build/ios/Info.plist")
            .exists(),
        "a replay runs nothing"
    );
}

// spec: FS-PACK-37
#[test]
fn fs_pack_37_record_and_replay_together_are_refused() {
    let (dir, mut env) = project();
    let root = dir.path().join("lend");
    env.insert(
        "SHERPA_TOOLS_RECORD".to_owned(),
        dir.path().join("rec.jsonl").display().to_string(),
    );
    let err = ProcessHost::with_vars(&root, &globals(), env).unwrap_err();
    assert!(err.contains("SHERPA_TOOLS_RECORD"), "{err}");
}

// spec: FS-REL-04
// spec: FS-PACK-37
#[test]
fn fs_rel_04_code_flow_reads_this_machine_settings() {
    let (dir, mut env) = project();
    let root = dir.path().join("lend");
    copy(
        &sherpa_testkit::pack::engine_folder("android"),
        &root.join(".sherpa/packs/android"),
    );
    let destination = "platform=iOS Simulator,name=Test Phone 9";
    let sdk = dir.path().join("android-sdk");
    std::fs::create_dir_all(&sdk).unwrap();
    env.extend(machine(
        dir.path(),
        "unused",
        "/Applications/Xcode-test.app",
    ));
    std::fs::write(
        dir.path().join("settings/machine.yaml"),
        format!("targets:\n  ios:\n    destination: \"{destination}\"\n"),
    )
    .unwrap();
    env.insert("ANDROID_HOME".to_owned(), sdk.display().to_string());
    // A recorded call that names this machine's values by placeholder only.
    let recorded = ToolCall::new(
        "xcodebuild",
        [
            "-destination".to_owned(),
            "{machine:ios.destination}".to_owned(),
            "{env:ANDROID_HOME}/platform-tools".to_owned(),
        ],
        Duration::from_secs(5),
    );
    let tools = dir.path().join("tools.jsonl");
    let line = serde_json::to_string(&sherpa_tools::Recording {
        call: recorded,
        outcome: ToolOutcome {
            exit: Exit::Code(0),
            stdout: "built\n".to_owned(),
            stderr: String::new(),
            files: BTreeMap::new(),
        },
        skipped: Vec::new(),
    })
    .unwrap();
    std::fs::write(&tools, format!("{line}\n")).unwrap();
    let host = ProcessHost::with_vars(&root, &globals(), env).unwrap();
    let mut seen = Vec::new();
    let out = host.with_env(&Cancel::new(), &mut |env| {
        let code = env.code.unwrap();
        // machine.yaml gives the destination; the SDK comes from the setting's `from` places.
        let ios = code.recipe_settings.get("ios").cloned().unwrap_or_default();
        let android = code
            .recipe_settings
            .get("android")
            .cloned()
            .unwrap_or_default();
        seen.push(format!("destination {:?}", ios.get("destination")));
        seen.push(format!(
            "sdk {}",
            android.get("sdk") == Some(&sdk.display().to_string())
        ));
        // The call as the engine makes it, with the values themselves, replays the recording.
        let call = ToolCall::new(
            "xcodebuild",
            [
                "-destination".to_owned(),
                destination.to_owned(),
                format!("{}/platform-tools", sdk.display()),
            ],
            Duration::from_secs(5),
        );
        let got = code.tools.run(&call, &Cancel::new()).map(|o| o.stdout);
        seen.push(format!("replay {got:?}"));
        Outcome::ok(Value::Null)
    });
    assert_eq!(out.exit, 0);
    assert_eq!(
        seen,
        [
            format!("destination Some({destination:?})"),
            "sdk true".to_owned(),
            "replay Ok(\"built\\n\")".to_owned(),
        ]
    );
}
