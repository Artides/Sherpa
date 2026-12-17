//! M2 exit criterion (plan §5, M2): on a project of 25 features, checking again with nothing changed
//! costs under a tenth of the first check. Ignored in the ordinary run, as a timing; run with
//! `cargo test --release -p sherpa-ir --test scale -- --ignored --nocapture`.
#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use sherpa_ir::check::Context;
use sherpa_ir::check::check_cached;
use sherpa_ir::project::Snapshot;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lend")
}

/// Lend with 24 more copies of `lend.loans`, each its own feature: 25 features with their ports.
fn project() -> Vec<(String, String)> {
    let dir = root().join(".sherpa/ir");
    let mut files: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (
                format!(".sherpa/ir/{name}"),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    let loans = files
        .iter()
        .find(|(p, _)| p.ends_with("lend.loans.yaml"))
        .map(|(_, t)| t.clone())
        .unwrap();
    for n in 2..=25 {
        let id = format!("lend.loans{n}");
        let text = loans.replacen("id: lend.loans\n", &format!("id: {id}\n"), 1);
        files.push((format!(".sherpa/ir/{id}.yaml"), text));
    }
    files
}

#[test]
#[ignore = "a timing; run in release with --ignored"]
fn repeated_check_costs_a_tenth() {
    let snapshot = Snapshot::from_texts(project());
    let features = snapshot
        .working
        .keys()
        .filter(|id| id.starts_with("lend.loans"))
        .count();
    assert!(features >= 24, "{features}");
    let context = Context {
        root: Some(root()),
        brief: Some(
            (1..=40)
                .map(|i| format!("R-{i}"))
                .chain(
                    ["G", "X", "N", "A"]
                        .iter()
                        .flat_map(|k| (1..=40).map(move |i| format!("{k}-{i}"))),
                )
                .collect::<BTreeSet<_>>(),
        ),
        decisions: None,
        rules: None,
        targets: Some(["ios", "android"].map(str::to_owned).into()),
        context_tokens: None,
    };
    let cache = tempfile::tempdir().unwrap();
    let start = Instant::now();
    let first = check_cached(&snapshot, &context, cache.path());
    let cold = start.elapsed();
    let start = Instant::now();
    let again = check_cached(&snapshot, &context, cache.path());
    let warm = start.elapsed();
    assert_eq!(first.diagnostics, again.diagnostics);
    assert!(again.checked.is_empty(), "{:?}", again.checked);
    println!(
        "{} files ({features} copies of the loans feature): first {cold:?}, again {warm:?} ({:.1}%)",
        snapshot.working.len(),
        100.0 * warm.as_secs_f64() / cold.as_secs_f64()
    );
    assert!(
        warm * 10 < cold,
        "a repeated check took {warm:?}, the first {cold:?}"
    );
}
