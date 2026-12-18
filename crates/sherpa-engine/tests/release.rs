//! Targets, release records, delivery forms and G5 on Lend with a release test pack (13 FS-REL;
//! 07 FS-GATE-47). Tool runs are answered by a stand-in for recordings; `ssh-keygen` runs for real
//! in temporary folders only. Nothing here reaches a model, a store, Xcode or Gradle.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::json;
use sherpa_base::{Cancel, FixedClock, Hash, RecordId, RecordKind, SeededIds, Timestamp};
use sherpa_brief::Brief;
use sherpa_brief::model::{Decision, DecisionLog, DecisionSource, Side};
use sherpa_engine::gate::records::{self, VerdictRecord, VerdictTag, mode_key};
use sherpa_engine::gate::{Gate, GateResult, Status, g4};
use sherpa_engine::release::delivery::{self, Form};
use sherpa_engine::release::g5::{self, Args};
use sherpa_engine::release::home::{Home, MACHINE, PERSON};
use sherpa_engine::release::record::{self, Cut};
use sherpa_engine::release::settings::{self as rsettings, Set};
use sherpa_engine::release::{Release, ReleaseError, acts, target};
use sherpa_pack::load::Pack;
use sherpa_pack::recipe::Environment;
use sherpa_pack::settings::Source;
use sherpa_sign::{ActKind, Mode};
use sherpa_testkit::{lend, pack};
use sherpa_tools::{Exit, ProcessRunner, ToolCall, ToolError, ToolOutcome, ToolRunner};

const TEAM: &str = "TEAM123456";

const MORE: &str = r#"deliver:
  app:
    checks: [signing]
    equals: {signing: team}
    floors:
      - {id: sdk-x, after: "2026-01-01", description: "Uploads are built with the newest system", platform: os, atLeast: "18.0"}
    settings:
      team: {scope: identity, type: string, group: release, description: The team that signs the app.}
      appId: {scope: identity, type: string, group: release, description: The app's ID., perEnvironment: true, unique: true}
      signingStyle: {scope: project, type: enum, values: [automatic, manual], group: release, description: How signing is managed.}
      devices: {scope: machine, type: string, group: build, description: The devices to build for., default: iphone}
      editor: {scope: person, type: string, group: build, description: The person's editor.}
      storePassword: {scope: secret, type: secret, group: publish, description: The store's password.}
    recipes:
      signing:
        role: check
        steps:
          - run: {program: tool, args: [signing, "{{ settings.team }}"], capture: {from: stdout, as: found, parse: text}}
          - emit: {ok: 'true', value: 'found.trim()', fingerprint: '"sha1:0011"', expires: '"2027-01-15"'}
      package:
        role: app.package
        steps:
          - run: {program: tool, args: [package, "{{ work }}"], capture: {from: stdout, as: made, parse: text}}
          - emit: {artifact: {path: 'made.trim()', kind: '"ipa"'}}
      launch:
        role: app.launch
        steps:
          - run: {program: tool, args: [launch, "{{ settings.destination }}"]}
  library:
    surface:
      port: ["{{ element.id | pascal }}Contract"]
      feature: ["{{ element.id | pascal }}Feature"]
"#;

fn release_pack() -> Pack {
    pack::load_files(pack::files(pack::UNITS, MORE, pack::TEMPLATES)).expect("the pack loads")
}

fn at(text: &str) -> Timestamp {
    text.parse().expect("a timestamp")
}

/// A stand-in for tool recordings: `git` answers an author, `tool` the pack's recipes, `security`
/// a credential; `ssh-keygen` runs for real.
struct Desk {
    root: PathBuf,
    process: ProcessRunner,
    /// What the signing check prints; the team when none.
    signing: Mutex<Option<String>>,
    /// The bytes the package recipe makes.
    package: Mutex<String>,
    no_git: Mutex<bool>,
    tool_calls: Mutex<Vec<Vec<String>>>,
}

impl Desk {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            process: ProcessRunner::new(root),
            signing: Mutex::new(None),
            package: Mutex::new("ipa-1".to_owned()),
            no_git: Mutex::new(false),
            tool_calls: Mutex::new(Vec::new()),
        }
    }

    fn tools(&self) -> Vec<Vec<String>> {
        self.tool_calls.lock().unwrap().clone()
    }

    fn ran(&self, first: &str) -> usize {
        self.tools()
            .iter()
            .filter(|c| c.first().map(String::as_str) == Some(first))
            .count()
    }
}

fn ok(stdout: impl Into<String>) -> ToolOutcome {
    ToolOutcome {
        exit: Exit::Code(0),
        stdout: stdout.into(),
        stderr: String::new(),
        files: BTreeMap::new(),
    }
}

impl ToolRunner for Desk {
    fn run(&self, call: &ToolCall, cancel: &Cancel) -> Result<ToolOutcome, ToolError> {
        match call.program.as_str() {
            "git" if *self.no_git.lock().unwrap() => Ok(ToolOutcome {
                exit: Exit::Code(128),
                ..ok("")
            }),
            "git" => Ok(ok("Test Person <test@example.org> 1700000000 +0000\n")),
            "ssh-keygen" => self.process.run(call, cancel),
            "security" => Ok(ok("from-the-keychain\n")),
            "tool" => {
                self.tool_calls.lock().unwrap().push(call.args.clone());
                match call.args.first().map(String::as_str) {
                    Some("signing") => {
                        let team = call.args.get(1).cloned().unwrap_or_default();
                        Ok(ok(self.signing.lock().unwrap().clone().unwrap_or(team)))
                    }
                    Some("package") => {
                        // The call names the work folder by its placeholder, as a recording does.
                        assert_eq!(call.args.get(1).map(String::as_str), Some("{work}"));
                        let work = self.root.join(".sherpa/cache/build/ios");
                        std::fs::create_dir_all(&work).expect("a folder");
                        std::fs::write(
                            work.join("App.ipa"),
                            self.package.lock().unwrap().as_bytes(),
                        )
                        .expect("writes");
                        Ok(ok("{work}/App.ipa\n"))
                    }
                    _ => Ok(ok("")),
                }
            }
            other => Err(ToolError::Unrecorded(other.to_owned())),
        }
    }
}

struct World {
    dir: tempfile::TempDir,
    home_dir: tempfile::TempDir,
    home: Home,
    env: BTreeMap<String, String>,
    packs: BTreeMap<String, Pack>,
    desk: Desk,
    clock: FixedClock,
    ids: SeededIds<FixedClock>,
    cancel: Cancel,
    allow_env: bool,
    brief: Brief,
}

fn brief_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sherpa-brief/tests/fixtures/lend/.sherpa/briefs")
}

