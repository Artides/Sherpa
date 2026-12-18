//! G2, the evaluator and the shadow policy (07 FS-GATE-11…17, FS-GATE-29…39), the reviser driven
//! by G2's findings (06 FS-WRITE-18, FS-WRITE-27, FS-WRITE-30), and judges' slices
//! (11 FS-MODEL-19), on E01 at Verify with recorded answers.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

mod g2_support;
mod interview_support;
mod write_support;

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Value, json};
use sherpa_engine::gate::decide::Decision;
use sherpa_engine::gate::finding::{Finding, Severity, State};
use sherpa_engine::gate::g2::{G2, Limits, Subject};
use sherpa_engine::gate::{Gate, GateResult, Status, calibration, evaluator, policy, records};
use sherpa_engine::interview::{Act, Next, Settings, exit_of};
use sherpa_engine::write::{record, verify};
use sherpa_ir::ops::{By as OpBy, Provenance};
use sherpa_ir::project::Snapshot;
use sherpa_model::config::RoleSettings;
use sherpa_model::{Request, Role, Tier};

use g2_support::{
    by_prefix, combine, findings, guess_until_said, keyed_judge_answer, result, run_until,
    saving_patch, text, world, world_with,
};
use interview_support::{AUTHOR, World, captured, config, runner_from};
use write_support::{answerer, calls_to, e01_ir_answers};

// --- helpers ---------------------------------------------------------------------------------

/// Changes draft `ir` as the engine records a change (`by: revise`).
fn edit(w: &World, ir: &str, f: impl FnOnce(&mut Value)) {
    let mut data = record::working_data(w.root(), ir).unwrap();
    f(&mut data);
    let mut r = record::Recorder::new(w.root(), record::marks(w.root()).unwrap());
    r.apply(ir, &data, OpBy::Revise, Provenance::default())
        .unwrap();
}

/// G2 on draft `ir`, as the flow runs it.
fn g2(w: &World, ir: &str) {
    verify::verify(&w.env(), &w.flow(), ir).unwrap();
}

fn find<'a>(r: &'a GateResult, key: &str) -> &'a Finding {
    r.findings()
        .find(|f| f.key.as_str() == key)
        .unwrap_or_else(|| {
            panic!(
                "no finding {key} in {:?}",
                r.findings().map(|f| f.key.to_string()).collect::<Vec<_>>()
            )
        })
}

fn decide(w: &World, finding: &str, chose: &str, reason: Option<&str>) {
    verify::decide(
        &w.env(),
        &w.flow(),
        &Decision {
            finding: finding.into(),
            chose: chose.into(),
            reason: reason.map(str::to_owned),
            author: AUTHOR.into(),
        },
    )
    .unwrap();
}

fn with_rules(w: &World) {
    let dir = w.root().join(".sherpa/rules");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("team.yaml"),
        "rules:\n  - id: TR-1\n    statement: No words written inside a screen; every text comes from the strings list.\n",
    )
    .unwrap();
}

/// A rule finding of TR-1 on `LoanDetail`, its quote found in the file.
fn rule_break() -> Value {
    json!({"findings": [{"element": "LoanDetail", "quote": "Loan detail", "why": "A word is written inside the screen."}]})
}

fn waiting_finding(w: &World) -> sherpa_engine::gate::records::Entry {
    let st = w.status();
    let wait = st
        .waiting
        .unwrap_or_else(|| panic!("no wait: {:?}", w.status()));
    assert_eq!(wait.acts, [Act::Decide]);
    let id = wait.finding.unwrap();
    let mut subjects: Vec<String> = verify::drafts(&write_support::record(w));
    subjects.push(evaluator::subject(&w.flow()));
    subjects
        .iter()
        .filter_map(|s| records::read_findings(w.root(), Gate::G2, s).unwrap())
        .flat_map(|r| r.findings)
        .find(|e| e.id == id)
        .unwrap()
}

// --- E01: a judge finding becomes a question and closes ----------------------------------------

// spec: FS-GATE-17
// spec: FS-APP-32
#[test]
fn e01_judge_finding_becomes_a_question_and_closes() {
    let w = world(
        combine(
            guess_until_said(),
            by_prefix(vec![(
                "ir.revise:lend.loans:",
                saving_patch("g2.guess:LoanDetail"),
            )]),
        ),
        Settings::default(),
    );
    let st = run_until(&w, |_| false);
    assert_eq!(exit_of(&st), 3);
    assert_ne!(st.next, Some(Next::Stage));
    let e = waiting_finding(&w);
    assert_eq!(e.finding.key.as_str(), "g2.guess:LoanDetail");
    assert_eq!(e.finding.about, ["lend.loans"]);
    let words = sherpa_engine::gate::language::body(e.question.as_deref().unwrap());
    assert!(!words.contains("LoanDetail"), "{words}");
    // The developer answers by the element it is about: a change, in their words.
    decide(
        &w,
        e.id.to_string().as_str(),
        "change",
        Some(&keyed_judge_answer()),
    );
    let st = run_until(&w, |_| false);
    assert_eq!(st.next, Some(Next::Stage), "{st:?}");
    let revise = calls_to(&w, "ir.revise:lend.loans:");
    assert_eq!(revise.len(), 1);
    let entry = findings(&w, "lend.loans");
    let e = entry.get("g2.guess:LoanDetail").unwrap();
    assert_eq!(e.state, State::Resolved);
    let data = record::working_data(w.root(), "lend.loans").unwrap();
    assert!(data.to_string().contains("both buttons are off"));
    assert_eq!(calibration::read(w.root(), calibration::GUESSES).len(), 1);
}

// --- FS-GATE-29 ------------------------------------------------------------------------------

// spec: FS-GATE-29
#[test]
fn fs_gate_29_layers_in_order() {
    let w = world(g2_support::none(), Settings::default());
    g2(&w, "lend.loans");
    let names: Vec<String> = result(&w, "lend.loans")
        .layers
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(
        names,
        ["program", "verifier", "probe", "blind", "intent", "risk"]
    );
}

// spec: FS-GATE-29
#[test]
fn fs_gate_29_composition_skips_feature_judges() {
    let w = world(g2_support::none(), Settings::default());
    g2(&w, "lend.app");
    let names: Vec<String> = result(&w, "lend.app")
        .layers
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(names, ["program", "intent", "risk"]);
    for p in [
        "g2.fact:lend.app",
        "g2.rule:lend.app",
        "g2.coverage:lend.app",
        "g2.trace:lend.app",
        "g2.probe:lend.app",
        "g2.blind:lend.app",
    ] {
        assert_eq!(calls_to(&w, p), Vec::<String>::new());
    }
    assert_eq!(calls_to(&w, "g2.intent:lend.app").len(), 1);
}

// --- FS-GATE-30 ------------------------------------------------------------------------------

// spec: FS-GATE-30
#[test]
fn fs_gate_30_low_score_fails() {
    let settings = Settings {
        mutation_score: 1000,
        ..Settings::default()
    };
    let w = world(g2_support::none(), settings);
    edit(&w, "lend.loans", |d| {
        let s = d["scenarios"].as_array_mut().unwrap();
        s.retain(|x| x["id"] != "dueSooner" && x["id"] != "dueAtEarliest");
    });
    g2(&w, "lend.loans");
    let r = result(&w, "lend.loans");
    let program = r.layer("program").unwrap();
    assert_eq!(program.status, Status::Fail);
    assert!(
        program.findings.iter().any(|f| f
            .key
            .as_str()
            .starts_with("g2.program:ir/scenario/mutation")),
        "{:?}",
        program.findings
    );
    assert!(r.layers.iter().skip(1).all(|l| l.status == Status::NotRun));
    assert_eq!(calls_to(&w, "g2."), Vec::<String>::new());
}

