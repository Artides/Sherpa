//! Acceptance of 15-diagrams.md FS-UML-21's last sentence beyond its listed scenario: computing
//! any diagram's two text forms, any outline and any storyboard twice, in two `sherpa` processes,
//! gives byte-identical results (`fs_uml_21_same_bytes_in_two_processes` in cli.rs covers the
//! diagrams' JSON). Lend is written fresh by the test kit, a private copy per test; no model is
//! configured or called.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn sherpa(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sherpa"))
        .args(args)
        .current_dir(cwd)
        .env_remove("SHERPA_RECORDING")
        .env_remove("SHERPA_NOW")
        .output()
        .unwrap()
}

fn lend() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    sherpa_testkit::lend::write(dir.path()).unwrap();
    dir
}

/// Runs `args` in two separate processes; both must exit alike with byte-identical output.
fn twice(root: &Path, args: &[&str]) -> Output {
    let first = sherpa(root, args);
    let second = sherpa(root, args);
    assert_eq!(first.status.code(), second.status.code(), "{args:?}");
    assert!(!first.stdout.is_empty(), "{args:?}");
    assert!(
        first.stdout == second.stdout,
        "{args:?}: two processes differ"
    );
    first
}

/// The IDs of Lend's working IR files.
fn ir_ids(root: &Path) -> Vec<String> {
    let snapshot = sherpa_ir::project::Snapshot::read(root).unwrap();
    snapshot.working.keys().map(ToString::to_string).collect()
}

// spec: FS-UML-21
#[test]
fn fs_uml_21_text_forms_outlines_and_storyboards_same_in_two_processes() {
    let p = lend();
    let root = p.path();
    let before = files(root);
    // Every diagram's two text forms.
    let listed: Value =
        serde_json::from_slice(&twice(root, &["ir", "diagrams", "--json"]).stdout).unwrap();
    let diagrams: Vec<String> = listed["diagrams"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .map(|d| d["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(diagrams.len() > 5, "{listed}");
    for id in &diagrams {
        for format in ["plantuml", "mermaid"] {
            let o = twice(
                root,
                &["ir", "diagram-text", id, "--format", format, "--json"],
            );
            assert_eq!(o.status.code(), Some(0), "{id} {format}");
        }
    }
    // Every IR file's outline, and every storyboard: a storyboard exists for a feature or a
    // composition; on another kind of file both processes refuse it with the same bytes.
    let ids = ir_ids(root);
    assert!(ids.len() > 1, "{ids:?}");
    let mut storyboards = 0;
    for id in &ids {
        let o = twice(root, &["ir", "outline", id, "--json"]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{id}: {}",
            String::from_utf8_lossy(&o.stdout)
        );
        let o = twice(root, &["ir", "storyboard", id, "--json"]);
        match o.status.code() {
            Some(0) => storyboards += 1,
            Some(2) => {}
            other => panic!("{id}: storyboard exit {other:?}"),
        }
    }
    assert!(storyboards >= 2, "{storyboards} storyboards computed");
    // And every one of them was a read.
    assert!(files(root) == before, "a diagram read wrote a file");
}

/// Every file under `root` and its bytes.
fn files(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let path = e.path();
            if e.file_type().unwrap().is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}
