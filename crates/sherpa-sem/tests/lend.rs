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

#[test]
fn lend_proposals_dump() {
    let Some(dir) = std::env::var_os("SHERPA_DUMP_PROPOSALS").map(PathBuf::from) else {
        return;
    };
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut out = Vec::new();
    let links = link(&snapshot, &mut out);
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
        let (report, _) = mutator.report(&prog, None, &[], sherpa_sem::mutants::DEFAULT_THRESHOLD);
        let proposals = mutator.propose(&prog, &report, sherpa_sem::propose::SEARCH_INDEXES);
        let text = serde_json::to_string_pretty(&proposals).expect("serialise");
        std::fs::write(dir.join(format!("{id}.proposals.json")), text).expect("writes");
        let scenarios: Vec<_> = proposals.proposals.iter().map(|p| &p.scenario).collect();
        let yaml =
            sherpa_text::to_yaml(&serde_json::to_value(&scenarios).expect("json")).expect("yaml");
        std::fs::write(dir.join(format!("{id}.proposals.yaml")), yaml).expect("writes");
    }
}

/// The reference app's mutants no run can tell apart from it, with the reason a person gives.
/// `saving` is entered and left within the same step (the store answers before the step ends),
/// so what only differs while saving, or a value every way out of saving overwrites, is never
/// observed.
const EQUIVALENT: [(&str, &str); 7] = [
    ("lend.loans", "dropAssign:LoanDetail.markReturned.failure"),
    ("lend.loans", "dropAssign:LoanDetail.markLost.failure"),
    ("lend.loans", "dropVisible:LoanDetail.closeDetail"),
    ("lend.loans", "dropAssign:AddLoan.save.failure"),
    ("lend.loans", "dropVisible:AddLoan.closeForm"),
    ("lend.friends", "dropAssign:AddFriend.save.failure"),
    ("lend.friends", "dropVisible:AddFriend.closeAdd"),
];

/// The owner's target for the reference app (2026-12-16): 97 in 100 mutants killed.
const LEND_TARGET: f64 = 0.97;

// spec: FS-SEM-34, FS-SEM-36
#[test]
fn lend_kills_its_mutants() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut out = Vec::new();
    let links = link(&snapshot, &mut out);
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
        let declarations: Vec<_> = EQUIVALENT
            .iter()
            .filter(|(ir, _)| *ir == id)
            .map(|(_, mutant)| sherpa_sem::mutants::Declaration {
                mutant: (*mutant).to_owned(),
                version: "0.1.0".to_owned(),
                reason: "Differs only while saving, which no step ends in.".to_owned(),
                by: "reference app".to_owned(),
            })
            .collect();
        let (report, _) = mutator.report(&prog, None, &declarations, LEND_TARGET);
        let survivors: Vec<&str> = report
            .mutants
            .iter()
            .filter(|m| matches!(m.outcome, sherpa_sem::mutants::Outcome::Survived { .. }))
            .map(|m| m.id.as_str())
            .collect();
        assert!(survivors.is_empty(), "{id}: {survivors:?}");
        assert!(report.score >= LEND_TARGET, "{id}: {}", report.score);
    }
}

// spec: FS-SEM-44
#[test]
fn lend_storyboard_reaches_every_resting_state() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut out = Vec::new();
    let links = link(&snapshot, &mut out);
    for id in ["lend.loans", "lend.friends"] {
        let entry = &snapshot.working[id];
        let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
        let prog = prepared.program();
        let walks = sherpa_sem::walks::walks(&prog).expect("walks");
        let frames = sherpa_sem::views::storyboard(&prog, Some(&walks));
        let unreached: Vec<String> = frames
            .iter()
            .filter(|f| f.view.is_none())
            .map(|f| format!("{}/{}", f.screen, f.state))
            .collect();
        let expected: &[&str] = if id == "lend.loans" {
            &LOANS_PASSING
        } else {
            &FRIENDS_PASSING
        };
        assert_eq!(unreached, expected, "{id}");
    }
}

/// States no record can rest in: `closed` is terminal (the screen has gone), and `loading`,
/// `saving` and `picking` are entered and left within the step that enters them, because a port
/// answers before the step ends (FS-SEM-14). Every other state is reached.
const LOANS_PASSING: [&str; 6] = [
    "LoanList/loading",
    "LoanDetail/saving",
    "LoanDetail/closed",
    "AddLoan/loading",
    "AddLoan/saving",
    "AddLoan/closed",
];
const FRIENDS_PASSING: [&str; 4] = [
    "FriendList/loading",
    "AddFriend/picking",
    "AddFriend/saving",
    "AddFriend/closed",
];
