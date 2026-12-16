//! The engine's packs on the reference app: each loads with no diagnostic, plans every IR file
//! of Lend, and writes exactly the reviewed bytes (`tests/snapshots/lend/<target>/`). A changed
//! template changes a snapshot, which a person reviews: `SHERPA_BLESS=1 cargo test -p
//! sherpa-engine --test packs` rewrites them.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sherpa_base::Cancel;
use sherpa_engine::generate::key::Process;
use sherpa_engine::generate::plan::{Plan, Settings, plan};
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;
use sherpa_pack::recipe::{self, Call, Ended, Environment, Inputs, Roots};
use sherpa_testkit::{lend, pack};
use sherpa_tools::{Exit, Recording, Replay, ToolCall, ToolOutcome};

fn settings() -> Settings {
    Settings {
        targets: vec!["ios".to_owned(), "android".to_owned()],
        view_tests: false,
        process: Process {
            model: "claude-opus-5-5".to_owned(),
            prompts: BTreeMap::from([("implementer".to_owned(), "1".to_owned())]),
            team: None,
        },
        ..Settings::default()
    }
}

fn snapshots(target: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots/lend")
        .join(target)
}

fn engine_pack(target: &str) -> Pack {
    let loaded = pack::engine_loaded(target).expect("the pack folder reads");
    let shown: Vec<String> = loaded
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} {:?} {:?} {:?}",
                d.rule.as_str(),
                d.file,
                d.pointer,
                d.params
            )
        })
        .collect();
    assert_eq!(
        shown,
        Vec::<String>::new(),
        "the {target} pack loads with no diagnostic"
    );
    loaded.pack.expect("the pack loads")
}

/// Lend frozen, with its plan on `target` by the engine's pack.
fn lend_plan(target: &str) -> (tempfile::TempDir, Pack, Plan) {
    let pack = engine_pack(target);
    let dir = lend::frozen().expect("Lend freezes");
    let snapshot = Snapshot::read(dir.path()).expect("the project reads");
    let p = plan(dir.path(), &snapshot, target, &pack, &settings());
    (dir, pack, p)
}

/// Every file a program writes for Lend on `target`, by path, and each model unit's stub under
/// `stubs/<path>`.
fn rendered(target: &str) -> BTreeMap<String, Vec<u8>> {
    let (_dir, pack, p) = lend_plan(target);
    let problems: Vec<String> = p
        .diagnostics
        .iter()
        .map(|d| format!("{} {:?} {:?}", d.rule.as_str(), d.pointer, d.params))
        .collect();
    assert_eq!(problems, Vec::<String>::new(), "Lend plans on {target}");
    assert_eq!(p.waiting.len(), 0, "no IR file waits");
    let mut out = BTreeMap::new();
    for u in p.units {
        if let Some(bytes) = u.bytes {
            out.insert(u.unit.path.clone(), bytes);
        }
        if let Some(stub) = u.stub {
            assert!(
                stub.contains(pack.manifest.stub_marker.as_str()),
                "the stub of {} has the marker",
                u.unit.id
            );
            out.insert(format!("stubs/{}", u.unit.path), stub.into_bytes());
        }
    }
    out
}

fn on_disk(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .expect("inside")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, std::fs::read(&path).expect("readable"));
            }
        }
    }
    out
}

fn check(target: &str) {
    let got = rendered(target);
    let dir = snapshots(target);
    if std::env::var_os("SHERPA_BLESS").is_some() {
        let _ = std::fs::remove_dir_all(&dir);
        for (path, bytes) in &got {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().expect("a parent")).expect("folders");
            std::fs::write(file, bytes).expect("written");
        }
        return;
    }
    let want = on_disk(&dir);
    let missing: Vec<&String> = want.keys().filter(|k| !got.contains_key(*k)).collect();
    let extra: Vec<&String> = got.keys().filter(|k| !want.contains_key(*k)).collect();
    assert_eq!(
        (missing, extra),
        (vec![], vec![]),
        "the {target} files are the reviewed ones"
    );
    for (path, bytes) in &got {
        assert_eq!(
            String::from_utf8_lossy(bytes),
            String::from_utf8_lossy(&want[path]),
            "{target}: {path} differs from its snapshot"
        );
    }
}

// spec: FS-GEN-06
#[test]
fn lend_on_ios_writes_the_reviewed_files() {
    check("ios");
}

// spec: FS-GEN-06
#[test]
fn lend_on_android_writes_the_reviewed_files() {
    check("android");
}

fn unit<'p>(p: &'p Plan, id: &str) -> &'p sherpa_engine::generate::plan::Planned {
    p.units
        .iter()
        .find(|u| u.unit.id == id)
        .unwrap_or_else(|| panic!("no unit {id}"))
}

// spec: FS-PACK-13
#[test]
fn fs_pack_13_source_has_the_header() {
    let (_dir, _pack, p) = lend_plan("ios");
    let u = unit(&p, "lend.loan-store/port");
    let text = String::from_utf8(u.bytes.clone().expect("a program unit")).expect("text");
    let first = text.lines().next().unwrap_or_default();
    let key = u.key.to_string();
    let digits = key.trim_start_matches("sha256:");
    assert_eq!(
        first,
        format!(
            "// sherpa: generated lend.loan-store/port from lend.loan-store@0.1.0 key {} by ios@1.0.0. Do not edit.",
            &digits[..12]
        )
    );
}

