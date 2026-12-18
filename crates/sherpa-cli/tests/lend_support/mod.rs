//! Lend's sample and its inputs (16-reference-app.md FS-APP-02, FS-APP-46): the folders, the
//! people-owned files, the production host on a fresh copy, and the scripted developer driving
//! E01 through the command line, reading its waits from `flow.status` (FS-APP-51).

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use sherpa_base::Cancel;
use sherpa_brief::model::{Link, LinkKind};
use sherpa_cli::host::ProcessHost;
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::Host;
use sherpa_testkit::developer::{Plan, Script, Then as PlanThen};

pub mod author;

/// The person of the sample, as git names them in the run's folder (13 FS-REL-16).
pub const NAME: &str = "Lend Developer";
/// Their address.
pub const EMAIL: &str = "developer@lend.example";
/// Lend's request (FS-APP-01).
pub const REQUEST: &str = "I want a small app to keep track of the things I lend to friends: what I lent, to whom, and when it should come back. Remind me when something is due, and let me pick the friend from my phone's contacts. It's for iPhone and Android.";
/// The clock of the sample's creation.
pub const NOW: &str = "2027-01-04T09:00:00Z";
/// The seed of the sample's IDs.
pub const SEED: &str = "7";

/// The repository's root.
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The committed sample.
pub fn sample_dir() -> PathBuf {
    repo().join("examples/lend")
}

/// The folder of the sample's three inputs, beside it and outside `.sherpa/` (FS-APP-46).
pub fn inputs_dir() -> PathBuf {
    repo().join("examples/lend-inputs")
}

/// The three inputs of the sample.
pub struct Inputs {
    /// The scripted developer's script (the person).
    pub script: PathBuf,
    /// The authored recording (the models), in the format `SHERPA_RECORDING` reads.
    pub recording: PathBuf,
    /// The tool recording (Xcode and Gradle), in the format `SHERPA_TOOLS` reads.
    pub tools: PathBuf,
}

pub fn inputs() -> Inputs {
    let d = inputs_dir();
    Inputs {
        script: d.join("script.yaml"),
        recording: d.join("recording.yaml"),
        tools: d.join("tools.jsonl"),
    }
}

/// Whether `rel` (a path of the sample, `/`-separated) is a file people own (FS-APP-02): the
/// configuration, the team rules, the motion tokens and the port modules under `native/`.
pub fn people_owned(rel: &str) -> bool {
    rel == ".sherpa/config.yaml"
        || rel.starts_with(".sherpa/rules/")
        || rel.starts_with("tokens/")
        || rel.starts_with("native/")
}

/// Whether `rel` is a machine file, never part of the sample (01-records.md FS-REC-02).
pub fn machine(rel: &str) -> bool {
    rel == ".git"
        || rel.starts_with(".git/")
        || rel == ".sherpa/lock"
        || [
            ".sherpa/cache/",
            ".sherpa/runs/",
            ".sherpa/run/",
            ".sherpa/apply/",
        ]
        .iter()
        .any(|p| rel.starts_with(p))
        || rel.ends_with(".sherpa-tmp")
}

