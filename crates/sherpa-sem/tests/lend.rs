//! The reference app's scenarios through the interpreter.

use std::path::PathBuf;

use sherpa_ir::check::Context;
use sherpa_ir::link::link;
use sherpa_ir::project::Snapshot;
use sherpa_sem::scenarios::{Prepared, blocking, run_all};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherpa-ir/tests/fixtures/lend")
}

#[test]
fn lend_scenarios_pass() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut out = Vec::new();
    let links = link(&snapshot, &mut out);
    let context = Context {
        root: Some(root()),
        ..Context::default()
    };
    for id in ["lend.loans", "lend.friends"] {
        assert!(blocking(&snapshot, &links, id, &context).is_empty(), "{id}");
        let entry = &snapshot.working[id];
        let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
        let failed: Vec<String> = run_all(&prepared.program())
            .into_iter()
            .filter(|(_, r)| !r.passed())
            .map(|(name, r)| format!("{id} {name}: {:?}", r.failure))
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}

#[test]
fn lend_vectors_have_no_findings() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut out = Vec::new();
    let links = link(&snapshot, &mut out);
    let dump = std::env::var_os("SHERPA_DUMP_VECTORS").map(PathBuf::from);
    for (id, entry) in &snapshot.working {
        let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
        let (vectors, diagnostics) = sherpa_sem::vectors::vectors(&prepared.program());
        let vectors = vectors.expect("no scenario fails");
        assert!(diagnostics.is_empty(), "{id}: {diagnostics:#?}");
        if let Some(dir) = &dump {
            let text = serde_json::to_string_pretty(&vectors).expect("vectors serialise");
            std::fs::write(dir.join(format!("{id}.json")), text).expect("the dump writes");
        }
    }
}

#[test]
fn lend_walks_replay() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut out = Vec::new();
    let links = link(&snapshot, &mut out);
    let dump = std::env::var_os("SHERPA_DUMP_VECTORS").map(PathBuf::from);
    for id in ["lend.loans", "lend.friends"] {
        let entry = &snapshot.working[id];
        let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
        let prog = prepared.program();
        let walks = sherpa_sem::walks::walks(&prog).expect("a feature has walks");
        if let Some(dir) = &dump {
            let text = serde_json::to_string_pretty(&walks).expect("walks serialise");
            std::fs::write(dir.join(format!("{id}.walks.json")), text).expect("the dump writes");
        }
        for w in &walks.walks {
            let drive = sherpa_sem::walks::drive(&prog, w).expect("a stored walk reads back");
            let result = sherpa_sem::run::run(&prog, &drive, None, false);
            assert!(result.passed(), "{id} {}: {:?}", w.id, result.failure);
            assert_eq!(result.records, w.records, "{id} {}", w.id);
        }
    }
}

#[test]
fn lend_mutation_report() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut out = Vec::new();
    let links = link(&snapshot, &mut out);
    let dump = std::env::var_os("SHERPA_DUMP_VECTORS").map(PathBuf::from);
    for id in ["lend.loans", "lend.friends"] {
        let entry = &snapshot.working[id];
        let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
        let prog = prepared.program();
        let mutator = sherpa_sem::mutants::Mutator::new(
            &snapshot,
            &links,
            entry,
            &prepared.files,
            prepared.catalogue.as_ref(),
        );
        let (report, diagnostics) =
            mutator.report(&prog, None, &[], sherpa_sem::mutants::DEFAULT_THRESHOLD);
        if let Some(dir) = &dump {
            let text = serde_json::to_string_pretty(&(report, diagnostics)).expect("serialise");
            std::fs::write(dir.join(format!("{id}.mutants.json")), text).expect("the dump writes");
        }
    }
}

fn leaves(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(items) => items.iter().for_each(|i| leaves(i, out)),
        serde_json::Value::Object(map) => map.values().for_each(|i| leaves(i, out)),
        other => out.push(other.to_string()),
    }
}

// spec: FS-SEM-45
#[test]
fn fs_sem_45_every_leaf_of_lend_appears() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let dump = std::env::var_os("SHERPA_DUMP_VECTORS").map(PathBuf::from);
    for (id, entry) in &snapshot.working {
        let view = sherpa_sem::markdown::markdown(&entry.ir);
        if let Some(dir) = &dump {
            std::fs::write(dir.join(format!("{id}.md")), &view).expect("the dump writes");
        }
        let mut all = Vec::new();
        leaves(&entry.data, &mut all);
        for leaf in all {
            for line in leaf.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let escaped = line.replace('|', "\\|");
                assert!(
                    view.contains(line) || view.contains(&escaped),
                    "{id}: {line:?} is missing from the view"
                );
            }
        }
    }
}
