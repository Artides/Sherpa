//! test/walks.test.ts, moved in part (S7-R3, 0205): the random walks and the golden test of the stored oracles. The tests
//! that generate code or run G3 move with those slices.

mod support;

use serde_json::Value;
use sherpa_ir::version::ORACLE_VERSION;
use sherpa_ir::walks::{MAX_EVENTS, WALKS, build_walks, walk_self_test};
use std::collections::HashSet;
use std::rc::Rc;

fn example() -> Rc<sherpa_ir::workspace::Workspace> {
    sherpa_ir::load(&support::repo().join("examples/notes")).unwrap()
}

// ts: "walks.test.ts > the random walks > are thirty distinct walks of at most twelve events, the same on every run, from a seed of the IR's content"
#[test]
fn thirty_distinct_walks() {
    let ws = example();
    let file = ws.file("notes.feature").unwrap();
    let walks = build_walks(&ws, &file).unwrap();
    let list = walks["walks"].as_array().unwrap();
    assert_eq!(list.len(), WALKS);
    let ids: Vec<&str> = list.iter().map(|w| w["id"].as_str().unwrap()).collect();
    let expected: Vec<String> = (1..=WALKS).map(|i| format!("walk{i:02}")).collect();
    assert_eq!(ids, expected);
    assert!(list.iter().all(|w| {
        let steps = w["steps"].as_array().unwrap().len();
        steps as f64 <= MAX_EVENTS && w["records"].as_array().unwrap().len() == steps + 1
    }));
    let distinct: HashSet<String> = list.iter().map(|w| w["records"].to_string()).collect();
    assert_eq!(distinct.len(), WALKS);
    assert_eq!(walks["oracle"], ORACLE_VERSION);
    // Determinism: the same IR gives the same bytes.
    let again = example();
    assert_eq!(
        build_walks(&again, &again.file("notes.feature").unwrap()).unwrap(),
        walks
    );
    // Port answers are drawn from the contract: both outcomes appear, a value and a declared error.
    let answers: Vec<&Value> = list
        .iter()
        .flat_map(|w| w["ports"].as_array().unwrap())
        .collect();
    assert!(answers.iter().any(|a| a["fails"] == "Unavailable"));
    assert!(
        answers
            .iter()
            .any(|a| a.get("returns").is_some_and(|r| r != "[]"))
    );
}

// ts: "walks.test.ts > the random walks > notice at least 80% of the mutants of the sample's feature (the self-test)"
#[test]
fn notice_the_mutants() {
    let ws = example();
    let file = ws.file("notes.feature").unwrap();
    let test = walk_self_test(&ws, &file, &build_walks(&ws, &file).unwrap()).unwrap();
    assert!(test["counted"].as_u64().unwrap() > 40);
    assert!(test["score"].as_f64().unwrap() >= 0.8);
}

// ts: "walks.test.ts > the random walks > the stored oracles of the sample are what this engine computes (the golden test: a change of the outputs needs a new oracle version)"
#[test]
fn the_stored_oracles_are_what_this_engine_computes() {
    let ws = example();
    for id in [
        "notes.domain",
        "notes.note-store",
        "notes.feature",
        "notes.app",
    ] {
        let problems = sherpa_ir::oracle::oracle_problems(&ws, &ws.file(id).unwrap()).unwrap();
        assert!(problems.is_empty(), "{id}: {problems:?}");
    }
    assert!(
        support::repo()
            .join("examples/notes/.sherpa/tests/notes.feature/0.2.0/walks.json")
            .exists()
    );
}