/// Every file under `root` but the machine files, by `/`-separated path.
pub fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries {
            let p = e.unwrap().path();
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if machine(&rel) {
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

/// Runs git in `root`.
pub fn git(root: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Whether the committed tool recording is the stand-in's (see [`author`]); shadow run 2 replaces
/// it with the recording of the real programs and sets this to `false`, after which authoring
/// keeps the committed tool recording and no longer compares or writes it.
pub const TOOLS_FROM_STAND_IN: bool = true;

/// The environment of the production host on the sample: the recording, the tool recording, the
/// clock and the seed, nothing of the machine running the test.
///
/// Shadow run 2 only: with `SHERPA_LEND_RECORD_TOOLS=<file>` the host runs the real programs and
/// records them there (`SHERPA_TOOLS_RECORD`) instead of replaying, with the settings folder
/// `SHERPA_LEND_HOME` (this machine's `machine.yaml`) and this process's `PATH`, `HOME` and SDK
/// and tool paths. Nothing sets these in CI.
pub fn env(recording: &Path, tools: &Path) -> BTreeMap<String, String> {
    let mut env = BTreeMap::from([
        (
            "SHERPA_RECORDING".to_owned(),
            recording.display().to_string(),
        ),
        ("SHERPA_TOOLS".to_owned(), tools.display().to_string()),
        ("SHERPA_NOW".to_owned(), NOW.to_owned()),
        ("SHERPA_SEED".to_owned(), SEED.to_owned()),
        (
            "SHERPA_HOME".to_owned(),
            machine_home().display().to_string(),
        ),
    ]);
    if let Ok(record) = std::env::var("SHERPA_LEND_RECORD_TOOLS") {
        env.remove("SHERPA_TOOLS");
        env.insert("SHERPA_TOOLS_RECORD".to_owned(), record);
        let home = std::env::var("SHERPA_LEND_HOME")
            .unwrap_or_else(|_| panic!("SHERPA_LEND_RECORD_TOOLS needs SHERPA_LEND_HOME"));
        env.insert("SHERPA_HOME".to_owned(), home);
        for name in [
            "PATH",
            "HOME",
            "TMPDIR",
            "DEVELOPER_DIR",
            "JAVA_HOME",
            "ANDROID_HOME",
            "ANDROID_SDK_ROOT",
            "GRADLE_USER_HOME",
        ] {
            if let Ok(v) = std::env::var(name) {
                env.insert(name.to_owned(), v);
            }
        }
    }
    env
}

/// A tool recording's lines sorted by call, the lines of one call in call order (a stable sort):
/// a replay matches a call as a whole and uses each line once, so the order of different calls
/// does not matter, and parallel steps call in any order.
pub fn sorted_tools(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines.sort_by_cached_key(|l| {
        let v: Value = serde_json::from_str(l).unwrap();
        v["call"].to_string()
    });
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// A settings folder holding this test machine's values of the packs' machine settings
/// (10-packs.md FS-PACK-37): stand-ins, which a tool recording holds as `{machine:<target>.<field>}`
/// and never as the values (00-principles.md FS-PRIN-16).
pub fn machine_home() -> &'static Path {
    static HOME: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(sherpa_engine::release::home::MACHINE),
            "targets:\n  ios:\n    destination: \"platform=iOS Simulator,name=Test Phone\"\n  android:\n    sdk: /test/android-sdk\n",
        )
        .unwrap();
        dir
    })
    .path()
}

/// The role that answers a call of `label` (11-models.md FS-MODEL-01's table, by the labels of
/// the steps that make the calls). `None` for a label no E01 step makes.
pub fn role_of(label: &str) -> Option<&'static str> {
    let step = label.split(':').next().unwrap_or_default();
    Some(match step {
        "interview.turn" | "brief.write" | "brief.merge" => "interviewer",
        "architecture.propose" => "architect",
        "ir.write" | "ir.write.clarify" => "irWriter",
        "ir.revise" => "irReviser",
        "scenario.write" => "scenarioWriter",
        "g1.contradictions" | "g1.trace" | "g2.trace" | "g2.rule" | "g2.coverage" => "verifier",
        "g1.harmonise" => "harmoniseJudge",
        "g2.probe" => "probe",
        "g2.risk" | "g3.risk" => "highRiskReviewer",
        "g2.blind" => "blindScenarioJudge",
        "g2.intent" => "intentJudge",
        "gate.evaluate" => "evaluator",
        "gen.write" | "gen.repair" => "implementer",
        _ => return None,
    })
}