impl World {
    fn new() -> Self {
        Self::at_clock("2026-12-20T10:00:00Z")
    }

    /// Lend frozen, delivered as an app on iOS by its brief, with no release record yet.
    fn at_clock(now: &str) -> Self {
        let dir = lend::frozen().expect("Lend freezes");
        let briefs = dir.path().join(".sherpa/briefs");
        std::fs::create_dir_all(&briefs).expect("a folder");
        for e in std::fs::read_dir(brief_fixture()).expect("reads").flatten() {
            std::fs::copy(e.path(), briefs.join(e.file_name())).expect("copies");
        }
        std::fs::write(dir.path().join(".sherpa/config.yaml"), "targets: [ios]\n").expect("writes");
        let loaded =
            sherpa_brief::load::load(dir.path(), "lend", &sherpa_brief::check::Context::default());
        let brief = loaded.usable().expect("the brief loads").clone();
        let home_dir = tempfile::tempdir().expect("a folder");
        let home = Home::at(home_dir.path());
        Self {
            desk: Desk::new(dir.path()),
            dir,
            home,
            home_dir,
            env: BTreeMap::new(),
            packs: BTreeMap::from([("ios".to_owned(), release_pack())]),
            clock: FixedClock::new(at(now)),
            ids: SeededIds::new(FixedClock::new(at(now)), 11),
            cancel: Cancel::new(),
            allow_env: false,
            brief,
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn ctx(&self) -> Release<'_> {
        Release {
            root: self.root(),
            home: Some(&self.home),
            env: &self.env,
            packs: &self.packs,
            tools: &self.desk,
            local: &self.desk,
            clock: &self.clock,
            ids: &self.ids,
            cancel: &self.cancel,
            allow_env: self.allow_env,
            key: None,
        }
    }

    fn config(&self, text: &str) {
        std::fs::write(self.root().join(".sherpa/config.yaml"), text).expect("writes");
    }

    fn args(&self) -> Args<'_> {
        Args {
            app: "lend.app",
            target: "ios",
            env: Environment::Release,
            online: false,
            brief: Some(&self.brief),
        }
    }

    /// The team and both app IDs linked: release record version 1.
    fn link(&self) {
        rsettings::link(
            &self.ctx(),
            "ios",
            &[
                Set {
                    field: "team".into(),
                    env: None,
                    value: json!(TEAM),
                },
                Set {
                    field: "appId".into(),
                    env: Some(Environment::Debug),
                    value: json!("app.lend.debug"),
                },
                Set {
                    field: "appId".into(),
                    env: Some(Environment::Release),
                    value: json!("app.lend"),
                },
            ],
            Some("lend.app"),
            false,
        )
        .expect("links");
    }

    fn cut(&self, version: &str) -> Cut {
        record::cut(&self.ctx(), "lend.app", Some(version), Some(&self.brief)).expect("cuts")
    }

    /// Q-1 closed by a decision of the log.
    fn close_q1(&self) {
        let mut log = DecisionLog::new("lend");
        log.append(Decision {
            id: RecordId::draw(RecordKind::Decision, &self.ids),
            title: "Returned and lost loans".into(),
            decision: "They are kept on the phone and not shown.".into(),
            source: DecisionSource::Gate,
            side: Side::Spec,
            touches: Vec::new(),
            requirements: Vec::new(),
            closes: Some("Q-1".into()),
            supersedes: None,
            flow: Some(RecordId::draw(RecordKind::Flow, &self.ids)),
            author: "Test Person <test@example.org>".into(),
            at: self.clock_now(),
        })
        .expect("appends");
        let text = sherpa_text::to_yaml(&serde_json::to_value(&log).expect("JSON")).expect("YAML");
        let path = self
            .root()
            .join(sherpa_brief::write::decisions_path("lend"));
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, text).expect("writes");
    }

    fn clock_now(&self) -> Timestamp {
        use sherpa_base::Clock as _;
        self.clock.now()
    }

    /// G4 recorded complete on the code as it is.
    fn g4_complete(&self) {
        let hash = g4::subject_hash(self.root(), &self.packs, "lend.app").expect("reads");
        let result = GateResult {
            gate: Gate::G4,
            mode: None,
            subject: "lend.app".into(),
            subject_hash: hash,
            status: Status::Pass,
            overdue: Vec::new(),
            layers: Vec::new(),
        };
        records::write_verdict(
            self.root(),
            &VerdictRecord {
                record: VerdictTag::Verdict,
                gate: Gate::G4,
                subject: "lend.app".into(),
                subject_hash: hash,
                results: BTreeMap::from([(mode_key(None), result)]),
                harmonise: None,
                checks: Vec::new(),
                independence: None,
                program: None,
                code: None,
            },
            &BTreeSet::new(),
        )
        .expect("writes");
    }

    /// Everything G5 needs before the approval.
    fn ready(&self) {
        self.link();
        self.cut("1.0.0");
        self.close_q1();
        self.g4_complete();
    }

    fn g5(&self) -> g5::Outcome {
        g5::run(&self.ctx(), self.args()).expect("G5 runs")
    }

    /// Every committed file under `.sherpa/` but the caches, with its bytes.
    fn committed(&self) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                let rel = p
                    .strip_prefix(root)
                    .expect("inside")
                    .to_string_lossy()
                    .into_owned();
                if rel.starts_with(".sherpa/cache") {
                    continue;
                }
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    out.insert(rel, std::fs::read(&p).expect("reads"));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(self.root(), self.root(), &mut out);
        out
    }

    fn home_files(&self) -> BTreeMap<String, Vec<u8>> {
        let mut out = BTreeMap::new();
        for rel in [PERSON, MACHINE, &Home::project_file(self.root())] {
            if let Ok(b) = std::fs::read(self.home_dir.path().join(rel)) {
                out.insert(rel.to_owned(), b);
            }
        }
        out
    }
}

fn layer_keys(out: &g5::Outcome, name: &str) -> Vec<String> {
    out.result
        .layer(name)
        .map_or_default(|l| l.findings.iter().map(|f| f.key.to_string()).collect())
}