// spec: FS-GATE-30
#[test]
fn fs_gate_30_unharmonised_brief_fails() {
    let w = world(g2_support::none(), Settings::default());
    let drafts: BTreeSet<String> = verify::drafts(&write_support::record(&w))
        .into_iter()
        .collect();
    let brief = w.brief();
    let out = G2 {
        root: w.root(),
        runner: &w.runner,
        ids: &w.ids,
        limits: Limits::default(),
        targets: vec!["android".into(), "ios".into()],
        keep: BTreeSet::new(),
        judges: true,
    }
    .run(&Subject {
        ir: "lend.loans",
        brief: &brief,
        brief_confirmed: false,
        drafts: &drafts,
        flow: None,
    })
    .unwrap();
    let program = out.result.layer("program").unwrap();
    assert_eq!(program.status, Status::Fail);
    assert!(
        program
            .findings
            .iter()
            .any(|f| f.key.as_str().starts_with("g2.program:gate/brief"))
    );
}

fn with_assumption(w: &World) {
    edit(w, "lend.loan-store", |d| {
        d["assumptions"] = json!([{
            "id": "notification-delivery",
            "statement": "The platform delivers a scheduled notification within a minute of its time."
        }]);
    });
}

// spec: FS-GATE-30
#[test]
fn fs_gate_30_assumption_is_asked() {
    let w = world(g2_support::none(), Settings::default());
    with_assumption(&w);
    g2(&w, "lend.loan-store");
    let r = result(&w, "lend.loan-store");
    assert_eq!(r.layer("program").unwrap().status, Status::Waits);
    let f = find(&r, "g2.assumption:lend.loan-store:1");
    assert_eq!(f.severity, Severity::Question);
    assert_eq!(f.proposed.as_deref(), Some("keep"));
    assert!(!r.is_clear());
}

// spec: FS-WRITE-18
#[test]
fn fs_write_18_assumption_becomes_a_question() {
    let w = world(g2_support::none(), Settings::default());
    with_assumption(&w);
    let st = run_until(&w, |_| false);
    assert_ne!(st.next, Some(Next::Stage));
    let e = waiting_finding(&w);
    assert_eq!(e.finding.key.as_str(), "g2.assumption:lend.loan-store:1");
}

fn without_sooner(w: &World) {
    edit(w, "lend.loans", |d| {
        let s = d["scenarios"].as_array_mut().unwrap();
        s.retain(|x| x["id"] != "dueSooner" && x["id"] != "dueAtEarliest");
    });
}

fn no_threshold() -> Settings {
    Settings {
        mutation_score: 0,
        ..Settings::default()
    }
}

// spec: FS-GATE-30
#[test]
fn fs_gate_30_proposals_are_one_question_group() {
    let w = world(g2_support::none(), no_threshold());
    without_sooner(&w);
    g2(&w, "lend.loans");
    let r = result(&w, "lend.loans");
    let groups: Vec<&Finding> = r
        .findings()
        .filter(|f| f.key.check() == "g2.proposals")
        .collect();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].key.as_str(), "g2.proposals:lend.loans");
    assert_eq!(groups[0].options, ["add", "keep"]);
    assert_eq!(groups[0].proposed.as_deref(), Some("add"));
    assert_eq!(groups[0].about, ["lend.loans"]);
}

// spec: FS-WRITE-30
#[test]
fn fs_write_30_proposals_wait_for_the_act() {
    let w = world(g2_support::none(), no_threshold());
    without_sooner(&w);
    g2(&w, "lend.loans");
    let before = record::working_data(w.root(), "lend.loans").unwrap();
    assert!(!before.to_string().contains("proposed1"));
    let hash = sherpa_ir::hash::data_hash(&before).unwrap();
    let evidence = records::read_verdict(w.root(), Gate::G2, "lend.loans", &hash)
        .unwrap()
        .unwrap()
        .program
        .unwrap();
    assert_ne!(evidence.proposals.len(), 0);
    let lines = record::log_of(w.root(), "lend.loans").lines.len();
    decide(&w, "g2.proposals:lend.loans", "add", None);
    let log = record::log_of(w.root(), "lend.loans");
    assert_eq!(log.lines.len(), lines + 1);
    assert_eq!(
        log.lines.last().unwrap().as_ref().unwrap().by,
        OpBy::Scenario
    );
    assert_eq!(calls_to(&w, "scenario."), Vec::<String>::new());
    g2(&w, "lend.loans");
    let after = records::read_verdict(
        w.root(),
        Gate::G2,
        "lend.loans",
        &sherpa_ir::hash::data_hash(&record::working_data(w.root(), "lend.loans").unwrap())
            .unwrap(),
    )
    .unwrap()
    .unwrap()
    .program
    .unwrap();
    assert!(after.survivors.len() < evidence.survivors.len());
}

// --- FS-GATE-31 ------------------------------------------------------------------------------

// spec: FS-GATE-31
#[test]
fn fs_gate_31_rule_break_blocks_with_quote() {
    let w = world_with(
        vec![("g2.rule:lend.loans:TR-1:", rule_break())],
        Settings::default(),
    );
    with_rules(&w);
    g2(&w, "lend.loans");
    let f = find(&result(&w, "lend.loans"), "g2.rule:TR-1:LoanDetail").clone();
    assert_eq!(f.severity, Severity::Blocking);
    assert!(f.verified);
}

// spec: FS-GATE-31
#[test]
fn fs_gate_31_pass_without_element_is_asked() {
    let w = world_with(
        vec![(
            "g2.coverage:lend.loans:R-13:",
            json!({"pass": ["NoSuchScreen"]}),
        )],
        Settings::default(),
    );
    g2(&w, "lend.loans");
    let f = find(&result(&w, "lend.loans"), "g2.uncovered:R-13:lend.loans").clone();
    assert_eq!(f.severity, Severity::Question);
    assert_eq!(f.proposed.as_deref(), Some("keep"));
}

// --- FS-GATE-32 ------------------------------------------------------------------------------

// spec: FS-GATE-32
#[test]
fn fs_gate_32_disagreeing_readings_block() {
    let w = world_with(
        vec![
            (
                "g2.probe:lend.loans:ios:yaml",
                json!({"predictions": [{"scenario": "lendOne", "screen": "LoanList", "state": "ready"}]}),
            ),
            (
                "g2.probe:lend.loans:ios:markdown",
                json!({"predictions": [{"scenario": "lendOne", "screen": "AddLoan", "state": "editing"}]}),
            ),
        ],
        Settings::default(),
    );
    g2(&w, "lend.loans");
    let f = find(&result(&w, "lend.loans"), "g2.ambiguous:ios:lendOne").clone();
    assert_eq!(f.severity, Severity::Blocking);
}

