//! Seeded defects: each test edits Lend's clean files in memory and expects the rule the defect
//! breaks (M2 exit criterion: each seeded defect raises its rule).
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use sherpa_base::{Diagnostic, Severity};
use sherpa_ir::check::{Context, check};
use sherpa_ir::project::Snapshot;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lend")
}

struct Lend(Vec<(String, String)>);

impl Lend {
    fn new() -> Self {
        let dir = root().join(".sherpa/ir");
        let mut files: Vec<(String, String)> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".yaml"))
            .map(|e| {
                (
                    format!(".sherpa/ir/{}", e.file_name().to_string_lossy()),
                    std::fs::read_to_string(e.path()).unwrap(),
                )
            })
            .collect();
        files.sort();
        Self(files)
    }

    /// Replaces the first `old` in the file `id` with `new`; the seed must apply.
    fn edit(mut self, id: &str, old: &str, new: &str) -> Self {
        let path = format!(".sherpa/ir/{id}.yaml");
        let (_, text) = self.0.iter_mut().find(|(p, _)| *p == path).unwrap();
        assert!(text.contains(old), "seed does not apply to {id}: {old:?}");
        *text = text.replacen(old, new, 1);
        self
    }

    /// Replaces the whole top-level block `key:` of the file `id` (up to the next top-level key) with
    /// `new`.
    fn block(mut self, id: &str, key: &str, new: &str) -> Self {
        let path = format!(".sherpa/ir/{id}.yaml");
        let (_, text) = self.0.iter_mut().find(|(p, _)| *p == path).unwrap();
        let start = text.find(&format!("\n{key}:")).unwrap() + 1;
        // The block ends at the next line that starts with a top-level key.
        let end = text[start..]
            .match_indices('\n')
            .map(|(i, _)| start + i + 1)
            .find(|&at| text[at..].starts_with(|c: char| c.is_ascii_lowercase()))
            .unwrap_or(text.len());
        text.replace_range(start..end, new);
        self
    }

    /// The files, in a given order.
    fn reversed(mut self) -> Self {
        self.0.reverse();
        self
    }

    /// Moves the file `id` to `path`.
    fn rename(mut self, id: &str, path: &str) -> Self {
        let from = format!(".sherpa/ir/{id}.yaml");
        let entry = self.0.iter_mut().find(|(p, _)| *p == from).unwrap();
        path.clone_into(&mut entry.0);
        self
    }

    fn check(self) -> Vec<Diagnostic> {
        self.check_within(None)
    }

    fn check_within(self, context_tokens: Option<u64>) -> Vec<Diagnostic> {
        let brief: BTreeSet<String> = (1..=40)
            .map(|i| format!("R-{i}"))
            .chain(
                ["G", "X", "N", "A"]
                    .iter()
                    .flat_map(|k| (1..=40).map(move |i| format!("{k}-{i}"))),
            )
            .collect();
        let context = Context {
            root: Some(root()),
            brief: Some(brief),
            decisions: None,
            rules: None,
            targets: Some(["ios", "android"].map(str::to_owned).into()),
            context_tokens,
        };
        check(&Snapshot::from_texts(self.0), &context)
    }
}

fn summary(found: &[Diagnostic]) -> String {
    found
        .iter()
        .map(|d| {
            format!(
                "{} {} {} {:?}",
                d.rule.as_str(),
                d.file.as_deref().unwrap_or(""),
                d.pointer.as_deref().unwrap_or(""),
                d.params
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn has(found: &[Diagnostic], rule: &str) -> bool {
    found.iter().any(|d| d.rule.as_str() == rule)
}

#[track_caller]
fn expect(found: &[Diagnostic], rule: &str, pointer: &str) {
    let hit = found
        .iter()
        .any(|d| d.rule.as_str() == rule && d.pointer.as_deref() == Some(pointer));
    let seen: Vec<String> = found
        .iter()
        .map(|d| format!("{} {}", d.rule.as_str(), d.pointer.as_deref().unwrap_or("")))
        .collect();
    assert!(hit, "expected {rule} at {pointer}; found {seen:#?}");
}

const IGNORED: &str = "    ignored:\n      - states:\n          - due\n        events:\n          - reachDue\n        rationale: A due loan stays due.\n";
const FALLS_DUE: &str = "        event: reachDue\n        to: due\n";

// spec: FS-IR-02
#[test]
fn fs_ir_02_id_must_match_the_path() {
    let found = Lend::new()
        .rename("lend.domain", ".sherpa/ir/domain.yaml")
        .check();
    expect(&found, "ir/path", "/id");
}

// spec: FS-IR-05
#[test]
fn fs_ir_05_invalid_file_is_left_out() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "title: Loans and friends\n",
            "title: [Loans\n",
        )
        .check();
    assert!(has(&found, "ir/yaml/syntax"));
    expect(&found, "ir/link/invalid-provider", "/requires/0");
    // Nothing in the dependents reports a cascade of unresolved references.
    assert!(!has(&found, "ir/ref/unresolved"), "{}", summary(&found));
    // Nor of expressions or errors whose types or raises come through the failed requirement.
    let store = Lend::new()
        .edit("lend.loan-store", "  party: us\n", "  party: vendor\n")
        .check();
    assert!(
        has(&store, "ir/link/invalid-provider"),
        "{}",
        summary(&store)
    );
    let cascade = [
        "ir/ref/unresolved",
        "ir/expr/invalid",
        "ir/expr/type",
        "ir/usecase/unused-error",
    ];
    assert!(
        !store.iter().any(|d| cascade.contains(&d.rule.as_str())),
        "{}",
        summary(&store)
    );
}

// spec: FS-IR-06
#[test]
fn fs_ir_06_failures_do_not_hide_others() {
    let found = Lend::new()
        .edit("lend.domain", "title: Loans and friends\n", "title: [Loans\n")
        .edit("lend.friends", "        - id: typing\n", "        - id: idle\n          title: Idle\n          description: Waits.\n        - id: typing\n")
        .check();
    assert!(has(&found, "ir/yaml/syntax"), "{}", summary(&found));
    assert!(has(&found, "ir/machine/unreachable"), "{}", summary(&found));
}

// spec: FS-IR-06
#[test]
fn fs_ir_06_diagnostic_order_is_stable() {
    let seeded = || {
        Lend::new()
            .edit("lend.domain", "  - InvalidLoan\n", "  - InvalidLoans\n")
            .edit(
                "lend.friends",
                "            text: addFriend\n",
                "            text: addFriends\n",
            )
            .edit("lend.loan-store", "  level: high\n", "  level: low\n")
            .check()
    };
    let first = seeded();
    assert!(first.len() >= 3);
    assert_eq!(first, seeded());
    let keys: Vec<_> = first
        .iter()
        .map(|d| {
            (
                d.file.clone(),
                d.span.map(|s| s.start.byte),
                d.rule.as_str().to_owned(),
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
}

// spec: FS-IR-12
#[test]
fn fs_ir_12_nameable_ids_share_a_namespace() {
    let found = Lend::new()
        .edit("lend.domain", "  - id: InvalidLoan\n", "  - id: Loan\n")
        .check();
    expect(&found, "ir/ids/unique", "/errors/0/id");
}

// spec: FS-IR-12
#[test]
fn fs_ir_12_field_ids_are_unique() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "        - id: thing\n",
            "        - id: lentOn\n",
        )
        .check();
    expect(&found, "ir/ids/unique", "/types/0/entity/fields/3/id");
}

// spec: FS-IR-14
#[test]
fn fs_ir_14_unknown_brief_entry() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "origin:\n  - brief: R-1\n",
            "origin:\n  - brief: R-99\n",
        )
        .check();
    expect(&found, "ir/origin/unknown", "/origin/0");
}

// spec: FS-IR-14
#[test]
fn fs_ir_14_frozen_files_keep_their_origins() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "origin:\n  - brief: R-1\n",
            "origin:\n  - brief: R-99\n",
        )
        .edit("lend.domain", "status: draft\n", "status: frozen\n")
        .check();
    assert!(!has(&found, "ir/origin/unknown"), "{}", summary(&found));
}

