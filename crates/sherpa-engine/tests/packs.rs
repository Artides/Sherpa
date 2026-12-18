//! The engine's packs on the reference app: each loads with no diagnostic, plans every IR file
//! of Lend, and writes exactly the reviewed bytes (`tests/snapshots/lend/<target>/`). A changed
//! template changes a snapshot, which a person reviews: `SHERPA_BLESS=1 cargo test -p
//! sherpa-engine --test packs` rewrites them.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sherpa_base::Cancel;
use sherpa_engine::generate::key::Process;
use sherpa_engine::generate::plan::{Plan, Settings, plan};
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_pack::model::{Fact, Writer};
use sherpa_pack::recipe::{
    self, Call, CheckResult, Ended, Environment, Inputs, Outcome, RoleResult, Roots,
};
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

// spec: FS-PRIN-20
#[test]
fn fs_prin_20_generated_tree_never_names_the_engine() {
    for target in ["ios", "android"] {
        for (path, bytes) in rendered(target) {
            assert!(!path.to_lowercase().contains("sherpa"), "{target}: {path}");
            let text = String::from_utf8_lossy(&bytes).to_lowercase();
            assert!(
                !text.contains("sherpa"),
                "{target}: {path} names the engine"
            );
        }
    }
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
            "// Generated lend.loan-store/port from lend.loan-store@0.1.0 key {} by ios@1.0.0. Do not edit.",
            &digits[..12]
        )
    );
}

// spec: FS-PACK-13
#[test]
fn fs_pack_13_data_unit_has_no_header() {
    data_unit_is_the_stored_vectors("ios");
}

// spec: FS-PACK-17
#[test]
fn fs_pack_17_vectors_are_copied_byte_for_byte() {
    data_unit_is_the_stored_vectors("ios");
    data_unit_is_the_stored_vectors("android");
    let (_d1, _p1, ios) = lend_plan("ios");
    let (_d2, _p2, android) = lend_plan("android");
    assert_eq!(
        unit(&ios, "lend.loans/featureVectors").bytes,
        unit(&android, "lend.loans/featureVectors").bytes,
        "both targets write the same bytes"
    );
}

fn data_unit_is_the_stored_vectors(target: &str) {
    let (dir, _pack, p) = lend_plan(target);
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
        skipped: Vec::new(),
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
        &[
            "--console=plain",
            "--project-cache-dir",
            "{work}/gradle-project",
            ":lend-loan-store:verifyBuild",
        ],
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

/// A delivery call of the iOS pack in a fresh project, with `settings`.
struct Delivery {
    dir: tempfile::TempDir,
    pack: Pack,
}

impl Delivery {
    fn new(target: &str) -> Self {
        Self {
            dir: tempfile::tempdir().expect("a folder"),
            pack: engine_pack(target),
        }
    }

    /// Writes `bytes` at `rel`, under the project's root.
    fn file(&self, rel: &str, bytes: &[u8]) {
        let path = self.dir.path().join(rel);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, bytes).expect("written");
    }

    fn run(
        &self,
        role: &str,
        form: &str,
        settings: &[(&str, &str)],
        secrets: &[(&str, &str)],
        host_only: Option<Vec<String>>,
        tools: &Replay,
    ) -> Outcome {
        let target = self.pack.manifest.target.clone();
        let roots = Roots::of(self.dir.path(), &target);
        let call = Call {
            pack: &self.pack,
            roots: &roots,
            environment: Environment::Release,
            project: serde_json::json!({}),
            settings: settings
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            secrets: secrets
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            inputs: Inputs {
                subject: Some(
                    serde_json::json!({"id": "lend.app", "kind": "composition", "version": "0.1.0"}),
                ),
                form: Some(form.to_owned()),
                host_only,
                ..Inputs::default()
            },
        };
        let id = recipe::for_role(&self.pack, role, Some(form)).expect("a recipe of the role");
        recipe::run(&call, id, tools, &Cancel::new())
    }
}

fn plist_xml(body: &str) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n{body}\n</plist>\n"
    )
    .into_bytes()
}

