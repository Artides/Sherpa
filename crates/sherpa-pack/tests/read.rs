//! Reading tool output with the read rules (FS-PACK-19, FS-PACK-21).

#![expect(clippy::expect_used, reason = "integration tests fail by panicking")]

mod common;

use std::collections::BTreeMap;

use sherpa_pack::load::{Files, Pack, load};
use sherpa_pack::model::ReadRules;
use sherpa_pack::read::{self, OBSERVED};

fn pack() -> Pack {
    let files: Files = BTreeMap::from([
        ("pack.yaml".to_owned(), common::MANIFEST.as_bytes().to_vec()),
        ("templates/Port.tpl".to_owned(), b"x\n".to_vec()),
    ]);
    load(files, Some("ios")).pack.expect("the pack loads")
}

// spec: FS-PACK-19
#[test]
fn fs_pack_19_observed_lines_are_read() {
    let output = "\
Test Suite 'LendLoansTests' started
SCENARIO-OBSERVED {\"suite\":\"lend.loans\",\"scenario\":\"saveTimesOut\",\"step\":0,\"observed\":{\"screen\":\"AddLoan\"}}
SCENARIO-OBSERVED {\"suite\":\"lend.loans\",\"scenario\":\"saveTimesOut\",\"step\":1,\"observed\":{\"screen\":\"AddLoan\"}}
SCENARIO-OBSERVED {\"suite\":\"lend.loans\",\"scenario\":\"saveTimesOut\",\"step\":2,\"observed\":{\"screen\":\"LoanList\"}}
Test test_saveTimesOut passed
";
    let keys: Vec<(String, String, u64)> = read::printed(OBSERVED, output)
        .iter()
        .map(|p| {
            (
                p.value["suite"].as_str().unwrap_or_default().to_owned(),
                p.value["scenario"].as_str().unwrap_or_default().to_owned(),
                p.value["step"].as_u64().unwrap_or(u64::MAX),
            )
        })
        .collect();
    let want: Vec<(String, String, u64)> = (0..3)
        .map(|s| ("lend.loans".to_owned(), "saveTimesOut".to_owned(), s))
        .collect();
    assert_eq!(keys, want);
}

// spec: FS-PACK-19
#[test]
fn fs_pack_19_test_name_follows_the_pack() {
    let p = pack();
    let name = read::test_name(&p, "saveTimesOut").expect("renders");
    assert_eq!(name, "test_saveTimesOut");
    let ran = read::tests(&p.manifest.read, "Test test_saveTimesOut passed\n").expect("reads");
    assert_eq!(ran.get(&name), Some(&true));
}

fn rules(problems: &[&str]) -> ReadRules {
    let mut r = pack().manifest.read;
    r.problems = problems.iter().map(|p| (*p).to_owned()).collect();
    r
}

// spec: FS-PACK-21
#[test]
fn fs_pack_21_first_problem_pattern_wins() {
    let r = rules(&[
        r"^(?<file>[^:]+):(?<line>\d+): error: (?<message>.+)$",
        r"error: (?<message>.+)$",
    ]);
    let found = read::problems(&r, "Sources/A.swift:7: error: no such name\n").expect("reads");
    assert_eq!(found.len(), 1);
    let p = found.first().expect("one problem");
    assert_eq!(p.file.as_deref(), Some("Sources/A.swift"));
    assert_eq!(p.line, Some(7));
    assert_eq!(p.message, "no such name");
}

// spec: FS-PACK-21
#[test]
fn fs_pack_21_comments_are_removed_but_marks_kept() {
    let mut r = rules(&[]);
    r.mark = r"^\s*// trace:(?<id>\S+)".to_owned();
    r.comments = Some(sherpa_pack::model::Comments {
        line: Some("//".to_owned()),
        block_start: Some("/*".to_owned()),
        block_end: Some("*/".to_owned()),
    });
    let code = "package lend\n\n// trace:loans.save\nfun save() { // explains\n    /* first\n       second\n       third */\n    store.put(loan)\n}\n";
    let read = read::without_comments(&r, code).expect("reads");
    assert!(
        !read.contains("explains") && !read.contains("first") && !read.contains("third"),
        "{read}"
    );
    for kept in [
        "package lend",
        "// trace:loans.save",
        "fun save() {",
        "    store.put(loan)",
        "}",
    ] {
        assert!(
            read.lines().any(|l| l == kept),
            "{kept:?} missing in {read}"
        );
    }
}
