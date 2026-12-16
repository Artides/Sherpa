//! The store's promises, as `test/writer-lock.test.ts` and `test/swap.test.ts` hold them for the TypeScript engine.

use serde_json::json;
use sherpa_store::lock::{LockError, hostname, lock_path, take};
use sherpa_store::store::{append_text, json_lines, list_files, write_text};
use sherpa_store::swap::{finish_swaps, swap_in};
use std::fs;

// ts-partial: "writer-lock.test.ts > files are written whole or not at all (S1-04) > a write that fails between its bytes and its rename leaves the old file and no temporary file"
#[test]
fn a_write_is_whole_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a/b.yaml");
    write_text(&path, b"one\n").unwrap();
    write_text(&path, b"two\n").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "two\n");
    assert_eq!(fs::read_dir(dir.path().join("a")).unwrap().count(), 1);
}

#[test]
fn a_torn_last_line_is_cut_before_the_next_append_and_never_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("log.jsonl");
    fs::write(&path, "{\"a\":1}\n{\"b\":").unwrap();
    assert_eq!(
        json_lines(&fs::read_to_string(&path).unwrap()).unwrap(),
        vec![json!({"a": 1})]
    );
    append_text(&path, "{\"c\":3}\n").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\":1}\n{\"c\":3}\n");
}

#[test]
fn files_are_listed_in_javascript_order() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["b.yaml", "C.yaml", "a.yaml", "x.txt"] {
        fs::write(dir.path().join(name), "").unwrap();
    }
    let names: Vec<String> = list_files(dir.path(), ".yaml")
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["C.yaml", "a.yaml", "b.yaml"]);
}

// ts-partial: "writer-lock.test.ts > one writer at a time across processes (S1-04) > a write while another process holds the lock stops with exit 4 and names the holder; a read goes on; a lock whose process is gone is taken over"
#[test]
fn the_lock_is_one_writer_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    // Nothing to lock without .sherpa/.
    drop(take(root, "x").unwrap());
    assert!(!lock_path(root).exists());
    fs::create_dir(root.join(".sherpa")).unwrap();
    {
        let outer = take(root, "flow next CH-1").unwrap();
        let holder: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(lock_path(root)).unwrap()).unwrap();
        assert_eq!(holder["command"], "flow next CH-1");
        assert_eq!(holder["pid"], std::process::id());
        // Re-entrant within the process.
        let inner = take(root, "again").unwrap();
        drop(inner);
        assert!(lock_path(root).exists());
        drop(outer);
    }
    assert!(!lock_path(root).exists());
}

// ts-partial: "writer-lock.test.ts > one writer at a time across processes (S1-04) > a stale lock left on this machine by a process that is gone is taken over; the lock is re-entrant in one process"
#[test]
fn a_lock_whose_process_is_gone_is_taken_over_and_a_live_one_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join(".sherpa")).unwrap();
    let gone = json!({"pid": 999_999, "host": hostname(), "startedAt": "2026-12-15T10:00:00.000Z", "command": "old"});
    fs::write(lock_path(root), format!("{gone}\n")).unwrap();
    drop(take(root, "new").unwrap());
    // PID 1 is always there and never ours.
    let live = json!({"pid": 1, "host": hostname(), "startedAt": "2026-12-15T10:00:00.000Z", "command": "generate --target ios"});
    fs::write(lock_path(root), format!("{live}\n")).unwrap();
    match take(root, "new") {
        Err(e @ LockError::Locked(_)) => assert_eq!(
            e.message(),
            format!(
                "another sherpa process is writing (generate --target ios, PID 1 on {}, since 2026-12-15T10:00:00.000Z); run this again once it is done",
                hostname()
            )
        ),
        _ => panic!("a live writer's lock is not taken"),
    }
}

// ts-partial: "swap.test.ts > the swap of a Result (S1-02) > a swap stopped after its journal is finished by the next writer, when it takes the lock"
// ts-partial: "swap.test.ts > the swap of a Result (S1-02) > brings in what changed, takes away what the copy no longer has, never the caches; the change record first"
#[test]
fn a_swap_brings_a_copy_in_and_one_left_part_way_is_finished() {
    let project = tempfile::tempdir().unwrap();
    let copy = tempfile::tempdir().unwrap();
    for (p, t) in [
        ("keep.txt", "same"),
        ("change.txt", "old"),
        ("gone.txt", "x"),
    ] {
        fs::write(project.path().join(p), t).unwrap();
    }
    for (p, t) in [
        ("keep.txt", "same"),
        ("change.txt", "new"),
        ("new/added.txt", "a"),
    ] {
        fs::create_dir_all(copy.path().join(p).parent().unwrap()).unwrap();
        fs::write(copy.path().join(p), t).unwrap();
    }
    let changed = swap_in(project.path(), copy.path(), "CH-1", &[], None).unwrap();
    assert_eq!(changed, ["change.txt", "new/added.txt", "gone.txt"]);
    assert_eq!(
        fs::read_to_string(project.path().join("change.txt")).unwrap(),
        "new"
    );
    assert!(!project.path().join("gone.txt").exists());

    // A journal written, one file still staged: the next writer finishes it. One with no journal is taken away.
    let apply = project.path().join(".sherpa/changes/CH-2/apply");
    fs::create_dir_all(apply.join("files")).unwrap();
    fs::write(apply.join("files/change.txt"), "newer").unwrap();
    fs::write(
        apply.join("journal.json"),
        "{\"write\": [\"change.txt\"], \"remove\": [\"keep.txt\"]}\n",
    )
    .unwrap();
    let half = project.path().join(".sherpa/changes/CH-3/apply/files");
    fs::create_dir_all(&half).unwrap();
    assert_eq!(finish_swaps(project.path()).unwrap(), ["CH-2"]);
    assert_eq!(
        fs::read_to_string(project.path().join("change.txt")).unwrap(),
        "newer"
    );
    assert!(!project.path().join("keep.txt").exists());
    assert!(!half.exists());
}
