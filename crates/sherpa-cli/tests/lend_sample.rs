//! The committed sample `examples/lend/` and its three inputs (16-reference-app.md FS-APP-01,
//! FS-APP-02, FS-APP-43…47): E01 runs to `done` through the production host, its models answered
//! by the authored recording (`SHERPA_RECORDING`) and its tools by the tool recording
//! (`SHERPA_TOOLS`), the person by the scripted developer, in a folder that starts with only the
//! people-owned files of the sample. With `SHERPA_BLESS=1` the run's end is copied to
//! `examples/lend/`. Nothing reaches a model, Xcode or Gradle.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod lend_support;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::OnceLock;

use serde_json::{Value, json};
use sherpa_base::Hash;
use sherpa_brief::model::{By, LinkKind, TurnBody};
use sherpa_model::Role;

use lend_support::{
    Cli, Developer, REQUEST, Sample, TOOLS_FROM_STAND_IN, author_inputs, entries, env, fresh,
    inputs, install_packs, link, model_calls, role_of, sample_dir, write_entries,
};

/// The one run of E01 on the committed inputs that the tests below read.
fn produced() -> &'static Sample {
    static RUN: OnceLock<Sample> = OnceLock::new();
    RUN.get_or_init(Sample::produce)
}

/// The run log entries of `kind` of the project at `root`.
fn logged(root: &Path, kind: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir(root.join(".sherpa/runs")) else {
        return out;
    };
    for log in dir.filter_map(Result::ok) {
        for line in std::fs::read_to_string(log.path()).unwrap().lines() {
            let v: Value = serde_json::from_str(line).unwrap();
            if v["kind"] == kind {
                out.push(v);
            }
        }
    }
    out
}

/// The providers the run logs of the project at `root` name on a call.
fn providers(root: &Path) -> BTreeSet<String> {
    logged(root, "call")
        .iter()
        .filter_map(|v| v["provider"].as_str().map(str::to_owned))
        .collect()
}

/// The sample's configuration names one provider; the recording stands in for it.
fn configured() -> BTreeSet<String> {
    BTreeSet::from(["subscription".to_owned()])
}

// spec: FS-APP-01
#[test]
fn fs_app_01_creation_starts_from_the_request() {
    let first = link(&sample_dir(), 1);
    assert_eq!(first.kind, LinkKind::Functional);
    let turn = first.turns.first().unwrap();
    assert_eq!(turn.n, 1);
    assert_eq!(turn.by, By::Developer);
    match &turn.body {
        TurnBody::Request(said) => assert_eq!(said.text.as_bytes(), REQUEST.as_bytes()),
        other => panic!("turn 1 is not the request: {other:?}"),
    }
}

// spec: FS-APP-02
#[test]
fn fs_app_02_sample_is_reproduced_from_its_inputs() {
    let run = produced();
    run.compare_or_bless(&sample_dir());
    assert_eq!(run.unused, Vec::<String>::new(), "unused recording entries");
    // Zero real model calls: every call the run logs went to the one configured provider, which
    // the recording replaces.
    assert_eq!(providers(run.dir.path()), configured());
    // The role table the snapshot groups by is the engine's: every logged call's role is it.
    for (label, role, _) in model_calls(run.dir.path()) {
        assert_eq!(role_of(&label), Some(role.as_str()), "the role of {label}");
    }
}

// spec: FS-APP-43, FS-APP-44
#[test]
fn fs_app_43_inputs_answer_every_call_of_e01() {
    // Authoring E01 against the committed inputs gives them back: every call has its entry, in
    // call order, and the tool recording is what the tools answer. With `SHERPA_BLESS=1` the run
    // writes them, the implementer's bodies taken from `SHERPA_LEND_UNITS` when it names a folder
    // of unit files (`<target>/<path under generated/<target>>`).
    let i = inputs();
    let units = std::env::var("SHERPA_LEND_UNITS")
        .ok()
        .map(std::path::PathBuf::from);
    let authored = author_inputs(units);
    if std::env::var("SHERPA_BLESS").as_deref() == Ok("1") {
        std::fs::write(&i.recording, &authored.recording).unwrap();
        if TOOLS_FROM_STAND_IN {
            std::fs::write(&i.tools, &authored.tools).unwrap();
        }
        return;
    }
    assert!(
        authored.recording == std::fs::read_to_string(&i.recording).unwrap(),
        "the recording is not what authoring E01 gives (SHERPA_BLESS=1 rewrites it)"
    );
    if TOOLS_FROM_STAND_IN {
        assert!(
            authored.tools == std::fs::read(&i.tools).unwrap(),
            "the tool recording is not what authoring E01 gives (SHERPA_BLESS=1 rewrites it)"
        );
    }
}

