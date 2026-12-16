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
        assert!(diagnostics.is_empty(), "{id}: {diagnostics:#?}");
        if let Some(dir) = &dump {
            let text = serde_json::to_string_pretty(&vectors).expect("vectors serialise");
            std::fs::write(dir.join(format!("{id}.json")), text).expect("the dump writes");
        }
    }
}