// spec: FS-IR-16
#[test]
fn fs_ir_16_unknown_type() {
    let found = Lend::new()
        .edit("lend.loans", "domain.Friend", "domain.Borrower")
        .check();
    assert!(has(&found, "ir/type/unknown"), "{}", summary(&found));
}

// spec: FS-IR-20
#[test]
fn fs_ir_20_transition_leaves_terminal() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "        from:\n          - lent\n        event: reachDue\n",
            "        from:\n          - returned\n        event: reachDue\n",
        )
        .check();
    expect(
        &found,
        "ir/machine/terminal",
        "/lifecycles/0/transitions/0/from/0",
    );
}

// spec: FS-IR-20
#[test]
fn fs_ir_20_unknown_state() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            FALLS_DUE,
            "        event: reachDue\n        to: dew\n",
        )
        .check();
    expect(
        &found,
        "ir/machine/unknown-state",
        "/lifecycles/0/transitions/0/to",
    );
}

// spec: FS-IR-21
#[test]
fn fs_ir_21_unhandled_pair() {
    let found = Lend::new().edit("lend.domain", IGNORED, "").check();
    expect(&found, "ir/machine/total", "/lifecycles/0");
}

// spec: FS-IR-21
#[test]
fn fs_ir_21_handled_and_ignored() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "      - states:\n          - due\n",
            "      - states:\n          - due\n          - lent\n",
        )
        .check();
    let both = found.iter().any(|d| {
        d.rule.as_str() == "ir/machine/total"
            && d.params.get("found").map(String::as_str) == Some("both")
    });
    assert!(both, "{}", summary(&found));
}

// spec: FS-IR-22
#[test]
fn fs_ir_22_last_has_a_guard() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            FALLS_DUE,
            "        event: reachDue\n        to: due\n        guard: \"true\"\n",
        )
        .check();
    expect(
        &found,
        "ir/machine/guard-group",
        "/lifecycles/0/transitions/0",
    );
}

// spec: FS-IR-23
#[test]
fn fs_ir_23_unreachable_state() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            FALLS_DUE,
            "        event: reachDue\n        to: lent\n",
        )
        .check();
    expect(&found, "ir/machine/unreachable", "/lifecycles/0/states/1");
}

// spec: FS-IR-24
#[test]
fn fs_ir_24_lifecycle_cannot_assign() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            FALLS_DUE,
            "        event: reachDue\n        to: due\n        assign:\n          status: \"1\"\n",
        )
        .check();
    expect(&found, "ir/machine/pure", "/lifecycles/0/transitions/0");
}

// spec: FS-IR-26
#[test]
fn fs_ir_26_identity_is_a_field() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "      identity: id\n",
            "      identity: loanId\n",
        )
        .check();
    expect(&found, "ir/ref/unresolved", "/types/0/entity/identity");
}

// spec: FS-IR-27
#[test]
fn fs_ir_27_states_are_the_enum_values() {
    let found = Lend::new()
        .edit("lend.domain", "        - id: lost\n          title: Lost\n          description: The thing is not coming back.\n", "")
        .check();
    expect(&found, "ir/machine/subject", "/lifecycles/0/subject");
}

// spec: FS-IR-32
#[test]
fn fs_ir_32_unused_port_error() {
    let found = Lend::new()
        .edit("lend.clock", "errors:\n", "errors:\n  - id: Busy\n    title: Busy\n    description: The clock is busy.\n    origin:\n      - brief: R-2\n")
        .check();
    assert!(has(&found, "ir/error/unused"), "{}", summary(&found));
}

// spec: FS-IR-33
#[test]
fn fs_ir_33_timeout_error_is_raised() {
    let found = Lend::new()
        .edit("lend.loan-store", "onTimeout: TimedOut", "onTimeout: Gone")
        .check();
    assert!(has(&found, "ir/port/timeout-error"), "{}", summary(&found));
}

// spec: FS-IR-34
#[test]
fn fs_ir_34_module_under_native() {
    let found = Lend::new()
        .edit(
            "lend.loan-store",
            "module: native/ios/LoanStore",
            "module: src/LoanStore",
        )
        .check();
    expect(&found, "ir/port/implementation", "/implementations/ios");
}

// spec: FS-IR-34
#[test]
fn fs_ir_34_missing_module() {
    let found = Lend::new()
        .edit(
            "lend.loan-store",
            "  android:\n    module: native/android/loanstore\n",
            "",
        )
        .check();
    assert!(has(&found, "ir/port/implementation"), "{}", summary(&found));
}