// spec: FS-GATE-32
// spec: FS-GATE-16
#[test]
fn fs_gate_32_every_guess_is_asked() {
    let w = world(guess_until_said(), Settings::default());
    g2(&w, "lend.loans");
    let f = find(&result(&w, "lend.loans"), "g2.guess:LoanDetail").clone();
    assert_eq!(f.severity, Severity::Question);
    assert_eq!(f.raised.to_string(), "1/4");
    decide(
        &w,
        "g2.guess:LoanDetail",
        "keep",
        Some("R-5 says both marks are final; the screen shows one at a time."),
    );
    let entries = calibration::read(w.root(), calibration::GUESSES);
    assert_eq!(entries.len(), 1);
    let counts = entries[0].counts.clone().unwrap();
    assert_eq!((counts.calls, counts.raised, counts.blocking), (4, 1, 0));
}

// --- FS-GATE-33 ------------------------------------------------------------------------------

/// `lendOne` expecting, against R-5, that the list is still loading at its end.
fn wrong_expectation() -> Value {
    let data = write_support::fixture_data("lend.loans");
    let mut s = data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "lendOne")
        .unwrap()
        .clone();
    s["id"] = json!("blindOne");
    s["origin"] = json!([{"brief": "R-5"}]);
    let steps = s["steps"].as_array_mut().unwrap();
    let last = steps
        .iter_mut()
        .rev()
        .find(|x| x.get("expect").is_some())
        .unwrap();
    last["expect"] = json!({"screen": "LoanList", "state": "editing"});
    s
}

// spec: FS-GATE-33
#[test]
fn fs_gate_33_wrong_guard_is_found() {
    let blind = wrong_expectation();
    let w = world(
        Arc::new(move |r: &Request| {
            let l = r.label.as_str();
            (l.starts_with("g2.blind:lend.loans:") && !l.ends_with("#s3"))
                .then(|| json!({"scenarios": [blind.clone()]}))
        }),
        Settings::default(),
    );
    g2(&w, "lend.loans");
    let r = result(&w, "lend.loans");
    let f = find(&r, "g2.blind:LoanList:R-5").clone();
    assert_eq!(f.severity, Severity::Question);
    assert_eq!(f.raised.to_string(), "2/3");
    assert_eq!(f.proposed.as_deref(), Some("change"));
    assert!(f.evidence.program.as_deref().unwrap().contains("step"));
}

// spec: FS-GATE-33
#[test]
fn fs_gate_33_forbidden_inputs_never_reach_the_judge() {
    let w = world(g2_support::none(), Settings::default());
    g2(&w, "lend.loans");
    let prompt = captured(w.machine.path())
        .into_iter()
        .find(|c| {
            c["label"]
                .as_str()
                .is_some_and(|l| l.starts_with("g2.blind:lend.loans:"))
        })
        .unwrap()
        .to_string();
    for word in ["guard:", "transitions:", "assign:", "effects:", "steps:"] {
        assert!(!prompt.contains(word), "the blind judge saw {word}");
    }
}

// --- FS-GATE-34 ------------------------------------------------------------------------------

// spec: FS-GATE-34
#[test]
fn fs_gate_34_verified_contradiction_blocks() {
    let w = world_with(
        vec![(
            "g2.intent:lend.loans:",
            json!({"entries": [{
                "entry": "R-5", "verdict": "contradicts", "element": "LoanList",
                "quoteBrief": "such a loan leaves the list",
                "quoteFile": "Loan detail",
                "why": "A returned loan stays in the list."
            }]}),
        )],
        Settings::default(),
    );
    g2(&w, "lend.loans");
    let f = find(&result(&w, "lend.loans"), "g2.intent:R-5:LoanList").clone();
    assert_eq!(f.severity, Severity::Blocking);
}

// spec: FS-GATE-34
#[test]
fn fs_gate_34_absent_is_a_question() {
    let w = world_with(
        vec![(
            "g2.intent:lend.loans:",
            json!({"entries": [{
                "entry": "R-13", "verdict": "absent",
                "quoteBrief": "the lend form says to add a friend first",
                "why": "Nothing says it."
            }]}),
        )],
        Settings::default(),
    );
    g2(&w, "lend.loans");
    let f = find(&result(&w, "lend.loans"), "g2.intent:R-13:lend.loans").clone();
    assert_eq!(f.severity, Severity::Question);
    assert_eq!(f.proposed.as_deref(), Some("keep"));
}

// --- FS-GATE-35 ------------------------------------------------------------------------------

// spec: FS-GATE-35
#[test]
fn fs_gate_35_store_is_reviewed() {
    let w = world(g2_support::none(), Settings::default());
    g2(&w, "lend.loan-store");
    g2(&w, "lend.reminders");
    assert_eq!(calls_to(&w, "g2.risk:lend.loan-store:").len(), 1);
    assert_eq!(
        calls_to(&w, "g2.risk:lend.reminders:"),
        Vec::<String>::new()
    );
}

// spec: FS-GATE-35
#[test]
fn fs_gate_35_out_of_scope_finding_is_asked() {
    let w = world_with(
        vec![(
            "g2.risk:lend.loan-store:",
            json!({"findings": [{
                "area": "data", "element": "domain.Loan", "quote": "Loan", "why": "The loan's friend is stored whole.", "blocking": true
            }]}),
        )],
        Settings::default(),
    );
    g2(&w, "lend.loan-store");
    let f = find(&result(&w, "lend.loan-store"), "g2.risk:data:domain.Loan").clone();
    assert_eq!(f.severity, Severity::Question);
    assert_eq!(f.about, ["lend.domain"]);
}

// --- FS-GATE-37…39 ---------------------------------------------------------------------------

// spec: FS-GATE-37
#[test]
fn fs_gate_37_context_is_clean() {
    let w = world(g2_support::none(), Settings::default());
    let st = run_until(&w, |_| false);
    assert_eq!(st.next, Some(Next::Stage));
    let prompt = captured(w.machine.path())
        .into_iter()
        .find(|c| {
            c["label"]
                .as_str()
                .is_some_and(|l| l.starts_with("gate.evaluate:"))
        })
        .unwrap()
        .to_string();
    assert!(prompt.contains(".sherpa/briefs/lend.brief.yaml"));
    for (_, ir) in write_support::FILES {
        assert!(prompt.contains(&format!(".sherpa/ir/{ir}.yaml")), "{ir}");
    }
    assert!(prompt.contains("#evidence"));
    assert!(
        !prompt.contains("g2."),
        "a finding key reached the evaluator"
    );
    assert!(
        !prompt.contains("I want a small app"),
        "a transcript turn reached the evaluator"
    );
    assert!(!prompt.contains("On the due date itself it's due."));
    assert!(!prompt.contains("ir.revise"));
}