fn status(out: &g5::Outcome, name: &str) -> Status {
    out.result.layer(name).expect("the layer").status
}

fn rules(e: &ReleaseError) -> Vec<String> {
    e.rules()
}

// --- Settings (FS-REL-01…14) ---

// spec: FS-REL-01
#[test]
fn fs_rel_01_unknown_target_is_usage() {
    let w = World::new();
    let e = rsettings::show(&w.ctx(), "web", None, Environment::Debug).expect_err("refused");
    assert_eq!(e.exit(), 2);
    assert_eq!(rules(&e), vec!["target/unknown"]);
}

// spec: FS-REL-01
#[test]
fn fs_rel_01_targets_are_a_list_for_every_reader() {
    let w = World::new();
    let path = w.root().join(".sherpa/config.yaml");
    let listed = std::fs::read_to_string(&path).expect("reads");
    assert!(listed.contains("targets:"), "Lend names its targets");
    let config = |text: &str| {
        std::fs::write(&path, text).expect("writes");
        let c = sherpa_engine::release::config::ProjectConfig::read(w.root());
        let code = sherpa_engine::generate::installed::targets(&c.config);
        let found: Vec<String> = c.diagnostics.iter().map(|d| d.rule.to_string()).collect();
        (c.targets, code, found)
    };
    // The list: both readers name the same targets, in order, and nothing is reported.
    let (release, code, found) = config("targets: [android, ios]\n");
    assert_eq!(release, ["android", "ios"]);
    assert_eq!(code, release);
    assert_eq!(found, Vec::<String>::new());
    // A map is not the list: neither reader names a target, and the release side reports it.
    let (release, code, found) = config("targets:\n  ios: {}\n  android: {}\n");
    assert!(release.is_empty() && code.is_empty());
    assert_eq!(found, ["config/targets"]);
    let e = rsettings::show(&w.ctx(), "ios", None, Environment::Debug).expect_err("refused");
    assert_eq!(rules(&e), vec!["target/unknown"]);
}

// spec: FS-REL-02
#[test]
fn fs_rel_02_show_names_source_and_scope() {
    let w = World::new();
    w.home
        .set(
            &Home::project_file(w.root()),
            &["targets", "ios", "destination"],
            Some(json!("platform=iOS Simulator,name=Test Phone")),
        )
        .expect("sets");
    rsettings::secret(&w.ctx(), "ios", "storePassword", "env:LEND_STORE_PASSWORD")
        .expect("records");
    let before = (w.committed(), w.home_files());
    let shown = rsettings::show(&w.ctx(), "ios", None, Environment::Debug).expect("shows");
    let get = |f: &str| shown.iter().find(|r| r.field == f).expect("shown").clone();
    let destination = get("destination");
    assert_eq!(destination.source, Some(Source::ProjectMachine));
    assert_eq!(destination.scope, sherpa_pack::model::SettingScope::Machine);
    let password = get("storePassword");
    assert_eq!(
        password.value,
        Some(json!("env:LEND_STORE_PASSWORD")),
        "a secret shows its reference"
    );
    assert!(
        get("editor").how.is_some(),
        "a missing value says how to set it"
    );
    assert_eq!(
        (w.committed(), w.home_files()),
        before,
        "a read writes nothing"
    );
}

// spec: FS-REL-03
#[test]
fn fs_rel_03_each_scope_goes_to_its_place() {
    let w = World::new();
    let config = std::fs::read(w.root().join(".sherpa/config.yaml")).expect("reads");
    let linked = rsettings::link(
        &w.ctx(),
        "ios",
        &[
            Set {
                field: "team".into(),
                env: None,
                value: json!(TEAM),
            },
            Set {
                field: "signingStyle".into(),
                env: None,
                value: json!("automatic"),
            },
            Set {
                field: "devices".into(),
                env: None,
                value: json!("ipad"),
            },
            Set {
                field: "editor".into(),
                env: None,
                value: json!("vim"),
            },
        ],
        Some("lend.app"),
        false,
    )
    .expect("links");
    rsettings::secret(&w.ctx(), "ios", "storePassword", "env:LEND_STORE_PASSWORD")
        .expect("records");
    let place = |f: &str| {
        linked
            .written
            .iter()
            .find(|(x, _)| x == f)
            .map(|(_, p)| p.clone())
            .expect("written")
    };
    assert_eq!(place("team"), record::path("lend.app", 1));
    assert_eq!(place("signingStyle"), ".sherpa/settings.yaml");
    assert_eq!(place("devices"), Home::project_file(w.root()));
    assert_eq!(place("editor"), PERSON);
    assert_eq!(
        std::fs::read(w.root().join(".sherpa/config.yaml")).expect("reads"),
        config
    );
    let release: Vec<String> = w
        .committed()
        .keys()
        .filter(|k| k.starts_with(".sherpa/release/"))
        .cloned()
        .collect();
    assert_eq!(release, vec![record::path("lend.app", 1)]);
    let text = String::from_utf8(
        std::fs::read(w.root().join(record::path("lend.app", 1))).expect("reads"),
    )
    .expect("UTF-8");
    assert!(!text.contains("vim") && !text.contains("ipad") && !text.contains("automatic"));
    let person = w.home.read(PERSON);
    assert_eq!(
        person["secrets"]["ios"]["storePassword"],
        json!("env:LEND_STORE_PASSWORD")
    );
}

// spec: FS-REL-04
#[test]
fn fs_rel_04_machine_file_beats_pack_default() {
    let w = World::new();
    let shown = rsettings::show(&w.ctx(), "ios", None, Environment::Debug).expect("shows");
    let devices = shown.iter().find(|r| r.field == "devices").expect("shown");
    assert_eq!(
        (devices.value.clone(), devices.source.clone()),
        (Some(json!("iphone")), Some(Source::Default))
    );
    w.home
        .set(
            &Home::project_file(w.root()),
            &["targets", "ios", "devices"],
            Some(json!("ipad")),
        )
        .expect("sets");
    let shown = rsettings::show(&w.ctx(), "ios", None, Environment::Debug).expect("shows");
    let devices = shown.iter().find(|r| r.field == "devices").expect("shown");
    assert_eq!(
        (devices.value.clone(), devices.source.clone()),
        (Some(json!("ipad")), Some(Source::ProjectMachine))
    );
}

