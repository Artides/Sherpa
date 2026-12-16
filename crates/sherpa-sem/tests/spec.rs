//! The acceptance tests of `04-semantics.md`, on the reference app and on copies of it with one
//! change each, held in memory.
#![expect(
    clippy::expect_used,
    clippy::format_collect,
    reason = "integration-test helpers fail the test by panicking and build YAML texts"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value as Json;
use sherpa_ir::check::Context;
use sherpa_ir::link::link;
use sherpa_ir::model::IrFile;
use sherpa_ir::model::feature::ScenarioStep;
use sherpa_ir::project::Snapshot;
use sherpa_sem::journeys::{JourneyPrepared, run_journeys};
use sherpa_sem::mutants::Outcome;
use sherpa_sem::program::{JourneyProgram, Program};
use sherpa_sem::record::{Action, MessageKind};
use sherpa_sem::run::{RunResult, run};
use sherpa_sem::scenarios::{Prepared, blocking, drive, run_all};

const LOANS: &str = ".sherpa/ir/lend.loans.yaml";
const DOMAIN: &str = ".sherpa/ir/lend.domain.yaml";
const STORE: &str = ".sherpa/ir/lend.loan-store.yaml";
const REMINDERS: &str = ".sherpa/ir/lend.reminders.yaml";

const LOAN: &str = r#"domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lent"}"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherpa-ir/tests/fixtures/lend")
}

fn collect(dir: &Path, prefix: &str, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).expect("the fixture reads") {
        let e = e.expect("an entry");
        let name = e.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}/{name}");
        if e.path().is_dir() {
            collect(&e.path(), &path, out);
        } else {
            out.insert(path, std::fs::read_to_string(e.path()).expect("a text"));
        }
    }
}

/// The reference app's IR files, as texts, to change.
#[derive(Clone)]
struct Lend {
    texts: BTreeMap<String, String>,
}

impl Lend {
    fn new() -> Self {
        let mut texts = BTreeMap::new();
        collect(&root().join(".sherpa/ir"), ".sherpa/ir", &mut texts);
        Self { texts }
    }

    fn edit(mut self, file: &str, from: &str, to: &str) -> Self {
        let text = self.texts.get_mut(file).expect("the file exists");
        assert_eq!(text.matches(from).count(), 1, "{from:?} once in {file}");
        *text = text.replacen(from, to, 1);
        self
    }

    /// Adds a scenario to the loans feature, written at the list's indentation.
    fn scenario(self, yaml: &str) -> Self {
        let body: String = yaml
            .trim_matches('\n')
            .lines()
            .map(|l| format!("  {l}\n"))
            .collect();
        self.edit(LOANS, "\nscenarios:\n", &format!("\nscenarios:\n{body}"))
    }

    /// Removes the scenario `id` of `file`: its lines up to the next list item or top-level key.
    fn without(mut self, file: &str, id: &str) -> Self {
        let text = self.texts.get_mut(file).expect("the file exists");
        let head = format!("  - id: {id}");
        let lines: Vec<&str> = text.lines().collect();
        let first = lines
            .iter()
            .position(|l| *l == head)
            .expect("the scenario exists");
        let last = lines[first + 1..]
            .iter()
            .position(|l| l.starts_with("  - ") || (!l.is_empty() && !l.starts_with(' ')))
            .map_or(lines.len(), |n| first + 1 + n);
        let kept: Vec<&str> = lines[..first]
            .iter()
            .chain(&lines[last..])
            .copied()
            .collect();
        *text = kept.join("\n") + "\n";
        self
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot::from_texts(self.texts.clone())
    }

    /// Writes the engine's pins into every file, after a provider changed.
    fn repin(mut self) -> Self {
        let snapshot = self.snapshot();
        let context = Context {
            root: Some(root()),
            ..Context::default()
        };
        let pins = sherpa_ir::check::expected_pins(&snapshot, &context);
        for (id, entry) in &snapshot.working {
            let Some(by_alias) = pins.get(id) else {
                continue;
            };
            let mut ir = entry.ir.clone();
            for req in &mut ir.header_mut().requires {
                req.pinned = by_alias.get(&req.alias).cloned();
            }
            let text = sherpa_text::to_yaml(&ir.to_json().expect("json")).expect("yaml");
            self.texts.insert(entry.path.clone(), text);
        }
        self
    }
}

/// Runs `f` on the program of `id` in `lend`.
fn with<T>(lend: &Lend, id: &str, f: impl FnOnce(&Program<'_>) -> T) -> T {
    let snapshot = lend.snapshot();
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let entry = &snapshot.working[id];
    let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
    f(&prepared.program())
}

/// Runs the loans scenario `id`.
fn scenario(lend: &Lend, id: &str) -> RunResult {
    with(lend, "lend.loans", |prog| {
        let body = prog.feature().expect("a feature");
        let i = body
            .scenarios
            .iter()
            .position(|s| s.meta.id == id)
            .expect("the scenario exists");
        let d = drive(body, i).expect("it drives");
        run(prog, &d, None, false)
    })
}

/// A scenario `id` of the loans feature: start, ports and steps as YAML.
fn written(id: &str, start: &str, ports: &str, steps: &str) -> String {
    let indent = |text: &str, n: usize| -> String {
        text.trim_matches('\n')
            .lines()
            .map(|l| format!("{}{l}\n", " ".repeat(n)))
            .collect()
    };
    let ports = if ports.trim().is_empty() {
        "  ports: []\n".to_owned()
    } else {
        format!("  ports:\n{}", indent(ports, 4))
    };
    let steps = if steps.trim().is_empty() {
        "  steps: []\n".to_owned()
    } else {
        format!("  steps:\n{}", indent(steps, 4))
    };
    format!(
        "- id: {id}\n  title: {id}\n  description: A test.\n  covers:\n    - loadLoans\n  start:\n{}{ports}{steps}",
        indent(start, 4),
    )
}

fn main_start() -> &'static str {
    "entry: main"
}

fn detail_start(loan: &str) -> String {
    format!("screen:\n  id: LoanDetail\n  with:\n    loan: '{loan}'")
}

fn list_answer(loans: &[&str]) -> String {
    format!(
        "- operation: store.listLoans\n  answer:\n    returns: '[{}]'",
        loans.join(", ")
    )
}

fn failure_kind(r: &RunResult) -> Option<&str> {
    r.failure.as_ref().map(|f| f.kind.as_str())
}

fn loan(id: &str, status: &str) -> String {
    LOAN.replace("\"l1\"", &format!("\"{id}\""))
        .replace("\"lent\"", &format!("\"{status}\""))
}

// spec: FS-SEM-01
#[test]
fn fs_sem_01_outputs_are_repeatable_and_reads_write_nothing() {
    let before = Lend::new().texts;
    let lend = Lend::new();
    let once = || {
        with(&lend, "lend.loans", |prog| {
            let vectors = sherpa_sem::oracle::compute(prog, sherpa_sem::oracle::Oracle::Vectors)
                .expect("vectors");
            let walks = sherpa_sem::oracle::compute(prog, sherpa_sem::oracle::Oracle::Walks)
                .expect("walks");
            let view = sherpa_sem::markdown::markdown(&prog.entry().ir);
            let seq = serde_json::to_string(&sherpa_sem::views::sequence_of(prog, "lendOne", None))
                .expect("json");
            (vectors, walks, view, seq)
        })
    };
    assert_eq!(once(), once());
    assert_eq!(Lend::new().texts, before, "the fixture is unchanged");
}

// spec: FS-SEM-02, FS-SEM-26
#[test]
fn fs_sem_02_annotations_and_titles_do_not_change_outputs() {
    let outputs = |lend: &Lend| {
        with(lend, "lend.loans", |prog| {
            let v = sherpa_sem::vectors::vectors(prog).0.expect("vectors");
            serde_json::to_string(&(v.scenarios, v.machines, v.samples, v.invariants, v.cases))
                .expect("json")
        })
    };
    let changed = Lend::new()
        .edit(
            LOANS,
            "            transition: motion.transition.listToDetail\n",
            "            transition: motion.transition.listToEdit\n",
        )
        .edit(
            LOANS,
            "description: Two weeks unless changed.",
            "description: Fourteen days unless changed.",
        );
    assert_eq!(outputs(&Lend::new()), outputs(&changed));
}

// spec: FS-SEM-26
#[test]
fn fs_sem_26_guard_change_changes_outputs() {
    let outputs = |lend: &Lend| {
        with(lend, "lend.loans", |prog| {
            serde_json::to_string(
                &run_all(prog)
                    .into_iter()
                    .map(|(_, r)| r.records)
                    .collect::<Vec<_>>(),
            )
            .expect("json")
        })
    };
    let negated = Lend::new().edit(
        LOANS,
        "guard: error == \"SaveFailed\" || error == \"NotOnLoan\"",
        "guard: \"!(error == \\\"SaveFailed\\\" || error == \\\"NotOnLoan\\\")\"",
    );
    assert_ne!(outputs(&Lend::new()), outputs(&negated));
}