// spec: FS-GATE-37
// spec: FS-MODEL-05
#[test]
fn fs_gate_37_same_model_is_refused() {
    let mut w = world(g2_support::none(), Settings::default());
    let mut c = config("");
    c.roles.insert(
        Role::Evaluator,
        RoleSettings {
            tier: Some(Tier::Top),
            ..RoleSettings::default()
        },
    );
    let base = answerer(e01_ir_answers());
    w.runner = runner_from(
        w.machine.path(),
        c.clone(),
        Box::new(move |r: &Request| base(r).or_else(|| g2_support::nothing(r.label.as_str()))),
    )
    .0;
    let err = g2_support::try_run(&w).unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().unwrap().as_str(), "model/evaluator-same-model");
    // A reason relaxes it, and the verdict record carries it.
    c.evaluator_reason = Some("One model is all the team may use.".into());
    let base = answerer(e01_ir_answers());
    w.runner = runner_from(
        w.machine.path(),
        c,
        Box::new(move |r: &Request| base(r).or_else(|| g2_support::nothing(r.label.as_str()))),
    )
    .0;
    let st = g2_support::try_run(&w).unwrap();
    assert_eq!(st.next, Some(Next::Stage));
    let v = records::verdicts(w.root(), Gate::G2, &evaluator::subject(&w.flow()));
    assert_eq!(
        v.last().unwrap().independence.as_deref(),
        Some("One model is all the team may use.")
    );
}

fn not_confident_r11() -> Value {
    json!({"items": [{"about": "R-11", "ir": "lend.loans", "verdict": "not-confident", "quote": "", "why": "Nothing shows the list reloading after a slow save."}], "verdict": "not-confident"})
}

// spec: FS-GATE-38
#[test]
fn fs_gate_38_not_confident_is_asked() {
    let w = world_with(
        vec![("gate.evaluate:", not_confident_r11())],
        Settings::default(),
    );
    let st = run_until(&w, |_| false);
    assert_eq!(exit_of(&st), 3);
    let e = waiting_finding(&w);
    assert_eq!(e.finding.role, Some(Role::Evaluator));
    assert_eq!(e.finding.proposed.as_deref(), Some("yes"));
    let q = e.question.unwrap();
    let words = sherpa_engine::gate::language::body(&q);
    assert!(
        words.contains("When a save takes more than 5 seconds"),
        "{words}"
    );
    assert!(!w.root().join(".sherpa/packets").exists());
}

// spec: FS-GATE-38
#[test]
fn fs_gate_38_no_goes_to_the_reviser() {
    let w = world(
        Arc::new(|r: &Request| {
            let l = r.label.as_str();
            if l.starts_with("gate.evaluate:") {
                return Some(
                    if text(r).contains("may not have been saved")
                        && text(r).contains("reload after a slow save")
                    {
                        json!({"items": [], "verdict": "confident"})
                    } else {
                        not_confident_r11()
                    },
                );
            }
            l.starts_with("ir.revise:lend.loans:").then(|| json!({
                "operations": [{"file": "lend.loans", "op": "replace", "at": "screens/LoanDetail/description", "value": "One loan, with actions to mark it returned or lost; the list will reload after a slow save."}],
                "answers": []
            }))
        }),
        Settings::default(),
    );
    run_until(&w, |_| false);
    let e = waiting_finding(&w);
    decide(
        &w,
        &e.id.to_string(),
        "no",
        Some("The list must reload after a slow save, as R-11 says."),
    );
    let st = run_until(&w, |_| false);
    let revise = captured(w.machine.path())
        .into_iter()
        .find(|c| {
            c["label"]
                .as_str()
                .is_some_and(|l| l.starts_with("ir.revise:lend.loans:"))
        })
        .unwrap()
        .to_string();
    assert!(
        revise.contains("gate.evaluator:"),
        "the reviser was not handed the finding"
    );
    assert!(revise.contains("The list must reload after a slow save"));
    assert_ne!(calls_to(&w, "g2.").len(), 0);
    let _ = st;
}

// spec: FS-GATE-39
#[test]
fn fs_gate_39_policy_is_written_and_asks() {
    let w = world(g2_support::none(), Settings::default());
    run_until(&w, |_| false);
    let irs = verify::drafts(&write_support::record(&w));
    let out = policy::run(
        w.root(),
        &w.flow(),
        &w.brief(),
        &irs,
        &Limits::default(),
        &w.ids,
    )
    .unwrap();
    let store = out.iter().find(|p| p.ir == "lend.loan-store").unwrap();
    assert_eq!(store.conditions["P6"], policy::Holds::Fails);
    assert!(
        w.root()
            .join(policy::path("lend.loan-store", &store.version))
            .exists()
    );
    let asked = evaluator::open(w.root(), &w.flow()).unwrap();
    let about_store: Vec<_> = asked
        .iter()
        .filter(|e| {
            e.finding
                .key
                .as_str()
                .starts_with("gate.policy:lend.loan-store:")
        })
        .collect();
    assert_eq!(
        about_store.len(),
        1,
        "{:?}",
        asked
            .iter()
            .map(|e| e.finding.key.to_string())
            .collect::<Vec<_>>()
    );
}

// spec: FS-GATE-39
#[test]
fn fs_gate_39_policy_reads_no_machine_file() {
    let w = world(g2_support::none(), Settings::default());
    run_until(&w, |_| false);
    let first = policy::compute(w.root(), "lend.loan-store", &Limits::default()).unwrap();
    let clone = interview_support::clone(w.root());
    let second = policy::compute(clone.path(), "lend.loan-store", &Limits::default()).unwrap();
    assert_eq!(first, second);
}

// --- Shared rules, on G2 -----------------------------------------------------------------------

/// A reviser that rejects TR-1's finding with a quote of the draft.
fn rejects() -> Value {
    json!({"answers": [{"finding": "g2.rule:TR-1:LoanDetail", "answer": "reject", "quote": "Loan detail"}]})
}

// spec: FS-GATE-11
#[test]
fn fs_gate_11_spent_rounds_ask_a_person() {
    let settings = Settings {
        finding_rounds: 2,
        ..Settings::default()
    };
    let w = world_with(
        vec![
            ("g2.rule:lend.loans:TR-1:", rule_break()),
            ("ir.revise:lend.loans:", rejects()),
        ],
        settings,
    );
    with_rules(&w);
    let st = run_until(&w, |_| false);
    assert_eq!(exit_of(&st), 3);
    assert_eq!(calls_to(&w, "ir.revise:lend.loans:").len(), 2);
    let e = waiting_finding(&w);
    assert_eq!(e.finding.key.as_str(), "g2.rule:TR-1:LoanDetail");
    assert_eq!(e.finding.severity, Severity::Question);
    assert_eq!(e.finding.proposed.as_deref(), Some("change"));
    let q = e.question.unwrap();
    assert!(
        q.contains("- reviser: reject") && q.contains("quote of lend.loans"),
        "{q}"
    );
}

// spec: FS-GATE-11
#[test]
fn fs_gate_11_fixed_finding_is_resolved() {
    let w = world(
        Arc::new(|r: &Request| {
            let l = r.label.as_str();
            if l.starts_with("g2.rule:lend.loans:TR-1:") {
                return Some(if text(r).contains("Loan, in full") {
                    json!({})
                } else {
                    rule_break()
                });
            }
            l.starts_with("ir.revise:lend.loans:").then(|| json!({
                "operations": [{"file": "lend.loans", "op": "replace", "at": "screens/LoanDetail/title", "value": "Loan, in full"}],
                "answers": [{"finding": "g2.rule:TR-1:LoanDetail", "answer": "patch"}]
            }))
        }),
        Settings::default(),
    );
    with_rules(&w);
    let st = run_until(&w, |_| false);
    assert_eq!(st.next, Some(Next::Stage), "{st:?}");
    let e = findings(&w, "lend.loans");
    assert_eq!(
        e.get("g2.rule:TR-1:LoanDetail").unwrap().state,
        State::Resolved
    );
}