// spec: FS-PACK-13
#[test]
fn fs_pack_13_data_unit_has_no_header() {
    let (dir, _pack, p) = lend_plan("ios");
    let u = unit(&p, "lend.loans/featureVectors");
    let bytes = u.bytes.clone().expect("a data unit");
    let stored = std::fs::read(
        dir.path()
            .join(".sherpa")
            .join(sherpa_sem::oracle::Oracle::Vectors.path("lend.loans", "0.1.0")),
    )
    .expect("the stored vectors");
    let mut value: serde_json::Value = serde_json::from_slice(&stored).expect("JSON");
    // The unit is the vectors without their version and hash, so that a new version with the same
    // vectors writes the same bytes.
    if let Some(map) = value.as_object_mut() {
        map.remove("version");
        map.remove("hash");
    }
    let file = sherpa_base::to_canonical_file(&value).expect("canonical");
    assert!(
        bytes == file.as_bytes(),
        "the vectors unit is the stored vectors in canonical file form"
    );
}

// spec: FS-GEN-04
#[test]
fn fs_gen_04_one_unit_per_element() {
    let (_dir, _pack, p) = lend_plan("ios");
    let screens: Vec<&str> = p
        .units
        .iter()
        .filter(|u| u.unit.id.starts_with("lend.loans/screenModel/"))
        .map(|u| u.unit.id.as_str())
        .collect();
    assert_eq!(
        screens,
        [
            "lend.loans/screenModel/AddLoan",
            "lend.loans/screenModel/LoanDetail",
            "lend.loans/screenModel/LoanList"
        ]
    );
}

fn answer(program: &str, args: &[&str], cwd: &str, minutes: u64, stdout: &str) -> Recording {
    Recording {
        call: ToolCall::new(program, args.iter().copied(), Duration::from_mins(minutes))
            .in_folder(cwd),
        outcome: ToolOutcome {
            exit: Exit::Code(0),
            stdout: stdout.to_owned(),
            stderr: String::new(),
            files: BTreeMap::new(),
        },
    }
}

// spec: FS-GEN-05
#[test]
fn fs_gen_05_tests_are_program_units() {
    for target in ["ios", "android"] {
        let (_dir, _pack, p) = lend_plan(target);
        let tests: Vec<&str> = p
            .units
            .iter()
            .filter(|u| u.unit.decl.test)
            .map(|u| u.unit.id.as_str())
            .collect();
        assert!(!tests.is_empty(), "{target} plans tests for Lend");
        for u in p.units.iter().filter(|u| u.unit.decl.test) {
            assert!(
                matches!(u.unit.decl.writer, Writer::Template | Writer::Data),
                "{target}: the test {} is written by a program",
                u.unit.id
            );
        }
    }
}

// spec: FS-PACK-30
#[test]
fn ios_build_takes_the_scheme_of_every_product() {
    let pack = engine_pack("ios");
    let dir = tempfile::tempdir().expect("a folder");
    let roots = Roots::of(dir.path(), "ios");
    let package = "{root}/generated/ios/LendLoanStore";
    let listing = r#"{"workspace":{"name":"LendLoanStore","schemes":["LendLoanStore","LendLoanStore-Package","LendLoanStoreContract","LendLoanStoreTesting"]}}"#;
    let build = answer(
        "xcodebuild",
        &[
            "build",
            "-scheme",
            "LendLoanStore-Package",
            "-destination",
            "platform=iOS Simulator,name=iPhone 16",
            "-derivedDataPath",
            "{work}/derived",
        ],
        package,
        30,
        "** BUILD SUCCEEDED **\n",
    );
    let replay = Replay::new(vec![
        answer("xcodebuild", &["-list", "-json"], package, 15, listing),
        build,
    ]);
    let call = Call {
        pack: &pack,
        roots: &roots,
        environment: Environment::Debug,
        project: serde_json::json!({}),
        settings: BTreeMap::from([(
            "destination".to_owned(),
            "platform=iOS Simulator,name=iPhone 16".to_owned(),
        )]),
        secrets: BTreeMap::new(),
        inputs: Inputs {
            subject: Some(
                serde_json::json!({"id": "lend.loan-store", "kind": "port", "version": "0.1.0"}),
            ),
            ..Inputs::default()
        },
    };
    let id = recipe::for_role(&pack, "build", None).expect("a build recipe");
    let o = recipe::run(&call, id, &replay, &Cancel::new());
    assert_eq!(o.ended, Ended::Done, "{:?}", o.ended);
    assert_eq!(o.runs.len(), 2);
}

// spec: FS-PACK-30
#[test]
fn android_build_runs_the_task_of_the_module() {
    let pack = engine_pack("android");
    let dir = tempfile::tempdir().expect("a folder");
    let roots = Roots::of(dir.path(), "android");
    let sdk = "/opt/android-sdk";
    let mut build = answer(
        "gradle",
        &["--console=plain", ":lend-loan-store:sherpaBuild"],
        "{root}/generated/android",
        30,
        "BUILD SUCCESSFUL in 1s\n",
    );
    build.call = build.call.with_env("ANDROID_HOME", sdk);
    let replay = Replay::new(vec![build]);
    let call = Call {
        pack: &pack,
        roots: &roots,
        environment: Environment::Debug,
        project: serde_json::json!({}),
        settings: BTreeMap::from([("sdk".to_owned(), sdk.to_owned())]),
        secrets: BTreeMap::new(),
        inputs: Inputs {
            subject: Some(
                serde_json::json!({"id": "lend.loan-store", "kind": "port", "version": "0.1.0"}),
            ),
            ..Inputs::default()
        },
    };
    let id = recipe::for_role(&pack, "build", None).expect("a build recipe");
    let o = recipe::run(&call, id, &replay, &Cancel::new());
    assert_eq!(o.ended, Ended::Done, "{:?}", o.ended);
    assert_eq!(o.runs.len(), 1);
}