// spec: FS-SEM-03
#[test]
fn fs_sem_03_unchecked_file_does_not_run() {
    let lend = Lend::new().edit(
        LOANS,
        "guard: error == \"SaveFailed\" || error == \"NotOnLoan\"",
        "guard: error - 1 > 0",
    );
    let snapshot = lend.snapshot();
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let context = Context {
        root: Some(root()),
        ..Context::default()
    };
    let errors = blocking(&snapshot, &links, "lend.loans", &context);
    assert!(
        errors.iter().any(|d| d.rule.as_str() == "ir/expr/invalid"),
        "{errors:?}"
    );
}

// spec: FS-SEM-03
#[test]
fn fs_sem_03_failures_are_located() {
    let ports = format!(
        "{}\n- operation: store.listFriends\n  answer:\n    returns: '[]'",
        list_answer(&[])
    );
    let lend = Lend::new().scenario(&written(
        "wrongState",
        main_start(),
        &ports,
        "- send:\n    event: newTapped\n- expect:\n    screen: AddLoan\n    state: saving",
    ));
    let f = scenario(&lend, "wrongState").failure.expect("it fails");
    assert_eq!(f.kind, "sem/expect-state");
    assert_eq!(f.step, 2);
    assert!(
        f.element.starts_with("lend.loans#/scenarios/0/steps/1"),
        "{}",
        f.element
    );
}

// spec: FS-SEM-04
#[test]
fn fs_sem_04_first_true_guard_wins() {
    let ports = |error: &str| format!("- operation: store.saveLoan\n  answer:\n    fails: {error}");
    let steps = |state: &str| {
        format!(
            "- send:\n    event: returnTapped\n- expect:\n    screen: LoanDetail\n    state: {state}"
        )
    };
    let lend = Lend::new()
        .scenario(&written(
            "uncertain",
            &detail_start(LOAN),
            &ports("TimedOut"),
            &steps("settled"),
        ))
        .scenario(&written(
            "retryable",
            &detail_start(LOAN),
            &ports("Unavailable"),
            &steps("viewing"),
        ));
    assert!(
        scenario(&lend, "uncertain").passed(),
        "{:?}",
        scenario(&lend, "uncertain").failure
    );
    assert!(
        scenario(&lend, "retryable").passed(),
        "{:?}",
        scenario(&lend, "retryable").failure
    );
}

// spec: FS-SEM-04, FS-SEM-22
#[test]
fn fs_sem_04_terminal_takes_nothing() {
    let v = with(&Lend::new(), "lend.domain", |prog| {
        sherpa_sem::vectors::vectors(prog).0
    })
    .expect("vectors");
    let pairs: Vec<_> = v
        .machines
        .iter()
        .filter(|m| m.machine == "LoanLifecycle")
        .collect();
    assert_eq!(pairs.len(), 16, "4 states by 4 events");
    for m in &pairs {
        if m.state == "returned" || m.state == "lost" {
            assert!(m.outcomes.is_empty(), "{} {}", m.state, m.event);
        }
    }
}