// spec: FS-IR-35
#[test]
fn fs_ir_35_default_only_when_optional() {
    let found = Lend::new()
        .edit("lend.reminders", "optional: true", "optional: false")
        .check();
    assert!(
        has(&found, "ir/port/optional-default"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-35
#[test]
fn fs_ir_35_optional_needs_no_module() {
    let found = Lend::new()
        .edit(
            "lend.reminders",
            "  android:\n    module: native/android/reminders\n",
            "",
        )
        .check();
    assert!(
        !has(&found, "ir/port/implementation"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-38
#[test]
fn fs_ir_38_port_is_high_risk() {
    let found = Lend::new()
        .edit("lend.loan-store", "  level: high\n", "  level: medium\n")
        .check();
    expect(&found, "ir/risk/port", "/risk/level");
}

// spec: FS-IR-39
#[test]
fn fs_ir_39_feature_cannot_require_a_composition() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "requires:\n",
            "requires:\n  - ir: lend.app\n    as: app\n    version: ^0.1.0\n",
        )
        .check();
    expect(&found, "ir/link/kind", "/requires/0/ir");
}

// spec: FS-IR-41
#[test]
fn fs_ir_41_apply_names_a_lifecycle_event() {
    let found = Lend::new()
        .edit("lend.loans", "event: markLost", "event: lose")
        .check();
    assert!(
        has(&found, "ir/machine/unknown-event"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-42
#[test]
fn fs_ir_42_timeout_must_be_mapped() {
    let found = Lend::new()
        .edit("lend.loans", "            TimedOut: SaveUncertain\n", "")
        .check();
    assert!(
        has(&found, "ir/usecase/unmapped-error"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-43
#[test]
fn fs_ir_43_unused_feature_error() {
    let found = Lend::new()
        .edit("lend.friends", "errors:\n  - id: LoadFailed\n", "errors:\n  - id: Offline\n    title: Offline\n    description: No network.\n    origin:\n      - brief: R-7\n    handling: retry\n    outcome:\n      surface: notice\n      message: loadFailed\n  - id: LoadFailed\n")
        .check();
    expect(&found, "ir/error/unused", "/errors/0");
}

// spec: FS-IR-45
#[test]
fn fs_ir_45_failure_must_be_handled() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "                onFailure: loadFailed\n",
            "",
        )
        .check();
    assert!(has(&found, "ir/effect/unhandled"), "{}", summary(&found));
}

// spec: FS-IR-46
#[test]
fn fs_ir_46_send_names_an_event() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "              event: addTapped\n",
            "              event: addTaped\n",
        )
        .check();
    assert!(
        has(&found, "ir/machine/unknown-event"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-47
#[test]
fn fs_ir_47_back_takes_no_params() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "      kind: back\n",
            "      kind: back\n      params:\n        x: \"1\"\n",
        )
        .check();
    assert!(has(&found, "ir/route/params"), "{}", summary(&found));
}

// spec: FS-IR-48
#[test]
fn fs_ir_48_unused_route() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "          effects:\n            - navigate: openAdd\n",
            "",
        )
        .check();
    expect(&found, "ir/route/unused", "/navigation/routes/0");
}

// spec: FS-IR-49
#[test]
fn fs_ir_49_text_key_is_declared() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "            text: addFriend\n",
            "            text: addFriends\n",
        )
        .check();
    assert!(has(&found, "ir/ref/unresolved"), "{}", summary(&found));
}

/// Lend with an event `thingChanged(value: <ty>)` on `LoanDetail` too, ignored in every state,
/// and a scenario that sends it from the list with no `expect` of the screen on top.
fn send_on_two_screens(ty: &str) -> Vec<Diagnostic> {
    Lend::new()
        .edit(
            "lend.loans",
            "        - id: closeTapped\n          title: Close tapped\n          description: The user closes the screen.\n      transitions:",
            &format!("        - id: closeTapped\n          title: Close tapped\n          description: The user closes the screen.\n        - id: thingChanged\n          title: Thing changed\n          description: A test event.\n          params:\n            - id: value\n              title: Value\n              description: A value.\n              type: {ty}\n      transitions:"),
        )
        .edit(
            "lend.loans",
            "            - changeFailed\n          rationale: Nothing is being stored.",
            "            - changeFailed\n            - thingChanged\n          rationale: Nothing is being stored.",
        )
        .edit(
            "lend.loans",
            "            - closeTapped\n          rationale: The screen waits for the store.",
            "            - closeTapped\n            - thingChanged\n          rationale: The screen waits for the store.",
        )
        .edit(
            "lend.loans",
            "            - changeFailed\n          rationale: Only closing is left.",
            "            - changeFailed\n            - thingChanged\n          rationale: Only closing is left.",
        )
        .edit(
            "lend.loans",
            "\nscenarios:\n",
            "\nscenarios:\n  - id: unscreened\n    title: Unscreened\n    description: A send with no screen said.\n    origin:\n      - brief: R-1\n    covers:\n      - loadLoans\n    start:\n      entry: main\n    ports: []\n    steps:\n      - send:\n          event: thingChanged\n          with:\n            value: \"\\\"x\\\"\"\n",
        )
        .check()
}

// spec: FS-IR-50
#[test]
fn fs_ir_50_send_needs_its_screen() {
    let found = send_on_two_screens("int");
    assert!(
        has(&found, "ir/scenario/send-screen"),
        "{}",
        summary(&found)
    );
    let found = send_on_two_screens("string");
    assert!(
        !has(&found, "ir/scenario/send-screen"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-50
#[test]
fn fs_ir_50_reserved_id() {
    let found = Lend::new()
        .edit("lend.loans", "  - id: saveTimesOut\n", "  - id: walk07\n")
        .check();
    assert!(
        has(&found, "ir/scenario/reserved-id"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-51
#[test]
fn fs_ir_51_uncovered_error() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "      - SaveUncertain\n    start",
            "      - lendThing\n    start",
        )
        .edit(
            "lend.loans",
            "      - loseLoan\n      - SaveUncertain\n",
            "      - loseLoan\n",
        )
        .edit(
            "lend.loans",
            "      - returnLoan\n      - SaveUncertain\n",
            "      - returnLoan\n",
        )
        .check();
    let hit = found.iter().any(|d| {
        d.rule.as_str() == "ir/scenario/coverage"
            && d.params.get("uncovered").map(String::as_str) == Some("SaveUncertain")
    });
    assert!(hit, "{}", summary(&found));
}

// spec: FS-IR-53
#[test]
fn fs_ir_53_discretion_scope_resolves() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "    scope:\n      - LoanList\n",
            "    scope:\n      - Archive\n",
        )
        .check();
    expect(&found, "ir/ref/unresolved", "/discretion/0/scope/0");
}

// spec: FS-IR-54
#[test]
fn fs_ir_54_platform_word_in_hook_id() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "  - id: dueBadgeStyle\n",
            "  - id: swiftuiBadgeStyle\n",
        )
        .check();
    assert!(
        has(&found, "ir/ladder/platform-name"),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-58
#[test]
fn fs_ir_58_feature_unreachable() {
    let app = Lend::new();
    let text = app
        .0
        .iter()
        .find(|(p, _)| p.ends_with("lend.app.yaml"))
        .unwrap()
        .1
        .clone();
    let tail = &text[text.find("navigation:\n").unwrap()..];
    let found = Lend::new()
        .edit("lend.app", tail, "navigation: []\n")
        .check();
    expect(&found, "ir/composition/unreachable-feature", "/features/1");
}

// spec: FS-IR-58
#[test]
fn fs_ir_58_open_exit_warns() {
    let app = Lend::new();
    let text = app
        .0
        .iter()
        .find(|(p, _)| p.ends_with("lend.app.yaml"))
        .unwrap()
        .1
        .clone();
    let tail = &text[text.find("navigation:\n").unwrap()..];
    let found = Lend::new()
        .edit("lend.app", tail, "navigation: []\n")
        .check();
    let warned = found
        .iter()
        .any(|d| d.rule.as_str() == "ir/composition/open-exit" && d.severity == Severity::Warning);
    assert!(warned, "{}", summary(&found));
}

// spec: FS-IR-59
#[test]
fn fs_ir_59_unwired_port() {
    let found = Lend::new()
        .edit(
            "lend.app",
            "    port: reminders\n    consumers:\n      - loans\n",
            "    port: reminders\n    consumers:\n      - friends\n",
        )
        .check();
    expect(&found, "ir/composition/unwired", "/features/0");
    expect(
        &found,
        "ir/composition/not-required",
        "/wiring/1/consumers/0",
    );
}

// spec: FS-IR-59
#[test]
fn fs_ir_59_double_wired() {
    let found = Lend::new()
        .edit(
            "lend.app",
            "    port: clock\n    consumers:\n      - loans\n",
            "    port: store\n    consumers:\n      - loans\n",
        )
        .check();
    expect(&found, "ir/composition/double-wired", "/features/0");
}

// spec: FS-IR-61
#[test]
fn fs_ir_61_alias_twice() {
    let found = Lend::new()
        .edit("lend.friends", "    as: contacts\n", "    as: store\n")
        .check();
    expect(&found, "ir/link/alias", "/requires/2/as");
}

// spec: FS-IR-62
#[test]
fn fs_ir_62_domain_cannot_require_a_port() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "requires: []\n",
            "requires:\n  - ir: lend.loan-store\n    as: store\n    version: ^0.1.0\n",
        )
        .check();
    expect(&found, "ir/link/kind", "/requires/0/ir");
}

// spec: FS-IR-64
#[test]
fn fs_ir_64_provided_element_exists() {
    let found = Lend::new()
        .edit("lend.domain", "  - InvalidLoan\n", "  - Borrower\n")
        .check();
    expect(&found, "ir/link/provides", "/provides/4");
}

// spec: FS-IR-65
#[test]
fn fs_ir_65_out_of_range() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "    as: contacts\n    version: ^0.1.0\n",
            "    as: contacts\n    version: ^0.2.0\n",
        )
        .check();
    expect(&found, "ir/link/version", "/requires/2");
}

// spec: FS-IR-65
#[test]
fn fs_ir_65_unknown_ir() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "  - ir: lend.contacts\n",
            "  - ir: lend.contact\n",
        )
        .check();
    expect(&found, "ir/link/unknown-ir", "/requires/2");
}