fn facts(o: &Outcome) -> BTreeSet<(String, String)> {
    assert_eq!(o.ended, Ended::Done, "{:?}\n{}", o.ended, o.output);
    match &o.result {
        RoleResult::Facts { facts } => facts
            .iter()
            .map(|Fact { kind, value }| (kind.clone(), value.clone()))
            .collect(),
        other => panic!("not facts: {other:?}"),
    }
}

fn check_result(o: &Outcome) -> CheckResult {
    assert_eq!(o.ended, Ended::Done, "{:?}\n{}", o.ended, o.output);
    match &o.result {
        RoleResult::Check(c) => c.clone(),
        other => panic!("not a check: {other:?}"),
    }
}

fn pairs(list: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    list.iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

const IOS_APP: &str =
    ".sherpa/cache/build/ios/release/LendApp.xcarchive/Products/Applications/LendApp.app";

// spec: FS-PACK-38
#[test]
fn fs_pack_38_declared_recipes_give_the_old_facts() {
    let d = Delivery::new("ios");
    d.file(
        &format!("{IOS_APP}/Info.plist"),
        &plist_xml(
            "<dict>\n<key>CFBundleDisplayName</key><string>Lend</string>\n<key>CFBundleName</key><string>LendApp</string>\n<key>CFBundleIdentifier</key><string>app.lend</string>\n<key>CFBundleShortVersionString</key><string>1.2.0</string>\n<key>CFBundleVersion</key><string>7</string>\n<key>NSContactsUsageDescription</key><string>To pick a friend.</string>\n<key>UIBackgroundModes</key><array><string>fetch</string></array>\n</dict>",
        ),
    );
    d.file(
        &format!("{IOS_APP}/PrivacyInfo.xcprivacy"),
        &plist_xml(
            "<dict>\n<key>NSPrivacyCollectedDataTypes</key><array><dict><key>NSPrivacyCollectedDataType</key><string>NSPrivacyCollectedDataTypeContacts</string></dict></array>\n<key>NSPrivacyAccessedAPITypes</key><array><dict><key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategoryUserDefaults</string><key>NSPrivacyAccessedAPITypeReasons</key><array><string>CA92.1</string></array></dict></array>\n</dict>",
        ),
    );
    d.file(
        &format!("{IOS_APP}/LendApp"),
        b"\x00binary hostOnlyName\x00",
    );
    let o = d.run(
        "app.declared",
        "app",
        &[],
        &[],
        Some(vec!["hostOnlyName".to_owned(), "absentName".to_owned()]),
        &Replay::new(vec![]),
    );
    assert_eq!(
        facts(&o),
        pairs(&[
            ("name", "Lend"),
            ("id", "app.lend"),
            ("version", "1.2.0"),
            ("build", "7"),
            ("usage", "NSContactsUsageDescription"),
            ("background", "fetch"),
            ("privacy-manifest", "present"),
            ("privacy", "NSPrivacyCollectedDataTypeContacts"),
            ("reason", "NSPrivacyAccessedAPICategoryUserDefaults:CA92.1"),
            ("host-only", "hostOnlyName"),
            ("icon", "placeholder"),
        ])
    );
}

const MERGED: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="app.lend" android:versionCode="7" android:versionName="1.2.0">
  <uses-sdk android:minSdkVersion="26" android:targetSdkVersion="37"/>
  <uses-permission android:name="android.permission.READ_CONTACTS"/>
  <uses-permission-sdk-23 android:name="android.permission.POST_NOTIFICATIONS"/>
  <uses-permission android:name="app.lend.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION"/>
  <application android:label="Lend"/>
</manifest>
"#;

// spec: FS-PACK-38
#[test]
fn fs_pack_38_android_declared_reads_the_merged_manifest() {
    let d = Delivery::new("android");
    d.file(
        ".sherpa/cache/build/android/gradle/lend-app/intermediates/merged_manifest/release/processReleaseMainManifest/AndroidManifest.xml",
        MERGED.as_bytes(),
    );
    let o = d.run("app.declared", "app", &[], &[], None, &Replay::new(vec![]));
    assert_eq!(
        facts(&o),
        pairs(&[
            ("id", "app.lend"),
            ("version", "1.2.0"),
            ("build", "7"),
            ("targetSdk", "37"),
            ("permission", "android.permission.READ_CONTACTS"),
            ("permission", "android.permission.POST_NOTIFICATIONS"),
            (
                "permission",
                "app.lend.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION"
            ),
        ])
    );
}

fn keytool(stdout: &str) -> Recording {
    let mut r = answer(
        "keytool",
        &[
            "-J-Duser.language=en",
            "-J-Duser.country=US",
            "-list",
            "-v",
            "-keystore",
            "/keys/upload.jks",
            "-alias",
            "upload",
            "-storepass:env",
            "SHERPA_STORE_PASSWORD",
        ],
        "",
        15,
        stdout,
    );
    r.call = r
        .call
        .with_env("SHERPA_STORE_PASSWORD", sherpa_tools::SECRET);
    r
}

// spec: FS-PACK-38
#[test]
fn android_keystore_check_gives_the_digest_and_expiry() {
    let d = Delivery::new("android");
    let printed = "Alias name: upload\nCreation date: Jan 2, 2026\nEntry type: PrivateKeyEntry\nOwner: CN=Lend\nValid from: Fri Jan 02 10:00:00 UTC 2026 until: Tue Jun 2 10:00:00 UTC 2054\nCertificate fingerprints:\n\t SHA1: 00:11\n\t SHA256: AB:CD:EF:01\nSignature algorithm name: SHA256withRSA\n";
    let settings = [("keystore", "/keys/upload.jks"), ("keyAlias", "upload")];
    let secrets = [("storePassword", "pw")];
    let c = check_result(&d.run(
        "check",
        "app",
        &settings,
        &secrets,
        None,
        &Replay::new(vec![keytool(printed)]),
    ));
    assert_eq!(c.ok, Some(true));
    assert_eq!(c.fingerprint.as_deref(), Some("sha256:abcdef01"));
    assert_eq!(c.expires.as_deref(), Some("2054-06-02"));
    let unreadable = check_result(&d.run(
        "check",
        "app",
        &settings,
        &secrets,
        None,
        &Replay::new(vec![keytool(
            "keytool error: java.io.IOException: keystore password was incorrect\n",
        )]),
    ));
    assert_eq!(unreadable.ok, Some(false));
}

// spec: FS-PACK-38
#[test]
fn android_package_signs_the_release_bundle() {
    let d = Delivery::new("android");
    d.file(
        ".sherpa/cache/build/android/gradle/lend-app/outputs/bundle/release/lend-app-release.aab",
        b"PK",
    );
    let mut sign = answer(
        "jarsigner",
        &[
            "-keystore",
            "/keys/upload.jks",
            "-storepass:env",
            "SHERPA_STORE_PASSWORD",
            "-keypass:env",
            "SHERPA_KEY_PASSWORD",
            "{work}/dist/app-release.aab",
            "upload",
        ],
        "",
        15,
        "jar signed.\n",
    );
    sign.call = sign
        .call
        .with_env("SHERPA_STORE_PASSWORD", sherpa_tools::SECRET)
        .with_env("SHERPA_KEY_PASSWORD", sherpa_tools::SECRET);
    let o = d.run(
        "app.package",
        "app",
        &[("keystore", "/keys/upload.jks"), ("keyAlias", "upload")],
        &[("storePassword", "a"), ("keyPassword", "b")],
        None,
        &Replay::new(vec![sign]),
    );
    assert_eq!(o.ended, Ended::Done, "{:?}\n{}", o.ended, o.output);
    assert!(
        d.dir
            .path()
            .join(".sherpa/cache/build/android/dist/app-release.aab")
            .is_file()
    );
    match &o.result {
        RoleResult::Package { artifact: Some(a) } => assert_eq!(a.kind, "aab"),
        other => panic!("no artifact: {other:?}"),
    }
}

// spec: FS-PACK-38
#[test]
fn android_launch_installs_and_starts_the_debug_app() {
    let d = Delivery::new("android");
    d.file(
        ".sherpa/cache/build/android/gradle/lend-app/outputs/apk/debug/output-metadata.json",
        br#"{"version":3,"applicationId":"app.lend","elements":[{"outputFile":"lend-app-debug.apk"}]}"#,
    );
    let tools = Replay::new(vec![
        answer(
            "/sdk/platform-tools/adb",
            &[
                "install",
                "-r",
                "{work}/gradle/lend-app/outputs/apk/debug/lend-app-debug.apk",
            ],
            "",
            15,
            "Success\n",
        ),
        answer(
            "/sdk/platform-tools/adb",
            &[
                "shell",
                "monkey",
                "-p",
                "app.lend",
                "-c",
                "android.intent.category.LAUNCHER",
                "1",
            ],
            "",
            15,
            "",
        ),
    ]);
    let o = d.run("app.launch", "app", &[("sdk", "/sdk")], &[], None, &tools);
    assert_eq!(o.ended, Ended::Done, "{:?}\n{}", o.ended, o.output);
    assert_eq!(o.runs.len(), 2);
}

// spec: FS-PACK-38
#[test]
fn ios_signing_check_names_the_identity_of_the_team() {
    let d = Delivery::new("ios");
    let listing = "  1) 0123456789ABCDEF0123456789ABCDEF01234567 \"Apple Distribution: Lend Ltd (ABCDE12345)\"\n  2) FEDCBA9876543210FEDCBA9876543210FEDCBA98 \"Apple Development: Other (ZZZZZ99999)\"\n     2 valid identities found\n";
    let tools = Replay::new(vec![answer(
        "security",
        &["find-identity", "-v", "-p", "codesigning"],
        "",
        15,
        listing,
    )]);
    let c = check_result(&d.run(
        "check",
        "app",
        &[("team", "ABCDE12345"), ("signing", "manual")],
        &[],
        None,
        &tools,
    ));
    assert_eq!(c.ok, Some(true));
    assert_eq!(
        c.value.as_deref(),
        Some("Apple Distribution: Lend Ltd (ABCDE12345)")
    );
    assert_eq!(
        c.fingerprint.as_deref(),
        Some("sha1:0123456789ABCDEF0123456789ABCDEF01234567")
    );
    let none = Replay::new(vec![answer(
        "security",
        &["find-identity", "-v", "-p", "codesigning"],
        "",
        15,
        "     0 valid identities found\n",
    )]);
    let c = check_result(&d.run(
        "check",
        "app",
        &[("team", "ABCDE12345"), ("signing", "manual")],
        &[],
        None,
        &none,
    ));
    assert_eq!(c.ok, Some(false));
    assert!(c.message.is_some_and(|m| m.contains("ABCDE12345")));
}

// spec: FS-PACK-38
#[test]
fn ios_launch_installs_and_starts_the_debug_app() {
    let d = Delivery::new("ios");
    let app =
        ".sherpa/cache/build/ios/derived-app/Build/Products/Debug-iphonesimulator/LendApp.app";
    d.file(
        &format!("{app}/Info.plist"),
        &plist_xml("<dict><key>CFBundleIdentifier</key><string>app.lend</string></dict>"),
    );
    let installed = "{work}/derived-app/Build/Products/Debug-iphonesimulator/LendApp.app";
    let tools = Replay::new(vec![
        answer("xcrun", &["simctl", "boot", "iPhone 16"], "", 15, ""),
        answer(
            "xcrun",
            &["simctl", "install", "iPhone 16", installed],
            "",
            15,
            "",
        ),
        answer(
            "xcrun",
            &["simctl", "launch", "iPhone 16", "app.lend"],
            "",
            15,
            "",
        ),
    ]);
    let o = d.run(
        "app.launch",
        "app",
        &[("destination", "platform=iOS Simulator,name=iPhone 16")],
        &[],
        None,
        &tools,
    );
    assert_eq!(o.ended, Ended::Done, "{:?}\n{}", o.ended, o.output);
    assert_eq!(o.runs.len(), 3);
}

// spec: FS-PACK-38
#[test]
fn ios_package_exports_the_archive() {
    let d = Delivery::new("ios");
    d.file(
        ".sherpa/cache/build/ios/release/LendApp.xcarchive/Info.plist",
        &plist_xml("<dict/>"),
    );
    // The export's product, as xcodebuild leaves it.
    d.file(".sherpa/cache/build/ios/dist/LendApp.ipa", b"PK");
    let tools = Replay::new(vec![answer(
        "xcodebuild",
        &[
            "-exportArchive",
            "-archivePath",
            "{work}/release/LendApp.xcarchive",
            "-exportPath",
            "{work}/dist",
            "-exportOptionsPlist",
            "{root}/generated/ios/App/ExportOptions.plist",
            "-allowProvisioningUpdates",
        ],
        "",
        30,
        "** EXPORT SUCCEEDED **\n",
    )]);
    let o = d.run("app.package", "app", &[], &[], None, &tools);
    assert_eq!(o.ended, Ended::Done, "{:?}\n{}", o.ended, o.output);
    match &o.result {
        RoleResult::Package { artifact: Some(a) } => {
            assert!(a.path.ends_with("/dist/LendApp.ipa"), "{}", a.path);
            assert_eq!(a.kind, "ipa");
        }
        other => panic!("no artifact: {other:?}"),
    }
}

fn curl(target: &str, code: &str) -> Recording {
    let mut r = answer(
        "curl",
        &[
            "--silent",
            "--head",
            "--output",
            "/dev/null",
            "--write-out",
            "%{http_code}",
            "--max-time",
            "30",
            "--variable",
            "%SHERPA_REGISTRY_TOKEN",
            "--expand-header",
            "Authorization: Bearer {{SHERPA_REGISTRY_TOKEN}}",
            "https://registry.example/lend",
        ],
        "",
        15,
        code,
    );
    r.call = r
        .call
        .with_env("SHERPA_REGISTRY_TOKEN", sherpa_tools::SECRET);
    let _ = target;
    r
}

// spec: FS-PACK-38
#[test]
fn registry_check_reads_the_status_code() {
    for target in ["ios", "android"] {
        let d = Delivery::new(target);
        let settings = [("registry", "https://registry.example/lend")];
        let secrets = [("registryToken", "s3cret")];
        let ok = check_result(&d.run(
            "check",
            "library",
            &settings,
            &secrets,
            None,
            &Replay::new(vec![curl(target, "200")]),
        ));
        assert_eq!(ok.ok, Some(true));
        let refused = check_result(&d.run(
            "check",
            "library",
            &settings,
            &secrets,
            None,
            &Replay::new(vec![curl(target, "401")]),
        ));
        assert_eq!(refused.ok, Some(false));
        assert!(refused.message.is_some_and(|m| m.contains("401")));
    }
}

// spec: FS-PACK-38
#[test]
fn fs_pack_38_no_script_left() {
    let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    let mut scripts = Vec::new();
    let mut stack = vec![packs];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).expect("the packs folder reads") {
            let path = e.expect("an entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| ["mjs", "js", "cjs", "ts", "py", "rb", "sh", "pl"].contains(&x))
            {
                scripts.push(path.display().to_string());
            }
        }
    }
    assert_eq!(
        scripts,
        Vec::<String>::new(),
        "no script is left in the packs"
    );
    for target in ["ios", "android"] {
        let pack = engine_pack(target);
        let text = String::from_utf8(
            std::fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../../packs/{target}/pack.yaml")),
            )
            .expect("the manifest reads"),
        )
        .expect("UTF-8");
        for program in ["node", "sherpa", "{node}", "python", "ruby"] {
            assert!(
                !text.contains(&format!("program: {program}\n"))
                    && !text.contains(&format!("program: {program},")),
                "{target} runs {program}"
            );
        }
        drop(pack);
    }
}
