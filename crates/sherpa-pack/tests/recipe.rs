//! Running recipes against tool recordings (`docs/rewrite/spec/10-packs.md` FS-PACK-30 to
//! FS-PACK-37). No test starts a platform tool; the one real program is `sh` sleeping, to prove a
//! timeout kills.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use sherpa_base::{Cancel, Diagnostic};
use sherpa_pack::model::Fact;
use sherpa_pack::recipe::{
    self, Call, CheckResult, Ended, Environment, Inputs, Outcome, RoleResult, Roots,
};
use sherpa_pack::{Files, Pack, load};
use sherpa_tools::{Exit, ProcessRunner, Recording, Replay, ToolCall, ToolOutcome, ToolRunner};

/// The test pack with `recipes` appended to its manifest and `extra` files added.
fn pack(recipes: &str, extra: &[(&str, &str)]) -> Pack {
    let mut files: Files = BTreeMap::from([
        (
            "pack.yaml".to_owned(),
            format!("{}{recipes}", common::MANIFEST).into_bytes(),
        ),
        (
            "templates/Port.tpl".to_owned(),
            b"{% for op in file.operations %}\nfunc {{ op | camel }}()\n{% endfor %}\n".to_vec(),
        ),
    ]);
    for (path, text) in extra {
        files.insert((*path).to_owned(), text.as_bytes().to_vec());
    }
    let loaded = load(files, Some("ios"));
    loaded.pack.unwrap_or_else(|| {
        panic!(
            "the pack loads: {:?}",
            loaded
                .diagnostics
                .iter()
                .map(|d| (d.rule.as_str(), d.pointer.clone()))
                .collect::<Vec<_>>()
        )
    })
}

/// A copy of a project: a temporary folder with the iOS roots.
struct Project {
    _dir: tempfile::TempDir,
    roots: Roots,
}

impl Project {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let roots = Roots::of(dir.path(), "ios");
        Self { _dir: dir, roots }
    }

    fn root(&self) -> &Path {
        &self.roots.root
    }

    fn file(&self, rel: &str, bytes: &[u8]) {
        let path = self.root().join(rel);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, bytes).expect("written");
    }
}

fn call<'a>(pack: &'a Pack, project: &'a Project, inputs: Inputs) -> Call<'a> {
    Call {
        pack,
        roots: &project.roots,
        environment: Environment::Release,
        project: serde_json::json!({"name": "Lend"}),
        settings: BTreeMap::new(),
        secrets: BTreeMap::new(),
        inputs,
    }
}

/// A recorded run of `program` with `args` in the root, with the default time limit.
fn answer(program: &str, args: &[&str], exit: i32, stdout: &str) -> Recording {
    Recording {
        call: ToolCall::new(program, args.iter().copied(), Duration::from_mins(15)),
        outcome: ToolOutcome {
            exit: Exit::Code(exit),
            stdout: stdout.to_owned(),
            stderr: String::new(),
            files: BTreeMap::new(),
        },
        skipped: Vec::new(),
    }
}

fn run(call: &Call<'_>, id: &str, tools: &dyn ToolRunner) -> Outcome {
    recipe::run(call, id, tools, &Cancel::new())
}

#[track_caller]
fn failed(o: &Outcome) -> &Diagnostic {
    match &o.ended {
        Ended::Failed(d) => d,
        other => panic!("the recipe did not fail: {other:?}"),
    }
}

#[track_caller]
fn done(o: &Outcome) {
    assert_eq!(o.ended, Ended::Done, "{:?}", o.ended);
}

fn param<'d>(d: &'d Diagnostic, name: &str) -> &'d str {
    d.params.get(name).map_or("", String::as_str)
}

fn facts(o: &Outcome) -> BTreeSet<Fact> {
    match &o.result {
        RoleResult::Facts { facts } => facts.clone(),
        other => panic!("not facts: {other:?}"),
    }
}

fn fact(kind: &str, value: &str) -> Fact {
    Fact {
        kind: kind.to_owned(),
        value: value.to_owned(),
    }
}