/// The entries of the recording at `path`: each label with its whole entry.
pub fn entries(path: &Path) -> Vec<(String, Value)> {
    let text = std::fs::read_to_string(path).unwrap();
    let source = sherpa_text::read(&text, "recording.yaml");
    let value = source.root.map_or(Value::Null, |n| n.to_json());
    value["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| (a["label"].as_str().unwrap().to_owned(), a.clone()))
        .collect()
}

/// Writes `entries` as a recording at `path`.
pub fn write_entries(path: &Path, entries: &[(String, Value)]) {
    let answers: Vec<Value> = entries.iter().map(|(_, e)| e.clone()).collect();
    std::fs::write(
        path,
        sherpa_text::to_yaml(&json!({"answers": answers})).unwrap(),
    )
    .unwrap();
}

/// A fresh folder holding only the people-owned files of the sample at `sample`, made a git
/// repository whose person is the sample's.
pub fn fresh(sample: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files(sample) {
        if people_owned(&rel) {
            let to = dir.path().join(&rel);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::write(to, bytes).unwrap();
        }
    }
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.name", NAME]);
    git(dir.path(), &["config", "user.email", EMAIL]);
    dir
}

/// The command line in this process, on one host for the whole run (the host keeps the
/// recording's answers used, as a server does).
pub struct Cli {
    pub host: Arc<dyn Host>,
    pub root: PathBuf,
    /// Every call made, with its exit.
    pub calls: Vec<(String, u8)>,
}

impl Cli {
    /// The production host on `root` with `env`.
    pub fn production(root: &Path, env: BTreeMap<String, String>) -> Self {
        let host = ProcessHost::with_vars(root, &Globals::default(), env)
            .unwrap_or_else(|e| panic!("the production host: {e}"));
        Self {
            host: Arc::new(host),
            root: root.to_path_buf(),
            calls: Vec::new(),
        }
    }

    /// The command line on `host`.
    pub fn on(host: Arc<dyn Host>) -> Self {
        let root = host.root().to_path_buf();
        Self {
            host,
            root,
            calls: Vec::new(),
        }
    }

    /// One call: operands in the table's order, every other parameter an option, a list one
    /// comma-joined option; the exit and the JSON printed.
    pub fn call(&mut self, method: &str, params: Value) -> (u8, Value) {
        let m = sherpa_protocol::table::method(method).unwrap();
        let mut args = m.command();
        let ps = m.params();
        let operands: Vec<&sherpa_protocol::table::Param> =
            ps.iter().filter(|p| p.operand).collect();
        let Value::Object(object) = params else {
            panic!("{method}: the parameters are not an object")
        };
        for p in &operands {
            if let Some(v) = object.get(p.name) {
                args.push(v.as_str().unwrap().to_owned());
            }
        }
        for (k, v) in &object {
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
        let make =
            move |_: &Path, _: &Globals| -> Result<Arc<dyn Host>, String> { Ok(Arc::clone(&host)) };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let exit = sherpa_cli::run(&args, &self.root, &make, &Cancel::new(), &mut out, &mut err);
        let text = String::from_utf8(out).unwrap();
        let value = serde_json::from_str(&text).unwrap_or_else(|_| {
            panic!(
                "{args:?}: not JSON: {text}{}",
                String::from_utf8_lossy(&err)
            )
        });
        self.calls.push((method.to_owned(), exit));
        (exit, value)
    }

    /// A call that must succeed (exit 0, or 3 when a person is asked next).
    pub fn act(&mut self, method: &str, params: Value) -> Value {
        let shown = params.to_string();
        let (exit, v) = self.call(method, params);
        assert!(
            exit == 0 || exit == 3,
            "{method} {shown}: exit {exit}: {v}\nthe run log ends:\n{}",
            run_log_tail(&self.root, 6)
        );
        if exit == 0 { v } else { v["result"].clone() }
    }
}

/// The last `n` lines of the run logs of the project at `root`.
pub fn run_log_tail(root: &Path, n: usize) -> String {
    let mut lines = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join(".sherpa/runs")) {
        for e in entries.filter_map(Result::ok) {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            lines.extend(text.lines().map(str::to_owned));
        }
    }
    let from = lines.len().saturating_sub(n);
    lines[from..].join("\n")
}

/// The link `n` of Lend's brief in the project at `root`, as written.
pub fn link(root: &Path, n: u32) -> Link {
    let files = sherpa_brief::load::link_files(root, "lend").unwrap();
    let id = sherpa_brief::LinkId::new("lend", n);
    let kind = files[&id];
    let path = sherpa_brief::write::link_path(&id, kind);
    let text = std::fs::read_to_string(root.join(path)).unwrap();
    sherpa_brief::load::read_link(&text, "x").value.unwrap()
}

/// The number of a link ID's text, `lend.<n>`.
fn link_n(v: &Value) -> u32 {
    let s = v.as_str().unwrap();
    s.rsplit('.').next().unwrap().parse().unwrap()
}

/// The scripted developer of scenario `name` at the command line: it reads its waits from
/// `flow.status` and gives only the acts a wait names (FS-APP-16…29, FS-APP-51).
pub struct Developer {
    pub script: Script,
    pub plan: Plan,
}

impl Developer {
    pub fn of(script: &Path, name: &str) -> Self {
        let text = std::fs::read_to_string(script).unwrap();
        let script = Script::parse(&text, "script.yaml").unwrap();
        let plan = script.plan(name).unwrap().clone();
        Self { script, plan }
    }

    /// The developer's answer to a judge's or the evaluator's question (FS-APP-27, FS-APP-32):
    /// keyed by who asks and the IDs it is about. A judge's question lists only its file as
    /// `about`; the elements it is about are read from the gate's findings record.
    fn decide(&self, root: &Path, asked: &Value) -> (String, String) {
        let by = asked["by"].as_str().unwrap_or_default();
        if by == "evaluator" {
            return ("yes".to_owned(), "It is intended.".to_owned());
        }
        let mut about: Vec<String> = asked["about"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().map(str::to_owned))
            .collect();
        let id = asked["id"].as_str().unwrap_or_default();
        for ir in about.clone() {
            if let Ok(Some(record)) = sherpa_engine::gate::records::read_findings(
                root,
                sherpa_engine::gate::Gate::G2,
                &ir,
            ) && let Some(e) = record.findings.iter().find(|e| e.id.to_string() == id)
            {
                about.extend(e.finding.elements.iter().cloned());
            }
        }
        let keyed = self
            .script
            .keyed
            .iter()
            .find(|k| k.by == by && k.about.iter().all(|a| about.contains(a)))
            .unwrap_or_else(|| panic!("no keyed answer for the {by} question {asked}"));
        ("change".to_owned(), keyed.answer.clone())
    }

    /// Drives E01 from Lend's request to `done`.
    pub fn run_e01(&self, cli: &mut Cli) {
        self.run_e01_until(cli, &|st| st["phase"] == "done");
    }

    /// Drives E01 from Lend's request until `until` holds of the flow's status; returns the flow's
    /// ID and that status.
    pub fn run_e01_until(&self, cli: &mut Cli, until: &dyn Fn(&Value) -> bool) -> (String, Value) {
        let started = cli.act(
            "flow.start",
            json!({"kind": "create", "brief": "lend", "request": REQUEST}),
        );
        let id = started["id"].as_str().unwrap().to_owned();
        for _ in 0..3000 {
            let (exit, st) = cli.call("flow.status", json!({"id": id}));
            assert_eq!(exit, 0, "flow.status: {st}");
            if until(&st) {
                return (id, st);
            }
            if !st["next"].is_null() {
                cli.act("flow.next", json!({"id": id}));
                continue;
            }
            let w = &st["waiting"];
            assert!(!w.is_null(), "neither a step nor a wait: {st}");
            let acts: Vec<&str> = w["acts"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let has = |a: &str| acts.contains(&a);
            if has("greenLight") {
                cli.act("flow.greenLight", json!({"id": id, "packet": w["packet"]}));
            } else if has("ready") {
                let n = link_n(&w["link"]);
                let l = link(&cli.root, n);
                let mut p = json!({"id": id, "phase": st["interview"], "packet": w["packet"]});
                if st["interview"] == "functional" && l.kind == LinkKind::Functional {
                    p["then"] = json!(match self.plan.then {
                        PlanThen::Interview => "interview",
                        PlanThen::Propose => "propose",
                        PlanThen::Unchanged => "unchanged",
                    });
                }
                cli.act("flow.ready", p);
            } else if has("accept") {
                let packet: Value = w["packet"].clone();
                let named = high_risk(&cli.root, &id, &packet);
                let mut p = json!({"id": id, "packet": packet, "all": true});
                if !named.is_empty() {
                    p["named"] = json!(named);
                }
                cli.act("flow.accept", p);
            } else if has("decide") {
                let asked = w["list"]
                    .as_array()
                    .and_then(|l| l.first())
                    .cloned()
                    .unwrap_or_else(|| panic!("a decide wait with nothing listed: {w}"));
                let (chose, reason) = self.decide(&cli.root, &asked);
                cli.act(
                    "finding.decide",
                    json!({"flow": id, "finding": w["finding"], "chose": chose, "reason": reason}),
                );
            } else if let Some(q) = w["question"].as_u64() {
                let q = u32::try_from(q).unwrap();
                let l = link(&cli.root, link_n(&w["link"]));
                let banner = !w["banner"].is_null() && !self.script.unreleased(&l, q);
                if banner {
                    cli.act("flow.review", json!({"id": id}));
                } else {
                    let text = self.script.answer(&l, q).unwrap();
                    cli.act("flow.answer", json!({"id": id, "text": text}));
                }
            } else if has("review") {
                cli.act("flow.review", json!({"id": id}));
            } else {
                panic!("no act planned for {w}");
            }
        }
        panic!("E01 did not end");
    }
}

/// The IDs of the proposals the packet `packet` of flow `id` marks high-risk (FS-APP-24).
pub fn high_risk(root: &Path, id: &str, packet: &Value) -> Vec<String> {
    let flow: sherpa_base::RecordId = id.parse().unwrap();
    let hash: sherpa_base::Hash = serde_json::from_value(packet.clone()).unwrap();
    let p = sherpa_engine::interview::propose::read_packet(root, &flow, &hash).unwrap();
    p.high_risk().map(|p| p.id.to_string()).collect()
}

/// `pack install` of both targets in the project at `root`, each on its own production host (a
/// process reads the installed packs when it starts, FS-PACK-02).
pub fn install_packs(root: &Path, recording: &Path, tools: &Path) {
    for target in ["ios", "android"] {
        Cli::production(root, env(recording, tools)).act("pack.install", json!({"target": target}));
    }
}

/// The model calls of a run, from the run logs of the project at `root`: each call's label and
/// role, and whether the call cache answered it.
pub fn model_calls(root: &Path) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root.join(".sherpa/runs")) else {
        return out;
    };
    let mut logs: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    logs.sort();
    for log in logs {
        for line in std::fs::read_to_string(&log).unwrap().lines() {
            let v: Value = serde_json::from_str(line).unwrap();
            let entry = if v["kind"] == "call" { &v } else { &v["call"] };
            if let Some(label) = entry["label"].as_str() {
                out.push((
                    label.to_owned(),
                    entry["role"].as_str().unwrap_or_default().to_owned(),
                    entry["cached"].as_bool().unwrap_or(false),
                ));
            }
        }
    }
    out
}