// spec: FS-IR-65
#[test]
fn fs_ir_65_cycle() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "requires: []\n",
            "requires:\n  - ir: lend.domain\n    as: self\n    version: ^0.1.0\n",
        )
        .check();
    expect(&found, "ir/link/cycle", "/requires");
}

// spec: FS-IR-66
#[test]
fn fs_ir_66_stale_pin() {
    let found = Lend::new()
        .edit("lend.friends", "interface: sha256:d", "interface: sha256:e")
        .check();
    expect(&found, "ir/link/pin", "/requires/2/pinned");
}

// spec: FS-IR-67
#[test]
fn fs_ir_67_not_provided() {
    let found = Lend::new().edit("lend.domain", "  - Friend\n", "").check();
    assert!(has(&found, "ir/link/not-provided"), "{}", summary(&found));
}

// spec: FS-IR-67
#[test]
fn fs_ir_67_unused_requirement_warns() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "requires:\n",
            "requires:\n  - ir: lend.clock\n    as: clock\n    version: ^0.1.0\n",
        )
        .check();
    let warned = found
        .iter()
        .any(|d| d.rule.as_str() == "ir/link/unused" && d.severity == Severity::Warning);
    assert!(warned, "{}", summary(&found));
}

// spec: FS-IR-80
#[test]
fn fs_ir_80_asset_hash() {
    let found = Lend::new()
        .edit("lend.friends", "hash: sha256:8", "hash: sha256:0")
        .check();
    expect(&found, "ir/asset/hash", "/assets/0/hash");
}

// spec: FS-IR-81
#[test]
fn fs_ir_81_platform_word_in_description() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "description: What a loan is",
            "description: Uses a SwiftUI sheet for what a loan is",
        )
        .check();
    expect(&found, "ir/ladder/platform-name", "/description");
}

// spec: FS-IR-82
#[test]
fn fs_ir_82_variance_element_resolves() {
    let variance = "variances:\n  - id: archiveDiffers\n    title: Archive differs\n    description: The archive differs.\n    origin:\n      - brief: R-1\n    element: Archive\n    targets:\n      ios: drawn as a sheet\n    reason: each platform draws it its own way\nrisk:\n";
    let found = Lend::new().edit("lend.loans", "risk:\n", variance).check();
    expect(&found, "ir/ref/unresolved", "/variances/0/element");
}

// --- Expression places (FS-IR-15, FS-IR-17; FS-EXPR-28…37) ---

/// The diagnostic under `rule` whose pointer ends with `suffix`.
#[track_caller]
fn at_end<'d>(found: &'d [Diagnostic], rule: &str, suffix: &str) -> &'d Diagnostic {
    found
        .iter()
        .find(|d| {
            d.rule.as_str() == rule && d.pointer.as_deref().is_some_and(|p| p.ends_with(suffix))
        })
        .unwrap_or_else(|| panic!("expected {rule} at …{suffix}; found\n{}", summary(found)))
}