// spec: FS-GATE-12
#[test]
fn fs_gate_12_third_review_asks() {
    let settings = Settings {
        finding_rounds: 10,
        ..Settings::default()
    };
    let w = world(
        Arc::new(|r: &Request| {
            let l = r.label.as_str();
            if l.starts_with("g2.rule:lend.loan-store:TR-1:") {
                return Some(
                    json!({"findings": [{"element": "listLoans", "quote": "listLoans", "why": "A word is written."}]}),
                );
            }
            l.starts_with("ir.revise:lend.loan-store:").then(|| {
                let round = l.rsplit(':').next().unwrap();
                json!({
                    "operations": [{"file": "lend.loan-store", "op": "replace", "at": "description", "value": format!("Stores loans and friends, take {round}.")}],
                    "answers": [{"finding": "g2.rule:TR-1:listLoans", "answer": "patch"}]
                })
            })
        }),
        settings,
    );
    with_rules(&w);
    let st = run_until(&w, |_| false);
    assert_eq!(exit_of(&st), 3);
    let e = waiting_finding(&w);
    assert_eq!(e.finding.key.as_str(), "g2.rule:TR-1:listLoans");
    let rec = findings(&w, "lend.loan-store");
    let version = Snapshot::read(w.root()).unwrap().working["lend.loan-store"]
        .ir
        .header()
        .version
        .to_string();
    assert_eq!(rec.reviews_of(&version), 3);
    // The count survives a clone without machine files (fs_gate_12_counts_survive_a_clone).
    let clone = interview_support::clone(w.root());
    let cloned = records::read_findings(clone.path(), Gate::G2, "lend.loan-store")
        .unwrap()
        .unwrap();
    assert_eq!(cloned.reviews_of(&version), 3);
}

// spec: FS-GATE-13
#[test]
fn fs_gate_13_question_about_required_file() {
    let w = world_with(
        vec![(
            "g2.rule:lend.loans:TR-1:",
            json!({"findings": [{"element": "store.listLoans", "quote": "not in the file", "why": "The store's operation name is a word."}]}),
        )],
        Settings::default(),
    );
    with_rules(&w);
    g2(&w, "lend.loans");
    let f = find(&result(&w, "lend.loans"), "g2.rule:TR-1:store.listLoans").clone();
    assert_eq!(f.severity, Severity::Question);
    assert_eq!(f.about, ["lend.loan-store"]);
}

// spec: FS-GATE-13
#[test]
fn fs_gate_13_proposed_follows_evidence() {
    let w = world_with(
        vec![(
            "g2.rule:lend.loans:TR-1:",
            json!({"findings": [
                {"element": "LoanDetail", "quote": "Loan detail", "why": "Verified."},
                {"element": "LoanList", "quote": "words nobody wrote", "why": "Unverified."}
            ]}),
        )],
        Settings::default(),
    );
    with_rules(&w);
    g2(&w, "lend.loans");
    let r = result(&w, "lend.loans");
    assert_eq!(
        find(&r, "g2.rule:TR-1:LoanDetail").proposed.as_deref(),
        Some("change")
    );
    assert_eq!(
        find(&r, "g2.rule:TR-1:LoanList").proposed.as_deref(),
        Some("keep")
    );
}

// spec: FS-GATE-13
#[test]
fn fs_gate_13_time_never_answers() {
    let w = world(guess_until_said(), Settings::default());
    run_until(&w, |_| false);
    let before = waiting_finding(&w).id;
    // The test clock spans one day: a day of silence answers nothing either.
    w.clock.turn(60 * 14);
    let (_, st) = sherpa_engine::interview::next(&w.env(), &w.flow()).unwrap();
    assert_eq!(exit_of(&st), 3);
    assert_eq!(waiting_finding(&w).id, before);
}

// spec: FS-GATE-14
#[test]
fn fs_gate_14_keep_holds_on_same_element() {
    let w = world(guess_until_said(), Settings::default());
    g2(&w, "lend.loans");
    decide(
        &w,
        "g2.guess:LoanDetail",
        "keep",
        Some(&keyed_judge_answer()),
    );
    edit(&w, "lend.loans", |d| {
        d["screens"][0]["description"] = json!("The loans, newest first.");
    });
    g2(&w, "lend.loans");
    let e = findings(&w, "lend.loans");
    assert_eq!(e.get("g2.guess:LoanDetail").unwrap().state, State::Kept);
    assert!(
        result(&w, "lend.loans")
            .findings()
            .all(|f| !f.is_open_question())
    );
}

// spec: FS-GATE-14
#[test]
fn fs_gate_14_changed_element_asks_again() {
    let w = world(guess_until_said(), Settings::default());
    g2(&w, "lend.loans");
    decide(
        &w,
        "g2.guess:LoanDetail",
        "keep",
        Some(&keyed_judge_answer()),
    );
    edit(&w, "lend.loans", |d| {
        let screens = d["screens"].as_array_mut().unwrap();
        let detail = screens
            .iter_mut()
            .find(|s| s["id"] == "LoanDetail")
            .unwrap();
        detail["machine"]["states"][1]["description"] =
            json!("The change is being stored, slowly.");
    });
    g2(&w, "lend.loans");
    let e = findings(&w, "lend.loans");
    assert_eq!(e.get("g2.guess:LoanDetail").unwrap().state, State::Asked);
}

// spec: FS-GATE-14
#[test]
fn fs_gate_14_change_not_made_blocks() {
    let w = world(
        combine(
            guess_until_said(),
            by_prefix(vec![(
                "ir.revise:lend.loans:",
                json!({"answers": [{"finding": "g2.guess:LoanDetail", "answer": "reject", "quote": "Loan detail"}]}),
            )]),
        ),
        Settings::default(),
    );
    g2(&w, "lend.loans");
    decide(
        &w,
        "g2.guess:LoanDetail",
        "change",
        Some(&keyed_judge_answer()),
    );
    verify::revise_step(&w.env(), &w.flow(), "lend.loans").unwrap();
    let f = find(&result(&w, "lend.loans"), "g2.guess:LoanDetail").clone();
    assert_eq!(f.severity, Severity::Blocking);
    assert_eq!(f.evidence.program.as_deref(), Some("gate/asked-change"));
}

// spec: FS-GATE-15
#[test]
fn fs_gate_15_brief_only_question_opens_clarify() {
    let w = world_with(
        vec![(
            "g2.coverage:lend.loans:R-14:",
            json!({"findings": [{"element": "", "why": "Nothing keeps two friends apart by name."}]}),
        )],
        Settings::default(),
    );
    edit(&w, "lend.loans", |d| {
        d["screens"][0]["origin"]
            .as_array_mut()
            .unwrap()
            .push(json!({"brief": "R-14"}));
    });
    g2(&w, "lend.loans");
    let e = findings(&w, "lend.loans");
    let entry = e.get("g2.uncovered:R-14:lend.loans").unwrap();
    assert_eq!(entry.finding.about, ["R-14"]);
    let link = entry.routed.clone().unwrap();
    let l = w.link(link.n);
    assert_eq!(l.kind, sherpa_brief::model::LinkKind::Clarify);
    assert_eq!(l.turns[0].as_question().unwrap().about, ["R-14"]);
    assert_eq!(l.turns[0].by, sherpa_brief::model::By::Judge);
}