// spec: FS-PACK-30
#[test]
fn fs_pack_30_spread_gives_one_argument_per_file() {
    let p = pack(
        "recipes:\n  lint:\n    role: lint\n    steps:\n      - run: {program: swiftlint, args: [lint, {spread: files}]}\n",
        &[],
    );
    let project = Project::new();
    let names = [
        "Sources/A B.swift",
        "Sources/C D.swift",
        "Sources/E F.swift",
    ];
    let files: Vec<String> = names
        .iter()
        .map(|n| project.root().join(n).to_string_lossy().into_owned())
        .collect();
    let recorded: Vec<String> = names.iter().map(|n| format!("{{root}}/{n}")).collect();
    let mut args = vec!["lint"];
    args.extend(recorded.iter().map(String::as_str));
    let replay = Replay::new(vec![answer("swiftlint", &args, 0, "")]);
    let inputs = Inputs {
        files: Some(files),
        ..Inputs::default()
    };
    let o = run(&call(&p, &project, inputs), "lint", &replay);
    done(&o);
    assert_eq!(o.runs.len(), 1);
    assert_eq!(o.runs[0].call.args.len(), 4);
    assert_eq!(o.runs[0].call.args[1], "{root}/Sources/A B.swift");
}

// spec: FS-PACK-30
#[test]
fn fs_pack_30_exit_not_ok_fails() {
    let p = pack(
        "recipes:\n  b:\n    role: build\n    steps:\n      - {id: probe, run: {program: xcodebuild, args: [build], ok: [0, 1]}}\n",
        &[],
    );
    let project = Project::new();
    let o = run(
        &call(&p, &project, Inputs::default()),
        "b",
        &Replay::new(vec![answer("xcodebuild", &["build"], 2, "")]),
    );
    let d = failed(&o);
    assert_eq!(d.rule.as_str(), "recipe/exit");
    assert_eq!(param(d, "step"), "probe");
    assert_eq!(param(d, "code"), "2");
    let o = run(
        &call(&p, &project, Inputs::default()),
        "b",
        &Replay::new(vec![answer("xcodebuild", &["build"], 1, "")]),
    );
    done(&o);
}

// spec: FS-PACK-30
#[cfg(unix)]
#[test]
fn fs_pack_30_timeout_kills() {
    let p = pack(
        "recipes:\n  b:\n    role: build\n    steps:\n      - run: {program: sh, args: ['-c', 'sleep 30'], timeoutSeconds: 1}\n",
        &[],
    );
    let project = Project::new();
    let tools = ProcessRunner::new(project.root());
    let started = Instant::now();
    let o = run(&call(&p, &project, Inputs::default()), "b", &tools);
    assert_eq!(failed(&o).rule.as_str(), "recipe/timeout");
    assert_eq!(o.runs[0].exit, Exit::TimedOut);
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "the program was killed"
    );
}

// spec: FS-PACK-31
#[test]
fn fs_pack_31_regex_capture_gives_every_match() {
    let p = pack(
        r#"recipes:
  c:
    role: check
    steps:
      - run:
          program: keytool
          args: [-list]
          capture: {from: stdout, as: found, parse: regex, pattern: 'SHA256:\s*(?<sha>[0-9A-F:]+)'}
      - require: {that: 'found == [{"sha": "AB:CD"}, {"sha": "EF:01"}]', message: every match in order}
      - emit: {ok: 'true'}
"#,
        &[],
    );
    let project = Project::new();
    let replay = Replay::new(vec![answer(
        "keytool",
        &["-list"],
        0,
        "SHA256: AB:CD\nSHA256: EF:01\n",
    )]);
    let o = run(&call(&p, &project, Inputs::default()), "c", &replay);
    done(&o);
}

// spec: FS-PACK-31
#[test]
fn fs_pack_31_binary_plist_reads() {
    let p = pack(
        r#"recipes:
  d:
    role: app.declared
    steps:
      - read: {path: '{{ work }}/Info.plist', parse: plist, as: info}
      - require: {that: 'info.name == "Lend" && info.modes == ["fetch", "remote-notification"]', message: values}
      - emit: {kind: '"built"', value: info.built}
"#,
        &[],
    );
    let project = Project::new();
    let mut dict = plist::Dictionary::new();
    dict.insert("name".to_owned(), plist::Value::String("Lend".to_owned()));
    dict.insert(
        "modes".to_owned(),
        plist::Value::Array(vec!["fetch".into(), "remote-notification".into()]),
    );
    let built = SystemTime::UNIX_EPOCH + Duration::from_secs(1_767_323_045);
    dict.insert("built".to_owned(), plist::Value::Date(built.into()));
    let mut bytes = Vec::new();
    plist::to_writer_binary(&mut bytes, &plist::Value::Dictionary(dict)).expect("binary plist");
    assert!(bytes.starts_with(b"bplist"));
    project.file(".sherpa/cache/build/ios/Info.plist", &bytes);
    let o = run(
        &call(&p, &project, Inputs::default()),
        "d",
        &Replay::new(vec![]),
    );
    done(&o);
    assert_eq!(
        facts(&o),
        BTreeSet::from([fact("built", "2026-01-02T03:04:05Z")])
    );
}