fn kind(d: &Diagnostic) -> &str {
    d.params.get("kind").map_or("", String::as_str)
}

const CAN_SAVE: &str = "expr: state == \"typing\" && name.trim() != \"\"";

// spec: FS-IR-15
#[test]
fn fs_ir_15_guard_must_be_bool() {
    let found = Lend::new()
        .edit("lend.friends", "guard: canSave", "guard: failure")
        .check();
    at_end(&found, "ir/expr/type", "/guard");
}

// spec: FS-IR-15
#[test]
fn fs_ir_15_derived_cannot_read_event_params() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            CAN_SAVE,
            "expr: state == \"typing\" && value != \"\"",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/derived/0/expr")),
        "expr/undeclared"
    );
}

// spec: FS-IR-15, FS-EXPR-28
#[test]
fn fs_ir_15_default_reads_no_input() {
    let found = Lend::new()
        .edit(
            "lend.reminders",
            "returns: \"false\"",
            "returns: size(loan.thing) > 0",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/default/returns")),
        "expr/undeclared"
    );
}

// spec: FS-IR-17
#[test]
fn fs_ir_17_field_and_param_collide() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "      - id: current\n        title: Current\n",
            "      - id: loan\n        title: Current\n",
        )
        .check();
    let d = found
        .iter()
        .find(|d| d.rule.as_str() == "ir/ids/shadow")
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    assert!(
        d.pointer
            .as_deref()
            .is_some_and(|p| p.starts_with("/screens/") && p.matches('/').count() == 2)
    );
}

// spec: FS-IR-17
#[test]
fn fs_ir_17_binding_shadows_input() {
    let found = Lend::new()
        .edit("lend.friends", "name: draft\n", "name: name\n")
        .check();
    let d = at_end(&found, "ir/ids/shadow", "/steps/2");
    assert_eq!(d.params.get("name").map(String::as_str), Some("name"));
}

// spec: FS-EXPR-29
#[test]
fn fs_expr_29_later_steps_see_bindings() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "expr: \"!existing.exists(f, f.name.lowerAscii() == name.trim().lowerAscii())\"",
            "expr: draft.name != \"\"",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/check/expr")),
        "expr/undeclared"
    );
}

// spec: FS-EXPR-30
#[test]
fn fs_expr_30_derived_does_not_see_derived() {
    let found = Lend::new()
        .edit("lend.friends", CAN_SAVE, "expr: canSave")
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/derived/0/expr")),
        "expr/undeclared"
    );
}

// spec: FS-EXPR-30
#[test]
fn fs_expr_30_item_variable_is_typed() {
    let found = Lend::new()
        .edit("lend.friends", "value: friend.name", "value: friend.nme")
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/value")),
        "expr/unknown-field"
    );
}

// spec: FS-EXPR-30
#[test]
fn fs_expr_30_state_is_an_enum() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            CAN_SAVE,
            "expr: state == \"typng\" && name.trim() != \"\"",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/derived/0/expr")),
        "expr/enum-value"
    );
}

// spec: FS-EXPR-32
#[test]
fn fs_expr_32_answer_is_a_constant() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "returns: timestamp(\"2027-01-04T10:00:00Z\")",
            "returns: title",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/answer/returns")),
        "expr/undeclared"
    );
}

// spec: FS-EXPR-32
#[test]
fn fs_expr_32_answer_conditions_see_inputs() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "- loan.thing == \"Ladder\"",
            "- loan.thng == \"Ladder\"",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/expect/0")),
        "expr/unknown-field"
    );
}

// spec: FS-EXPR-34
#[test]
fn fs_expr_34_empty_list_fits_any_list() {
    // Lend's list fields start at `[]`; giving a number instead is the wrong type.
    let found = Lend::new()
        .edit("lend.friends", "initial: \"[]\"", "initial: \"0\"")
        .check();
    at_end(&found, "ir/expr/type", "/initial");
}

// spec: FS-EXPR-37
#[test]
fn fs_expr_37_span_of_unknown_field() {
    let seeded = "expr: loan.thing.trim() != \"\" && size(loan.thng) <= 80";
    let lend = Lend::new().edit(
        "lend.domain",
        "expr: loan.thing.trim() != \"\" && size(loan.thing) <= 80",
        seeded,
    );
    let text = lend
        .0
        .iter()
        .find(|(p, _)| p.ends_with("lend.domain.yaml"))
        .map(|(_, t)| t.clone())
        .unwrap();
    let found = lend.check();
    let d = at_end(&found, "ir/expr/invalid", "/invariants/0/expr");
    let span = d.span.unwrap();
    assert_eq!(&text[span.start.byte..span.end.byte], "loan.thng");
    let line = text[..span.start.byte].matches('\n').count() + 1;
    assert_eq!((span.start.line, span.end.line), (line, line));
}

// spec: FS-EXPR-37
#[test]
fn fs_expr_37_escaped_scalar_spans_whole_scalar() {
    let lend = Lend::new().edit(
        "lend.friends",
        "name: name.trim()} : domain",
        "name: nme.trim()} : domain",
    );
    let text = lend
        .0
        .iter()
        .find(|(p, _)| p.ends_with("lend.friends.yaml"))
        .map(|(_, t)| t.clone())
        .unwrap();
    let found = lend.check();
    let d = at_end(&found, "ir/expr/invalid", "/let/value");
    let span = d.span.unwrap();
    let raw = &text[span.start.byte..span.end.byte];
    assert!(
        raw.starts_with("\"contact == ") && raw.ends_with('"'),
        "{raw}"
    );
}

// --- Rules already enforced by the checks of 02 and 03, each with its seed ---

// spec: FS-IR-13
#[test]
fn fs_ir_13_top_level_element_needs_an_origin() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "    origin:\n      - brief: R-1\n    input: []\n",
            "    input: []\n",
        )
        .check();
    let d = at_end(&found, "schema/required", "/useCases/0");
    assert_eq!(
        d.params
            .get("name")
            .map(String::as_str)
            .or(d.params.get("property").map(String::as_str))
            .unwrap_or("origin"),
        "origin",
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-18
#[test]
fn fs_ir_18_call_misses_an_input() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "          with:\n            loan: draft\n          as: saved\n",
            "          with: {}\n          as: saved\n",
        )
        .check();
    let d = at_end(&found, "ir/args/missing", "/call/with");
    assert_eq!(d.params.get("name").map(String::as_str), Some("loan"));
}

