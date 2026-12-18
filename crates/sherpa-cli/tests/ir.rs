//! `sherpa ir check`, `ir refs` and `ir replay` through the binary, on Lend written by the engine.
#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use sherpa_ir::load::load;
use sherpa_ir::ops::{By, Provenance, log_path, record, working_path};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherpa-ir/tests/fixtures/lend")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

/// Lend with its IR files written through recorded operations.
fn lend() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for folder in ["strings", "tokens"] {
        copy_dir(&fixtures().join(folder), &dir.path().join(folder));
    }
    let ir = fixtures().join(".sherpa/ir");
    let mut names: Vec<String> = fs::read_dir(&ir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| Path::new(n).extension().is_some_and(|e| e == "yaml"))
        .collect();
    names.sort();
    for name in names {
        let text = fs::read_to_string(ir.join(&name)).unwrap();
        let data = load(&text, &name).file.unwrap().to_json().unwrap();
        let prov = Provenance {
            role: Some("ir-writer".into()),
            model: None,
            run: None,
            at: Some("2027-01-02T03:04:05Z".into()),
        };
        record(
            dir.path(),
            name.trim_end_matches(".yaml"),
            None,
            &data,
            By::Write,
            prov,
        )
        .unwrap();
    }
    dir
}

fn sherpa(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sherpa"))
        .args(args)
        .arg("--root")
        .arg(root)
        .output()
        .unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Every file under `root`, with its bytes.
fn tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for e in fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            let rel = path.strip_prefix(root).unwrap().to_owned();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

// spec: FS-IR-83, FS-PROTO-05
#[test]
fn ir_check_passes_and_writes_nothing() {
    // Q-PROTO-1: a read writes nothing, not even the check cache.
    let p = lend();
    let before = tree(p.path());
    let o = sherpa(p.path(), &["ir", "check"]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
    assert_eq!(tree(p.path()), before);
    assert!(!p.path().join(".sherpa/cache/checks").exists());
}

// spec: FS-IR-75
#[test]
fn ir_check_reports_a_hand_edit() {
    let p = lend();
    let file = p.path().join(working_path("lend.clock"));
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("title: Clock", "title: The clock")).unwrap();
    let o = sherpa(p.path(), &["ir", "check", "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let found: Value = serde_json::from_str(&stdout(&o)).unwrap();
    let found = &found["result"]["diagnostics"];
    assert!(
        found
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["rule"] == "ir/hand-edited" && d["file"] == ".sherpa/ir/lend.clock.yaml"),
        "{found:#}"
    );
}

// spec: FS-IR-68
#[test]
fn ir_refs_lists_every_place() {
    let p = lend();
    let o = sherpa(p.path(), &["ir", "refs", "lend.domain", "Loan", "--json"]);
    assert_eq!(o.status.code(), Some(0));
    let found: Value = serde_json::from_str(&stdout(&o)).unwrap();
    let files: Vec<&str> = found["refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ir"].as_str().unwrap())
        .collect();
    assert!(
        files.contains(&"lend.domain") && files.contains(&"lend.loans"),
        "{files:?}"
    );
    let missing = sherpa(p.path(), &["ir", "refs", "lend.domain", "Nope"]);
    assert_eq!(missing.status.code(), Some(1));
}

// spec: FS-IR-75
#[test]
fn ir_replay_finds_a_changed_log() {
    let p = lend();
    assert_eq!(sherpa(p.path(), &["ir", "replay"]).status.code(), Some(0));
    let log = p.path().join(log_path("lend.clock"));
    let text = fs::read_to_string(&log).unwrap();
    fs::write(&log, text.replace("Clock", "Clack")).unwrap();
    let o = sherpa(p.path(), &["ir", "replay"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("ir/replay/mismatch"), "{}", stdout(&o));
}

// spec: FS-PRIN-18
#[test]
fn a_wrong_command_line_exits_2() {
    let p = lend();
    for args in [
        &["ir", "check", "--bogus"][..],
        &["ir", "refs", "lend.domain"],
        &["ir"],
    ] {
        assert_eq!(sherpa(p.path(), args).status.code(), Some(2), "{args:?}");
    }
}