const MANIFEST_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="app.lend">
  <uses-permission android:name="android.permission.INTERNET"/>
  <uses-permission android:name="android.permission.POST_NOTIFICATIONS"/>
  <application android:label="Lend">
    <uses-permission android:name="android.permission.CAMERA"/>
  </application>
</manifest>
"#;

// spec: FS-PACK-31
#[test]
fn fs_pack_31_xml_elements_at_any_depth() {
    let p = pack(
        r#"recipes:
  d:
    role: library.declared
    steps:
      - read: {path: '{{ work }}/AndroidManifest.xml', parse: xml, elements: uses-permission, as: perms}
      - each:
          in: perms
          as: perm
          steps:
            - emit: {kind: '"permission"', value: 'perm.attributes["android:name"]'}
      - let: {names: 'perms.map(p, p.attributes["android:name"])'}
      - require:
          that: 'names == ["android.permission.INTERNET", "android.permission.POST_NOTIFICATIONS", "android.permission.CAMERA"]'
          message: document order
"#,
        &[],
    );
    let project = Project::new();
    project.file(
        ".sherpa/cache/build/ios/AndroidManifest.xml",
        MANIFEST_XML.as_bytes(),
    );
    let o = run(
        &call(&p, &project, Inputs::default()),
        "d",
        &Replay::new(vec![]),
    );
    done(&o);
    assert_eq!(facts(&o).len(), 3);
}

// spec: FS-PACK-31
#[test]
fn fs_pack_31_invalid_json_fails() {
    let p = pack(
        "recipes:\n  b:\n    role: build\n    steps:\n      - {id: describe, run: {program: xcodebuild, args: [-list, -json], capture: {from: stdout, as: list, parse: json}}}\n",
        &[],
    );
    let project = Project::new();
    let replay = Replay::new(vec![answer("xcodebuild", &["-list", "-json"], 0, "{oops")]);
    let o = run(&call(&p, &project, Inputs::default()), "b", &replay);
    let d = failed(&o);
    assert_eq!(d.rule.as_str(), "recipe/parse");
    assert_eq!(param(d, "step"), "describe");
}

// spec: FS-PACK-32
#[test]
fn fs_pack_32_when_skips_a_step() {
    let p = pack(
        "recipes:\n  b:\n    role: build\n    steps:\n      - {when: 'form == \"xcframework\"', run: {program: xcodebuild, args: [-create-xcframework]}}\n",
        &[],
    );
    let project = Project::new();
    let inputs = Inputs {
        form: Some("spm".to_owned()),
        ..Inputs::default()
    };
    let o = run(&call(&p, &project, inputs), "b", &Replay::new(vec![]));
    done(&o);
    assert_eq!(o.runs.len(), 0, "the program was not called");
}

// spec: FS-PACK-32
#[test]
fn fs_pack_32_require_fails_with_the_pack_message() {
    let p = pack(
        r#"recipes:
  k:
    role: app.package
    steps:
      - files: {in: '{{ work }}/export', glob: '*.ipa', as: found}
      - require: {that: 'size(found) > 0', message: no built product}
      - emit: {artifact: {path: 'found[0]', kind: '"ipa"'}}
"#,
        &[],
    );
    let project = Project::new();
    let o = run(
        &call(&p, &project, Inputs::default()),
        "k",
        &Replay::new(vec![]),
    );
    let d = failed(&o);
    assert_eq!(d.rule.as_str(), "recipe/require");
    assert_eq!(param(d, "message"), "no built product");
}

const INFO_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Lend</string>
  <key>UIBackgroundModes</key><string>fetch</string>
</dict>
</plist>
"#;