// spec: FS-APP-43
#[test]
fn fs_app_43_missing_label_fails_without_fallback() {
    let i = inputs();
    let scratch = tempfile::tempdir().unwrap();
    let mut all = entries(&i.recording);
    let at = all
        .iter()
        .position(|(l, _)| l.starts_with("ir.write.clarify:"))
        .unwrap();
    let (label, _) = all.remove(at);
    let recording = scratch.path().join("recording.yaml");
    write_entries(&recording, &all);
    let dir = fresh(&sample_dir());
    install_packs(dir.path(), &recording, &i.tools);
    let mut cli = Cli::production(dir.path(), env(&recording, &i.tools));
    // E01 stops at the step whose call has no entry: its failure waits for a person, and the
    // scripted developer has no act for a failure.
    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Developer::of(&i.script, "e01").run_e01(&mut cli);
    }));
    assert!(ended.is_err(), "E01 reached done without {label}");
    let unrecorded: Vec<Value> = logged(dir.path(), "stop")
        .into_iter()
        .filter(|s| s["diagnostic"] == "model/unrecorded")
        .collect();
    // The step's first attempt names the label; its further attempts (`<label>:2`, …) have no
    // entry either, and each stops naming its own.
    assert_eq!(
        unrecorded.first().map(|s| s["label"].clone()),
        Some(json!(label)),
        "the first stop names {label}"
    );
    assert!(
        unrecorded.iter().all(|s| {
            let l = s["label"].as_str().unwrap_or_default();
            l == label
                || l.strip_prefix(label.as_str())
                    .is_some_and(|k| k.starts_with(':'))
        }),
        "every stop names an attempt of {label}: {unrecorded:?}"
    );
    assert!(
        model_calls(dir.path()).iter().all(|(l, _, _)| l != &label),
        "nothing answered {label}"
    );
    assert_eq!(providers(dir.path()), configured());
}

// spec: FS-APP-43
#[test]
fn fs_app_43_unused_entry_is_reported() {
    let i = inputs();
    let scratch = tempfile::tempdir().unwrap();
    let mut all = entries(&i.recording);
    let extra = "g2.rule:lend.extra:00000000";
    all.push((
        extra.to_owned(),
        json!({"label": extra, "output": {"findings": []}}),
    ));
    let recording = scratch.path().join("recording.yaml");
    write_entries(&recording, &all);
    let run = Sample::produce_with(&sample_dir(), &recording, &i.tools, &i.script);
    assert_eq!(run.unused, [extra.to_owned()]);
}

// spec: FS-APP-44
#[test]
fn fs_app_44_every_role_has_an_entry() {
    let i = inputs();
    let mut by_role: BTreeMap<&str, usize> = BTreeMap::new();
    for (label, _) in entries(&i.recording) {
        let role = role_of(&label).unwrap_or_else(|| panic!("{label} is no step's label"));
        *by_role.entry(role).or_default() += 1;
    }
    // E01 calls every role but the two only later scenarios call: the escalation implementer (a
    // unit whose attempts are spent) and the diff reader (spec 16's reading of 2026-12-18).
    let later = [Role::EscalationImplementer, Role::DiffReader];
    for role in Role::ALL {
        if later.contains(&role) {
            continue;
        }
        assert!(
            by_role.get(role.as_str()).copied().unwrap_or(0) > 0,
            "no entry answers the role {}",
            role.as_str()
        );
    }
}

// spec: FS-APP-45
#[test]
fn fs_app_45_bad_authored_answer_is_refused_like_a_model_answer() {
    let i = inputs();
    let scratch = tempfile::tempdir().unwrap();
    let mut all = entries(&i.recording);
    let at = all
        .iter()
        .position(|(l, _)| l.starts_with("architecture.propose:"))
        .unwrap();
    let (label, good) = all[at].clone();
    let mut bad = good.clone();
    bad["output"]["proposals"][0]["options"][0]["downside"] = json!("");
    all[at] = (label.clone(), bad);
    // The architect's second attempt, as a model is asked again after a refusal (FS-BRIEF-34).
    let retry = format!("{label}:2");
    let mut again = good;
    again["label"] = json!(retry);
    all.insert(at + 1, (retry.clone(), again));
    let recording = scratch.path().join("recording.yaml");
    write_entries(&recording, &all);
    let dir = fresh(&sample_dir());
    install_packs(dir.path(), &recording, &i.tools);
    let mut cli = Cli::production(dir.path(), env(&recording, &i.tools));
    let (id, st) = Developer::of(&i.script, "e01").run_e01_until(&mut cli, &|st| {
        st["waiting"]["acts"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == "accept"))
    });
    let calls: Vec<String> = model_calls(dir.path())
        .into_iter()
        .map(|(l, _, _)| l)
        .filter(|l| l.starts_with("architecture.propose:"))
        .collect();
    assert_eq!(calls, [label, retry], "the refused answer is asked again");
    // What reaches the person is the second answer: every option has its downside.
    let flow: sherpa_base::RecordId = id.parse().unwrap();
    let hash: Hash = serde_json::from_value(st["waiting"]["packet"].clone()).unwrap();
    let packet = sherpa_engine::interview::propose::read_packet(dir.path(), &flow, &hash).unwrap();
    assert!(packet.proposals.iter().all(|m| {
        m.proposal
            .options
            .iter()
            .all(|o| !o.downside.trim().is_empty())
    }));
}