// spec: FS-IR-18
#[test]
fn fs_ir_18_text_arg_unknown() {
    let found = Lend::new()
        .edit("lend.loans", "                  args:\n                    friend:", "                  args:\n                    count: loan.thing\n                    friend:")
        .check();
    at_end(&found, "ir/args/unknown", "/args/count");
}

// spec: FS-IR-28
#[test]
fn fs_ir_28_error_fields_are_typed() {
    let found = Lend::new()
        .edit("lend.domain", "        description: The ID of the invariant that does not hold.\n        type: string\n", "        description: The ID of the invariant that does not hold.\n        type: Reason\n")
        .check();
    at_end(&found, "ir/type/unknown", "/errors/0/fields/0/type");
}

// spec: FS-IR-29
#[test]
fn fs_ir_29_port_needs_an_operation() {
    let found = Lend::new()
        .block("lend.loan-store", "operations", "operations: []\n")
        .check();
    assert!(
        found
            .iter()
            .any(|d| d.rule.as_str() == "schema/minItems"
                && d.pointer.as_deref() == Some("/operations")),
        "{}",
        summary(&found)
    );
}

// spec: FS-IR-30
#[test]
fn fs_ir_30_owner_party_is_closed() {
    let found = Lend::new()
        .edit("lend.loan-store", "  party: us\n", "  party: vendor\n")
        .check();
    expect(&found, "schema/enum", "/owner/party");
}

// spec: FS-IR-31
#[test]
fn fs_ir_31_postcondition_reads_result() {
    // Lend's `saveLoan` has the postcondition `result.id != ""` and checks clean; as a precondition
    // the same expression cannot read `result`.
    let found = Lend::new()
        .edit(
            "lend.loan-store",
            "    postconditions:\n      - id: hasId\n",
            "    preconditions:\n      - id: early\n        title: Early\n        description: Reads the result too early.\n        expr: result.id != \"\"\n    postconditions:\n      - id: hasId\n",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/preconditions/0/expr")),
        "expr/undeclared"
    );
}

// spec: FS-IR-36
#[test]
fn fs_ir_36_protocol_covers_operations() {
    let found = Lend::new()
        .edit(
            "lend.loan-store",
            "    - id: saveLoanAnyTime\n      title: Save a loan any time\n      description: A loan can be saved in any state.\n      from:\n        - ready\n      event: saveLoan\n      to: ready\n",
            "",
        )
        .check();
    let d = found
        .iter()
        .find(|d| {
            d.rule.as_str() == "ir/machine/total" && d.params.values().any(|v| v == "saveLoan")
        })
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    assert!(d.params.values().any(|v| v == "ready"), "{d:?}");
}

// spec: FS-IR-37
#[test]
fn fs_ir_37_unknown_capability() {
    let found = Lend::new()
        .edit(
            "lend.contacts",
            "  - capability: contacts\n",
            "  - capability: address-book\n",
        )
        .check();
    at_end(&found, "schema/enum", "/capability");
}

// spec: FS-IR-40
#[test]
fn fs_ir_40_binding_is_visible_later_only() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "          value: draft\n          type: domain.Friend\n          else: InvalidName\n",
            "          value: saved\n          type: domain.Friend\n          else: InvalidName\n",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/check/value")),
        "expr/undeclared"
    );
}

// spec: FS-IR-44
#[test]
fn fs_ir_44_assign_names_a_field() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "          assign:\n            contact: result.reference\n",
            "          assign:\n            canSave: \"true\"\n",
        )
        .check();
    at_end(&found, "ir/ref/unresolved", "/assign/canSave");
}

// spec: FS-IR-56
#[test]
fn fs_ir_56_composition_is_not_required() {
    let found = Lend::new()
        .edit(
            "lend.friends",
            "requires:\n",
            "requires:\n  - ir: lend.app\n    as: app\n    version: ^0.1.0\n",
        )
        .check();
    assert!(has(&found, "ir/link/kind"), "{}", summary(&found));
}

// spec: FS-IR-57
#[test]
fn fs_ir_57_unknown_target() {
    let found = Lend::new()
        .edit(
            "lend.app",
            "    - android\nfeatures:",
            "    - android\n    - web\nfeatures:",
        )
        .check();
    let d = found
        .iter()
        .find(|d| d.rule.as_str() == "ir/app/target")
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    assert!(d.params.values().any(|v| v == "web"), "{d:?}");
}

// spec: FS-EXPR-03
#[test]
fn fs_expr_03_alias_resolves_to_provider() {
    // `current` is a `domain.Loan`: its fields are the provider's.
    let found = Lend::new()
        .edit(
            "lend.loans",
            "date: string(current.lentOn)",
            "date: string(current.lentOnn)",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/expr/invalid", "/args/date")),
        "expr/unknown-field"
    );
}

// spec: FS-EXPR-03
#[test]
fn fs_expr_03_same_type_through_two_aliases() {
    // `lend.loans` reaches `Loan` directly (`domain`) and through the store (`store.domain`); a
    // `domain.Loan` passed to `store.saveLoan` type-checks.
    let found = Lend::new().check();
    assert!(
        !has(&found, "ir/expr/type") && !has(&found, "ir/expr/invalid"),
        "{}",
        summary(&found)
    );
}

// spec: FS-EXPR-03
#[test]
fn fs_expr_03_unknown_name() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "        type: domain.Loan\n    fields:",
            "        type: domain.Lone\n    fields:",
        )
        .check();
    at_end(&found, "ir/type/unknown", "/params/0/type");
}

// spec: FS-EXPR-04
#[test]
fn fs_expr_04_int_keys_are_refused() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "          type: optional<string>\n",
            "          type: map<int, string>\n",
        )
        .check();
    assert_eq!(
        kind(at_end(&found, "ir/type/syntax", "/type")),
        "expr/type-map-key"
    );
}

// spec: FS-EXPR-04
#[test]
fn fs_expr_04_enum_keys_are_accepted() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "          type: optional<string>\n",
            "          type: map<LoanStatus, int>\n",
        )
        .check();
    assert!(
        !has(&found, "ir/type/syntax") && !has(&found, "ir/type/unknown"),
        "{}",
        summary(&found)
    );
    let refused = Lend::new()
        .edit(
            "lend.domain",
            "          type: optional<string>\n",
            "          type: map<Friend, int>\n",
        )
        .check();
    assert_eq!(
        kind(at_end(&refused, "ir/type/syntax", "/type")),
        "expr/type-map-key"
    );
}