// spec: FS-PACK-32
#[test]
fn fs_pack_32_json_kind_mismatch_is_an_evaluation_error() {
    let p = pack(
        r#"recipes:
  d:
    role: app.declared
    steps:
      - read: {path: '{{ work }}/Lend.app/Info.plist', parse: plist, as: info}
      - each:
          in: info.UIBackgroundModes
          as: mode
          steps:
            - emit: {kind: '"backgroundMode"', value: mode}
"#,
        &[],
    );
    let project = Project::new();
    project.file(
        ".sherpa/cache/build/ios/Lend.app/Info.plist",
        INFO_XML.as_bytes(),
    );
    let o = run(
        &call(&p, &project, Inputs::default()),
        "d",
        &Replay::new(vec![]),
    );
    let d = failed(&o);
    assert_eq!(d.rule.as_str(), "recipe/eval");
    assert_eq!(param(d, "kind"), "expr/eval-type");
}

// spec: FS-PACK-32
#[test]
fn fs_pack_32_a_name_is_bound_once() {
    let p = pack(
        "recipes:\n  b:\n    role: build\n    steps:\n      - let: {x: '1'}\n      - let: {x: '2'}\n",
        &[],
    );
    let project = Project::new();
    let o = run(
        &call(&p, &project, Inputs::default()),
        "b",
        &Replay::new(vec![]),
    );
    let d = failed(&o);
    assert_eq!(d.rule.as_str(), "pack/expr");
    assert_eq!(param(d, "name"), "x");
}

// spec: FS-PACK-33
#[test]
fn fs_pack_33_write_outside_work_is_refused() {
    let p = pack(
        "recipes:\n  s:\n    role: library.stage\n    steps:\n      - copy: {from: '{{ root }}/Package.swift', to: '{{ root }}/Library'}\n",
        &[],
    );
    let project = Project::new();
    project.file("Package.swift", b"// swift-tools-version: 6.0\n");
    let o = run(
        &call(&p, &project, Inputs::default()),
        "s",
        &Replay::new(vec![]),
    );
    let d = failed(&o);
    assert_eq!(d.rule.as_str(), "recipe/outside");
    assert_eq!(param(d, "path"), "{root}/Library");
    assert!(
        !project.root().join("Library").exists(),
        "nothing was copied"
    );
}

// spec: FS-PACK-33
#[test]
fn fs_pack_33_scan_finds_literals() {
    let p = pack(
        r#"recipes:
  d:
    role: app.declared
    steps:
      - scan: {in: '{{ work }}/Lend.app', for: '["otherName", "hostOnlyName"]', as: found}
      - require: {that: 'found == ["hostOnlyName"]', message: found}
      - each:
          in: found
          as: name
          steps:
            - emit: {kind: '"hostOnly"', value: name}
"#,
        &[],
    );
    let project = Project::new();
    project.file(
        ".sherpa/cache/build/ios/Lend.app/Lend",
        b"\xcf\xfa\xed\xfe\x00\x01hostOnlyName\x00\xff",
    );
    let o = run(
        &call(&p, &project, Inputs::default()),
        "d",
        &Replay::new(vec![]),
    );
    done(&o);
    assert_eq!(
        facts(&o),
        BTreeSet::from([fact("hostOnly", "hostOnlyName")])
    );
}

// spec: FS-PACK-33
#[test]
fn fs_pack_33_files_are_sorted() {
    let p = pack(
        r#"recipes:
  b:
    role: build
    steps:
      - files: {in: '{{ work }}/out', glob: '**/*.txt', as: found}
      - require:
          that: 'found == [work + "/out/a.txt", work + "/out/b.txt", work + "/out/sub/c.txt"]'
          message: ascending order
"#,
        &[],
    );
    let project = Project::new();
    for name in ["out/sub/c.txt", "out/b.txt", "out/a.txt", "out/d.log"] {
        project.file(&format!(".sherpa/cache/build/ios/{name}"), b"x");
    }
    let o = run(
        &call(&p, &project, Inputs::default()),
        "b",
        &Replay::new(vec![]),
    );
    done(&o);
}

// spec: FS-PACK-34
#[test]
fn fs_pack_34_failure_stops_the_recipe() {
    let p = pack(
        r"recipes:
  b:
    role: build
    steps:
      - run: {program: one, args: []}
      - {id: two, run: {program: two, args: []}}
      - run: {program: three, args: []}
      - run: {program: four, args: []}
",
        &[],
    );
    let project = Project::new();
    let replay = Replay::new(vec![
        answer("one", &[], 0, "1\n"),
        answer("two", &[], 3, "2\n"),
    ]);
    let o = run(&call(&p, &project, Inputs::default()), "b", &replay);
    let d = failed(&o);
    assert_eq!(d.rule.as_str(), "recipe/exit");
    assert_eq!(param(d, "step"), "two");
    assert_eq!(o.runs.len(), 2, "steps three and four did not run");
    assert_eq!(o.output, "1\n2\n");
}