/// One run of E01 on a fresh copy of the sample's people-owned files.
pub struct Sample {
    pub dir: tempfile::TempDir,
    pub calls: Vec<(String, u8)>,
    /// The recording's entries no call used.
    pub unused: Vec<String>,
}

impl Sample {
    /// E01 to `done` through the production host against the committed inputs.
    pub fn produce() -> Self {
        let i = inputs();
        Self::produce_with(&sample_dir(), &i.recording, &i.tools, &i.script)
    }

    pub fn produce_with(sample: &Path, recording: &Path, tools: &Path, script: &Path) -> Self {
        let dir = fresh(sample);
        install_packs(dir.path(), recording, tools);
        let cli = Cli::production(dir.path(), env(recording, tools));
        let run = Self::drive(dir, cli, recording, script);
        if let Ok(record) = std::env::var("SHERPA_LEND_RECORD_TOOLS") {
            let text = std::fs::read_to_string(&record).unwrap();
            std::fs::write(&record, sorted_tools(&text)).unwrap();
        }
        run
    }

    /// E01 to `done` on `cli`, in `dir`; the entries of `recording` no call used.
    pub fn drive(dir: tempfile::TempDir, mut cli: Cli, recording: &Path, script: &Path) -> Self {
        Developer::of(script, "e01").run_e01(&mut cli);
        let used: Vec<String> = model_calls(dir.path())
            .into_iter()
            .filter(|(_, _, cached)| !cached)
            .map(|(l, _, _)| l)
            .collect();
        let unused = unused(recording, &used);
        Self {
            calls: cli.calls,
            dir,
            unused,
        }
    }