// spec: FS-EXPR-33
#[test]
fn fs_expr_33_check_order_does_not_matter() {
    let seeded = || {
        Lend::new().edit(
            "lend.friends",
            CAN_SAVE,
            "expr: state == \"typng\" && nme != \"\"",
        )
    };
    let exprs = |found: Vec<Diagnostic>| -> BTreeSet<String> {
        found
            .into_iter()
            .filter(|d| d.rule.as_str().starts_with("ir/expr/"))
            .map(|d| format!("{d:?}"))
            .collect()
    };
    let forward = exprs(seeded().check());
    assert!(!forward.is_empty());
    assert_eq!(forward, exprs(seeded().reversed().check()));
}

// spec: FS-IR-60
#[test]
fn fs_ir_60_purpose_in_every_language() {
    let found = Lend::new()
        .edit(
            "lend.contacts",
            "      it: Per aggiungere un amico dai tuoi contatti. Viene tenuto solo il nome.\n",
            "",
        )
        .check();
    let d = found
        .iter()
        .find(|d| d.rule.as_str() == "ir/app/purpose")
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    assert_eq!(d.file.as_deref(), Some(".sherpa/ir/lend.app.yaml"));
    assert_eq!(d.params.get("language").map(String::as_str), Some("it"));
}

// spec: FS-IR-77
#[test]
fn fs_ir_77_port_needs_its_ladder_entry() {
    let found = Lend::new().block("lend.loan-store", "ladder", "").check();
    let d = found
        .iter()
        .find(|d| d.rule.as_str() == "ir/ladder/justification")
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    assert_eq!(d.file.as_deref(), Some(".sherpa/ir/lend.loan-store.yaml"));
}

// spec: FS-IR-77
#[test]
fn fs_ir_77_every_lower_rung_has_a_reason() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "    rejected:\n      - rung: L0\n        reason: The core IR says that a screen opens, not how the change looks.\n",
            "    rejected: []\n",
        )
        .check();
    expect(&found, "ir/ladder/justification", "/ladder/0/rejected");
}

// spec: FS-IR-78
#[test]
fn fs_ir_78_undeclared_profile() {
    let found = Lend::new().block("lend.loans", "profiles", "").check();
    let d = found
        .iter()
        .find(|d| d.rule.as_str() == "ir/ladder/unknown-profile")
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    assert!(
        d.pointer
            .as_deref()
            .unwrap_or_default()
            .ends_with("/annotations/profiles/motion"),
        "{d:?}"
    );
}

fn lend_matrix(brief: &[&str]) -> sherpa_ir::trace::Matrix {
    let brief: BTreeSet<String> = brief.iter().map(|s| (*s).to_owned()).collect();
    sherpa_ir::trace::matrix(&Snapshot::from_texts(Lend::new().0), &brief)
}

// spec: FS-IR-85
#[test]
fn fs_ir_85_entry_reaches_nested_elements() {
    let m = lend_matrix(&["R-2"]);
    let paths: BTreeSet<&str> = m.entries["R-2"]
        .iter()
        .filter(|e| e.ir == "lend.loans")
        .map(|e| e.path.as_str())
        .collect();
    let snapshot = Snapshot::from_texts(Lend::new().0);
    let cases = snapshot.working["lend.loans"].data["useCases"]
        .as_array()
        .unwrap();
    let index = cases.iter().position(|u| u["id"] == "lendThing").unwrap();
    let lend = format!("/useCases/{index}");
    assert!(paths.contains(lend.as_str()), "{paths:?}");
    let steps = cases[index]["steps"].as_array().unwrap();
    assert!(steps.iter().all(|s| {
        s.as_object()
            .unwrap()
            .values()
            .all(|v| v.get("origin").is_none())
    }));
    for i in 0..steps.len() {
        let step = format!("{lend}/steps/{i}/");
        assert!(
            paths.iter().any(|p| p.starts_with(&step)),
            "step {i}: {paths:?}"
        );
    }
}

// spec: FS-IR-85
#[test]
fn fs_ir_85_uncited_entry_is_listed() {
    // No element of Lend cites R-99.
    let m = lend_matrix(&["R-1", "R-99"]);
    assert_eq!(m.uncited_entries, ["R-99"]);
}

// spec: FS-IR-85
#[test]
fn fs_ir_85_matrix_is_stable() {
    let a = sherpa_base::to_canonical_bytes(&lend_matrix(&["R-1", "R-2", "R-9"])).unwrap();
    let b = sherpa_base::to_canonical_bytes(&lend_matrix(&["R-1", "R-2", "R-9"])).unwrap();
    assert_eq!(a, b);
}

/// Lend with a parameterised hand-over: the loans' exit `openFriends` hands over `loanId`, the
/// friends' entry `main` takes `id`, and the app's link passes `with: {id: <link>}`.
fn handing_over(link: &str) -> Lend {
    let param = |id: &str| {
        format!(
            "      - id: {id}\n        title: Loan ID\n        description: The loan in view.\n        type: string\n"
        )
    };
    Lend::new()
        .edit(
            "lend.loans",
            "      from: LoanList\n      params: []\n",
            &format!("      from: LoanList\n      params:\n{}", param("loanId")),
        )
        .edit(
            "lend.friends",
            "      screen: FriendList\n      params: []\n",
            &format!("      screen: FriendList\n      params:\n{}", param("id")),
        )
        .edit(
            "lend.friends",
            "    description: The saved friends in alphabetical order.\n    origin:\n      - brief: R-7\n    fields:\n",
            &format!(
                "    description: The saved friends in alphabetical order.\n    origin:\n      - brief: R-7\n    params:\n{}    fields:\n",
                param("id")
            ),
        )
        .edit(
            "lend.app",
            "    to: friends.main\n",
            &format!("    to: friends.main\n    with:\n      id: {link}\n"),
        )
}

// spec: FS-EXPR-31
#[test]
fn fs_expr_31_link_reads_exit_params() {
    let found = handing_over("loanId").check();
    let exprs: Vec<_> = found
        .iter()
        .filter(|d| d.rule.as_str().starts_with("ir/expr/"))
        .collect();
    assert!(exprs.is_empty(), "{}", summary(&found));
    let unknown = handing_over("loanIdd").check();
    assert_eq!(
        kind(at_end(&unknown, "ir/expr/invalid", "/navigation/0/with/id")),
        "expr/undeclared"
    );
}

