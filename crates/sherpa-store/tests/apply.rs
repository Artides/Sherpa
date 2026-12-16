//! Journaled applies (FS-REC-17).

#![expect(
    clippy::expect_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;
use std::path::Path;

use sherpa_store::apply::{APPLY_DIR, finish, finish_at_most, pending, stage};
use sherpa_store::{Change, apply};

/// Every file under `root`, by relative path.
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).expect("the folder lists") {
            let p = e.expect("an entry").path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p
                    .strip_prefix(root)
                    .expect("inside")
                    .to_string_lossy()
                    .into_owned();
                out.insert(rel, std::fs::read(&p).expect("the file reads"));
            }
        }
    }
    out
}

/// A project with a flow record and three generated files.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary folder");
    for (p, t) in [
        (".sherpa/changes/CH-1.yaml", "phase: green\n"),
        ("generated/ios/A.swift", "a\n"),
        ("generated/ios/B.swift", "b\n"),
        ("generated/ios/Old.swift", "old\n"),
    ] {
        let path = dir.path().join(p);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, t).expect("written");
    }
    dir
}

fn changes() -> Vec<Change> {
    vec![
        Change::write(".sherpa/changes/CH-1.yaml", "phase: applied\n"),
        Change::write("generated/ios/A.swift", "a2\n"),
        Change::write("generated/ios/B.swift", "b\n"),
        Change::write("generated/ios/C.swift", "c\n"),
        Change::write("generated/ios/sherpa.lock.json", "{}\n"),
        Change::remove("generated/ios/Old.swift"),
    ]
}

fn after() -> BTreeMap<String, Vec<u8>> {
    let p = project();
    apply(p.path(), &changes()).expect("it applies");
    tree(p.path())
}

// spec: FS-REC-17
#[test]
fn fs_rec_17_stop_before_journal_changes_nothing() {
    let p = project();
    let before = tree(p.path());
    stage(p.path(), &changes()).expect("it stages");
    std::fs::remove_file(p.path().join(APPLY_DIR).join("journal.json")).expect("the journal");
    assert!(pending(p.path()));
    let mut staged_only = tree(p.path());
    staged_only.retain(|k, _| !k.starts_with(".sherpa/apply"));
    assert_eq!(
        staged_only, before,
        "nothing outside the apply folder changed"
    );
    finish(p.path()).expect("the next writer runs");
    assert_eq!(tree(p.path()), before);
    assert!(!pending(p.path()));
}

// spec: FS-REC-17
#[test]
fn fs_rec_17_stop_after_journal_is_finished() {
    let p = project();
    stage(p.path(), &changes()).expect("it stages");
    finish_at_most(p.path(), Some(3)).expect("three renames");
    assert!(pending(p.path()));
    finish(p.path()).expect("the next writer finishes it");
    assert_eq!(tree(p.path()), after());
}

// spec: FS-REC-17
#[test]
fn fs_rec_17_any_kill_point_is_before_or_after() {
    let before = tree(project().path());
    let after = after();
    let entries = changes().len();
    // Before the journal, with or without staged files.
    for staged in [false, true] {
        let p = project();
        if staged {
            stage(p.path(), &changes()).expect("it stages");
            std::fs::remove_file(p.path().join(APPLY_DIR).join("journal.json"))
                .expect("the journal");
        }
        finish(p.path()).expect("the next writer");
        assert_eq!(tree(p.path()), before);
    }
    // After the journal, after each number of renames, and stopped twice.
    for k in 0..=entries {
        for second in [None, Some(1)] {
            let p = project();
            stage(p.path(), &changes()).expect("it stages");
            finish_at_most(p.path(), Some(k)).expect("k renames");
            if let Some(m) = second {
                finish_at_most(p.path(), Some(m)).expect("a second stop");
            }
            finish(p.path()).expect("the next writer");
            assert_eq!(tree(p.path()), after, "stopped after {k} then {second:?}");
        }
    }
}

// spec: FS-REC-17
#[test]
fn fs_rec_17_read_reports_pending_apply() {
    let p = project();
    stage(p.path(), &changes()).expect("it stages");
    let before = tree(p.path());
    assert!(pending(p.path()), "a read sees the pending apply");
    assert_eq!(tree(p.path()), before, "and changes nothing");
}

#[test]
fn unchanged_files_are_not_staged() {
    let p = project();
    stage(p.path(), &changes()).expect("it stages");
    let journal = std::fs::read_to_string(p.path().join(APPLY_DIR).join("journal.json"))
        .expect("the journal");
    assert!(!journal.contains("B.swift"), "B already holds its bytes");
    assert!(journal.contains("Old.swift"));
    assert!(journal.find("CH-1").expect("the record") < journal.find("A.swift").expect("A"));
}

#[test]
fn a_path_outside_is_refused() {
    let p = project();
    let before = tree(p.path());
    assert!(apply(p.path(), &[Change::write("../x", "x")]).is_err());
    let mut now = tree(p.path());
    now.retain(|k, _| !k.starts_with(".sherpa/apply"));
    assert_eq!(now, before);
}