// spec: FS-APP-46
#[test]
fn fs_app_46_recording_holds_no_developer_text() {
    let i = inputs();
    let text = std::fs::read_to_string(&i.script).unwrap();
    let script = sherpa_text::read(&text, "script.yaml")
        .root
        .map_or(Value::Null, |n| n.to_json());
    // The script's answers in the scenarios the recording answers; the G0 variants
    // (FS-APP-33) are other people's words, which a model's text may happen to equal.
    let mut said = Vec::new();
    for (key, part) in script.as_object().unwrap() {
        if key != "variants" {
            strings(part, &mut said);
        }
    }
    said.push(REQUEST.to_owned());
    // An answer is a sentence: a word or two ("No.", "yes", a topic's name) occurs in any text.
    said.retain(|s| s.split_whitespace().count() >= 4);
    let mut found = Vec::new();
    for (label, entry) in entries(&i.recording) {
        let mut written = Vec::new();
        strings(&entry["output"], &mut written);
        for w in &written {
            for s in &said {
                if w.contains(s.as_str()) {
                    found.push(format!("{label}: {s}"));
                }
            }
        }
    }
    assert_eq!(
        found,
        Vec::<String>::new(),
        "developer text in the recording"
    );
    // The tool recording is program output only.
    let tools = std::fs::read_to_string(&i.tools).unwrap();
    for s in &said {
        assert!(
            !tools.contains(s.as_str()),
            "developer text in the tools: {s}"
        );
    }
}

/// Every string of `v`, in document order.
fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        Value::Object(o) => o.values().for_each(|x| strings(x, out)),
        _ => {}
    }
}

// spec: FS-APP-47
#[test]
fn fs_app_47_recording_snapshot_matches_review() {
    let i = inputs();
    let mut groups: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (label, entry) in entries(&i.recording) {
        let role = role_of(&label).unwrap_or_else(|| panic!("{label} is no step's label"));
        let bytes = sherpa_base::to_canonical_bytes(&entry).unwrap();
        groups
            .entry(role)
            .or_default()
            .push(format!("- `{label}` {}", Hash::of_bytes(&bytes).short(12)));
    }
    let mut snapshot = String::from(
        "# Lend's authored recording, for review (16-reference-app.md FS-APP-47)\n\n\
         Each entry of `examples/lend-inputs/recording.yaml` by scenario and role, in the\n\
         recording's order, with the first 12 hex digits of the SHA-256 of its canonical JSON.\n\
         A change to the recording changes this file in the same commit (`SHERPA_BLESS=1`).\n\n\
         ## E01\n",
    );
    for role in Role::ALL {
        let Some(lines) = groups.get(role.as_str()) else {
            continue;
        };
        let _ = write!(snapshot, "\n### {} ({})\n\n", role.as_str(), lines.len());
        for l in lines {
            snapshot.push_str(l);
            snapshot.push('\n');
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/lend_recording.md");
    if std::env::var("SHERPA_BLESS").as_deref() == Ok("1") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &snapshot).unwrap();
        return;
    }
    let reviewed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        reviewed == snapshot,
        "the recording changed: update tests/snapshots/lend_recording.md (SHERPA_BLESS=1)"
    );
}

// spec: FS-APP-11
#[test]
fn fs_app_11_every_port_has_a_native_module_per_target() {
    let root = sample_dir();
    let mut ports = Vec::new();
    for entry in std::fs::read_dir(root.join(".sherpa/ir")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "yaml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let ir = sherpa_text::read(&text, "ir.yaml")
            .root
            .map_or(Value::Null, |n| n.to_json());
        if ir["kind"] == "port" {
            ports.push(ir);
        }
    }
    assert_eq!(ports.len(), 4, "Lend has four ports");
    for ir in &ports {
        for target in ["ios", "android"] {
            let module = ir["implementations"][target]["module"]
                .as_str()
                .unwrap_or_else(|| panic!("{} has no {target} module", ir["id"]));
            assert!(
                module.starts_with(&format!("native/{target}/")),
                "{} on {target}: {module} is not under native/",
                ir["id"]
            );
            assert!(
                root.join(module).is_dir(),
                "{} on {target}: no module at {module}",
                ir["id"]
            );
        }
    }
    // No port's implementation is under generated/: the generated tree holds the ports' code
    // (protocol, fakes, contract kits), never a module people wrote.
    for module in ports
        .iter()
        .flat_map(|ir| ["ios", "android"].map(|t| ir["implementations"][t]["module"].clone()))
    {
        let name = Path::new(module.as_str().unwrap())
            .file_name()
            .unwrap()
            .to_owned();
        for target in ["ios", "android"] {
            assert!(
                !root.join("generated").join(target).join(&name).exists(),
                "{} is under generated/{target}",
                name.to_string_lossy()
            );
        }
    }
}