// spec: FS-IR-79
#[test]
fn fs_ir_79_token_must_exist() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "transition: motion.transition.listToDetail",
            "transition: motion.transition.nope",
        )
        .check();
    let d = found
        .iter()
        .find(|d| d.rule.as_str() == "ir/ladder/constraint")
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    assert_eq!(
        d.params.get("constraint").map(String::as_str),
        Some("tokenExists")
    );
    assert!(
        d.pointer
            .as_deref()
            .unwrap_or_default()
            .ends_with("/annotations/profiles/motion")
    );
}

// spec: FS-IR-79
#[test]
fn fs_ir_79_annotation_is_validated() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "transition: motion.transition.listToDetail",
            "transition: listToDetail",
        )
        .check();
    assert!(has(&found, "ir/ladder/annotation"), "{}", summary(&found));
}

// spec: FS-IR-78
#[test]
fn fs_ir_78_project_profile_wins() {
    use sherpa_ir::profile::{Source, resolve};
    let range = "^1.0.0".parse().unwrap();
    let (engine, source) = resolve(None, "motion", range).unwrap();
    assert_eq!(
        (engine.version.to_string().as_str(), source),
        ("1.0.0", Source::Engine)
    );
    let project = tempfile::tempdir().unwrap();
    let dir = project.path().join(".sherpa/profiles/motion");
    std::fs::create_dir_all(&dir).unwrap();
    let text = include_str!("../profiles/motion.yaml").replace("version: 1.0.0", "version: 1.1.0");
    std::fs::write(dir.join("profile.yaml"), text).unwrap();
    let (found, source) = resolve(Some(project.path()), "motion", range).unwrap();
    assert_eq!(
        (found.version.to_string().as_str(), source),
        ("1.1.0", Source::Project)
    );
    // Out of range, the project's is not taken.
    let (other, source) =
        resolve(Some(project.path()), "motion", "~1.0.0".parse().unwrap()).unwrap();
    assert_eq!(
        (other.version.to_string().as_str(), source),
        ("1.0.0", Source::Engine)
    );
}

// spec: FS-IR-84
#[test]
fn fs_ir_84_oversized_feature() {
    let found = Lend::new().check_within(Some(1000));
    let d = found
        .iter()
        .find(|d| {
            d.rule.as_str() == "ir/size/context"
                && d.file.as_deref() == Some(".sherpa/ir/lend.loans.yaml")
        })
        .unwrap_or_else(|| panic!("{}", summary(&found)));
    let estimate: u64 = d.params["estimate"].parse().unwrap();
    assert!(estimate > 1000, "{estimate}");
    // With room for it, nothing is reported.
    let roomy = Lend::new().check_within(Some(1_000_000));
    assert!(!has(&roomy, "ir/size/context"), "{}", summary(&roomy));
}

// spec: FS-IR-45
#[test]
fn fs_ir_45_exit_from_its_screen() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "      description: Hands over to the friends feature.\n      origin:\n        - brief: R-7\n      from: LoanList\n",
            "      description: Hands over to the friends feature.\n      origin:\n        - brief: R-7\n      from: AddLoan\n",
        )
        .check();
    assert!(has(&found, "ir/route/from"), "{}", summary(&found));
}

// spec: FS-IR-45
#[test]
fn fs_ir_45_exit_params() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "            - exit:\n                id: openFriends\n",
            "            - exit:\n                id: openFriends\n                with:\n                  who: '\"x\"'\n",
        )
        .check();
    assert!(has(&found, "ir/args/unknown"), "{}", summary(&found));
}

// spec: FS-IR-86
#[test]
fn fs_ir_86_link_must_be_covered() {
    let found = Lend::new().block("lend.app", "scenarios", "").check();
    let hit = found.iter().any(|d| {
        d.rule.as_str() == "ir/scenario/coverage" && d.params.iter().any(|(_, v)| v == "toFriends")
    });
    assert!(hit, "{}", summary(&found));
}

// spec: FS-IR-86
#[test]
fn fs_ir_86_expect_names_a_feature_screen() {
    let found = Lend::new()
        .edit(
            "lend.app",
            "screen: friends.FriendList",
            "screen: friends.Nowhere",
        )
        .check();
    assert!(has(&found, "ir/ref/unresolved"), "{}", summary(&found));
}

// spec: FS-IR-86
#[test]
fn fs_ir_86_back_only_in_journeys() {
    let found = Lend::new()
        .edit(
            "lend.loans",
            "      - send:\n          event: friendsTapped\n",
            "      - send:\n          event: friendsTapped\n      - back: {}\n",
        )
        .check();
    assert!(has(&found, "ir/scenario/back"), "{}", summary(&found));
}

fn invariant_paths(m: &sherpa_ir::trace::Matrix, entry: &str) -> Vec<String> {
    m.entries.get(entry).map_or_else(Vec::new, |els| {
        els.iter()
            .filter(|e| e.ir == "lend.domain" && e.path.contains("/invariants/"))
            .map(|e| e.path.clone())
            .collect()
    })
}

// spec: FS-IR-13
#[test]
fn fs_ir_13_guardrail_may_be_cited() {
    // Lend's `dueAfterLent` invariant cites G-4.
    let found = Lend::new().check();
    assert!(
        found
            .iter()
            .all(|d| !d.rule.as_str().starts_with("ir/origin")),
        "{}",
        summary(&found)
    );
    let m = lend_matrix(&["G-4"]);
    assert_eq!(invariant_paths(&m, "G-4"), ["/types/0/entity/invariants/2"]);
}

// spec: FS-IR-13
#[test]
fn fs_ir_13_open_question_is_not_an_origin() {
    let found = Lend::new()
        .edit(
            "lend.domain",
            "            - brief: G-4\n",
            "            - brief: Q-1\n",
        )
        .check();
    let d = found
        .iter()
        .find(|d| d.pointer.as_deref() == Some("/types/0/entity/invariants/2/origin/0/brief"))
        .unwrap_or_else(|| panic!("no diagnostic at the item: {}", summary(&found)));
    assert!(d.rule.as_str().starts_with("schema/"), "{}", d.rule);
}

// spec: FS-IR-85
#[test]
fn fs_ir_85_guardrail_reaches_its_invariant() {
    let m = lend_matrix(&["G-4"]);
    assert_ne!(invariant_paths(&m, "G-4"), Vec::<String>::new());
    assert!(!m.uncited_entries.iter().any(|e| e == "G-4"));
}
