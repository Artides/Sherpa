//! Lend's brief fixture: E01 at architectural ready, with its two links.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::path::{Path, PathBuf};

use sherpa_brief::Brief;
use sherpa_brief::check::Context;
use sherpa_brief::load::{self, Loaded};
use sherpa_brief::model::Link;
use sherpa_brief::proposal::Proposal;

/// The fixture project's root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lend")
}

/// The project's targets.
pub fn context() -> Context {
    Context {
        targets: Some(["android".to_owned(), "ios".to_owned()].into()),
    }
}

/// A copy of the fixture project in a temporary folder.
pub fn copy() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let from = root().join(".sherpa/briefs");
    let to = dir.path().join(".sherpa/briefs");
    std::fs::create_dir_all(&to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
    }
    dir
}

/// Loads the brief of the project at `root`.
pub fn load_at(root: &Path) -> Loaded {
    load::load(root, "lend", &context())
}

/// E01's brief and links, which load with no diagnostic.
pub fn lend() -> (Brief, Vec<Link>) {
    let loaded = load_at(&root());
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    (loaded.brief.unwrap(), loaded.links)
}

/// E01's authored proposals.
pub fn proposals() -> Vec<Proposal> {
    let text = std::fs::read_to_string(root().join("proposals.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The rules of a list of diagnostics.
pub fn rules(diagnostics: &[sherpa_base::Diagnostic]) -> Vec<&str> {
    diagnostics.iter().map(|d| d.rule.as_str()).collect()
}

/// Every file of a folder, recursively, with its bytes.
pub fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.push((path, bytes));
            }
        }
    }
    out.sort();
    out
}