// spec: FS-PACK-34
#[test]
fn fs_pack_34_a_call_shares_its_bindings() {
    let p = pack(
        r#"recipes:
  stage:
    role: library.stage
    steps:
      - let: {staged: '"Staged"'}
  consumer:
    role: library.consumer
    steps:
      - call: stage
      - require: {that: 'staged == "Staged"', message: the callee's binding}
"#,
        &[],
    );
    let project = Project::new();
    let o = run(
        &call(&p, &project, Inputs::default()),
        "consumer",
        &Replay::new(vec![]),
    );
    done(&o);
}

// spec: FS-PACK-35
#[test]
fn fs_pack_35_check_without_ok_fails() {
    let p = pack(
        "recipes:\n  c:\n    role: check\n    steps:\n      - emit: {message: '\"fine\"'}\n",
        &[],
    );
    let project = Project::new();
    let o = run(
        &call(&p, &project, Inputs::default()),
        "c",
        &Replay::new(vec![]),
    );
    assert_eq!(failed(&o).rule.as_str(), "recipe/result");
    assert_eq!(
        o.result,
        RoleResult::Check(CheckResult {
            message: Some("fine".to_owned()),
            ..CheckResult::default()
        }),
        "what was emitted is kept with the failure"
    );
}

// spec: FS-PACK-35
#[test]
fn fs_pack_35_facts_are_a_set() {
    let recipe = |first: &str, second: &str| {
        pack(
            &format!(
                "recipes:\n  d:\n    role: app.declared\n    steps:\n      - emit: {{kind: '\"usage\"', value: '\"{first}\"'}}\n      - emit: {{kind: '\"usage\"', value: '\"{second}\"'}}\n"
            ),
            &[],
        )
    };
    let project = Project::new();
    let a = recipe("camera", "photos");
    let b = recipe("photos", "camera");
    let one = run(
        &call(&a, &project, Inputs::default()),
        "d",
        &Replay::new(vec![]),
    );
    let two = run(
        &call(&b, &project, Inputs::default()),
        "d",
        &Replay::new(vec![]),
    );
    done(&one);
    assert_eq!(one.result, two.result);
}

// spec: FS-PACK-35
#[test]
fn fs_pack_35_emit_in_an_output_role_is_refused() {
    let p = pack(
        "recipes:\n  b:\n    role: build\n    steps:\n      - emit: {kind: '\"x\"', value: '\"y\"'}\n",
        &[],
    );
    let project = Project::new();
    let o = run(
        &call(&p, &project, Inputs::default()),
        "b",
        &Replay::new(vec![]),
    );
    assert_eq!(failed(&o).rule.as_str(), "recipe/result");
    assert_eq!(o.runs.len(), 0);
}

// spec: FS-PACK-36
#[test]
fn fs_pack_36_shell_script_runs_as_a_program() {
    let p = pack(
        "recipes:\n  s:\n    role: library.stage\n    steps:\n      - run: {program: sh, args: ['{{ pack }}/scripts/stage.sh', --into, '{{ work }}/stage']}\n",
        &[("scripts/stage.sh", "#!/bin/sh\nmkdir -p \"$2\"\n")],
    );
    let project = Project::new();
    let replay = Replay::new(vec![answer(
        "sh",
        &[
            "{root}/.sherpa/packs/ios/scripts/stage.sh",
            "--into",
            "{work}/stage",
        ],
        0,
        "",
    )]);
    let o = run(&call(&p, &project, Inputs::default()), "s", &replay);
    done(&o);
    assert_eq!(o.runs[0].call.program, "sh");
}

// spec: FS-PACK-27
#[test]
fn fs_pack_27_secret_only_in_the_environment() {
    let p = pack(
        r#"settings:
  keystorePassword: {scope: secret, type: secret, group: publish, description: The password.}
recipes:
  k:
    role: app.package
    steps:
      - run:
          program: apksigner
          args: [sign]
          env: {KS_PASS: {secret: keystorePassword}}
      - emit: {artifact: {path: 'work + "/app.aab"', kind: '"aab"'}}
"#,
        &[],
    );
    let project = Project::new();
    let mut recorded = answer("apksigner", &["sign"], 0, "signed with hunter2\n");
    recorded.call = recorded.call.with_secret("KS_PASS", "anything");
    let replay = Replay::new(vec![recorded]);
    let mut c = call(&p, &project, Inputs::default());
    c.secrets = BTreeMap::from([("keystorePassword".to_owned(), "hunter2".to_owned())]);
    let o = run(&c, "k", &replay);
    done(&o);
    assert_eq!(o.output, "signed with ****\n");
    let logged = serde_json::to_string(&o.runs).expect("json");
    assert!(!logged.contains("hunter2"), "{logged}");
    assert!(logged.contains("<secret>"), "{logged}");
}

// spec: FS-PACK-27
#[cfg(unix)]
#[test]
fn fs_pack_27_a_real_program_receives_the_secret() {
    let p = pack(
        r#"settings:
  keystorePassword: {scope: secret, type: secret, group: publish, description: The password.}
recipes:
  b:
    role: build
    steps:
      - run:
          program: sh
          args: ['-c', 'printf "%s" "$KS_PASS"']
          env: {KS_PASS: {secret: keystorePassword}}
"#,
        &[],
    );
    let project = Project::new();
    let mut c = call(&p, &project, Inputs::default());
    c.secrets = BTreeMap::from([("keystorePassword".to_owned(), "hunter2".to_owned())]);
    let o = run(&c, "b", &ProcessRunner::new(project.root()));
    done(&o);
    assert_eq!(
        o.output, "****",
        "the program printed the value, kept redacted"
    );
}

// spec: FS-PACK-37
#[test]
fn fs_pack_37_unrecorded_program_fails() {
    let p = pack(
        "recipes:\n  r:\n    role: app.release\n    steps:\n      - run: {program: xcodebuild, args: [archive]}\n",
        &[],
    );
    let project = Project::new();
    let o = run(
        &call(&p, &project, Inputs::default()),
        "r",
        &Replay::new(vec![]),
    );
    assert_eq!(failed(&o).rule.as_str(), "tool/unrecorded");
    assert_eq!(o.runs.len(), 0, "no program ran");
}

// spec: FS-PACK-37
#[test]
fn fs_pack_37_recorded_files_are_placed() {
    let p = pack(
        r#"recipes:
  r:
    role: app.release
    steps:
      - run: {program: xcodebuild, args: [archive, -archivePath, '{{ work }}/Lend.xcarchive']}
  d:
    role: app.declared
    steps:
      - read: {path: '{{ work }}/Lend.xcarchive/Info.plist', parse: plist, as: info}
      - emit: {kind: '"name"', value: info.CFBundleName}
"#,
        &[],
    );
    let project = Project::new();
    let mut release = answer(
        "xcodebuild",
        &["archive", "-archivePath", "{work}/Lend.xcarchive"],
        0,
        "",
    );
    release.outcome.files = BTreeMap::from([(
        "{work}/Lend.xcarchive/Info.plist".to_owned(),
        INFO_XML.as_bytes().to_vec(),
    )]);
    let replay = Replay::new(vec![release]);
    let c = call(&p, &project, Inputs::default());
    done(&run(&c, "r", &replay));
    let o = run(&c, "d", &replay);
    done(&o);
    assert_eq!(facts(&o), BTreeSet::from([fact("name", "Lend")]));
}

// spec: FS-PACK-37
#[test]
fn fs_pack_37_recording_moves_between_copies() {
    let p = pack(
        r"recipes:
  b:
    role: build
    steps:
      - run: {program: xcodebuild, args: [-project, '{{ root }}/Lend.xcodeproj', -derivedDataPath, '{{ work }}/dd'], cwd: '{{ root }}'}
",
        &[],
    );
    let mut recorded = answer(
        "xcodebuild",
        &[
            "-project",
            "{root}/Lend.xcodeproj",
            "-derivedDataPath",
            "{work}/dd",
        ],
        0,
        "** BUILD SUCCEEDED **\n",
    );
    recorded.call = recorded.call.in_folder("{root}");
    let recording = serde_json::to_string(&recorded).expect("json");
    for _ in 0..2 {
        let project = Project::new();
        let replay = Replay::new(vec![serde_json::from_str(&recording).expect("parsed")]);
        let o = run(&call(&p, &project, Inputs::default()), "b", &replay);
        done(&o);
    }
}