// spec: FS-GATE-16
#[test]
fn fs_gate_16_answer_is_appended() {
    let w = world_with(
        vec![(
            "g2.intent:lend.loans:",
            json!({"entries": [{
                "entry": "R-13", "verdict": "absent", "quoteBrief": "the lend form says to add a friend first", "why": "Nothing says it."
            }]}),
        )],
        Settings::default(),
    );
    std::fs::create_dir_all(w.root().join(calibration::DIR)).unwrap();
    std::fs::write(w.root().join(calibration::FINDINGS), "- gate: G2\n  check: g2.old\n  key: g2.old:x\n  elementHash: sha256:0000000000000000000000000000000000000000000000000000000000000000\n  raised: 1/1\n  verified: false\n  answer: keep\n  author: someone\n  id: A-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f\n").unwrap();
    let before = std::fs::read_to_string(w.root().join(calibration::FINDINGS)).unwrap();
    g2(&w, "lend.loans");
    decide(
        &w,
        "g2.intent:R-13:lend.loans",
        "keep",
        Some("R-13 is the friends screen's, not this one's."),
    );
    let after = std::fs::read_to_string(w.root().join(calibration::FINDINGS)).unwrap();
    assert!(after.starts_with(&before));
    let entries = calibration::read(w.root(), calibration::FINDINGS);
    let last = entries.last().unwrap();
    assert_eq!(last.key, "g2.intent:R-13:lend.loans");
    assert_eq!(last.role.as_deref(), Some("intentJudge"));
    assert_eq!(last.tier.as_deref(), Some("balanced"));
    assert_eq!(last.model.as_deref(), Some("m-mid"));
    assert_eq!(last.proposed.as_deref(), Some("keep"));
    assert_eq!(last.answer, "keep");
}

// spec: FS-GATE-17
#[test]
fn fs_gate_17_questions_are_grouped() {
    let w = world_with(
        vec![(
            "g2.rule:lend.loans:TR-1:",
            json!({"findings": [
                {"element": "LoanList", "quote": "words nobody wrote", "why": "Unverified."},
                {"element": "store.listLoans", "quote": "words nobody wrote", "why": "Unverified."}
            ]}),
        )],
        Settings::default(),
    );
    with_rules(&w);
    g2(&w, "lend.loans");
    let groups =
        sherpa_engine::gate::g2::open_questions(w.root(), &["lend.loans".to_owned()]).unwrap();
    let files: Vec<&str> = groups.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(files, ["lend.loan-store", "lend.loans"]);
}

// --- FS-WRITE-27, gate-driven ------------------------------------------------------------------

// spec: FS-WRITE-27
// spec: FS-WRITE-23
#[test]
fn fs_write_27_reviser_bound_waits() {
    let w = world(
        Arc::new(|r: &Request| {
            let l = r.label.as_str();
            if l.starts_with("g2.rule:lend.loans:TR-1:") {
                return Some(rule_break());
            }
            l.starts_with("ir.revise:lend.loans:").then(|| {
                let round = l.rsplit(':').next().unwrap();
                json!({
                    "operations": [{"file": "lend.loans", "op": "replace", "at": "screens/LoanList/description", "value": format!("The loans, take {round}.")}],
                    "answers": [{"finding": "g2.rule:TR-1:LoanDetail", "answer": "patch"}]
                })
            })
        }),
        Settings {
            g2_reviews: 10,
            ..Settings::default()
        },
    );
    with_rules(&w);
    let st = run_until(&w, |_| false);
    assert_eq!(exit_of(&st), 3);
    assert_eq!(calls_to(&w, "ir.revise:lend.loans:").len(), 3);
    let why = st.waiting.unwrap().why;
    assert!(
        why.contains("findingRounds") && why.contains("lend.loans"),
        "{why}"
    );
}

// --- FS-MODEL-19 ---------------------------------------------------------------------------------

// spec: FS-MODEL-19
// spec: FS-WRITE-34
#[test]
fn fs_model_19_unrelated_edit_keeps_the_cache() {
    let w = world(g2_support::none(), Settings::default());
    g2(&w, "lend.loans");
    let first = calls_to(&w, "g2.trace:lend.loans:").len();
    edit(&w, "lend.loans", |d| {
        let screens = d["screens"].as_array_mut().unwrap();
        let detail = screens
            .iter_mut()
            .find(|s| s["id"] == "LoanDetail")
            .unwrap();
        detail["machine"]["states"][1]["description"] =
            json!("The change is being stored, slowly.");
    });
    g2(&w, "lend.loans");
    let again: Vec<String> = calls_to(&w, "g2.trace:lend.loans:")
        .into_iter()
        .skip(first)
        .collect();
    assert!(
        again
            .iter()
            .any(|l| l.starts_with("g2.trace:lend.loans:LoanDetail:")),
        "{again:?}"
    );
    assert!(
        again
            .iter()
            .all(|l| !l.starts_with("g2.trace:lend.loans:AddLoan:")),
        "{again:?}"
    );
}

// spec: FS-MODEL-19
#[test]
fn fs_model_19_referenced_change_invalidates() {
    let w = world(g2_support::none(), Settings::default());
    g2(&w, "lend.loans");
    let first = calls_to(&w, "g2.trace:lend.loans:").len();
    edit(&w, "lend.domain", |d| {
        let types = d["types"].as_array_mut().unwrap();
        let loan = types
            .iter_mut()
            .find(|t| t["entity"]["id"] == "Loan")
            .unwrap();
        loan["entity"]["description"] = json!("A thing lent to a friend, until it comes back.");
    });
    g2(&w, "lend.loans");
    let again: Vec<String> = calls_to(&w, "g2.trace:lend.loans:")
        .into_iter()
        .skip(first)
        .collect();
    assert!(
        again
            .iter()
            .any(|l| l.starts_with("g2.trace:lend.loans:LoanDetail:")),
        "{again:?}"
    );
}

// --- 08 FS-FLOW-24, FS-FLOW-25: the proposals packet and its act -----------------------------

use sherpa_engine::flow::survivors::{self, Accept, ScenariosAct};

/// `lend.loans` without the scenarios that tell apart the due-date choice and the give-back
/// error: two proposals, the first killing six survivors and the second one.
fn two_proposals(w: &World) {
    edit(w, "lend.loans", |d| {
        let s = d["scenarios"].as_array_mut().unwrap();
        s.retain(|x| {
            !["dueSooner", "dueAtEarliest", "retryLoans", "closedTwice"]
                .contains(&x["id"].as_str().unwrap_or_default())
        });
    });
    g2(w, "lend.loans");
}

fn packet(w: &World) -> Option<survivors::Packet> {
    survivors::packet(w.root(), "lend.loans").unwrap()
}

fn act(packet: &survivors::Packet) -> ScenariosAct {
    ScenariosAct {
        ir: "lend.loans".into(),
        packet: packet.hash,
        accept: Accept::These(Vec::new()),
        names: std::collections::BTreeMap::new(),
        equivalent: std::collections::BTreeMap::new(),
        change: None,
        author: AUTHOR.into(),
    }
}