// spec: FS-SEM-05
#[test]
fn fs_sem_05_apply_sets_state_only() {
    let saved = loan("l1", "returned");
    let ports = format!(
        "- operation: store.saveLoan\n  expect:\n    - 'loan == {saved}'\n  answer:\n    returns: '{saved}'\n- operation: reminders.cancel\n  answer:\n    returns: 'null'"
    );
    let lend = Lend::new().scenario(&written(
        "applies",
        &detail_start(LOAN),
        &ports,
        "- send:\n    event: returnTapped\n- expect:\n    screen: LoanDetail\n    state: closed",
    ));
    let r = scenario(&lend, "applies");
    assert_ne!(
        failure_kind(&r),
        Some("sem/answer-condition"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-05
#[test]
fn fs_sem_05_no_transition_ends_with_else() {
    let lend = Lend::new().scenario(&written(
        "closedAlready",
        &detail_start(&loan("l1", "returned")),
        "",
        "- send:\n    event: returnTapped\n- expect:\n    screen: LoanDetail\n    state: viewing\n    where: failure == \"NotOnLoan\"",
    ));
    let r = scenario(&lend, "closedAlready");
    assert!(r.passed(), "{:?}", r.failure);
}

// spec: FS-SEM-06
#[test]
fn fs_sem_06_first_broken_invariant_ends() {
    assert!(scenario(&Lend::new(), "thingTooLong").passed());
}

// spec: FS-SEM-06
#[test]
fn fs_sem_06_port_answer_is_not_checked() {
    let blank = LOAN.replace("thing: \"Ladder\"", "thing: \"\"");
    let lend = Lend::new().scenario(&written(
        "blankThing",
        main_start(),
        &list_answer(&[&blank]),
        "- expect:\n    screen: LoanList\n    state: ready\n    where: size(loans) == 1",
    ));
    let r = scenario(&lend, "blankThing");
    assert!(r.passed(), "{:?}", r.failure);
}

// spec: FS-SEM-07
#[test]
fn fs_sem_07_false_precondition_fails_the_run() {
    let lend = Lend::new()
        .edit(
            LOANS,
            "    steps:\n      - apply:\n          id: giveBack",
            "    preconditions:\n      - id: notReturned\n        title: Not returned\n        description: A test.\n        expr: loan.status != \"returned\"\n    steps:\n      - apply:\n          id: giveBack",
        )
        .scenario(&written(
            "precondition",
            &detail_start(&loan("l1", "returned")),
            "",
            "- send:\n    event: returnTapped",
        ));
    let r = scenario(&lend, "precondition");
    assert_eq!(
        failure_kind(&r),
        Some("sem/precondition"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-08
#[test]
fn fs_sem_08_postcondition_is_a_promise() {
    let lend = Lend::new()
        .edit(
            LOANS,
            "    steps:\n      - call:\n          id: readLoans",
            "    postconditions:\n      - id: nothingOpen\n        title: Nothing open\n        description: A test.\n        expr: size(result) == 0\n    steps:\n      - call:\n          id: readLoans",
        )
        .scenario(&written(
            "promise",
            main_start(),
            &list_answer(&[LOAN]),
            "- expect:\n    screen: LoanList\n    state: ready",
        ));
    let r = scenario(&lend, "promise");
    assert_eq!(
        failure_kind(&r),
        Some("sem/postcondition"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-09
#[test]
fn fs_sem_09_answers_follow_call_order() {
    let lend = Lend::new().scenario(&written(
        "outOfOrder",
        main_start(),
        "- operation: store.listFriends\n  answer:\n    returns: '[]'\n- operation: store.listLoans\n  answer:\n    returns: '[]'",
        "- expect:\n    screen: LoanList\n    state: ready",
    ));
    let r = scenario(&lend, "outOfOrder");
    assert_eq!(
        failure_kind(&r),
        Some("sem/answer-mismatch"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-09
#[test]
fn fs_sem_09_port_error_is_mapped() {
    assert!(scenario(&Lend::new(), "loansNotRead").passed());
}

// spec: FS-SEM-09
#[test]
fn fs_sem_09_answer_must_keep_the_contract() {
    let no_id = loan("", "returned");
    let lend = Lend::new().scenario(&written(
        "noId",
        &detail_start(LOAN),
        &format!("- operation: store.saveLoan\n  answer:\n    returns: '{no_id}'"),
        "- send:\n    event: returnTapped",
    ));
    let r = scenario(&lend, "noId");
    assert_eq!(
        failure_kind(&r),
        Some("sem/answer-contract"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-10
#[test]
fn fs_sem_10_call_in_wrong_state_fails() {
    let lend = Lend::new()
        .edit(STORE, "  states:\n    - id: ready\n", "  states:\n    - id: opened\n      title: Opened\n      description: A test.\n    - id: ready\n")
        .edit(STORE, "      from:\n        - ready\n      event: saveLoan", "      from:\n        - opened\n      event: saveLoan")
        .repin();
    let lend = lend.scenario(&written(
        "protocol",
        &detail_start(LOAN),
        &format!(
            "- operation: store.saveLoan\n  answer:\n    returns: '{}'",
            loan("l1", "returned")
        ),
        "- send:\n    event: returnTapped",
    ));
    let r = scenario(&lend, "protocol");
    assert_eq!(
        failure_kind(&r),
        Some("sem/port-protocol"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-11
#[test]
fn fs_sem_11_open_runs_entry_effects() {
    let r = scenario(&Lend::new(), "loansNotRead");
    let first = &r.records[0];
    assert_eq!(first.calls[0].operation, "store.listLoans");
}

// spec: FS-SEM-11
#[test]
fn fs_sem_11_missing_parameter() {
    let lend = Lend::new().scenario(&written(
        "noLoan",
        "screen:\n  id: LoanDetail",
        "",
        "- expect:\n    screen: LoanDetail\n    state: viewing",
    ));
    let r = scenario(&lend, "noLoan");
    assert_eq!(failure_kind(&r), Some("sem/arguments"), "{:?}", r.failure);
}

// spec: FS-SEM-12
#[test]
fn fs_sem_12_derived_follows_fields() {
    let r = scenario(&Lend::new(), "saveFails");
    let can_save: Vec<Json> = r
        .records
        .iter()
        .filter_map(|rec| rec.derived.get("canSave").cloned())
        .collect();
    assert_eq!(can_save.first(), Some(&Json::Bool(false)));
    assert!(can_save.contains(&Json::Bool(true)), "{can_save:?}");
}

// spec: FS-SEM-13
#[test]
fn fs_sem_13_ignored_pair_does_nothing() {
    let lend = Lend::new().scenario(&written(
        "ignored",
        main_start(),
        &list_answer(&[]),
        "- send:\n    event: retryTapped",
    ));
    let r = scenario(&lend, "ignored");
    assert!(r.passed(), "{:?}", r.failure);
    let (a, b) = (&r.records[0], &r.records[1]);
    assert_eq!(
        (&a.stack, &a.state, &a.view_state, &a.view),
        (&b.stack, &b.state, &b.view_state, &b.view)
    );
    assert!(matches!(b.action, Action::Send { .. }));
}

// spec: FS-SEM-14
#[test]
fn fs_sem_14_result_returns_as_event() {
    let lend = Lend::new().scenario(&written(
        "twoLoans",
        main_start(),
        &list_answer(&[LOAN, &loan("l2", "due")]),
        "- expect:\n    screen: LoanList\n    state: ready\n    where: size(loans) == 2",
    ));
    let r = scenario(&lend, "twoLoans");
    assert!(r.passed(), "{:?}", r.failure);
    assert_eq!(r.records[0].state.as_deref(), Some("ready"));
}

// spec: FS-SEM-15
#[test]
fn fs_sem_15_child_of_hidden_is_hidden() {
    let lend = Lend::new().scenario(&written(
        "empty",
        main_start(),
        &list_answer(&[]),
        "- expect:\n    screen: LoanList\n    state: ready",
    ));
    let r = scenario(&lend, "empty");
    let rec = &r.records[0];
    assert!(rec.shows("noLoans"));
    assert!(!rec.shows("loadError") && !rec.shows("retryButton"));
}

// spec: FS-SEM-15, FS-SEM-21
#[test]
fn fs_sem_15_list_child_per_item_in_order() {
    let lend = Lend::new().scenario(&written(
        "three",
        main_start(),
        &list_answer(&[&loan("l3", "due"), LOAN, &loan("l2", "due")]),
        "- expect:\n    screen: LoanList\n    state: ready",
    ));
    let r = scenario(&lend, "three");
    assert!(r.passed(), "{:?}", r.failure);
    let list = r.records[0]
        .view
        .iter()
        .find(|e| e.id == "loanRows")
        .expect("the list");
    let badges: Vec<_> = list
        .children
        .iter()
        .filter(|e| e.id == "dueBadge")
        .map(|e| e.item.clone().unwrap_or_default())
        .collect();
    assert_eq!(badges.len(), 2, "{list:#?}");
    let items: Vec<_> = list
        .children
        .iter()
        .filter_map(|e| e.item.clone())
        .collect();
    let first: Vec<_> = items.iter().fold(Vec::new(), |mut v: Vec<String>, i| {
        if !v.contains(i) {
            v.push(i.clone());
        }
        v
    });
    assert_eq!(first.len(), 3);
    assert!(
        first[0].contains("l3") && first[2].contains("l2"),
        "{first:?}"
    );
}

// spec: FS-SEM-16
#[test]
fn fs_sem_16_push_opens_target() {
    let lend = Lend::new().scenario(&written(
        "opens",
        main_start(),
        &list_answer(&[LOAN]),
        &format!("- send:\n    event: openTapped\n    with:\n      loan: '{LOAN}'\n- expect:\n    screen: LoanDetail\n    state: viewing\n    where: current.id == \"l1\""),
    ));
    let r = scenario(&lend, "opens");
    assert!(r.passed(), "{:?}", r.failure);
    assert_eq!(
        r.records[1].stack,
        vec!["LoanList".to_owned(), "LoanDetail".to_owned()]
    );
}

// spec: FS-SEM-17
#[test]
fn fs_sem_17_back_sends_on_arrive() {
    let r = scenario(&Lend::new(), "returnOne");
    assert!(r.passed(), "{:?}", r.failure);
    let last = r.records.last().expect("records");
    assert_eq!(last.stack, vec!["LoanList".to_owned()]);
    let listed = r
        .records
        .iter()
        .flat_map(|rec| &rec.calls)
        .filter(|c| c.operation == "store.listLoans")
        .count();
    assert_eq!(listed, 2, "refreshed on arrival reads the loans again");
}

// spec: FS-SEM-18
#[test]
fn fs_sem_18_unused_answer_fails() {
    let lend = Lend::new().scenario(&written(
        "extra",
        main_start(),
        &format!(
            "{}\n- operation: store.listFriends\n  answer:\n    returns: '[]'",
            list_answer(&[])
        ),
        "- expect:\n    screen: LoanList\n    state: ready",
    ));
    let r = scenario(&lend, "extra");
    assert_eq!(
        failure_kind(&r),
        Some("sem/answer-unused"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-18
#[test]
fn fs_sem_18_hidden_node_check_keeps_earlier_records() {
    let lend = Lend::new().scenario(&written(
        "hiddenCheck",
        main_start(),
        &list_answer(&[]),
        "- send:\n    event: retryTapped\n- expect:\n    screen: LoanList\n    state: ready\n    hidden:\n      - newLoanButton",
    ));
    let r = scenario(&lend, "hiddenCheck");
    assert_eq!(
        failure_kind(&r),
        Some("sem/expect-hidden"),
        "{:?}",
        r.failure
    );
    assert_eq!(r.records.len(), 2, "steps 0 and 1 are kept");
}

// spec: FS-SEM-19
#[test]
fn fs_sem_19_failing_scenario_blocks_vectors() {
    let lend = Lend::new().scenario(&written(
        "fails",
        main_start(),
        &list_answer(&[]),
        "- expect:\n    screen: LoanList\n    state: failed",
    ));
    let (v, d) = with(&lend, "lend.loans", |prog| {
        sherpa_sem::vectors::vectors(prog)
    });
    assert!(v.is_none());
    let fails: Vec<_> = d
        .iter()
        .filter(|d| d.rule.as_str() == "ir/scenario/fails")
        .collect();
    assert_eq!(fails.len(), 1);
    assert_eq!(fails[0].pointer.as_deref(), Some("/scenarios/0"));
}

// spec: FS-SEM-20
#[test]
fn fs_sem_20_record_members() {
    let lend = Lend::new().scenario(&written(
        "twoListed",
        main_start(),
        &list_answer(&[LOAN, &loan("l2", "lent")]),
        "- expect:\n    screen: LoanList\n    state: ready",
    ));
    let r = scenario(&lend, "twoListed");
    let rec = &r.records[0];
    assert_eq!(rec.step, 0);
    assert!(matches!(rec.action, Action::Start { .. }));
    assert_eq!(rec.stack, vec!["LoanList".to_owned()]);
    assert_eq!(rec.view_state["loans"].as_array().map(Vec::len), Some(2));
    assert_eq!(rec.calls.len(), 1);
    assert_eq!(rec.calls[0].operation, "store.listLoans");
    assert_ne!(rec.view, []);
}

// spec: FS-SEM-21
#[test]
fn fs_sem_21_labels_from_the_catalogue() {
    let lend = Lend::new().scenario(&written(
        "labels",
        main_start(),
        &list_answer(&[LOAN]),
        "- expect:\n    screen: LoanList\n    state: ready",
    ));
    let r = scenario(&lend, "labels");
    let list = r.records[0]
        .view
        .iter()
        .find(|e| e.id == "loanRows")
        .expect("the list");
    let row = list
        .children
        .iter()
        .find(|e| e.id == "loanRow")
        .expect("a row");
    assert_eq!(row.label.as_deref(), Some("Ladder, with Ada"));
}

// spec: FS-SEM-21
#[test]
fn fs_sem_21_missing_text_fails() {
    let lend = Lend::new()
        .edit(
            LOANS,
            "            text: noLoans\n",
            "            text: noSuchText\n",
        )
        .scenario(&written(
            "missingText",
            main_start(),
            &list_answer(&[]),
            "- expect:\n    screen: LoanList\n    state: ready",
        ));
    let r = scenario(&lend, "missingText");
    assert_eq!(
        failure_kind(&r),
        Some("sem/text-missing"),
        "{:?}",
        r.failure
    );
}

// spec: FS-SEM-22
#[test]
fn fs_sem_22_every_pair_is_listed() {
    let v = with(&Lend::new(), "lend.loan-store", |prog| {
        sherpa_sem::vectors::vectors(prog).0
    })
    .expect("vectors");
    assert_eq!(v.machines.len(), 4, "one state by four operations");
}

// spec: FS-SEM-23, FS-SEM-24
#[test]
fn fs_sem_24_one_field_variants_from_bounds() {
    let v = with(&Lend::new(), "lend.domain", |prog| {
        sherpa_sem::vectors::vectors(prog).0
    })
    .expect("vectors");
    let json = serde_json::to_value(&v.invariants).expect("json");
    let text = json.to_string();
    assert!(
        text.contains(&format!("\"{}\"", "a".repeat(81))),
        "a title of 81 breaks thingNamed"
    );
    assert!(text.contains("thingNamed"));
    let sample = serde_json::to_value(&v.samples).expect("json").to_string();
    assert!(sample.contains("Loan"));
}

// spec: FS-SEM-23
#[test]
fn fs_sem_23_literals_inside_strings_are_not_bounds() {
    let lend = Lend::new().edit(
        DOMAIN,
        "expr: size(loan.note.orValue(\"\")) <= 280",
        "expr: loan.note.orValue(\"\") != \"4242\"",
    );
    let v = with(&lend, "lend.domain", |prog| {
        sherpa_sem::vectors::vectors(prog).0
    })
    .expect("vectors");
    let text = serde_json::to_value(&v.invariants)
        .expect("json")
        .to_string();
    assert!(!text.contains(&"a".repeat(4243)), "4242 is not a bound");
}

// spec: FS-SEM-24
#[test]
fn fs_sem_24_unsatisfiable_type() {
    let lend = Lend::new().edit(
        DOMAIN,
        "expr: friend.name.trim() != \"\" && size(friend.name) <= 60",
        "expr: friend.name == \"a\" && friend.name == \"b\"",
    );
    let (_, d) = with(&lend, "lend.domain", |prog| {
        sherpa_sem::vectors::vectors(prog)
    });
    assert!(
        d.iter().any(|d| d.rule.as_str() == "sem/no-sample"),
        "{d:?}"
    );
}

// spec: FS-SEM-25
#[test]
fn fs_sem_25_cases_keep_preconditions() {
    let v = with(&Lend::new(), "lend.loan-store", |prog| {
        sherpa_sem::vectors::vectors(prog).0
    })
    .expect("vectors");
    assert_ne!(v.cases.len(), 0);
    assert!(v.cases.iter().any(|c| c.id == "in-order"));
}

// spec: FS-SEM-25
#[test]
fn fs_sem_25_default_breaks_postcondition() {
    let lend = Lend::new().edit(
        REMINDERS,
        "    default:\n      returns: \"false\"",
        "    postconditions:\n      - id: scheduled\n        title: Scheduled\n        description: A test.\n        expr: result\n    default:\n      returns: \"false\"",
    );
    let (_, d) = with(&lend, "lend.reminders", |prog| {
        sherpa_sem::vectors::vectors(prog)
    });
    assert!(
        d.iter()
            .any(|d| d.rule.as_str() == "ir/port/optional-default"),
        "{d:?}"
    );
}

// spec: FS-SEM-47
#[test]
fn fs_sem_47_lifelines_in_first_message_order() {
    let s = with(&Lend::new(), "lend.loans", |prog| {
        sherpa_sem::views::sequence_of(prog, "loansNotRead", None)
    })
    .expect("a sequence");
    assert_eq!(
        s.lifelines,
        [
            "person",
            "screen:LoanList",
            "useCase:loadLoans",
            "port:store"
        ]
    );
}

// spec: FS-SEM-48
#[test]
fn fs_sem_48_call_and_reply() {
    let s = with(&Lend::new(), "lend.loans", |prog| {
        sherpa_sem::views::sequence_of(prog, "returnOne", None)
    })
    .expect("a sequence");
    let kinds: Vec<(MessageKind, usize, usize)> =
        s.messages.iter().map(|m| (m.kind, m.n, m.step)).collect();
    let run_at = kinds
        .iter()
        .position(|(k, _, _)| {
            *k == MessageKind::Run
                && s.messages
                    .iter()
                    .any(|m| m.label.get("useCase") == Some(&Json::from("returnLoan")))
        })
        .expect("a run");
    let call = kinds[run_at..]
        .iter()
        .position(|(k, _, _)| *k == MessageKind::Call)
        .expect("a call")
        + run_at;
    assert_eq!(kinds[call + 1].0, MessageKind::Reply);
    for (i, m) in s.messages.iter().enumerate() {
        assert_eq!(m.n, i + 1);
    }
    assert!(s.failure.is_none());
}

// spec: FS-SEM-48
#[test]
fn fs_sem_48_failure_stops_messages() {
    let lend = Lend::new().scenario(&written(
        "noAnswer",
        main_start(),
        &list_answer(&[LOAN]),
        &format!("- send:\n    event: openTapped\n    with:\n      loan: '{LOAN}'\n- send:\n    event: returnTapped"),
    ));
    let s = with(&lend, "lend.loans", |prog| {
        sherpa_sem::views::sequence_of(prog, "noAnswer", None)
    })
    .expect("a sequence");
    let f = s.failure.expect("it fails");
    assert_eq!(f.kind, "sem/answer-missing");
    assert!(s.messages.iter().all(|m| m.step <= f.step));
}

fn loans_walks(lend: &Lend) -> sherpa_sem::walks::Walks {
    with(lend, "lend.loans", sherpa_sem::walks::walks).expect("walks")
}

// spec: FS-SEM-27
#[test]
fn fs_sem_27_seed_ignores_version_and_moves_with_elements() {
    let lend = Lend::new();
    let data = with(&lend, "lend.loans", |prog| prog.entry().data.clone());
    let mut next = data.clone();
    next["version"] = Json::from("0.2.0");
    next["status"] = Json::from("frozen");
    let seed = |d: &Json| sherpa_sem::walks::seed(d).expect("a seed");
    assert_eq!(seed(&data), seed(&next));
    let changed = Lend::new().edit(
        LOANS,
        "guard: error == \"SaveFailed\" || error == \"NotOnLoan\"",
        "guard: error == \"SaveFailed\"",
    );
    let other = with(&changed, "lend.loans", |prog| prog.entry().data.clone());
    assert_ne!(seed(&data), seed(&other));
}

// spec: FS-SEM-28
#[test]
fn fs_sem_28_walk_is_reproducible() {
    assert_eq!(loans_walks(&Lend::new()), loans_walks(&Lend::new()));
    let a = sherpa_sem::walks::generator("s", 5).next_u64();
    let b = sherpa_sem::walks::generator("s", 5).next_u64();
    assert_eq!(a, b);
}

// spec: FS-SEM-29
#[test]
fn fs_sem_29_walks_only_send_person_events_and_replay() {
    let lend = Lend::new();
    let walks = loans_walks(&lend);
    let effect_events = ["loaded", "loadFailed", "done", "changeFailed", "refreshed"];
    for w in &walks.walks {
        for s in &w.steps {
            assert!(
                !effect_events.contains(&s.event.as_str()),
                "{} sends {}",
                w.id,
                s.event
            );
        }
    }
    with(&lend, "lend.loans", |prog| {
        for w in &walks.walks {
            let d = sherpa_sem::walks::drive(prog, w).expect("it drives");
            let r = run(prog, &d, None, false);
            assert!(r.passed(), "{} {:?}", w.id, r.failure);
            assert_eq!(r.records, w.records, "{}", w.id);
        }
    });
}

// spec: FS-SEM-30
#[test]
fn fs_sem_30_drawn_answers_keep_the_contract_and_reuse_shown_values() {
    let walks = loans_walks(&Lend::new());
    for w in &walks.walks {
        for a in w.answers.iter().filter(|a| a.operation == "store.saveLoan") {
            if let sherpa_sem::record::Outcome::Returns(v) = &a.outcome {
                assert_ne!(v["id"], Json::from(""), "{}: hasId", w.id);
            }
        }
    }
    let reused = walks.walks.iter().any(|w| {
        w.steps.iter().enumerate().any(|(i, s)| {
            s.event == "openTapped"
                && w.records.get(i).is_some_and(|rec| {
                    rec.view_state
                        .get("loans")
                        .and_then(Json::as_array)
                        .is_some_and(|loans| loans.contains(&s.with["loan"]))
                })
        })
    });
    assert!(reused, "some walk opens a loan the list shows");
}

// spec: FS-SEM-31
#[test]
fn fs_sem_31_thirty_distinct_walks() {
    let walks = loans_walks(&Lend::new());
    assert_eq!(walks.walks.len(), 30);
    for (i, w) in walks.walks.iter().enumerate() {
        assert_eq!(w.id, format!("walk{:02}", i + 1));
        for other in &walks.walks[..i] {
            assert_ne!(other.records, w.records);
        }
    }
}

fn mutation(
    lend: &Lend,
    previous: Option<&Lend>,
    declarations: &[sherpa_sem::mutants::Declaration],
) -> (sherpa_sem::mutants::Report, Vec<sherpa_base::Diagnostic>) {
    mutation_at(
        lend,
        previous,
        declarations,
        sherpa_sem::mutants::DEFAULT_THRESHOLD,
    )
}

fn mutation_at(
    lend: &Lend,
    previous: Option<&Lend>,
    declarations: &[sherpa_sem::mutants::Declaration],
    threshold: f64,
) -> (sherpa_sem::mutants::Report, Vec<sherpa_base::Diagnostic>) {
    let snapshot = lend.snapshot();
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let entry = &snapshot.working["lend.loans"];
    let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
    let prog = prepared.program();
    let before = previous.map(Lend::snapshot);
    let prev = before.as_ref().map(|s| &s.working["lend.loans"]);
    let mutator = sherpa_sem::mutants::Mutator::new(
        &snapshot,
        &links,
        entry,
        &prepared.files,
        prepared.catalogue.as_ref(),
    );
    mutator.report(&prog, prev, declarations, threshold)
}

// spec: FS-SEM-32
#[test]
fn fs_sem_32_mutants_in_order() {
    let snapshot = Lend::new().snapshot();
    let sherpa_ir::IrFile::Feature(doc) = &snapshot.working["lend.loans"].ir else {
        panic!("a feature");
    };
    let all = sherpa_sem::mutants::mutants(&doc.body);
    let ops: Vec<&str> = all
        .iter()
        .filter(|m| m.id.contains("LoanDetail.canRetry"))
        .map(|m| m.operator)
        .collect();
    assert_eq!(
        ops,
        [
            "removeTransition",
            "negateGuard",
            "dropGuard",
            "retarget",
            "dropAssign"
        ]
    );
    let swap = all
        .iter()
        .find(|m| m.id == "swapError:lendThing.validDraft")
        .expect("a swap");
    assert!(
        swap.description
            .contains("SaveFailed instead of InvalidLoan"),
        "{}",
        swap.description
    );
}

// spec: FS-SEM-33, FS-SEM-34, FS-SEM-35
#[test]
fn fs_sem_34_report_of_the_first_version() {
    let lend = Lend::new()
        .without(LOANS, "dueSooner")
        .without(LOANS, "dueAtEarliest");
    let (report, d) = mutation_at(&lend, None, &[], 0.99);
    let killed = report
        .mutants
        .iter()
        .find(|m| m.id == "dropAssign:LoanList.gotLoans.loans")
        .expect("a mutant");
    assert_eq!(killed.outcome, sherpa_sem::mutants::Outcome::Killed);
    assert!(report.score < report.threshold);
    assert!(d.iter().any(|d| d.rule.as_str() == "ir/scenario/mutation"));
    assert!(
        report.mutants.iter().all(|m| m.changed),
        "a first version changes everything"
    );
    assert!(
        d.iter()
            .all(|d| d.rule.as_str() != "ir/scenario/mutation-survivor")
    );
    assert!(
        d.iter()
            .any(|d| d.rule.as_str() == "ir/scenario/mutation-survivor-changed")
    );
}

// spec: FS-SEM-35
#[test]
fn fs_sem_35_survivor_on_unchanged_element_warns() {
    let lend = Lend::new()
        .without(LOANS, "dueSooner")
        .without(LOANS, "dueAtEarliest");
    let (report, d) = mutation(&lend, Some(&lend), &[]);
    assert!(report.mutants.iter().all(|m| !m.changed));
    assert!(
        d.iter()
            .all(|d| d.rule.as_str() != "ir/scenario/mutation-survivor-changed")
    );
    assert!(
        d.iter()
            .any(|d| d.rule.as_str() == "ir/scenario/mutation-survivor")
    );
}

// spec: FS-SEM-36
#[test]
fn fs_sem_36_declarations_are_tested_by_walks() {
    let declare = |mutant: &str| sherpa_sem::mutants::Declaration {
        mutant: mutant.to_owned(),
        version: "0.1.0".to_owned(),
        reason: "A test.".to_owned(),
        by: "tester".to_owned(),
    };
    let declared = [
        "removeTransition:AddLoan.sooner",
        "dropAssign:LoanDetail.markReturned.failure",
    ];
    let lend = Lend::new()
        .without(LOANS, "dueSooner")
        .without(LOANS, "dueAtEarliest");
    let (report, _) = mutation(&lend, None, &declared.map(declare));
    let outcome = |id: &str| {
        report
            .mutants
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.outcome.clone())
    };
    assert!(
        matches!(
            outcome(declared[0]),
            Some(sherpa_sem::mutants::Outcome::Survived {
                counterexample: Some(_)
            })
        ),
        "a walk refutes the first declaration: {:?}",
        outcome(declared[0])
    );
    assert!(
        matches!(
            outcome(declared[1]),
            Some(sherpa_sem::mutants::Outcome::Equivalent { .. })
        ),
        "nothing refutes the second"
    );
    for id in declared {
        let m = report.mutants.iter().find(|m| m.id == id).expect("listed");
        match &m.outcome {
            sherpa_sem::mutants::Outcome::Survived { counterexample } => {
                assert!(
                    counterexample.is_some(),
                    "{id}: a refuted declaration names its walk"
                );
            }
            sherpa_sem::mutants::Outcome::Equivalent { by, .. } => assert_eq!(by, "tester"),
            other => panic!("{id}: {other:?}"),
        }
    }
    let countable = report
        .mutants
        .iter()
        .filter(|m| {
            matches!(
                m.outcome,
                sherpa_sem::mutants::Outcome::Killed
                    | sherpa_sem::mutants::Outcome::Survived { .. }
            )
        })
        .count();
    let killed = report
        .mutants
        .iter()
        .filter(|m| m.outcome == sherpa_sem::mutants::Outcome::Killed)
        .count();
    #[expect(clippy::cast_precision_loss, reason = "small counts")]
    let expected = killed as f64 / countable as f64;
    assert!((report.score - expected).abs() < 1e-12);
}

// spec: FS-SEM-37
#[test]
fn fs_sem_37_self_test_reports() {
    let before = Lend::new().texts;
    let lend = Lend::new();
    let walks = loans_walks(&lend);
    let snapshot = lend.snapshot();
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let entry = &snapshot.working["lend.loans"];
    let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
    let mutator = sherpa_sem::mutants::Mutator::new(
        &snapshot,
        &links,
        entry,
        &prepared.files,
        prepared.catalogue.as_ref(),
    );
    let t = mutator.self_test(&prepared.program(), &walks);
    assert!(
        t.valid > 0 && t.walks_kill > 0 && t.scenarios_kill > 0,
        "{t:?}"
    );
    assert!(t.walks_kill <= t.valid && t.scenarios_kill <= t.valid);
    assert_eq!(Lend::new().texts, before);
}

use sherpa_sem::oracle::{Oracle, OracleError, check, compute, rewrite};

// spec: FS-SEM-38
#[test]
fn fs_sem_38_which_files_hold_oracles() {
    let snapshot = Lend::new().snapshot();
    assert_eq!(
        Oracle::of(&snapshot.working["lend.loans"].ir),
        [Oracle::Vectors, Oracle::Walks]
    );
    assert_eq!(
        Oracle::of(&snapshot.working["lend.domain"].ir),
        [Oracle::Vectors]
    );
    assert_eq!(Oracle::of(&snapshot.working["lend.app"].ir).len(), 0);
    assert_eq!(
        Oracle::Walks.path("lend.loans", "0.1.0"),
        "tests/lend.loans/0.1.0/walks.json"
    );
}

// spec: FS-SEM-39
#[test]
fn fs_sem_39_domain_vectors_content() {
    let text = with(&Lend::new(), "lend.domain", |prog| {
        compute(prog, Oracle::Vectors)
    })
    .expect("vectors");
    let v: Json = serde_json::from_str(&text).expect("json");
    for key in [
        "oracle",
        "ir",
        "version",
        "hash",
        "machines",
        "samples",
        "invariants",
    ] {
        assert!(v.get(key).is_some(), "{key}");
    }
    assert!(v.get("scenarios").is_none());
    assert!(text.ends_with("}\n"));
}

// spec: FS-SEM-40
#[test]
fn fs_sem_40_hand_edit_and_other_version() {
    let lend = Lend::new();
    with(&lend, "lend.loans", |prog| {
        let stored = compute(prog, Oracle::Vectors).expect("vectors");
        assert_eq!(
            check(prog, Oracle::Vectors, "v.json", Some(&stored)).expect("checks"),
            None
        );
        let edited = stored.replacen("\"ready\"", "\"failed\"", 1);
        let d = check(prog, Oracle::Vectors, "v.json", Some(&edited))
            .expect("checks")
            .expect("found");
        assert_eq!(d.rule.as_str(), "oracle/edited");
        let old = stored.replacen("\"oracle\": \"1.0.0\"", "\"oracle\": \"0.9.0\"", 1);
        assert_ne!(old, stored);
        let d = check(prog, Oracle::Walks, "w.json", Some(&old))
            .expect("checks")
            .expect("found");
        assert_eq!(d.rule.as_str(), "oracle/version");
        let d = check(prog, Oracle::Walks, "w.json", None)
            .expect("checks")
            .expect("found");
        assert_eq!(d.rule.as_str(), "oracle/version");
    });
}

// spec: FS-SEM-41
#[test]
fn fs_sem_41_rewrite_lists_changes_and_refuses_drafts() {
    let draft = Lend::new();
    let refused = with(&draft, "lend.loans", |prog| {
        rewrite(prog, Oracle::Walks, None)
    });
    assert!(matches!(refused, Err(OracleError::Draft(_))));
    let mut frozen = Lend::new();
    let mut copies = Vec::new();
    for (path, text) in &mut frozen.texts {
        *text = text.replacen("\nstatus: draft\n", "\nstatus: frozen\n", 1);
        let id = path
            .trim_start_matches(".sherpa/ir/")
            .trim_end_matches(".yaml");
        copies.push((format!(".sherpa/ir/frozen/{id}/0.1.0.yaml"), text.clone()));
    }
    frozen.texts.extend(copies);
    with(&frozen, "lend.loans", |prog| {
        let current = compute(prog, Oracle::Vectors).expect("vectors");
        let mut old: Json = serde_json::from_str(&current).expect("json");
        old["oracle"] = Json::from("0.9.0");
        old["scenarios"][0]["records"][0]["state"] = Json::from("failed");
        let first = old["scenarios"][0]["id"]
            .as_str()
            .expect("an id")
            .to_owned();
        let stored = sherpa_base::to_canonical_file(&old).expect("canonical");
        let out = rewrite(prog, Oracle::Vectors, Some(&stored)).expect("rewrites");
        assert!(out.changed);
        assert_eq!(out.keys, [format!("scenario {first}")]);
        assert_eq!(out.bytes, current);
    });
}

// spec: FS-SEM-42
#[test]
fn fs_sem_42_golden_oracles_match() {
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let bless = std::env::var_os("SHERPA_BLESS").is_some();
    let lend = Lend::new();
    let mut stale = Vec::new();
    for (id, oracle) in [
        ("lend.domain", Oracle::Vectors),
        ("lend.loan-store", Oracle::Vectors),
        ("lend.loans", Oracle::Vectors),
        ("lend.loans", Oracle::Walks),
        ("lend.friends", Oracle::Vectors),
        ("lend.friends", Oracle::Walks),
    ] {
        let text = with(&lend, id, |prog| compute(prog, oracle)).expect("computes");
        let path = golden.join(format!("{id}.{}", oracle.file_name()));
        if bless {
            std::fs::create_dir_all(&golden).expect("a folder");
            std::fs::write(&path, &text).expect("writes");
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            stale.push(path.display().to_string());
        }
    }
    assert!(
        stale.is_empty(),
        "changed oracles need a new oracle version; SHERPA_BLESS=1 rewrites: {stale:?}"
    );
}

// spec: FS-SEM-43, FS-SEM-44
#[test]
fn fs_sem_44_storyboard_from_first_records() {
    let lend = Lend::new();
    with(&lend, "lend.loans", |prog| {
        let frames = sherpa_sem::views::storyboard(prog, None);
        let body = prog.feature().expect("a feature");
        let pairs: usize = body.screens.iter().map(|s| s.machine.states.len()).sum();
        assert_eq!(frames.len(), pairs);
        let loading = frames
            .iter()
            .find(|f| f.screen == "LoanList" && f.state == "loading")
            .expect("listed");
        assert!(
            loading.from.is_none() && loading.view.is_none(),
            "the list never rests while loading"
        );
        let ready = frames
            .iter()
            .find(|f| f.screen == "LoanList" && f.state == "ready")
            .expect("listed");
        let from = ready.from.as_ref().expect("reached");
        let runs = run_all(prog);
        let (first, result) = runs
            .iter()
            .find(|(_, r)| {
                r.records.iter().any(|rec| {
                    rec.screen.as_deref() == Some("LoanList")
                        && rec.state.as_deref() == Some("ready")
                })
            })
            .expect("a scenario reaches it");
        assert_eq!(&from.run, first);
        let rec = result
            .records
            .iter()
            .find(|rec| {
                rec.screen.as_deref() == Some("LoanList") && rec.state.as_deref() == Some("ready")
            })
            .expect("a record");
        assert_eq!(from.step, rec.step);
        assert_eq!(ready.view.as_ref(), Some(&rec.view));
    });
}

// spec: FS-SEM-45
#[test]
fn fs_sem_45_error_field_descriptions_appear() {
    let lend = Lend::new();
    let view = with(&lend, "lend.domain", |prog| {
        sherpa_sem::markdown::markdown(&prog.entry().ir)
    });
    let snapshot = lend.snapshot();
    let sherpa_ir::IrFile::Domain(d) = &snapshot.working["lend.domain"].ir else {
        panic!("a domain");
    };
    let field = &d.body.errors[0].fields[0];
    assert!(view.contains(field.meta.description.as_str()));
}

// spec: FS-SEM-46
#[test]
fn fs_sem_46_pipes_are_escaped_and_views_are_stable() {
    let lend = Lend::new();
    let snapshot = lend.snapshot();
    let piped = lend.clone().edit(
        DOMAIN,
        "description: The ID of the invariant that does not hold.\n",
        "description: a | b\n",
    );
    let view = with(&piped, "lend.domain", |prog| {
        sherpa_sem::markdown::markdown(&prog.entry().ir)
    });
    let row = view
        .lines()
        .find(|l| l.contains("a \\| b"))
        .expect("the escaped row");
    assert_eq!(row.matches(" | ").count() + 2, 5, "four columns: {row}");
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let bless = std::env::var_os("SHERPA_BLESS").is_some();
    let mut stale = Vec::new();
    for (id, entry) in &snapshot.working {
        let view = sherpa_sem::markdown::markdown(&entry.ir);
        assert_eq!(view, sherpa_sem::markdown::markdown(&entry.ir));
        let path = golden.join(format!("{id}.md"));
        if bless {
            std::fs::create_dir_all(&golden).expect("a folder");
            std::fs::write(&path, &view).expect("writes");
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(view.as_str()) {
            stale.push(id.clone());
        }
    }
    assert!(
        stale.is_empty(),
        "views differ from the reviewed snapshots: {stale:?}"
    );
}

fn propose(lend: &Lend, indexes: usize) -> sherpa_sem::propose::Proposals {
    let snapshot = lend.snapshot();
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let entry = &snapshot.working["lend.loans"];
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
    mutator.propose(&prog, &report, indexes)
}

/// The reference app's equivalent survivors: each changes only what happens in a state no step
/// ends in (`saving`, left within the step that enters it) or a value every way out overwrites.
const EQUIVALENT: [&str; 5] = [
    "dropAssign:LoanDetail.markReturned.failure",
    "dropAssign:LoanDetail.markLost.failure",
    "dropVisible:LoanDetail.closeDetail",
    "dropAssign:AddLoan.save.failure",
    "dropVisible:AddLoan.closeForm",
];

// spec: FS-SEM-32
#[test]
fn fs_sem_32_leaving_and_fallback_are_left_out() {
    let lend = Lend::new();
    let snapshot = lend.snapshot();
    let IrFile::Feature(doc) = &snapshot.working["lend.loans"].ir else {
        panic!("a feature");
    };
    let ids: Vec<String> = sherpa_sem::mutants::mutants(&doc.body)
        .into_iter()
        .map(|m| m.id)
        .collect();
    let has = |id: &str| ids.iter().any(|m| m == id);
    assert!(!has("retarget:LoanDetail.close"), "close navigates back");
    assert!(!has("retarget:AddLoan.finish"), "finish navigates back");
    assert!(
        !has("removeTransition:AddLoan.notYet"),
        "notYet is a fallback"
    );
    assert!(has("removeTransition:AddLoan.save"));
    assert!(has("removeTransition:LoanDetail.close"));
}

// spec: FS-SEM-49
#[test]
fn fs_sem_49_gaps_group_survivors_by_element() {
    let lend = Lend::new()
        .without(LOANS, "dueSooner")
        .without(LOANS, "dueAtEarliest");
    let (report, _) = mutation(&lend, None, &[]);
    let gaps = sherpa_sem::propose::gaps(&report);
    let sooner = gaps
        .iter()
        .find(|g| g.mutants.iter().any(|m| m == "negateGuard:AddLoan.sooner"))
        .expect("a gap for sooner");
    assert!(
        sooner
            .mutants
            .iter()
            .all(|m| m.ends_with("AddLoan.sooner") || m.contains("AddLoan.sooner."))
    );
    for g in &gaps {
        for m in &g.mutants {
            let r = report.mutants.iter().find(|r| &r.id == m).expect("listed");
            assert!(
                matches!(r.outcome, sherpa_sem::mutants::Outcome::Survived { .. }),
                "{m}"
            );
        }
    }
    let (full, _) = mutation(&Lend::new(), None, &[]);
    assert_eq!(sherpa_sem::propose::gaps(&full), Vec::new());
}

// spec: FS-SEM-50
#[test]
fn fs_sem_50_repetition_reaches_a_limit() {
    let lend = Lend::new().without(LOANS, "dueAtLatest");
    let found = propose(&lend, 300);
    let p = found
        .proposals
        .iter()
        .find(|p| p.kills.iter().any(|k| k == "dropGuard:AddLoan.later"))
        .expect("a proposal reaches the latest due date");
    let later = p
        .scenario
        .steps
        .iter()
        .filter(|s| matches!(s, ScenarioStep::Send(x) if x.event == "laterTapped"))
        .count();
    assert!(later >= 50, "{later} taps");
}

// spec: FS-SEM-50, FS-SEM-53, FS-SEM-01
#[test]
fn fs_sem_50_search_is_repeatable() {
    let lend = Lend::new().without(LOANS, "retryLoans");
    assert_eq!(propose(&lend, 200), propose(&lend, 200));
}

// spec: FS-SEM-51, FS-SEM-52
#[test]
fn fs_sem_51_proposals_are_short() {
    let lend = Lend::new()
        .without(LOANS, "dueSooner")
        .without(LOANS, "dueAtEarliest");
    let found = propose(&lend, 300);
    let p = found
        .proposals
        .iter()
        .find(|p| p.kills.iter().any(|k| k == "negateGuard:AddLoan.sooner"))
        .expect("a proposal for sooner");
    let sends = p
        .scenario
        .steps
        .iter()
        .filter(|s| matches!(s, ScenarioStep::Send(_)))
        .count();
    assert_eq!(found.proposals.len(), 1);
    assert_eq!(found.unkilled, Vec::<String>::new());
    assert!(sends <= 3, "{sends} events");
    assert!(
        p.scenario.ports.len() <= 2,
        "{} answers",
        p.scenario.ports.len()
    );
    assert!(p.scenario.covers.iter().any(|c| c == "loadFriends"));
}

// spec: FS-SEM-52
#[test]
fn fs_sem_52_proposal_is_a_valid_scenario() {
    let lend = Lend::new()
        .without(LOANS, "dueSooner")
        .without(LOANS, "dueAtEarliest");
    let found = propose(&lend, 300);
    let p = found
        .proposals
        .iter()
        .find(|p| p.kills.iter().any(|k| k == "negateGuard:AddLoan.sooner"))
        .expect("a proposal for sooner");
    assert!(p.scenario.meta.id.starts_with("proposed"));
    let yaml = sherpa_text::to_yaml(&serde_json::to_value(vec![&p.scenario]).expect("json"))
        .expect("yaml");
    let added = lend.scenario(&yaml);
    let snapshot = added.snapshot();
    let mut found_diags = Vec::new();
    let links = link(&snapshot, &mut found_diags);
    let context = Context {
        root: Some(root()),
        ..Context::default()
    };
    let checked = sherpa_ir::check::check(&snapshot, &context);
    let errors: Vec<_> = checked
        .iter()
        .filter(|d| {
            d.severity == sherpa_base::Severity::Error
                && !d.rule.as_str().starts_with("ir/scenario/mutation")
        })
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let entry = &snapshot.working["lend.loans"];
    let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
    let prog = prepared.program();
    let runs = sherpa_sem::scenarios::run_all(&prog);
    let (_, own) = runs
        .iter()
        .find(|(id, _)| id == &p.scenario.meta.id)
        .expect("it runs");
    assert!(own.passed(), "{:?}", own.failure);
    let (report, _) = mutation(&added, None, &[]);
    let sooner = report
        .mutants
        .iter()
        .find(|m| m.id == "negateGuard:AddLoan.sooner")
        .expect("listed");
    assert_eq!(sooner.outcome, sherpa_sem::mutants::Outcome::Killed);
}

// spec: FS-SEM-53
#[test]
fn fs_sem_53_unkilled_are_listed() {
    assert_eq!(propose(&Lend::new(), 200).proposals, Vec::new());
    let lend = Lend::new().edit(
        LOANS,
        "            visibleWhen: state != \"saving\"",
        "            visibleWhen: state != \"saving\" && size(failure) >= 0",
    );
    let found = propose(&lend, 200);
    assert_eq!(found.proposals, Vec::new());
    assert_eq!(found.unkilled, ["dropVisible:LoanDetail.closeDetail"]);
    assert!(found.searched > 0);
}

// spec: FS-SEM-55
#[test]
fn fs_sem_55_the_engine_proves_what_no_step_can_see() {
    let (report, _) = mutation(&Lend::new(), None, &[]);
    let by_engine: Vec<&str> = report
        .mutants
        .iter()
        .filter(|m| {
            matches!(&m.outcome, sherpa_sem::mutants::Outcome::Equivalent { by, .. } if by == sherpa_sem::mutants::ENGINE)
        })
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(by_engine, EQUIVALENT);
}

// spec: FS-SEM-55
#[test]
fn fs_sem_55_a_read_field_is_not_proven() {
    let lend = Lend::new().edit(
        LOANS,
        "            visibleWhen: state != \"saving\"",
        "            visibleWhen: state != \"saving\" && size(failure) >= 0",
    );
    let (report, _) = mutation(&lend, None, &[]);
    let close = report
        .mutants
        .iter()
        .find(|m| m.id == "dropVisible:LoanDetail.closeDetail")
        .expect("listed");
    assert!(matches!(
        close.outcome,
        sherpa_sem::mutants::Outcome::Survived { .. }
    ));
}

/// Lend without the 14 scenarios the search proposed for it.
fn lend_unproposed() -> Lend {
    let ids = [
        "retryLoans",
        "friendsNotReadInForm",
        "dueSooner",
        "dueAtEarliest",
        "dueLater",
        "dueAtLatest",
        "saveNeedsFriend",
        "clockUnavailable",
        "reminderNotScheduled",
        "returnNotSaved",
        "loseNotLent",
        "lostTimesOut",
        "lostNotSaved",
        "lostReminderStays",
    ];
    ids.into_iter()
        .fold(Lend::new(), |lend, id| lend.without(LOANS, id))
}

// spec: FS-SEM-54
#[test]
fn fs_sem_54_aimed_runs_need_no_draws() {
    let found = propose(&lend_unproposed(), 0);
    let kills: usize = found.proposals.iter().map(|p| p.kills.len()).sum();
    let survivors: usize = found.gaps.iter().map(|g| g.mutants.len()).sum();
    assert!(
        kills * 100 >= survivors * 95,
        "{kills} of {survivors}; unkilled {:?}",
        found.unkilled
    );
}

// spec: FS-SEM-56
#[test]
fn fs_sem_56_proposals_are_ranked() {
    let found = propose(&lend_unproposed(), 300);
    assert!(found.proposals.len() > 1);
    for (n, pair) in found.proposals.windows(2).enumerate() {
        assert!(pair[0].kills.len() >= pair[1].kills.len(), "{n}");
    }
    for (n, p) in found.proposals.iter().enumerate() {
        assert_eq!(p.scenario.meta.id, format!("proposed{}", n + 1));
    }
}

fn report_with(
    lend: &Lend,
    cache: &dyn sherpa_sem::mutants::VerdictCache,
) -> sherpa_sem::mutants::Report {
    let snapshot = lend.snapshot();
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let entry = &snapshot.working["lend.loans"];
    let prepared = Prepared::new(&snapshot, &links, entry, Some(&root()));
    let prog = prepared.program();
    let mutator = sherpa_sem::mutants::Mutator::new(
        &snapshot,
        &links,
        entry,
        &prepared.files,
        prepared.catalogue.as_ref(),
    );
    mutator
        .report_cached(
            &prog,
            None,
            &[],
            sherpa_sem::mutants::DEFAULT_THRESHOLD,
            cache,
        )
        .0
}

// spec: FS-SEM-57
#[test]
fn fs_sem_57_parallel_results_keep_their_order() {
    let items: Vec<usize> = (0..1000).collect();
    let squares = sherpa_sem::par::map(&items, |i| i * i);
    assert_eq!(squares, items.iter().map(|i| i * i).collect::<Vec<_>>());
}

// spec: FS-SEM-57
#[test]
fn fs_sem_57_cached_verdicts_give_the_same_report() {
    let cache = sherpa_sem::mutants::MemoryCache::default();
    let lend = Lend::new();
    let first = report_with(&lend, &cache);
    let kept = cache.len();
    assert_eq!(kept, first.mutants.len());
    let second = report_with(&lend, &cache);
    assert_eq!(first, second);
    assert_eq!(cache.len(), kept, "an unchanged file adds no verdict");
    let changed = Lend::new().without(LOANS, "dueSooner");
    let third = report_with(&changed, &cache);
    assert_eq!(
        cache.len(),
        kept * 2 - (first.mutants.len() - third.mutants.len())
    );
}

/// The loans feature with its screens copied `copies` times: every copy keeps the original's
/// machine and view, with its own screen ID and its own routes, so the copies are reached by
/// walks and aimed runs that start on them.
fn scaled(copies: usize) -> Lend {
    let lend = Lend::new();
    let snapshot = lend.snapshot();
    let mut data = snapshot.working["lend.loans"].data.clone();
    let screens = data["screens"].as_array().cloned().unwrap_or_default();
    let ids: Vec<String> = screens
        .iter()
        .filter_map(|s| s["id"].as_str().map(str::to_owned))
        .collect();
    let routes = data["navigation"]["routes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let entries = data["navigation"]["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for k in 2..=copies {
        let rename = |id: &str| format!("{id}{k}");
        for screen in &screens {
            let mut copy = screen.clone();
            copy["id"] = Json::String(rename(screen["id"].as_str().unwrap_or_default()));
            let text = serde_json::to_string(&copy).expect("json");
            let mut text = text;
            for r in &routes {
                let id = r["id"].as_str().unwrap_or_default();
                text = text.replace(
                    &format!("\"navigate\":\"{id}\""),
                    &format!("\"navigate\":\"{}\"", rename(id)),
                );
            }
            let copy: Json = serde_json::from_str(&text).expect("json");
            data["screens"].as_array_mut().expect("screens").push(copy);
        }
        for e in &entries {
            let mut copy = e.clone();
            for key in ["id", "screen"] {
                copy[key] = Json::String(rename(e[key].as_str().unwrap_or_default()));
            }
            data["navigation"]["entries"]
                .as_array_mut()
                .expect("entries")
                .push(copy);
        }
        for r in &routes {
            let mut copy = r.clone();
            if let Some(map) = copy.as_object_mut() {
                map.remove("annotations");
            }
            for key in ["id", "from", "to"] {
                let v = r[key].as_str().unwrap_or_default();
                if key == "id" || ids.iter().any(|s| s == v) {
                    copy[key] = Json::String(rename(v));
                }
            }
            data["navigation"]["routes"]
                .as_array_mut()
                .expect("routes")
                .push(copy);
        }
    }
    let text = sherpa_text::to_yaml(&data).expect("yaml");
    let mut out = lend;
    out.texts.insert(LOANS.to_owned(), text);
    out
}

// spec: FS-SEM-58
#[test]
#[ignore = "scale measurement: cargo xtask scale"]
fn fs_sem_58_scale() {
    let copies: usize = std::env::var("SHERPA_SCALE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    let lend = scaled(copies);
    let snapshot = lend.snapshot();
    let context = Context {
        root: Some(root()),
        ..Context::default()
    };
    let errors: Vec<String> = sherpa_ir::check::check(&snapshot, &context)
        .into_iter()
        .filter(|d| {
            d.severity == sherpa_base::Severity::Error
                && !d.rule.as_str().starts_with("ir/scenario/mutation")
                && d.rule.as_str() != "ir/hand-edited"
        })
        .map(|d| format!("{} {:?}", d.rule.as_str(), d.pointer))
        .take(10)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let t = std::time::Instant::now();
    let (report, _) = mutation(&lend, None, &[]);
    let report_time = t.elapsed();
    let t = std::time::Instant::now();
    let found = propose(&lend, sherpa_sem::propose::SEARCH_INDEXES);
    let propose_time = t.elapsed();
    let count = |f: fn(&sherpa_sem::mutants::Outcome) -> bool| {
        report.mutants.iter().filter(|m| f(&m.outcome)).count()
    };
    let killed = count(|o| *o == sherpa_sem::mutants::Outcome::Killed);
    let survived = count(|o| matches!(o, sherpa_sem::mutants::Outcome::Survived { .. }));
    let equivalent = count(|o| matches!(o, sherpa_sem::mutants::Outcome::Equivalent { .. }));
    let proposed: usize = found.proposals.iter().map(|p| p.kills.len()).sum();
    #[expect(clippy::cast_precision_loss, reason = "small counts")]
    let projected = (killed + proposed) as f64 / (killed + survived) as f64;
    println!(
        "copies {copies}: {} mutants, killed {killed}, survived {survived}, equivalent {equivalent}; report {report_time:?}; {} proposals kill {proposed}, unkilled {}, searched {}, propose {propose_time:?}; projected score {projected:.3}",
        report.mutants.len(),
        found.proposals.len(),
        found.unkilled.len(),
        found.searched,
    );
    assert!(
        projected >= 0.97,
        "projected {projected:.3}: {:?}",
        found.unkilled
    );
}

const APP: &str = ".sherpa/ir/lend.app.yaml";
const CONTACTS: &str = ".sherpa/ir/lend.contacts.yaml";

/// Runs `f` on the journey program of `lend.app` in `lend`.
fn with_journeys<T>(lend: &Lend, f: impl FnOnce(&JourneyProgram<'_>) -> T) -> T {
    let snapshot = lend.snapshot();
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let entry = &snapshot.working["lend.app"];
    let prepared =
        JourneyPrepared::new(&snapshot, &links, entry, Some(&root())).expect("a composition");
    f(&prepared.program())
}

/// The results of every journey of `lend`.
fn journeys(lend: &Lend) -> Vec<(String, RunResult)> {
    with_journeys(lend, |jp| run_journeys(jp, None))
}

/// Replaces the port answers and steps of the journey `friendsAndBack`, the last part of the file.
fn journey_steps(mut lend: Lend, ports: &str, steps: &str) -> Lend {
    let text = lend.texts.get_mut(APP).expect("the composition");
    let at = text.rfind("    ports:\n").expect("the journey has ports");
    text.truncate(at);
    text.push_str(ports);
    text.push_str(steps);
    lend
}

const LIST_EMPTY: &str =
    "      - operation: store.listLoans\n        answer:\n          returns: \"[]\"\n";
const FRIENDS_EMPTY: &str =
    "      - operation: store.listFriends\n        answer:\n          returns: \"[]\"\n";

// spec: FS-SEM-59
#[test]
fn fs_sem_59_exit_opens_the_linked_feature() {
    let found = journeys(&Lend::new());
    let (_, r) = &found[0];
    assert_eq!(r.failure, None);
    let after = r
        .records
        .iter()
        .find(|rec| matches!(&rec.action, Action::Send { event, .. } if event == "friendsTapped"))
        .expect("the tap is recorded");
    assert_eq!(after.stack, ["loans.LoanList", "friends.FriendList"]);
    let exits: Vec<&str> = after.exits.iter().map(|x| x.exit.as_str()).collect();
    assert_eq!(exits, ["openFriends"]);
}

// spec: FS-SEM-59
#[test]
fn fs_sem_59_back_returns_across_features() {
    let found = journeys(&Lend::new());
    let (_, r) = &found[0];
    assert_eq!(r.failure, None);
    let last = r.records.last().expect("records");
    assert_eq!(last.screen.as_deref(), Some("loans.LoanList"));
    assert_eq!(last.stack, ["loans.LoanList"]);
    assert!(r.records.iter().any(|rec| rec.action == Action::Back));
}

// spec: FS-SEM-59
#[test]
fn fs_sem_59_back_at_the_root_fails() {
    let lend = journey_steps(
        Lend::new(),
        &format!("    ports:\n{LIST_EMPTY}"),
        "    steps:\n      - back: {}\n",
    );
    let found = journeys(&lend);
    assert_eq!(failure_kind(&found[0].1), Some("sem/back-root"));
}

// spec: FS-SEM-59
#[test]
fn fs_sem_59_exit_recorded_in_a_feature_run() {
    let r = scenario(&Lend::new(), "friendsFromList");
    assert_eq!(r.failure, None);
    let after = r
        .records
        .iter()
        .find(|rec| matches!(&rec.action, Action::Send { event, .. } if event == "friendsTapped"))
        .expect("the tap is recorded");
    assert_eq!(after.stack, ["LoanList"]);
    let exits: Vec<&str> = after.exits.iter().map(|x| x.exit.as_str()).collect();
    assert_eq!(exits, ["openFriends"]);
}

/// Lend whose contacts protocol forbids a second pick, the contact picker wired with `scope`, and
/// a journey that opens the friends, then the add form, twice.
fn picks_twice(scope: &str) -> Lend {
    let pick = "      - operation: contacts.pick\n        answer:\n          returns: \"contacts.Picked{name: \\\"Ada\\\", reference: \\\"c1\\\"}\"\n";
    let ports = format!(
        "    ports:\n{LIST_EMPTY}{FRIENDS_EMPTY}{pick}{FRIENDS_EMPTY}{FRIENDS_EMPTY}{pick}"
    );
    let round = "      - send:\n          event: friendsTapped\n      - send:\n          event: addTapped\n      - expect:\n          screen: friends.AddFriend\n          state: typing\n";
    let steps = format!(
        "    steps:\n{round}      - send:\n          event: closeTapped\n      - back: {{}}\n{round}"
    );
    journey_steps(Lend::new(), &ports, &steps)
        .edit(
            CONTACTS,
            "      description: No picker is shown.\n",
            "      description: No picker is shown.\n    - id: used\n      title: Used\n      description: A pick was made.\n",
        )
        .edit(CONTACTS, "      event: pick\n      to: idle\n", "      event: pick\n      to: used\n")
        .edit(APP, "    scope: feature\n", &format!("    scope: {scope}\n"))
        .repin()
}

// spec: FS-SEM-60
#[test]
fn fs_sem_60_feature_scope_starts_afresh() {
    let found = journeys(&picks_twice("feature"));
    assert_eq!(found[0].1.failure, None, "{:?}", found[0].1.failure);
    let found = journeys(&picks_twice("app"));
    assert_eq!(failure_kind(&found[0].1), Some("sem/port-protocol"));
}

// spec: FS-SEM-61
#[test]
fn fs_sem_61_composition_mutants() {
    let ids: Vec<String> = with_journeys(&Lend::new(), |jp| {
        sherpa_sem::journeys::mutants(jp)
            .into_iter()
            .map(|m| m.id)
            .collect()
    });
    assert_eq!(
        ids,
        [
            "retargetEntry:start",
            "dropLink:toFriends",
            "retargetLink:toFriends"
        ]
    );
}

// spec: FS-SEM-61
#[test]
fn fs_sem_61_journeys_kill_them() {
    let (report, diagnostics) = with_journeys(&Lend::new(), |jp| {
        sherpa_sem::journeys::report(jp, None, &[], 0.8)
    });
    let survivors: Vec<&str> = report
        .mutants
        .iter()
        .filter(|m| m.outcome != Outcome::Killed)
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(survivors, Vec::<&str>::new());
    assert_eq!(diagnostics, Vec::new());
}