// spec: FS-REL-04
#[test]
fn fs_rel_04_identity_has_no_default() {
    let w = World::new();
    let shown =
        rsettings::show(&w.ctx(), "ios", Some("lend.app"), Environment::Release).expect("shows");
    let team = shown.iter().find(|r| r.field == "team").expect("shown");
    assert_eq!(team.value, None);
    assert!(team.how.as_deref().is_some_and(|h| h.contains("team")));
}

// spec: FS-REL-05
#[test]
fn fs_rel_05_project_variable_needs_allow_env() {
    let mut w = World::new();
    w.config("targets: [ios]\nsettings:\n  ios:\n    signingStyle: manual\n");
    w.env
        .insert("SHERPA_IOS_SIGNINGSTYLE".into(), "automatic".into());
    let style = |w: &World| {
        rsettings::show(&w.ctx(), "ios", None, Environment::Debug)
            .expect("shows")
            .into_iter()
            .find(|r| r.field == "signingStyle")
            .expect("shown")
    };
    let without = style(&w);
    assert_eq!(
        (without.value, without.overridden),
        (Some(json!("manual")), false)
    );
    w.allow_env = true;
    let with = style(&w);
    assert_eq!(
        (with.value, with.overridden),
        (Some(json!("automatic")), true)
    );
}

// spec: FS-REL-05
#[test]
fn fs_rel_05_identity_override_fails_g5() {
    let mut w = World::new();
    w.ready();
    w.env.insert("SHERPA_IOS_TEAM".into(), "OTHERTEAM1".into());
    w.env.insert("SHERPA_IDENTITY_OVERRIDE".into(), "1".into());
    let out = w.g5();
    assert_eq!(status(&out, "record"), Status::Fail);
    assert!(layer_keys(&out, "record").contains(&"release/override:team".to_owned()));
}

// spec: FS-REL-06
#[test]
fn fs_rel_06_simulator_in_config_is_out_of_scope() {
    let w = World::new();
    w.config("targets: [ios]\nsettings:\n  ios:\n    destination: platform=iOS Simulator\n");
    let found = rsettings::check(&w.ctx());
    let d = found
        .iter()
        .find(|d| d.rule.as_str() == "settings/out-of-scope")
        .expect("reported");
    assert_eq!(d.file.as_deref(), Some(".sherpa/config.yaml"));
    assert_eq!(d.pointer.as_deref(), Some("/settings/ios/destination"));
}

// spec: FS-REL-06
#[test]
fn fs_rel_06_unknown_field_is_refused() {
    let w = World::new();
    let before = (w.committed(), w.home_files());
    let e = rsettings::link(
        &w.ctx(),
        "ios",
        &[Set {
            field: "color".into(),
            env: None,
            value: json!("blue"),
        }],
        None,
        false,
    )
    .expect_err("refused");
    assert_eq!(
        (e.exit(), rules(&e)),
        (5, vec!["settings/unknown".to_owned()])
    );
    assert_eq!((w.committed(), w.home_files()), before);
}

// spec: FS-REL-07
#[test]
fn fs_rel_07_same_app_id_in_both_environments_is_refused() {
    let w = World::new();
    let before = w.committed();
    let e = rsettings::link(
        &w.ctx(),
        "ios",
        &[
            Set {
                field: "appId".into(),
                env: Some(Environment::Debug),
                value: json!("app.lend"),
            },
            Set {
                field: "appId".into(),
                env: Some(Environment::Release),
                value: json!("app.lend"),
            },
        ],
        Some("lend.app"),
        false,
    )
    .expect_err("refused");
    assert_eq!((e.exit(), rules(&e)), (5, vec!["release/field".to_owned()]));
    assert_eq!(w.committed(), before, "no record version is written");
}

// spec: FS-REL-08
#[test]
fn fs_rel_08_link_writes_each_value_once() {
    let w = World::new();
    let linked = rsettings::link(
        &w.ctx(),
        "ios",
        &[
            Set {
                field: "team".into(),
                env: None,
                value: json!(TEAM),
            },
            Set {
                field: "appId".into(),
                env: Some(Environment::Debug),
                value: json!("app.lend.debug"),
            },
            Set {
                field: "appId".into(),
                env: Some(Environment::Release),
                value: json!("app.lend"),
            },
            Set {
                field: "signingStyle".into(),
                env: None,
                value: json!("automatic"),
            },
        ],
        Some("lend.app"),
        false,
    )
    .expect("links");
    let r = record::read(&w.ctx(), "lend.app");
    assert_eq!(r.versions.len(), 1);
    let ios = &r.head().expect("a head").targets["ios"];
    assert_eq!(ios["team"], json!(TEAM));
    assert_eq!(
        ios["appId"],
        json!({"debug": "app.lend.debug", "release": "app.lend"})
    );
    let settings = std::fs::read_to_string(w.root().join(".sherpa/settings.yaml")).expect("reads");
    assert!(settings.contains("signingStyle"));
    let places: BTreeSet<&String> = linked.written.iter().map(|(_, p)| p).collect();
    assert_eq!(places.len(), 2);
}

// spec: FS-REL-08
#[test]
fn fs_rel_08_identity_without_app_is_usage() {
    let w = World::new();
    let e = rsettings::link(
        &w.ctx(),
        "ios",
        &[Set {
            field: "team".into(),
            env: None,
            value: json!(TEAM),
        }],
        None,
        false,
    )
    .expect_err("refused");
    assert_eq!(
        (e.exit(), rules(&e)),
        (2, vec!["target/needs-app".to_owned()])
    );
}

// spec: FS-REL-09
#[test]
fn fs_rel_09_worktree_uses_the_main_tree_values() {
    let main = tempfile::tempdir().expect("a folder");
    std::fs::create_dir_all(main.path().join(".git/worktrees/e06")).expect("a folder");
    let tree = tempfile::tempdir().expect("a folder");
    std::fs::write(
        tree.path().join(".git"),
        format!(
            "gitdir: {}\n",
            main.path().join(".git/worktrees/e06").display()
        ),
    )
    .expect("writes");
    assert_eq!(
        Home::project_file(tree.path()),
        Home::project_file(main.path())
    );
    assert_ne!(
        Home::project_file(tree.path()),
        Home::project_file(tempfile::tempdir().expect("a folder").path())
    );
}