    /// Compares the run's end with the sample at `sample`, byte for byte, machine files aside;
    /// with `SHERPA_BLESS=1` writes the run's end there instead.
    pub fn compare_or_bless(&self, sample: &Path) {
        let got = files(self.dir.path());
        if std::env::var("SHERPA_BLESS").as_deref() == Ok("1") {
            for rel in files(sample).keys() {
                if !people_owned(rel) {
                    std::fs::remove_file(sample.join(rel)).unwrap();
                }
            }
            for (rel, bytes) in &got {
                if people_owned(rel) {
                    continue;
                }
                let to = sample.join(rel);
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::write(to, bytes).unwrap();
            }
            return;
        }
        let want = files(sample);
        let names = |m: &BTreeMap<String, Vec<u8>>| m.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&got), names(&want), "the sample's files differ");
        for (rel, bytes) in &got {
            assert!(
                want[rel] == *bytes,
                "{rel} differs from the committed sample"
            );
        }
    }
}

/// The recording and the tool recording an authoring run gives (see [`author`]).
pub struct Authored {
    pub recording: String,
    pub tools: Vec<u8>,
}

/// Authors the recording and the tool recording: E01 on the production host with the models
/// answered from the committed recording by label shape (the implementer from the unit files
/// under `units`, when given) and the tools by the `Lab` stand-in. Panics naming every label
/// nothing answered. With `SHERPA_LEND_KEEP` set to a folder, the run's end is copied there.
pub fn author_inputs(units: Option<PathBuf>) -> Authored {
    let i = inputs();
    let dir = fresh(&sample_dir());
    let scratch = tempfile::tempdir().unwrap();
    let empty = scratch.path().join("empty.yaml");
    std::fs::write(&empty, "answers: []\n").unwrap();
    let no_tools = scratch.path().join("none.jsonl");
    std::fs::write(&no_tools, "").unwrap();
    let new_tools = scratch.path().join("tools.jsonl");
    let mut source = author::Source::new(author::by_shape(&i.recording));
    source.units = units;
    install_packs(dir.path(), &empty, &no_tools);
    let inner = ProcessHost::with_vars(dir.path(), &Globals::default(), env(&empty, &no_tools))
        .unwrap_or_else(|e| panic!("the production host: {e}"));
    let host = Arc::new(author::AuthorHost::new(Arc::new(inner), source, &new_tools));
    let mut cli = Cli::on(Arc::clone(&host) as Arc<dyn Host>);
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Developer::of(&i.script, "e01").run_e01(&mut cli);
    }));
    let missing = host.source.missing.lock().unwrap().clone();
    if let Err(e) = ran {
        eprintln!("labels nothing answered: {missing:#?}");
        eprintln!("the run's folder is kept at {}", dir.keep().display());
        std::panic::resume_unwind(e);
    }
    assert_eq!(missing, Vec::<String>::new(), "labels nothing answered");
    if let Ok(keep) = std::env::var("SHERPA_LEND_KEEP") {
        copy_tree(dir.path(), Path::new(&keep));
    }
    let tools = sorted_tools(&std::fs::read_to_string(&new_tools).unwrap());
    Authored {
        recording: host.source.recording(),
        tools: tools.into_bytes(),
    }
}

/// Copies the files of `from` under `to`, machine files and `.git` left out.
pub fn copy_tree(from: &Path, to: &Path) {
    for (rel, bytes) in files(from) {
        if machine(&rel) {
            continue;
        }
        let dest = to.join(&rel);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(dest, bytes).unwrap();
    }
}

/// The labels of `recording` no call of `used` took, in the recording's order: each entry answers
/// one call of its label (or of its `prefix*`), in order.
pub fn unused(recording: &Path, used: &[String]) -> Vec<String> {
    let labels: Vec<String> = entries(recording).into_iter().map(|(l, _)| l).collect();
    let mut taken = vec![false; labels.len()];
    for u in used {
        let at = labels.iter().enumerate().position(|(i, l)| {
            !taken[i]
                && l.strip_suffix('*')
                    .map_or(l == u, |prefix| u.starts_with(prefix))
        });
        if let Some(i) = at {
            taken[i] = true;
        }
    }
    labels
        .into_iter()
        .zip(taken)
        .filter(|(_, t)| !t)
        .map(|(l, _)| l)
        .collect()
}