fn scenario_ids(w: &World) -> Vec<String> {
    record::working_data(w.root(), "lend.loans").unwrap()["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_owned())
        .collect()
}

// spec: FS-FLOW-24
#[test]
fn fs_flow_24_group_is_ranked_and_one_act() {
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    // The flow waits for the act on the file's packet.
    let wait = run_until(&w, |_| false).waiting.unwrap();
    assert_eq!(wait.acts, [Act::AcceptScenarios, Act::Decide], "{wait:?}");
    assert_eq!(wait.packet, Some(p.hash));
    // Most survivors killed first.
    let kills: Vec<usize> = p.evidence.proposals.iter().map(|x| x.kills.len()).collect();
    assert_eq!(kills, [6, 1]);
    let lines = record::log_of(w.root(), "lend.loans").lines.len();
    let mut a = act(&p);
    a.accept = Accept::All;
    survivors::accept_scenarios(&w.env(), &w.flow(), &a).unwrap();
    let log = record::log_of(w.root(), "lend.loans");
    assert_eq!(log.lines.len(), lines + 1);
    assert_eq!(
        log.lines.last().unwrap().as_ref().unwrap().by,
        OpBy::Scenario
    );
    assert!(scenario_ids(&w).contains(&"proposed1".to_owned()));
    assert!(scenario_ids(&w).contains(&"proposed2".to_owned()));
    assert_eq!(calls_to(&w, "scenario."), Vec::<String>::new());
    g2(&w, "lend.loans");
    assert_eq!(packet(&w), None);
    let r = result(&w, "lend.loans");
    assert_eq!(r.layer("program").unwrap().status, Status::Pass, "{r:?}");
}

// spec: FS-FLOW-24
#[test]
fn fs_flow_24_part_of_the_group_leaves_the_rest_open() {
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    let lines = record::log_of(w.root(), "lend.loans").lines.len();
    let mut a = act(&p);
    a.accept = Accept::These(vec!["proposed2".into()]);
    a.names.insert(
        "proposed2".into(),
        ("giveBackFails".into(), "Giving back fails".into()),
    );
    survivors::accept_scenarios(&w.env(), &w.flow(), &a).unwrap();
    assert_eq!(
        record::log_of(w.root(), "lend.loans").lines.len(),
        lines + 1
    );
    let ids = scenario_ids(&w);
    assert!(ids.contains(&"giveBackFails".to_owned()), "{ids:?}");
    assert!(!ids.iter().any(|i| i.starts_with("proposed")), "{ids:?}");
    // Verify still blocks, and a new packet holds the proposal not taken.
    g2(&w, "lend.loans");
    let r = result(&w, "lend.loans");
    assert_ne!(r.layer("program").unwrap().status, Status::Pass);
    let again = packet(&w).unwrap();
    assert_ne!(again.hash, p.hash);
    assert_eq!(again.evidence.proposals.len(), 1);
    assert_eq!(again.evidence.proposals[0].kills.len(), 6);
    assert_eq!(
        run_until(&w, |_| false).waiting.unwrap().acts,
        [Act::AcceptScenarios, Act::Decide]
    );
}

// spec: FS-FLOW-24
#[test]
fn fs_flow_24_empty_act_is_refused() {
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    let before = record::working_data(w.root(), "lend.loans").unwrap();
    let e = survivors::accept_scenarios(&w.env(), &w.flow(), &act(&p)).unwrap_err();
    assert_eq!(e.exit(), 2);
    assert_eq!(e.rule().as_deref(), Some("flow/empty-act"));
    assert_eq!(
        record::working_data(w.root(), "lend.loans").unwrap(),
        before
    );
    // A packet the person did not read is not the one waiting.
    let mut stale = act(&p);
    stale.accept = Accept::All;
    stale.packet = sherpa_base::Hash::of_bytes(b"another packet");
    let e = survivors::accept_scenarios(&w.env(), &w.flow(), &stale).unwrap_err();
    assert_eq!(e.exit(), 5);
    assert_eq!(
        record::working_data(w.root(), "lend.loans").unwrap(),
        before
    );
}

// spec: FS-FLOW-25
#[test]
fn fs_flow_25_declaration_is_recorded_with_its_person_and_packet() {
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    let mut a = act(&p);
    a.equivalent.insert(
        "swapError:returnLoan.giveBack".into(),
        "Both errors read the same to a person.".into(),
    );
    survivors::accept_scenarios(&w.env(), &w.flow(), &a).unwrap();
    let declared = sherpa_engine::gate::mutants::read(w.root(), "lend.loans").unwrap();
    assert_eq!(declared.len(), 1);
    let d = &declared[0];
    assert_eq!(d.mutant, "swapError:returnLoan.giveBack");
    assert_eq!(d.by, AUTHOR);
    assert_eq!(d.packet, p.hash);
    let version = record::working_data(w.root(), "lend.loans").unwrap()["version"].clone();
    assert_eq!(json!(d.version), version);
    assert!(
        w.root()
            .join(sherpa_engine::gate::mutants::path("lend.loans"))
            .is_file()
    );
}

// spec: FS-FLOW-25
#[test]
fn fs_flow_25_refuted_declaration_keeps_blocking() {
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    let mut a = act(&p);
    a.equivalent.insert(
        "swapError:returnLoan.giveBack".into(),
        "Both errors read the same to a person.".into(),
    );
    survivors::accept_scenarios(&w.env(), &w.flow(), &a).unwrap();
    g2(&w, "lend.loans");
    // A walk tells the mutant apart: it stays a survivor, Verify still blocks, and the new
    // packet names the walk.
    let again = packet(&w).unwrap();
    assert_ne!(again.hash, p.hash);
    let refuted = &again.evidence.refuted;
    assert_eq!(refuted.len(), 1, "{refuted:?}");
    assert_eq!(refuted[0].mutant, "swapError:returnLoan.giveBack");
    assert_ne!(refuted[0].walk, "");
    assert!(
        again
            .evidence
            .survivors
            .contains(&"swapError:returnLoan.giveBack".to_owned())
    );
    let r = result(&w, "lend.loans");
    assert_ne!(r.layer("program").unwrap().status, Status::Pass);
    assert_eq!(
        run_until(&w, |_| false).waiting.unwrap().acts,
        [Act::AcceptScenarios, Act::Decide]
    );
}

// spec: FS-FLOW-25
#[test]
fn fs_flow_25_declaration_needs_a_reason() {
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    let mut a = act(&p);
    a.equivalent
        .insert("swapError:returnLoan.giveBack".into(), "  ".into());
    let e = survivors::accept_scenarios(&w.env(), &w.flow(), &a).unwrap_err();
    assert_eq!(e.exit(), 5);
    assert_eq!(e.rule().as_deref(), Some("mutant/reason"));
    assert_eq!(
        sherpa_engine::gate::mutants::read(w.root(), "lend.loans").unwrap(),
        []
    );
}

// spec: FS-FLOW-24
#[test]
fn fs_flow_24_change_goes_to_the_reviser() {
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    let mut a = act(&p);
    a.change = Some("Choosing a sooner due date is not part of this app.".into());
    survivors::accept_scenarios(&w.env(), &w.flow(), &a).unwrap();
    let e = records::read_findings(w.root(), Gate::G2, "lend.loans")
        .unwrap()
        .unwrap()
        .findings
        .into_iter()
        .find(|e| e.finding.key.as_str() == "g2.proposals:lend.loans")
        .unwrap();
    assert_eq!(e.state, State::ToChange);
    assert_eq!(
        e.answers.last().unwrap().reason.as_deref(),
        Some("Choosing a sooner due date is not part of this app.")
    );
    let st = run_until(&w, |st| matches!(st.next, Some(Next::Revise { .. })));
    assert_eq!(
        st.next,
        Some(Next::Revise {
            ir: "lend.loans".into()
        })
    );
}

// --- FS-FLOW-22, FS-FLOW-27: the flow's waits before the green light --------------------------

// spec: FS-FLOW-22
#[test]
fn fs_flow_22_reviser_bound_ends_in_a_wait() {
    let w = world(
        Arc::new(|r: &Request| {
            let l = r.label.as_str();
            if l.starts_with("g2.rule:lend.loans:TR-1:") {
                return Some(rule_break());
            }
            l.starts_with("ir.revise:lend.loans:").then(|| {
                let round = l.rsplit(':').next().unwrap();
                json!({
                    "operations": [{"file": "lend.loans", "op": "replace", "at": "screens/LoanList/description", "value": format!("The loans, take {round}.")}],
                    "answers": [{"finding": "g2.rule:TR-1:LoanDetail", "answer": "patch"}]
                })
            })
        }),
        Settings {
            g2_reviews: 10,
            ..Settings::default()
        },
    );
    with_rules(&w);
    let st = run_until(&w, |_| false);
    // The bound ends in a wait for a person, never in a failure: the flow is still open.
    assert_eq!(exit_of(&st), 3);
    assert!(st.next.is_none());
    let flow = write_support::record(&w);
    assert_eq!(flow.state, sherpa_engine::flow::State::Open);
    let waiting = st.waiting.unwrap();
    assert!(
        waiting.why.contains("findingRounds") && waiting.why.contains("lend.loans"),
        "{}",
        waiting.why
    );
    // The blocking diagnostic is the one question waiting, in words, about the draft.
    assert_eq!(waiting.acts, [Act::Decide]);
    assert_eq!(waiting.list.len(), 1, "{waiting:?}");
    let q = &waiting.list[0];
    assert_eq!(Some(q.id.clone()), waiting.finding.map(|f| f.to_string()));
    assert!(
        q.question.contains("A word is written inside the screen."),
        "{q:?}"
    );
    assert_eq!(q.about, ["lend.loans"]);
    assert_eq!(calls_to(&w, "ir.revise:lend.loans:").len(), 3);
}

// spec: FS-FLOW-27
#[test]
fn fs_flow_27_evaluator_question_waits() {
    let w = world_with(
        vec![("gate.evaluate:", not_confident_r11())],
        Settings::default(),
    );
    let st = run_until(&w, |_| false);
    assert_eq!(exit_of(&st), 3);
    let waiting = st.waiting.unwrap();
    assert_eq!(waiting.acts, [Act::Decide]);
    let asked: Vec<_> = waiting
        .list
        .iter()
        .filter(|q| q.by == "evaluator")
        .collect();
    assert_eq!(asked.len(), 1, "{:?}", waiting.list);
    assert_eq!(asked[0].proposed.as_deref(), Some("yes"));
    assert!(
        asked[0].question.contains("could not confirm"),
        "{:?}",
        asked[0]
    );
    // No packet waits.
    assert!(waiting.packet.is_none());
    assert_eq!(write_support::record(&w).staged.len(), 0);
}

// spec: FS-FLOW-27
#[test]
fn fs_flow_27_no_returns_to_the_reviser() {
    let w = world(
        Arc::new(|r: &Request| {
            let l = r.label.as_str();
            if l.starts_with("gate.evaluate:") {
                return Some(if text(r).contains("reload after a slow save") {
                    json!({"items": [], "verdict": "confident"})
                } else {
                    not_confident_r11()
                });
            }
            l.starts_with("ir.revise:lend.loans:").then(|| json!({
                "operations": [{"file": "lend.loans", "op": "replace", "at": "screens/LoanDetail/description", "value": "One loan, with actions to mark it returned or lost; the list will reload after a slow save."}],
                "answers": []
            }))
        }),
        Settings::default(),
    );
    run_until(&w, |_| false);
    let e = waiting_finding(&w);
    decide(
        &w,
        &e.id.to_string(),
        "no",
        Some("The list must reload after a slow save, as R-11 says."),
    );
    let st = run_until(&w, |_| false);
    // The reviser ran on the upheld finding, then Verify, before any packet.
    let labels: Vec<String> = captured(w.machine.path())
        .into_iter()
        .filter_map(|c| c["label"].as_str().map(str::to_owned))
        .collect();
    let revise = labels
        .iter()
        .position(|l| l.starts_with("ir.revise:lend.loans:"))
        .unwrap();
    assert!(
        labels[revise..].iter().any(|l| l.starts_with("g2.")),
        "no Verify after the reviser: {labels:?}"
    );
    assert_eq!(write_support::record(&w).staged.len(), 0);
    assert_eq!(st.next, Some(Next::Stage), "{st:?}");
}

// spec: FS-FLOW-65, FS-FLOW-24, FS-FLOW-25
#[test]
fn fs_flow_65_kill_at_every_failpoint_accept_scenarios() {
    // The act with a declaration and a taken proposal, given again after each stop as a client
    // would after a crash, ends as the act given once.
    let act_on = |p: &survivors::Packet| {
        let mut a = act(p);
        a.accept = Accept::These(vec!["proposed1".into()]);
        a.equivalent.insert(
            "swapError:returnLoan.giveBack".into(),
            "Both errors read the same to a person.".into(),
        );
        a
    };
    let reference = world(g2_support::none(), no_threshold());
    two_proposals(&reference);
    let first = packet(&reference).unwrap();
    survivors::accept_scenarios(&reference.env(), &reference.flow(), &act_on(&first)).unwrap();
    let w = world(g2_support::none(), no_threshold());
    two_proposals(&w);
    let p = packet(&w).unwrap();
    assert_eq!(p.hash, first.hash);
    w.kill.every_site();
    let mut done = false;
    for _ in 0..50 {
        match survivors::accept_scenarios(&w.env(), &w.flow(), &act_on(&p)) {
            Ok(_) => {
                done = true;
                break;
            }
            Err(sherpa_engine::interview::InterviewError::Killed(_)) => {}
            Err(e) => panic!("{e:?}"),
        }
    }
    w.kill.off();
    assert!(done, "the act never ended");
    let stopped: Vec<String> = w.kill.stopped().into_iter().map(|(p, _)| p).collect();
    assert!(
        stopped.iter().any(|p| p == "scenarios.declared"),
        "{stopped:?}"
    );
    assert_eq!(scenario_ids(&w), scenario_ids(&reference));
    assert_eq!(
        record::log_of(w.root(), "lend.loans").lines.len(),
        record::log_of(reference.root(), "lend.loans").lines.len()
    );
    let declared = |x: &World| {
        sherpa_engine::gate::mutants::read(x.root(), "lend.loans")
            .unwrap()
            .into_iter()
            .map(|d| (d.mutant, d.by, d.packet))
            .collect::<Vec<_>>()
    };
    assert_eq!(declared(&w), declared(&reference));
}