// spec: FS-REL-10
#[test]
fn fs_rel_10_missing_destination_waits() {
    let w = World::new();
    let e = target::run(&w.ctx(), "ios", "lend.app", Some(&w.brief)).expect_err("waits");
    assert_eq!(e.exit(), 3);
    let ReleaseError::Waits(ds) = &e else {
        panic!("not a wait: {e:?}")
    };
    assert_eq!(
        ds[0].params.get("field").map(String::as_str),
        Some("destination")
    );
    assert!(
        ds[0]
            .params
            .get("how")
            .is_some_and(|h| h.contains("destination"))
    );
    assert!(w.desk.tools().is_empty(), "no tool ran");
}

// spec: FS-REL-11
#[test]
fn fs_rel_11_group_readable_file_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("password");
    std::fs::write(&path, "s3cret-file-value\n").expect("writes");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("sets");
    let desk = Desk::new(dir.path());
    let r = sherpa_pack::settings::SecretRef::File(path.clone());
    let d = sherpa_pack::settings::resolve_secret(
        "storePassword",
        &r,
        &BTreeMap::new(),
        &desk,
        &Cancel::new(),
    )
    .expect_err("refused");
    assert_eq!(d.rule.as_str(), "secret/file-mode");
    assert_eq!(
        d.params.get("field").map(String::as_str),
        Some("storePassword")
    );
    assert_eq!(
        d.params.get("path").map(String::as_str),
        Some(path.to_string_lossy().as_ref())
    );
    assert_eq!(desk.tools(), Vec::<Vec<String>>::new());
}

// spec: FS-REL-11
#[test]
fn fs_rel_11_keychain_reference_resolves_through_the_tool_runner() {
    let dir = tempfile::tempdir().expect("a folder");
    let desk = Desk::new(dir.path());
    let r: sherpa_pack::settings::SecretRef = "keychain:lend/store".parse().expect("a reference");
    let v = sherpa_pack::settings::resolve_secret(
        "storePassword",
        &r,
        &BTreeMap::new(),
        &desk,
        &Cancel::new(),
    )
    .expect("resolves");
    assert_eq!(v, "from-the-keychain");
    assert_eq!(
        sherpa_store::secrets::scrub("log: from-the-keychain"),
        "log: ****"
    );
}

// spec: FS-REL-12
#[test]
fn fs_rel_12_rpc_takes_only_a_reference() {
    let w = World::new();
    let before = w.home_files();
    let e = rsettings::secret(&w.ctx(), "ios", "storePassword", "hunter2").expect_err("refused");
    assert_eq!(
        (e.exit(), rules(&e)),
        (5, vec!["secret/reference".to_owned()])
    );
    assert_eq!(w.home_files(), before);
}

// spec: FS-REL-14
#[test]
fn fs_rel_14_record_with_a_secret_is_refused() {
    let w = World::new();
    sherpa_store::secrets::register("TEAMSECRET9");
    let before = w.committed();
    let e = rsettings::link(
        &w.ctx(),
        "ios",
        &[Set {
            field: "team".into(),
            env: None,
            value: json!("TEAMSECRET9"),
        }],
        Some("lend.app"),
        false,
    )
    .expect_err("refused");
    assert_eq!(
        (e.exit(), rules(&e)),
        (5, vec!["secret/in-record".to_owned()])
    );
    assert_eq!(w.committed(), before);
}

// --- Acts (FS-REL-15…22) ---

// spec: FS-REL-15
#[test]
fn fs_rel_15_unsigned_by_default() {
    let w = World::new();
    let act = acts::give(&w.ctx(), ActKind::Answer, "Q-1", Hash::of_bytes(b"x")).expect("given");
    assert_eq!(act.author, "Test Person <test@example.org>");
    assert!(act.signature.is_none());
    assert_eq!(w.ctx().config().signing, Mode::None);
    assert!(acts::counts(&w.ctx(), &act).is_ok());
}

// spec: FS-REL-16
#[test]
fn fs_rel_16_no_git_identity_is_refused() {
    let w = World::new();
    *w.desk.no_git.lock().unwrap() = true;
    let before = w.committed();
    let e = rsettings::link(
        &w.ctx(),
        "ios",
        &[Set {
            field: "team".into(),
            env: None,
            value: json!(TEAM),
        }],
        Some("lend.app"),
        false,
    )
    .expect_err("refused");
    assert_eq!((e.exit(), rules(&e)), (5, vec!["act/no-author".to_owned()]));
    assert_eq!(w.committed(), before);
}

// spec: FS-REL-22
#[test]
fn fs_rel_22_simulate_on_a_copy() {
    let w = World::new();
    let made = acts::simulate(&w.ctx()).expect("simulates");
    assert_eq!(w.ctx().config().signing, Mode::Ssh);
    let v1 = std::fs::read_to_string(w.root().join(".sherpa/approvers/0001.yaml")).expect("reads");
    assert!(v1.contains(acts::SIMULATED));
    assert!(
        w.home
            .trusted_roots(&BTreeMap::new())
            .contains(&made.root.to_string())
    );
    assert!(
        made.key.starts_with(w.home_dir.path()),
        "the key is in the settings folder"
    );
    // Every act is now signed by the throwaway key and verifies.
    let act = acts::give(&w.ctx(), ActKind::Answer, "Q-1", Hash::of_bytes(b"x")).expect("given");
    assert!(act.signature.is_some());
    assert!(acts::counts(&w.ctx(), &act).is_ok());
    let mut forged = act;
    forged.hash = Hash::of_bytes(b"y");
    assert!(
        acts::counts(&w.ctx(), &forged).is_err(),
        "a forged act counts as absent"
    );
}

/// Tools that answer nothing: a replay with no entry for any program.
struct Unrecorded;

impl ToolRunner for Unrecorded {
    fn run(&self, call: &ToolCall, _: &Cancel) -> Result<ToolOutcome, ToolError> {
        Err(ToolError::Unrecorded(call.program.clone()))
    }
}

// spec: FS-REL-19
#[test]
fn fs_rel_19_acts_sign_with_local_programs_under_a_replay() {
    let w = World::new();
    let mut ctx = w.ctx();
    ctx.tools = &Unrecorded;
    // The chain, the key and every signature come from `git` and `ssh-keygen` run here; the
    // tool recording is never asked.
    acts::simulate(&ctx).expect("simulates");
    let act = acts::give(&ctx, ActKind::Answer, "Q-1", Hash::of_bytes(b"x")).expect("given");
    assert!(act.signature.is_some());
    assert!(acts::counts(&ctx, &act).is_ok());
    // With no local programs, nothing is signed, whatever the recording holds.
    let mut ctx = w.ctx();
    ctx.local = &Unrecorded;
    let e = acts::give(&ctx, ActKind::Answer, "Q-2", Hash::of_bytes(b"y")).expect_err("refused");
    assert_ne!(e.exit(), 0);
}

