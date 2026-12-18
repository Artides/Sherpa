//! The methods bound onto the engine's generation, oracle, pack, release and G0 functions
//! (14-protocol.md FS-PROTO-02), each through both fronts on two private copies of Lend after E01:
//! the same exit and the same JSON, and a read writes nothing. The engine's own test support runs
//! E01 to `done` once in this run (models scripted, tools stood in by the engine's `Lab`). Nothing
//! reaches a model, Xcode or Gradle.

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

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_support::{Flow, project_files};
use serde_json::{Value, json};
use sherpa_base::{Cancel, Timestamp};
use sherpa_engine::flow::Code;
use sherpa_engine::gate::{evaluator, g4};
use sherpa_engine::generate::run::Limits;
use sherpa_engine::interview::{Env, Settings};
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_server::{Options, listen};
use support::Client;

/// A host on one of the engine's test flows: its world, its packs, its `Lab` and its writer; the
/// call's own cancel signal reaches the code side.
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
    fn packs(&self) -> Option<&std::collections::BTreeMap<String, sherpa_pack::load::Pack>> {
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

/// One front: a method with its parameters in, the exit and the JSON out.
trait Front {
    fn call(&mut self, method: &str, params: Value) -> (u8, Value);
}

/// The server, over one connection.
struct Wire(Client);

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

/// The command line, run in this process on the same host type.
struct Line {
    host: Arc<FlowHost>,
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

fn options() -> Options {
    Options {
        watch: Duration::from_millis(200),
        ..Options::default()
    }
}

/// A private copy of Lend after E01.
fn lend() -> Arc<FlowHost> {
    Arc::new(FlowHost(Flow::after_e01(g2_support::none())))
}

/// Lend's targets as `.sherpa/config.yaml` lists them (13 FS-REL-01), and the machine paths of
/// `init` (01 FS-REC-02), on a copy.
fn configured(root: &Path) {
    std::fs::write(
        root.join(".sherpa/config.yaml"),
        "targets: [android, ios]\n",
    )
    .unwrap();
    sherpa_engine::records::write_gitignore(root).unwrap();
}

/// The project's files, the server's own folder left out (it lives only while it runs).
fn files(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut f = project_files(root);
    f.retain(|k, _| !k.starts_with(".sherpa/run/"));
    f
}

/// What one method did on both fronts.
struct Both {
    exit: u8,
    value: Value,
    line: Arc<FlowHost>,
    wire: Arc<FlowHost>,
    /// The project before the call (the CLI's copy).
    before: std::collections::BTreeMap<String, Vec<u8>>,
}

/// Runs `method` with `params` through the CLI on one fresh copy and through the server on
/// another, each prepared by `setup`: both give the same exit and the same JSON, and a read leaves
/// both projects byte-identical.
fn both(method: &str, params: &Value, setup: &dyn Fn(&Path)) -> Both {
    let line_host = lend();
    let wire_host = lend();
    setup(line_host.root());
    setup(wire_host.root());
    let before = files(line_host.root());
    assert_eq!(before, files(wire_host.root()), "the copies differ");
    let mut line = Line {
        host: Arc::clone(&line_host),
    };
    let (exit, value) = line.call(method, params.clone());
    let server = listen(Arc::clone(&wire_host) as Arc<dyn Host>, options()).unwrap();
    let mut wire = Wire(Client::hello(&server.socket));
    let (wire_exit, wire_value) = wire.call(method, params.clone());
    server.stop();
    assert_eq!(
        (wire_exit, &wire_value),
        (exit, &value),
        "{method}: the fronts differ"
    );
    assert_eq!(
        files(line_host.root()),
        files(wire_host.root()),
        "{method}: the projects differ"
    );
    let m = sherpa_protocol::table::method(method).unwrap();
    if m.kind == sherpa_protocol::table::Kind::Read {
        assert_eq!(
            changed(&before, &files(line_host.root())),
            Vec::<String>::new(),
            "{method}: a read wrote"
        );
    }
    Both {
        exit,
        value,
        line: line_host,
        wire: wire_host,
        before,
    }
}

fn nothing(_: &Path) {}

/// The paths whose bytes differ between two pictures of a project.
fn changed(
    a: &std::collections::BTreeMap<String, Vec<u8>>,
    b: &std::collections::BTreeMap<String, Vec<u8>>,
) -> Vec<String> {
    let mut out: Vec<String> = a
        .keys()
        .chain(b.keys())
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect();
    out.sort();
    out.dedup();
    out
}

const LOAN: &str = "generated/ios/Sources/LendDomain/Loan.swift";

// spec: FS-GEN-42, FS-GEN-12
#[test]
fn fs_gen_42_quiet_after_generate_on_both_fronts() {
    let plan = both("generate.plan", &json!({}), &nothing);
    assert_eq!(plan.exit, 0, "{}", plan.value);
    for target in ["android", "ios"] {
        let units = plan.value["targets"][target]["units"].as_array().unwrap();
        assert!(!units.is_empty(), "{target}");
        for u in units {
            assert_eq!(u["state"], "current", "{u}");
        }
        assert_eq!(plan.value["targets"][target]["removals"], json!([]));
    }
    let replay = both("replay", &json!({}), &nothing);
    assert_eq!(
        (replay.exit, &replay.value),
        (0, &json!({"diagnostics": []}))
    );
}

// spec: FS-GEN-20, FS-PRIN-05
#[test]
fn fs_gen_20_generate_on_unchanged_lend_changes_nothing() {
    let g = both("generate", &json!({}), &configured);
    assert_eq!(g.exit, 0, "{}", g.value);
    for target in ["android", "ios"] {
        assert_eq!(g.value["targets"][target]["exit"], 0, "{}", g.value);
        assert_eq!(
            g.value["targets"][target]["report"]["units"],
            json!([]),
            "{}",
            g.value
        );
    }
    assert_eq!(
        changed(&g.before, &files(g.line.root())),
        Vec::<String>::new()
    );
    assert!(g.line.0.writer.written.lock().unwrap().is_empty());
}

// spec: FS-GEN-17
#[test]
fn fs_gen_17_restore_puts_back_a_template_unit() {
    let original = std::fs::read(lend().root().join(LOAN)).unwrap();
    let r = both("drift.restore", &json!({"target": "ios"}), &|root| {
        configured(root);
        std::fs::remove_file(root.join(LOAN)).unwrap();
    });
    assert_eq!(r.exit, 0, "{}", r.value);
    assert_eq!(
        r.value["targets"]["ios"]["restored"],
        json!(["Sources/LendDomain/Loan.swift"])
    );
    for host in [&r.line, &r.wire] {
        assert!(std::fs::read(host.root().join(LOAN)).unwrap() == original);
    }
    assert_eq!(
        changed(&r.before, &files(r.line.root())),
        vec![LOAN.to_owned()]
    );
}

// spec: FS-PROTO-36
#[test]
fn fs_proto_36_file_engine_gives_the_engine_bytes() {
    let e = both("file.engine", &json!({"path": LOAN}), &nothing);
    assert_eq!(e.exit, 0, "{}", e.value);
    let disk = std::fs::read_to_string(e.line.root().join(LOAN)).unwrap();
    assert_eq!(e.value["text"].as_str(), Some(disk.as_str()));
    assert_eq!(e.value.get("unknown"), None);
    let u = both(
        "file.engine",
        &json!({"path": ".sherpa/ir/lend.domain.yaml"}),
        &nothing,
    );
    assert_eq!(
        (u.exit, &u.value),
        (
            0,
            &json!({"path": ".sherpa/ir/lend.domain.yaml", "unknown": true})
        )
    );
}

// spec: FS-FLOW-47
#[test]
fn fs_flow_47_hand_list_is_a_read() {
    let h = both("hand.list", &json!({}), &nothing);
    assert_eq!(h.exit, 0, "{}", h.value);
    for target in ["android", "ios"] {
        let t = &h.value["targets"][target];
        assert_eq!(t["target"], target, "{}", h.value);
        assert_eq!(t["states"], json!({}), "{}", h.value);
    }
}

// spec: FS-SEM-43
#[test]
fn fs_sem_43_views_are_the_stored_records_trees() {
    let v = both("ir.views", &json!({"id": "lend.loans"}), &nothing);
    assert_eq!(v.exit, 0, "{}", v.value);
    let stored: Value = serde_json::from_slice(
        &std::fs::read(
            v.line
                .root()
                .join(".sherpa/tests/lend.loans/0.1.0/vectors.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let scenarios = stored["scenarios"].as_array().unwrap();
    let got = v.value["scenarios"].as_array().unwrap();
    assert_eq!(got.len(), scenarios.len());
    assert_ne!(got.len(), 0);
    for (g, s) in got.iter().zip(scenarios) {
        assert_eq!(g["id"], s["id"]);
        let records = s["records"].as_array().unwrap();
        let steps = g["steps"].as_array().unwrap();
        assert_eq!(steps.len(), records.len());
        for (step, record) in steps.iter().zip(records) {
            assert_eq!(step["step"], record["step"]);
            assert_eq!(step["view"], record["view"]);
        }
    }
    let walks: Value = serde_json::from_slice(
        &std::fs::read(
            v.line
                .root()
                .join(".sherpa/tests/lend.loans/0.1.0/walks.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let got = v.value["walks"].as_array().unwrap();
    assert_eq!(got.len(), walks["walks"].as_array().unwrap().len());
    let d = both("ir.views", &json!({"id": "lend.domain"}), &nothing);
    assert_eq!(
        (d.exit, &d.value["rule"]),
        (2, &json!("views/not-a-feature"))
    );
}

// spec: FS-SEM-41
#[test]
fn fs_sem_41_rewrite_of_a_current_oracle_changes_nothing() {
    let w = both("vectors.write", &json!({"id": "lend.loans"}), &configured);
    assert_eq!(w.exit, 0, "{}", w.value);
    assert_eq!(w.value["changed"], false);
    assert_eq!(w.value["keys"], json!([]));
    assert_eq!(
        changed(&w.before, &files(w.line.root())),
        Vec::<String>::new()
    );
    let n = both("walks.write", &json!({"id": "lend.domain"}), &configured);
    assert_eq!((n.exit, &n.value["rule"]), (5, &json!("oracle/not-held")));
    assert_eq!(
        changed(&n.before, &files(n.line.root())),
        Vec::<String>::new()
    );
}

/// The engine's iOS pack, installed in a copy as `pack install` would.
fn install_ios(root: &Path) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/ios");
    copy_dir(&from, &root.join(".sherpa/packs/ios"));
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

// spec: FS-PACK-03
#[test]
fn fs_pack_03_pack_check_is_a_read() {
    let c = both("pack.check", &json!({"pack": "ios"}), &install_ios);
    assert_eq!(c.exit, 0, "{}", c.value);
    assert!(
        c.value["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["severity"] != "error"),
        "{}",
        c.value
    );
    assert!(c.value["hash"].as_str().unwrap().starts_with("sha256:"));
    let missing = both("pack.check", &json!({"pack": "web"}), &nothing);
    assert_eq!(
        (missing.exit, &missing.value["rule"]),
        (2, &json!("pack/missing"))
    );
}

// spec: FS-REL-01, FS-REL-02
#[test]
fn fs_rel_01_unknown_target_is_usage_on_both_fronts() {
    let s = both("target.show", &json!({"target": "web"}), &configured);
    assert_eq!((s.exit, &s.value["rule"]), (2, &json!("target/unknown")));
    let ok = both("target.show", &json!({"target": "ios"}), &configured);
    assert_eq!(ok.exit, 0, "{}", ok.value);
    assert!(ok.value["targets"]["ios"].is_array(), "{}", ok.value);
}

// spec: FS-REL-28, FS-REL-30, FS-REL-20
#[test]
fn fs_rel_28_release_reads_write_nothing() {
    let r = both("release.show", &json!({}), &configured);
    assert_eq!(r.exit, 0, "{}", r.value);
    assert_eq!(r.value["composition"], "lend.app");
    assert_eq!(r.value["history"], json!([]));
    assert_eq!(r.value["head"], Value::Null);
    let d = both("delivery.show", &json!({"app": "lend.app"}), &configured);
    assert_eq!(d.exit, 0, "{}", d.value);
    assert_eq!(
        d.value["targets"].as_array().unwrap().len(),
        2,
        "{}",
        d.value
    );
    let a = both("approvers.list", &json!({}), &configured);
    assert_eq!(
        (a.exit, &a.value),
        (0, &json!({"versions": [], "people": []}))
    );
}

// spec: FS-GATE-06
#[test]
fn fs_gate_06_approve_is_refused_for_g2_on_both_fronts() {
    let packet = sherpa_base::Hash::of_bytes(b"a packet").to_string();
    let a = both(
        "gate.approve",
        &json!({"gate": "G2", "subject": "lend.loans", "packet": packet}),
        &configured,
    );
    assert_eq!((a.exit, &a.value["rule"]), (5, &json!("gate/flow-only")));
    assert_eq!(
        changed(&a.before, &files(a.line.root())),
        Vec::<String>::new()
    );
}

// spec: FS-REL-26
#[test]
fn fs_rel_26_cut_without_version_cuts_nothing_on_both_fronts() {
    let c = both("release.cut", &json!({"app": "lend.app"}), &configured);
    assert_eq!(c.exit, 3, "{}", c.value);
    assert_eq!(c.value["result"]["app"], "lend.app", "{}", c.value);
    assert_eq!(c.value["result"]["head"], Value::Null, "{}", c.value);
    assert_eq!(
        changed(&c.before, &files(c.line.root())),
        Vec::<String>::new()
    );
}

// spec: FS-EVAL-35
#[test]
fn fs_eval_35_calibration_is_a_read() {
    let c = both("eval.calibration", &json!({}), &nothing);
    assert_eq!(c.exit, 0, "{}", c.value);
    let rows = c.value["rows"].as_array().unwrap();
    assert_ne!(rows.len(), 0);
    for r in rows {
        assert!(r["against"].as_u64() <= r["answered"].as_u64(), "{r}");
    }
    // The policy's questions answered `yes` are not answers against: its word is `no`.
    let policy = rows.iter().find(|r| r["check"] == "gate.policy").unwrap();
    assert_eq!(policy["against"], 0, "{policy}");
    assert_eq!(policy["asProposed"], policy["answered"], "{policy}");
}

// spec: FS-BRIEF-41
#[test]
fn fs_brief_41_e01_clarify_diff_on_both_fronts() {
    let id = lend().0.id().to_string();
    let d = both("flow.briefDiff", &json!({"id": id}), &nothing);
    assert_eq!(d.exit, 0, "{}", d.value);
    assert_ne!(d.value["from"], d.value["to"]);
    let state = |e: &str| -> String {
        d.value["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == e)
            .unwrap_or_else(|| panic!("{e} is not listed: {}", d.value))["state"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(state("R-3"), "changed");
    assert_eq!(state("G-4"), "changed");
    assert_eq!(state("R-15"), "added");
    for e in d.value["entries"].as_array().unwrap() {
        if !["R-3", "G-4", "R-15"].contains(&e["id"].as_str().unwrap()) {
            assert_eq!(e["state"], "unchanged", "{e}");
        }
    }
}

// --- Through the binary: the engine's packs are embedded in it (10-packs.md FS-PACK-02). ---

/// The configuration of a project the binary runs on: Lend's targets as a list, and the model
/// tiers a write's environment needs (no call is made).
const BINARY_CONFIG: &str = "targets: [ios, android]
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

/// The process environment both fronts run with on `root`.
fn process_env(root: &Path) -> std::collections::BTreeMap<String, String> {
    let mut env: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    env.remove("SHERPA_RECORDING");
    // A tool recording with no run: any tool a call would run is an error, never a real run.
    env.insert(
        "SHERPA_TOOLS".to_owned(),
        root.join("../tools.jsonl").display().to_string(),
    );
    for (k, v) in [
        ("SHERPA_NOW", "2027-03-01T09:00:00Z".to_owned()),
        ("SHERPA_SEED", "11".to_owned()),
        ("SHERPA_HOME", root.join("../home").display().to_string()),
        ("GIT_AUTHOR_NAME", "Lend Developer".to_owned()),
        ("GIT_AUTHOR_EMAIL", "developer@lend.example".to_owned()),
    ] {
        env.insert(k.to_owned(), v);
    }
    env
}

/// Lend's IR in a fresh project with the binary's configuration, in a git repository.
fn binary_project() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lend");
    std::fs::create_dir_all(&root).unwrap();
    sherpa_testkit::lend::write(&root).unwrap();
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../sherpa-brief/tests/fixtures/lend/.sherpa/briefs"),
        &root.join(".sherpa/briefs"),
    );
    std::fs::write(dir.path().join("tools.jsonl"), "").unwrap();
    std::fs::write(root.join(".sherpa/config.yaml"), BINARY_CONFIG).unwrap();
    sherpa_engine::records::write_gitignore(&root).unwrap();
    let git = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(git.success());
    (dir, root)
}

/// The `sherpa` binary on `root` with `args` and `--json`.
fn binary(root: &Path, args: &[&str]) -> (u8, Value) {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_sherpa"));
    cmd.args(args).arg("--json").current_dir(root).env_clear();
    for (k, v) in process_env(root) {
        cmd.env(k, v);
    }
    let o = cmd.output().unwrap();
    let value = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| {
        panic!(
            "{args:?}: {e}: {}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    });
    (u8::try_from(o.status.code().unwrap()).unwrap(), value)
}

/// The same call over the server, on a host the process composes from `root` (a new host per
/// call, as a new `sherpa serve` would read the project).
fn served(root: &Path, method: &str, params: Value) -> (u8, Value) {
    let host =
        sherpa_cli::host::ProcessHost::with_vars(root, &Globals::default(), process_env(root))
            .unwrap();
    let server = listen(Arc::new(host) as Arc<dyn Host>, options()).unwrap();
    let mut wire = Wire(Client::hello(&server.socket));
    let out = wire.call(method, params);
    server.stop();
    out
}

/// One method through the binary on `a` and the server on `b`: the same exit and JSON.
fn on_both(a: &Path, b: &Path, args: &[&str], method: &str, params: Value) -> (u8, Value) {
    let by_line = binary(a, args);
    let by_wire = served(b, method, params);
    assert_eq!(by_wire, by_line, "{method}: the fronts differ");
    assert_eq!(files(a), files(b), "{method}: the projects differ");
    by_line
}

// spec: FS-PACK-02
#[test]
fn fs_pack_02_install_refuses_an_existing_copy_on_both_fronts() {
    let (_da, a) = binary_project();
    let (_db, b) = binary_project();
    let install = |force: bool| {
        let mut args = vec!["pack", "install", "ios"];
        let mut params = json!({"target": "ios"});
        if force {
            args.push("--force");
            params["force"] = json!(true);
        }
        on_both(&a, &b, &args, "pack.install", params)
    };
    let (exit, v) = install(false);
    assert_eq!(exit, 0, "{v}");
    assert!(a.join(".sherpa/packs/ios/pack.yaml").is_file());
    let written: Vec<&str> = v["written"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert!(written.contains(&".sherpa/packs/ios/pack.yaml"), "{v}");
    // An installed copy keeps its bytes without `force`.
    let manifest = a.join(".sherpa/packs/ios/pack.yaml");
    let edited = format!("{}\n# kept\n", std::fs::read_to_string(&manifest).unwrap());
    for root in [&a, &b] {
        std::fs::write(root.join(".sherpa/packs/ios/pack.yaml"), &edited).unwrap();
    }
    let before = files(&a);
    let (exit, v) = install(false);
    assert_eq!((exit, &v["rule"]), (5, &json!("pack/installed")), "{v}");
    assert_eq!(changed(&before, &files(&a)), Vec::<String>::new());
    // `force` replaces the folder whole, and the copy equals the engine's.
    let (exit, v) = install(true);
    assert_eq!(exit, 0, "{v}");
    assert_ne!(std::fs::read_to_string(&manifest).unwrap(), edited);
    let (exit, list) = on_both(&a, &b, &["pack", "list"], "pack.list", json!({}));
    assert_eq!(exit, 0, "{list}");
    let ios = list["installed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["target"] == "ios")
        .unwrap_or_else(|| panic!("{list}"));
    assert_eq!(ios["engine"], true, "{list}");
    assert!(
        list["engine"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["target"] == "android"),
        "{list}"
    );
    // FS-PACK-03: the installed engine pack checks clean.
    let (exit, c) = on_both(
        &a,
        &b,
        &["pack", "check", "ios"],
        "pack.check",
        json!({"pack": "ios"}),
    );
    assert_eq!(exit, 0, "{c}");
}

// spec: FS-REL-08
#[test]
fn fs_rel_08_identity_without_app_is_usage_on_both_fronts() {
    let (_da, a) = binary_project();
    let (_db, b) = binary_project();
    on_both(
        &a,
        &b,
        &["pack", "install", "ios"],
        "pack.install",
        json!({"target": "ios"}),
    );
    let set = json!([{"field": "team", "value": "ABCDE12345"}]);
    let before = files(&a);
    let (exit, v) = on_both(
        &a,
        &b,
        &["target", "link", "ios", "--set", &set.to_string()],
        "target.link",
        json!({"target": "ios", "set": set}),
    );
    assert_eq!((exit, &v["rule"]), (2, &json!("target/needs-app")), "{v}");
    assert_eq!(changed(&before, &files(&a)), Vec::<String>::new());
}

// spec: FS-REL-34
#[test]
fn fs_rel_34_record_layer_waits_without_a_release_record_on_both_fronts() {
    let (_da, a) = binary_project();
    let (_db, b) = binary_project();
    on_both(
        &a,
        &b,
        &["pack", "install", "ios"],
        "pack.install",
        json!({"target": "ios"}),
    );
    let before = files(&a);
    let (exit, v) = on_both(
        &a,
        &b,
        &["gate", "run", "--gate", "G5", "--subject", "lend.app@ios"],
        "gate.run",
        json!({"gate": "G5", "subject": "lend.app@ios"}),
    );
    assert_eq!(exit, 3, "{v}");
    let layers = v["result"]["layers"].as_array().unwrap();
    assert_eq!(layers[0]["name"], "record", "{v}");
    assert_eq!(layers[0]["status"], "waits", "{v}");
    assert!(
        layers[0]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["evidence"]["program"] == "release/unlinked"),
        "{v}"
    );
    for l in &layers[1..] {
        assert_eq!(l["status"], "not-run", "{l}");
    }
    assert_eq!(v["result"]["recipesRun"], json!([]), "{v}");
    assert_eq!(changed(&before, &files(&a)), Vec::<String>::new());
}