// spec: FS-REL-22
#[test]
fn fs_rel_22_simulate_without_home_is_refused() {
    let w = World::new();
    let before = w.committed();
    let mut ctx = w.ctx();
    ctx.home = None;
    let e = acts::simulate(&ctx).expect_err("refused");
    assert_eq!(
        (e.exit(), rules(&e)),
        (5, vec!["approvers/simulate-home".to_owned()])
    );
    assert_eq!(w.committed(), before);
}

// --- The release record (FS-REL-23…28) ---

// spec: FS-REL-23
#[test]
fn fs_rel_23_each_version_holds_the_whole_state() {
    let w = World::new();
    w.link();
    w.cut("1.0.0");
    w.cut("1.0.1");
    let r = record::read(&w.ctx(), "lend.app");
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    assert_eq!(r.versions.len(), 3);
    for (i, v) in r.versions.iter().enumerate() {
        assert_eq!(v.targets["ios"]["team"], json!(TEAM));
        assert!(v.targets["ios"].contains_key("appId"));
        if i > 0 {
            let bytes = std::fs::read(
                w.root()
                    .join(record::path("lend.app", u32::try_from(i).expect("small"))),
            )
            .expect("reads");
            assert_eq!(v.previous, Some(Hash::of_bytes(&bytes)));
        }
    }
    assert_eq!(
        r.versions[2]
            .release
            .version
            .map(|v| v.to_string())
            .as_deref(),
        Some("1.0.1")
    );
}

// spec: FS-REL-24
#[test]
fn fs_rel_24_edited_version_breaks_the_chain() {
    let w = World::new();
    w.link();
    w.cut("1.0.0");
    w.cut("1.0.1");
    let path = w.root().join(record::path("lend.app", 2));
    let text = std::fs::read_to_string(&path).expect("reads");
    std::fs::write(&path, text.replace("1.0.0", "1.0.5")).expect("writes");
    let shown = record::show(&w.ctx(), "lend.app", Some(&w.brief));
    assert!(
        shown
            .problems
            .iter()
            .any(|d| d.rule.as_str() == "release/chain"),
        "{:?}",
        shown.problems
    );
    assert_eq!(shown.head, None);
    let before = w.committed();
    let e = record::cut(&w.ctx(), "lend.app", Some("1.0.2"), Some(&w.brief)).expect_err("refused");
    assert_eq!((e.exit(), rules(&e)), (5, vec!["release/chain".to_owned()]));
    assert_eq!(w.committed(), before);
}

// spec: FS-REL-26
#[test]
fn fs_rel_26_cut_increments_the_build() {
    let w = World::new();
    w.link();
    w.cut("1.0.0");
    let Cut::Cut(v) = w.cut("1.0.1") else {
        panic!("not cut")
    };
    assert_eq!(v.number, 3);
    assert_eq!(
        v.release.version.map(|x| x.to_string()).as_deref(),
        Some("1.0.1")
    );
    assert_eq!(v.release.build, Some(2));
}

// spec: FS-REL-26
#[test]
fn fs_rel_26_cut_without_version_cuts_nothing() {
    let w = World::new();
    w.link();
    w.cut("1.0.0");
    let before = w.committed();
    let shown = record::cut(&w.ctx(), "lend.app", None, Some(&w.brief)).expect("shows");
    assert_eq!(shown.exit(), 3);
    let Cut::Shown { head, .. } = shown else {
        panic!("cut")
    };
    assert_eq!(head.and_then(|(_, b)| b), Some(1));
    assert_eq!(w.committed(), before);
}

// spec: FS-REL-26
#[test]
fn fs_rel_26_build_above_the_packs_max_is_refused() {
    let w = World::new();
    w.link();
    let max = w.packs["ios"].manifest.release.build_max;
    record::write_next(&w.ctx(), "lend.app", |next| {
        next.release.version = Some("1.0.0".parse().expect("a version"));
        next.release.build = Some(max);
    })
    .expect("writes");
    let before = w.committed();
    let e = record::cut(&w.ctx(), "lend.app", Some("1.0.1"), Some(&w.brief)).expect_err("refused");
    assert_eq!(
        (e.exit(), rules(&e)),
        (5, vec!["release/build-max".to_owned()])
    );
    assert_eq!(w.committed(), before);
}

// spec: FS-REL-28
#[test]
fn fs_rel_28_show_lists_head_and_history() {
    let w = World::new();
    w.link();
    w.cut("1.0.0");
    let before = (w.committed(), w.home_files());
    let shown = record::show(&w.ctx(), "lend.app", Some(&w.brief));
    assert_eq!(shown.history.len(), 2);
    assert_eq!(shown.head, Some(2));
    assert_eq!(shown.identity["ios"]["team"], json!(TEAM));
    assert_eq!((w.committed(), w.home_files()), before);
    assert_eq!(w.desk.tools(), Vec::<Vec<String>>::new());
}

// --- Delivery (FS-REL-29…33) ---

// spec: FS-REL-29
#[test]
fn fs_rel_29_brief_decides_the_form() {
    let w = World::new();
    let shown = delivery::show(&w.ctx(), "lend.app", Some(&w.brief));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].form, Some(Form::App));
    assert!(
        shown[0]
            .source
            .as_deref()
            .is_some_and(|s| s.starts_with("A-")),
        "{:?}",
        shown[0].source
    );
}

// spec: FS-REL-29
#[test]
fn fs_rel_29_unsettled_delivery_waits() {
    let w = World::new();
    let shown = delivery::show(&w.ctx(), "lend.app", None);
    assert_eq!(shown[0].form, None);
    assert_eq!(
        shown[0].problem.as_ref().map(|d| d.rule.as_str()),
        Some("delivery/unsettled")
    );
}

// spec: FS-REL-30
#[test]
fn fs_rel_30_mismatch_refuses_generation() {
    let w = World::new();
    w.config("targets: [ios]\ndelivery: {ios: library}\n");
    let shown = delivery::show(&w.ctx(), "lend.app", Some(&w.brief));
    assert_eq!(
        shown[0].problem.as_ref().map(|d| d.rule.as_str()),
        Some("delivery/mismatch")
    );
    assert_eq!(shown[0].form, None);
}

// spec: FS-REL-32
#[test]
fn fs_rel_32_surface_names_the_port_contract() {
    let w = World::new();
    w.config("targets: [ios]\ndelivery: {ios: library}\n");
    let before = w.committed();
    let names = delivery::surface(&w.ctx(), "lend.app", "ios").expect("renders");
    assert!(names.contains(&"LoanStoreContract".to_owned()), "{names:?}");
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    assert_eq!(w.committed(), before);
}

// spec: FS-REL-33
#[test]
fn fs_rel_33_removed_name_needs_a_major() {
    let mut w = World::new();
    w.config("targets: [ios]\ndelivery: {ios: library}\n");
    // A library brief: no app entry for the target, so the configuration settles it.
    w.brief.architecture.retain(|e| e.forms.is_empty());
    let now = delivery::surface(&w.ctx(), "lend.app", "ios").expect("renders");
    let mut published = now.clone();
    published.push("RemovedOperationContract".to_owned());
    published.sort();
    record::write_next(&w.ctx(), "lend.app", |next| {
        next.release.version = Some("1.2.0".parse().expect("a version"));
        next.release.surface = Some(record::Surface {
            closure: BTreeMap::new(),
            names: BTreeMap::from([("ios".to_owned(), published)]),
        });
    })
    .expect("writes");
    let Cut::Shown { least, .. } =
        record::cut(&w.ctx(), "lend.app", None, Some(&w.brief)).expect("shows")
    else {
        panic!("cut")
    };
    let least = least.expect("a library's least version");
    assert_eq!(least.version.to_string(), "2.0.0");
    assert!(
        least
            .reasons
            .iter()
            .any(|r| r.contains("RemovedOperationContract")),
        "{:?}",
        least.reasons
    );
}

// --- G5 (FS-REL-34…45, FS-GATE-47) ---

// spec: FS-REL-34
#[test]
fn fs_rel_34_layers_stop_at_the_first_failure() {
    let w = World::new();
    let out = w.g5();
    assert_eq!(status(&out, "record"), Status::Waits);
    assert!(layer_keys(&out, "record").contains(&"release/unlinked:lend.app".to_owned()));
    for l in out.result.layers.iter().skip(1) {
        assert_eq!(l.status, Status::NotRun, "{}", l.name);
    }
    assert!(w.desk.tools().is_empty(), "no tool ran");
}

// spec: FS-REL-35
#[test]
fn fs_rel_35_open_brief_question_holds_the_release() {
    let w = early();
    w.link();
    w.cut("1.0.0");
    w.g4_complete();
    let out = w.g5();
    assert_eq!(out.result.status, Status::Waits);
    assert!(
        out.result
            .overdue
            .iter()
            .any(|f| f.key.as_str() == "question/overdue:Q-1")
    );
    assert_eq!(status(&out, "record"), Status::Pass);
    assert!(out.packet.is_none(), "no release packet is staged");
    assert!(!w.root().join(g5::packets_dir("lend.app")).exists());
}

// spec: FS-REL-36
#[test]
fn fs_rel_36_code_without_verdict_fails() {
    let w = World::new();
    w.link();
    w.cut("1.0.0");
    w.close_q1();
    let out = w.g5();
    assert_eq!(status(&out, "g4"), Status::Fail);
    assert_eq!(layer_keys(&out, "g4"), vec!["g5/g4:lend.app"]);
}

// spec: FS-GATE-47
#[test]
fn fs_gate_47_incomplete_g4_stops_g5() {
    let w = World::new();
    w.link();
    w.cut("1.0.0");
    w.close_q1();
    let out = w.g5();
    assert_eq!(out.result.status, Status::Fail);
    assert_eq!(status(&out, "approval"), Status::NotRun);
}

// spec: FS-REL-37
#[test]
fn fs_rel_37_past_floor_fails() {
    let w = World::at_clock("2026-12-24T10:00:00Z");
    w.ready();
    let out = w.g5();
    assert_eq!(status(&out, "floors"), Status::Fail);
    assert!(
        layer_keys(&out, "floors")
            .iter()
            .any(|k| k.starts_with("floors/sdk-x:"))
    );
    let early = World::at_clock("2025-11-01T10:00:00Z");
    early.ready();
    let out = early.g5();
    assert_eq!(status(&out, "floors"), Status::Pass);
    assert!(
        out.warnings
            .iter()
            .any(|d| d.rule.as_str() == "floors/soon")
    );
}

/// A world whose clock is before the floor, so G5 can reach its later layers.
fn early() -> World {
    World::at_clock("2025-11-01T10:00:00Z")
}

// spec: FS-REL-38
#[test]
fn fs_rel_38_upload_key_must_equal_identity() {
    let w = early();
    w.ready();
    *w.desk.signing.lock().unwrap() = Some("SOMEONEELS".to_owned());
    let out = w.g5();
    assert_eq!(status(&out, "local"), Status::Fail);
    assert_eq!(layer_keys(&out, "local"), vec!["local/signing:ios"]);
}

// spec: FS-REL-39
#[test]
fn fs_rel_39_artifact_is_reused() {
    let w = early();
    w.ready();
    let first = w.g5();
    let (h1, p1) = first.packet.expect("a packet");
    let packages = w.desk.ran("package");
    assert_eq!(packages, 1);
    let second = w.g5();
    let (h2, p2) = second.packet.expect("a packet");
    assert_eq!(
        w.desk.ran("package"),
        packages,
        "the package recipe did not run again"
    );
    assert_eq!(p1.artifact.hash, p2.artifact.hash);
    assert_eq!(h1, h2);
}

// spec: FS-REL-40
#[test]
fn fs_rel_40_required_online_without_checks_fails() {
    let w = early();
    w.ready();
    w.config("targets: [ios]\nrelease: {online: required}\n");
    let out = w.g5();
    assert_eq!(status(&out, "online"), Status::Fail);
    assert_eq!(layer_keys(&out, "online"), vec!["g5/online:ios"]);
}

// spec: FS-REL-41
#[test]
fn fs_rel_41_packet_names_identity_and_artifact() {
    let w = early();
    w.ready();
    let out = w.g5();
    assert_eq!(
        out.result.status,
        Status::Waits,
        "{:?}",
        out.result
            .layers
            .iter()
            .map(|l| (
                l.name.clone(),
                l.status,
                l.findings
                    .iter()
                    .map(|f| format!("{} {}", f.key, f.evidence.why))
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>()
    );
    let (hash, packet) = out.packet.expect("a packet");
    let head = record::read(&w.ctx(), "lend.app");
    assert_eq!(Some(packet.head.hash), head.head_hash());
    assert_eq!(packet.identity["team"], TEAM);
    assert_eq!(packet.identity["appId"], "app.lend");
    assert_eq!(packet.fingerprints["signing"], "sha1:0011");
    let bytes = std::fs::read(w.root().join(&packet.artifact.path)).expect("the artifact");
    assert_eq!(packet.artifact.hash, Hash::of_bytes(&bytes));
    let dir = w.root().join(g5::packets_dir("lend.app"));
    let text =
        std::fs::read_to_string(dir.join(format!("{}.md", hash.short(64)))).expect("the text");
    assert_eq!(text, packet.text(), "the text follows from the object");
    assert!(text.contains(TEAM));
}

// spec: FS-GATE-47, FS-REL-42
#[test]
fn fs_gate_47_approval_waits_for_the_act() {
    let w = early();
    w.ready();
    let out = w.g5();
    assert_eq!(out.result.status, Status::Waits);
    assert_eq!(out.result.exit(), 3);
    assert_eq!(layer_keys(&out, "approval"), vec!["g5/approval:lend.app"]);
    let (hash, _) = out.packet.expect("a packet");
    let id = g5::gate_approve(&w.ctx(), Gate::G5, w.args(), &hash).expect("approved");
    assert!(
        w.root()
            .join(format!(".sherpa/approvals/{id}.yaml"))
            .exists()
    );
}

// spec: FS-REL-42
#[test]
fn fs_rel_42_approval_passes_g5() {
    let w = early();
    w.ready();
    let (hash, _) = w.g5().packet.expect("a packet");
    g5::approve(&w.ctx(), w.args(), &hash).expect("approved");
    let approvals: Vec<_> = std::fs::read_dir(w.root().join(".sherpa/approvals"))
        .expect("reads")
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("RL-"))
        .collect();
    assert_eq!(approvals.len(), 1);
    let checks = w.desk.ran("signing");
    let packages = w.desk.ran("package");
    let again = w.g5();
    assert_eq!(again.result.status, Status::Pass, "{:?}", again.result);
    assert_eq!(
        w.desk.ran("package"),
        packages,
        "no tool run beyond the checks"
    );
    assert_eq!(w.desk.ran("signing"), checks + 1);
}

// spec: FS-REL-42
#[test]
fn fs_rel_42_new_head_voids_the_approval() {
    let w = early();
    w.ready();
    let (hash, _) = w.g5().packet.expect("a packet");
    g5::approve(&w.ctx(), w.args(), &hash).expect("approved");
    w.cut("1.0.1");
    let out = w.g5();
    assert_eq!(out.result.status, Status::Waits);
    let (new, _) = out.packet.expect("a new packet");
    assert_ne!(new, hash);
    // The old packet can no longer be approved: its head moved.
    let e = g5::approve(&w.ctx(), w.args(), &hash).expect_err("stale");
    assert_eq!((e.exit(), rules(&e)), (5, vec!["packet/stale".to_owned()]));
}

// spec: FS-GATE-06
#[test]
fn fs_gate_06_gate_approve_refuses_other_gates() {
    let w = early();
    let before = w.committed();
    let e =
        g5::gate_approve(&w.ctx(), Gate::G2, w.args(), &Hash::of_bytes(b"p")).expect_err("refused");
    assert_eq!(
        (e.exit(), rules(&e)),
        (5, vec!["gate/flow-only".to_owned()])
    );
    assert_eq!(w.committed(), before);
}

// spec: FS-REL-43
#[test]
fn fs_rel_43_check_writes_no_record() {
    let w = early();
    w.link();
    w.cut("1.0.0");
    let before = w.committed();
    let (exit, findings) = g5::check_target(&w.ctx(), w.args()).expect("checks");
    assert_eq!(exit, 3);
    assert!(
        findings
            .iter()
            .any(|f| f.key.as_str() == "question/overdue:Q-1")
    );
    let after: BTreeMap<String, Vec<u8>> = w
        .committed()
        .into_iter()
        .filter(|(k, _)| !k.starts_with(".sherpa/verdicts/") || before.contains_key(k))
        .collect();
    assert_eq!(after, before, "no committed record changed");
}

// spec: FS-REL-44
#[test]
fn fs_rel_44_certificate_expiring_soon_warns() {
    // The signing check emits an expiry on 2027-01-15: 26 days after this clock.
    let mut w = World::at_clock("2026-12-20T10:00:00Z");
    // The floor is moved far ahead, so it neither fails nor warns at this clock.
    let more = MORE.replace(
        r#"{id: sdk-x, after: "2026-01-01""#,
        r#"{id: sdk-y, after: "2028-01-01""#,
    );
    w.packs.insert(
        "ios".to_owned(),
        pack::load_files(pack::files(pack::UNITS, &more, pack::TEMPLATES)).expect("the pack loads"),
    );
    w.ready();
    let out = w.g5();
    assert_eq!(status(&out, "local"), Status::Pass);
    let shown = record::show(&w.ctx(), "lend.app", Some(&w.brief));
    let warning = shown
        .warnings
        .iter()
        .find(|d| d.rule.as_str() == "release/expires-soon")
        .expect("a warning");
    assert_eq!(
        warning.params.get("fingerprint").map(String::as_str),
        Some("sha1:0011")
    );
}

// spec: FS-REL-45
#[test]
fn fs_rel_45_launch_runs_the_recipe() {
    let w = World::new();
    w.home
        .set(
            &Home::project_file(w.root()),
            &["targets", "ios", "destination"],
            Some(json!("name=Test Phone")),
        )
        .expect("sets");
    let before = w.committed();
    target::run(&w.ctx(), "ios", "lend.app", Some(&w.brief)).expect("runs");
    assert_eq!(
        w.desk.tools(),
        vec![vec!["launch".to_owned(), "name=Test Phone".to_owned()]]
    );
    assert_eq!(w.committed(), before);
}
