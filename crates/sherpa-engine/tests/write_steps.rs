//! The IR writer's steps one rule at a time (06 FS-WRITE-04…30, FS-WRITE-34): the program filter,
//! the merge of unknown answers, refusals, repair and the bound, the reviser, the scenario writer
//! and slices, on E01's stages with recorded answers.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

mod interview_support;
mod write_support;

use std::sync::OnceLock;

use serde_json::{Value, json};
use sherpa_brief::model::{By, LinkKind};
use sherpa_engine::interview::{Next, Ran, Settings, next};
use sherpa_engine::write::revise::{Handed, RevOp, apply_all, round, rounds};
use sherpa_engine::write::{self, questions, record, scenarios, slice, sources};
use sherpa_ir::Kind;
use sherpa_ir::ops::By as OpBy;
use sherpa_ir::project::Snapshot;
use sherpa_testkit::authored::Authored;

use interview_support::{AUTHOR, captured};
use write_support::{
    Stage, at_clarify, at_domain, at_verify, calls_to, extend_ask, from_stage, r3_ask, readied,
    stage, writer_answer, writer_data,
};

fn at_preflight(st: &sherpa_engine::interview::Status) -> bool {
    st.next == Some(Next::Clarify)
}

static CONFIRMED: OnceLock<Stage> = OnceLock::new();
static DOMAIN: OnceLock<Stage> = OnceLock::new();
static VERIFY: OnceLock<Stage> = OnceLock::new();

fn confirmed() -> &'static Stage {
    CONFIRMED.get_or_init(|| stage(at_preflight))
}
fn domain() -> &'static Stage {
    DOMAIN.get_or_init(|| stage(at_domain))
}
fn verify() -> &'static Stage {
    VERIFY.get_or_init(|| stage(at_verify))
}

fn preflight_label() -> String {
    format!(
        "ir.write.clarify:lend:{}",
        readied().hash().unwrap().short(8)
    )
}

fn prompt_of(world: &interview_support::World, label: &str) -> String {
    captured(world.machine.path())
        .into_iter()
        .find(|c| c["label"] == label)
        .unwrap_or_else(|| panic!("no call {label}"))
        .to_string()
}

fn handed(id: &str, about: &str, answer: Option<&str>) -> Handed {
    Handed {
        id: id.into(),
        title: "Both buttons may be pressed while a mark is saving.".into(),
        about: vec![about.into()],
        evidence: "LoanDetail sends markReturned and markLost in state saving.".into(),
        answer: answer.map(str::to_owned),
    }
}

// spec: FS-WRITE-04
#[test]
fn fs_write_04_one_option_is_refused() {
    let mut one = r3_ask();
    one["options"] =
        json!([{"text": "Due on the date", "consequence": "A loan due today shows as due."}]);
    let mut extra = Authored::new();
    extra.insert(preflight_label(), json!({"ask": [one]}));
    extra.insert(
        format!("{}:2", preflight_label()),
        json!({"ask": [r3_ask(), extend_ask()]}),
    );
    let world = from_stage(confirmed(), extra, Settings::default());
    next(&world.env(), &world.flow()).unwrap();
    assert_eq!(
        calls_to(&world, "ir.write.clarify"),
        [preflight_label(), format!("{}:2", preflight_label())]
    );
    assert!(
        prompt_of(&world, &format!("{}:2", preflight_label())).contains("model/output-invalid")
    );
    assert_eq!(world.link(3).turns.len(), 2);
}

// spec: FS-WRITE-05
#[test]
fn fs_write_05_unknown_about_is_asked_again() {
    let mut bad = r3_ask();
    bad["about"] = json!(["R-99"]);
    let mut extra = Authored::new();
    extra.insert(preflight_label(), json!({"ask": [bad]}));
    extra.insert(
        format!("{}:2", preflight_label()),
        json!({"ask": [r3_ask()]}),
    );
    let world = from_stage(confirmed(), extra, Settings::default());
    next(&world.env(), &world.flow()).unwrap();
    assert!(prompt_of(&world, &format!("{}:2", preflight_label())).contains("ask/unknown-about"));
    let link = world.link(3);
    assert_eq!(link.turns.len(), 1);
    assert_eq!(link.turns[0].as_question().unwrap().about, ["R-3"]);
}

// spec: FS-WRITE-07
#[test]
fn fs_write_07_unknown_stays_open() {
    unknown_stays_open();
}

// spec: FS-APP-25
#[test]
fn fs_app_25_unscripted_ask_stays_open() {
    unknown_stays_open();
}

/// An ask about an ID the script does not key: the developer does not know, the merge keeps an
/// open question citing the ask, and no entry changes.
fn unknown_stays_open() {
    let mut ask = r3_ask();
    ask["about"] = json!(["R-13"]);
    let mut extra = Authored::new();
    extra.insert(preflight_label(), json!({"ask": [ask]}));
    extra.insert(
        "brief.merge:lend.3:58:1",
        json!({"openQuestions": [{
            "id": "new",
            "question": "In what order are loans due the same day shown?",
            "owner": "the developer",
            "closesAt": "G2",
            "highRisk": false,
            "about": ["R-13"],
            "turns": [57, 58]
        }]}),
    );
    let world = from_stage(confirmed(), extra, Settings::default());
    let before = world.brief();
    let script = sherpa_testkit::developer::Script::lend().unwrap();
    while !matches!(world.status().next, Some(Next::Harmonise { .. })) {
        assert!(write_support::ir_step(&world, &script).unwrap());
    }
    let link = world.link(3);
    assert_eq!(link.turns[1].text(), "I don't know.");
    let after = world.brief();
    let r13: sherpa_brief::EntryId = "R-13".parse().unwrap();
    assert_eq!(
        after.entry(r13).map(|e| e.to_json()),
        before.entry(r13).map(|e| e.to_json())
    );
    assert!(
        after
            .open_questions
            .iter()
            .any(|q| q.turns.contains(&57) && q.turns.contains(&58))
    );
}

fn broken_domain() -> Value {
    let mut d = writer_answer("domain");
    d["files"][0]["data"]["types"][0]["entity"]
        .as_object_mut()
        .unwrap()
        .remove("fields");
    d
}

// spec: FS-WRITE-13
#[test]
fn fs_write_13_schema_refusal_goes_back() {
    let mut extra = Authored::new();
    extra.insert("ir.write:lend:*:domain:1", broken_domain());
    extra.insert("ir.write:lend:*:domain:2", writer_answer("domain"));
    let world = from_stage(domain(), extra, Settings::default());
    next(&world.env(), &world.flow()).unwrap();
    let calls = calls_to(&world, "ir.write:");
    assert_eq!(calls.len(), 2, "{calls:?}");
    let second = prompt_of(&world, &calls[1]);
    assert!(second.contains("schema/required"), "{second}");
    assert!(second.contains("/types/0"));
    assert_eq!(record::log_of(world.root(), "lend.domain").lines.len(), 1);
}

// spec: FS-WRITE-14
#[test]
fn fs_write_14_port_in_domain_call_is_refused() {
    let mut both = writer_answer("domain");
    both["files"]
        .as_array_mut()
        .unwrap()
        .push(json!({"data": writer_data("lend.loan-store")}));
    let mut extra = Authored::new();
    extra.insert("ir.write:lend:*:domain:1", both);
    extra.insert("ir.write:lend:*:domain:2", writer_answer("domain"));
    let world = from_stage(domain(), extra, Settings::default());
    next(&world.env(), &world.flow()).unwrap();
    assert!(world.root().join(".sherpa/ir/lend.domain.yaml").exists());
    assert!(
        !world
            .root()
            .join(".sherpa/ir/lend.loan-store.yaml")
            .exists()
    );
    let calls = calls_to(&world, "ir.write:");
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(prompt_of(&world, &calls[1]).contains("write/kind"));
    assert_eq!(record::log_of(world.root(), "lend.domain").lines.len(), 1);
}

// spec: FS-WRITE-16
#[test]
fn fs_write_16_broken_domain_is_repaired() {
    let mut open = writer_answer("domain");
    let ignored = open["files"][0]["data"]["lifecycles"][0]
        .as_object_mut()
        .unwrap()
        .remove("ignored")
        .unwrap();
    let mut extra = Authored::new();
    extra.insert("ir.write:lend:*:domain:1", open);
    extra.insert(
        "ir.write.repair:lend.domain:*",
        json!({"operations": [{
            "file": "lend.domain",
            "op": "add",
            "at": "lifecycles/LoanLifecycle/ignored",
            "value": ignored
        }]}),
    );
    let world = from_stage(domain(), extra, Settings::default());
    next(&world.env(), &world.flow()).unwrap();
    let bys: Vec<OpBy> = record::log_of(world.root(), "lend.domain")
        .lines
        .iter()
        .map(|l| l.as_ref().unwrap().by)
        .collect();
    assert_eq!(bys, [OpBy::Write, OpBy::Revise], "{:?}", world.calls());
    assert_eq!(world.status().next, Some(Next::Write { kind: Kind::Port }));
    let snapshot = Snapshot::read(world.root()).unwrap();
    assert_eq!(sherpa_ir::integrity::replay(&snapshot), Vec::new());
    assert_eq!(
        std::fs::read_to_string(world.root().join(".sherpa/ir/lend.domain.yaml")).unwrap(),
        std::fs::read_to_string(write_support::ir_fixture().join(".sherpa/ir/lend.domain.yaml"))
            .unwrap()
    );
}

// spec: FS-WRITE-16
#[test]
fn fs_write_16_bound_waits_for_a_person() {
    let mut extra = Authored::new();
    extra.insert("ir.write:lend:*:domain:1", broken_domain());
    extra.insert("ir.write:lend:*:domain:2", broken_domain());
    extra.insert("ir.write:lend:*:domain:3", writer_answer("domain"));
    let settings = Settings {
        writer_attempts: 2,
        ..Settings::default()
    };
    let world = from_stage(domain(), extra, settings);
    next(&world.env(), &world.flow()).unwrap();
    let w = world.status().waiting.unwrap();
    assert!(w.flow_question.is_some());
    assert!(
        w.why.contains("domain") && w.why.contains("writerAttempts"),
        "{}",
        w.why
    );
    assert!(w.why.contains("schema/required"), "{}", w.why);
    assert_eq!(calls_to(&world, "ir.write:").len(), 2);
    let (ran, _) = next(&world.env(), &world.flow()).unwrap();
    assert_eq!(ran, Ran::Waits);
    assert_eq!(calls_to(&world, "ir.write:").len(), 2);
}

/// Lend's drafts in a new project, written by the engine.
fn lend_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    sherpa_testkit::lend::write(dir.path()).unwrap();
    dir
}

// spec: FS-WRITE-17
#[test]
fn fs_write_17_unchanged_file_gets_no_operation() {
    let dir = lend_project();
    let data = record::working_data(dir.path(), "lend.loans").unwrap();
    let marks = record::marks(dir.path()).unwrap();
    let mut recorder = record::Recorder::new(dir.path(), marks);
    let appended = recorder
        .apply(
            "lend.loans",
            &data,
            OpBy::Write,
            sherpa_ir::ops::Provenance::default(),
        )
        .unwrap();
    assert!(!appended);
    assert_eq!(record::log_of(dir.path(), "lend.loans").lines.len(), 1);
}

// spec: FS-WRITE-20
#[test]
fn fs_write_20_snapshot_is_named_by_hash() {
    let dir = tempfile::tempdir().unwrap();
    let mut data = json!({"citations": [{
        "id": "notify",
        "url": "https://developer.android.com/develop/ui/views/notifications",
        "version": "2026-11",
        "excerpt": "A notification is a message that Android displays outside your app's UI.",
        "retrieved": "2027-01-04"
    }]});
    sources::snapshot(dir.path(), &mut data).unwrap();
    let names: Vec<String> = std::fs::read_dir(dir.path().join(".sherpa/sources"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 1);
    let bytes = std::fs::read(dir.path().join(".sherpa/sources").join(&names[0])).unwrap();
    assert_eq!(
        names[0],
        format!("{}.txt", sherpa_base::Hash::of_bytes(&bytes).short(12))
    );
    assert_eq!(
        data["citations"][0]["snapshot"],
        format!(".sherpa/sources/{}", names[0])
    );
    assert_eq!(sources::check(dir.path(), &data), Vec::new());
    std::fs::write(
        dir.path().join(".sherpa/sources").join(&names[0]),
        "changed",
    )
    .unwrap();
    assert_eq!(
        sources::check(dir.path(), &data)[0].rule.as_str(),
        "write/snapshot"
    );
}

fn retitle(at: &str) -> RevOp {
    RevOp {
        file: "lend.loans".into(),
        op: write::revise::OpKind::Replace,
        at: at.into(),
        value: Some(json!("Loan, in full")),
    }
}

// spec: FS-WRITE-24
#[test]
fn fs_write_24_one_bad_address_refuses_all() {
    let dir = lend_project();
    let path = dir.path().join(".sherpa/ir/lend.loans.yaml");
    let before = std::fs::read(&path).unwrap();
    let ops = [
        retitle("screens/LoanDetail/title"),
        retitle("screens/LoanDetail/view/nodes/nowhere"),
    ];
    let refused = apply_all(dir.path(), "lend.loans", &ops).unwrap_err();
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].rule.as_str(), "revise/at");
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(record::log_of(dir.path(), "lend.loans").lines.len(), 1);
}

// spec: FS-WRITE-24
#[test]
fn fs_write_24_patch_replays() {
    let dir = lend_project();
    let data = apply_all(
        dir.path(),
        "lend.loans",
        &[retitle("screens/LoanDetail/title")],
    )
    .unwrap();
    let mut recorder = record::Recorder::new(dir.path(), record::marks(dir.path()).unwrap());
    assert!(
        recorder
            .apply(
                "lend.loans",
                &data,
                OpBy::Revise,
                sherpa_ir::ops::Provenance::default()
            )
            .unwrap()
    );
    let snapshot = Snapshot::read(dir.path()).unwrap();
    assert_eq!(sherpa_ir::integrity::replay(&snapshot), Vec::new());
    assert_eq!(
        snapshot.working["lend.loans"].data["screens"][1]["title"],
        "Loan, in full"
    );
}

fn reviser(answer: Value) -> interview_support::World {
    let mut extra = Authored::new();
    extra.insert("ir.revise:lend.loans:*", answer);
    from_stage(verify(), extra, Settings::default())
}

// spec: FS-WRITE-23
#[test]
fn fs_write_23_reviser_reads_the_answer() {
    let world =
        reviser(json!({"operations": [], "answers": [{"finding": "F-1", "answer": "patch"}]}));
    let said = "No: while it's saving, both buttons are off.";
    round(
        &world.env(),
        &world.flow(),
        "lend.loans",
        &[handed("F-1", "LoanDetail", Some(said))],
        1,
    )
    .unwrap();
    let call = captured(world.machine.path())
        .into_iter()
        .find(|c| {
            c["label"]
                .as_str()
                .is_some_and(|l| l.starts_with("ir.revise:lend.loans:"))
        })
        .unwrap()
        .to_string();
    assert!(call.contains(".sherpa/ir/lend.loans.yaml"));
    assert!(call.contains("finding F-1"));
    assert!(call.contains(said));
    assert!(!call.contains("\"source\":\"generated/"));
}

// spec: FS-WRITE-25
#[test]
fn fs_write_25_reject_without_quote_stays_open() {
    let world = reviser(json!({"answers": [{
        "finding": "F-1", "answer": "reject", "quote": "Both buttons stay on, by the owner's wish."
    }]}));
    let out = round(
        &world.env(),
        &world.flow(),
        "lend.loans",
        &[handed("F-1", "LoanDetail", None)],
        1,
    )
    .unwrap();
    assert_eq!(out.open, ["F-1"]);
    assert_eq!(out.refused[0].rule.as_str(), "revise/quote");
}

fn needs_intent(about: &str) -> Value {
    json!({"answers": [{
        "finding": "F-1",
        "answer": "needs-intent",
        "question": {
            "title": "Buttons while saving",
            "question": "While a mark is saving, may the other button still be pressed?",
            "options": ["No, both are off", "Yes, the other stays on"],
            "proposed": "No, both are off",
            "about": [about]
        }
    }]})
}

// spec: FS-WRITE-26
#[test]
fn fs_write_26_question_waits_and_answers_into_log() {
    let world = reviser(needs_intent("LoanDetail"));
    let out = round(
        &world.env(),
        &world.flow(),
        "lend.loans",
        &[handed("F-1", "LoanDetail", None)],
        1,
    )
    .unwrap();
    assert_eq!(out.questions.len(), 1);
    let q = out.questions[0];
    let st = world.status();
    assert_eq!(st.waiting.as_ref().unwrap().reviser_question, Some(q));
    world.clock.turn(60 * 14);
    let (ran, _) = next(&world.env(), &world.flow()).unwrap();
    assert_eq!(ran, Ran::Waits);
    questions::answer(&world.env(), &world.flow(), &q, "No, both are off", AUTHOR).unwrap();
    let log = std::fs::read_to_string(
        world
            .root()
            .join(sherpa_brief::write::decisions_path("lend")),
    )
    .unwrap();
    assert!(log.contains(&format!("closes: {q}")), "{log}");
    assert!(world.status().waiting.is_none());
}

// spec: FS-WRITE-10
#[test]
fn fs_write_10_brief_question_from_reviser_is_routed() {
    let world = reviser(needs_intent("R-6"));
    let out = round(
        &world.env(),
        &world.flow(),
        "lend.loans",
        &[handed("F-1", "R-6", None)],
        1,
    )
    .unwrap();
    assert!(out.routed);
    assert_eq!(out.questions, Vec::new());
    let link = world.link(4);
    assert_eq!(link.kind, LinkKind::Clarify);
    assert_eq!(link.turns[0].by, By::Reviser);
    assert_eq!(link.turns[0].as_question().unwrap().about, ["R-6"]);
    assert!(
        !world
            .root()
            .join(".sherpa/questions/lend.loans.yaml")
            .exists()
    );
}

// spec: FS-WRITE-27
#[test]
fn fs_write_27_reviser_bound_waits() {
    let world =
        reviser(json!({"operations": [], "answers": [{"finding": "F-1", "answer": "patch"}]}));
    let passed = rounds(&world.env(), &world.flow(), "lend.loans", &|_| {
        vec![handed("F-1", "LoanDetail", None)]
    })
    .unwrap();
    assert!(!passed);
    assert_eq!(calls_to(&world, "ir.revise:").len(), 3);
    let w = world.status().waiting.unwrap();
    assert!(w.flow_question.is_some());
    assert!(
        w.why.contains("findingRounds") && w.why.contains("lend.loans"),
        "{}",
        w.why
    );
}

// spec: FS-WRITE-28
#[test]
fn fs_write_28_vocabulary_has_no_guard() {
    let world = from_stage(verify(), Authored::new(), Settings::default());
    let data = record::working_data(world.root(), "lend.loans").unwrap();
    let blocks = scenarios::context_of(&world.env(), &world.brief(), "lend.loans", &data).unwrap();
    let vocabulary = blocks
        .iter()
        .find_map(|b| match b {
            sherpa_model::Block::Data { source, text, .. }
                if source == ".sherpa/ir/lend.loans.yaml#vocabulary" =>
            {
                Some(text.clone())
            }
            _ => None,
        })
        .unwrap();
    for word in ["LoanList", "\"loading\"", "\"openTapped\""] {
        assert!(vocabulary.contains(word), "{word}");
    }
    for key in ["guard", "transitions", "steps", "assign"] {
        assert!(!vocabulary.contains(&format!("\"{key}\":")), "{key}");
    }
}

// spec: FS-WRITE-28
#[test]
fn fs_write_28_guard_in_context_is_refused() {
    let world = from_stage(verify(), Authored::new(), Settings::default());
    let log = format!(
        "sherpa: \"1.0\"\nrecord: decisions\nbrief: lend\nentries:\n  - id: D-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b40\n    title: Saving\n    decision: \"Keep the rule as written: guard: state == 'ready'\"\n    source: spec\n    side: spec\n    touches: []\n    requirements: []\n    flow: {}\n    author: Lend Developer <developer@lend.example>\n    at: 2027-01-04T10:00:00Z\n",
        world.flow()
    );
    let path = world
        .root()
        .join(sherpa_brief::write::decisions_path("lend"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, log).unwrap();
    let data = record::working_data(world.root(), "lend.loans").unwrap();
    let err = scenarios::context_of(&world.env(), &world.brief(), "lend.loans", &data).unwrap_err();
    assert_eq!(
        err.rule().as_deref(),
        Some("scenario/context-refused"),
        "{err:?}"
    );
    assert_eq!(err.exit(), 5);
}

// spec: FS-WRITE-29
#[test]
fn fs_write_29_failing_scenario_is_kept_and_reported() {
    let dir = lend_project();
    let data = record::working_data(dir.path(), "lend.loans").unwrap();
    let mut wrong = data["scenarios"][0].clone();
    wrong["id"] = json!("lendOneWrong");
    let expect = wrong["steps"][0]["expect"].as_object_mut().unwrap();
    expect.insert("state".into(), json!("failed"));
    let after = scenarios::add(&data, &[wrong]).unwrap().unwrap();
    let mut recorder = record::Recorder::new(dir.path(), record::marks(dir.path()).unwrap());
    recorder
        .apply(
            "lend.loans",
            &after,
            OpBy::Scenario,
            sherpa_ir::ops::Provenance::default(),
        )
        .unwrap();
    let n = after["scenarios"].as_array().unwrap().len() - 1;
    let bys: Vec<OpBy> = record::log_of(dir.path(), "lend.loans")
        .lines
        .iter()
        .map(|l| l.as_ref().unwrap().by)
        .collect();
    assert_eq!(bys.last(), Some(&OpBy::Scenario));
    let failing = scenarios::failing(dir.path(), "lend.loans").unwrap();
    assert!(
        failing
            .iter()
            .any(|d| d.rule.as_str() == "ir/scenario/fails"
                && d.pointer.as_deref() == Some(format!("/scenarios/{n}").as_str())),
        "{failing:?}"
    );
    let dup = scenarios::add(&after, &[after["scenarios"][0].clone()]).unwrap_err();
    assert_eq!(dup[0].rule.as_str(), "scenario/duplicate-id");
}

// spec: FS-WRITE-30
#[test]
fn fs_write_30_accepted_group_is_one_operation() {
    let world = from_stage(verify(), Authored::new(), Settings::default());
    let data = record::working_data(world.root(), "lend.loans").unwrap();
    let lines = record::log_of(world.root(), "lend.loans").lines.len();
    let proposal = data["scenarios"][0].clone();
    let group = [
        (
            proposal.clone(),
            Some(("proposed1".to_owned(), "Sooner one".to_owned())),
        ),
        (
            proposal,
            Some(("proposed2".to_owned(), "Sooner two".to_owned())),
        ),
    ];
    scenarios::accept(&world.env(), &world.flow(), "lend.loans", &group).unwrap();
    let log = record::log_of(world.root(), "lend.loans");
    assert_eq!(log.lines.len(), lines + 1);
    assert_eq!(
        log.lines.last().unwrap().as_ref().unwrap().by,
        OpBy::Scenario
    );
    let after = record::working_data(world.root(), "lend.loans").unwrap();
    let ids: Vec<&str> = after["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert!(ids.contains(&"proposed1") && ids.contains(&"proposed2"));
    assert_eq!(calls_to(&world, "scenario."), Vec::<String>::new());
}

// spec: FS-WRITE-34
#[test]
fn fs_write_34_slice_ignores_unrelated_screen() {
    let world = from_stage(verify(), Authored::new(), Settings::default());
    let brief = world.brief();
    let before = Snapshot::read(world.root()).unwrap();
    let a = slice::slice(&before, &brief, "lend.loans", "screens/LoanDetail")
        .unwrap()
        .unwrap();
    let path = world.root().join(".sherpa/ir/lend.loans.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    let edited = text.replacen(
        "  - id: AddLoan\n    title: ",
        "  - id: AddLoan\n    title: New ",
        1,
    );
    assert_ne!(edited, text);
    std::fs::write(&path, edited).unwrap();
    let after = Snapshot::read(world.root()).unwrap();
    let b = slice::slice(&after, &brief, "lend.loans", "screens/LoanDetail")
        .unwrap()
        .unwrap();
    assert_eq!(
        String::from_utf8(slice::bytes(&a).unwrap()).unwrap(),
        String::from_utf8(slice::bytes(&b).unwrap()).unwrap()
    );
    assert!(
        a.references
            .iter()
            .all(|p| !p.path.starts_with("/screens/2"))
    );
}

// spec: FS-WRITE-34
#[test]
fn fs_write_34_slice_holds_cited_entries() {
    let world = from_stage(verify(), Authored::new(), Settings::default());
    let snapshot = Snapshot::read(world.root()).unwrap();
    let s = slice::slice(
        &snapshot,
        &world.brief(),
        "lend.domain",
        "lifecycles/LoanLifecycle",
    )
    .unwrap()
    .unwrap();
    let ids: Vec<&str> = s.brief.iter().map(|c| c.id.as_str()).collect();
    for e in ["R-3", "R-5", "R-15"] {
        assert!(ids.contains(&e), "{ids:?}");
    }
    let r15 = s.brief.iter().find(|c| c.id == "R-15").unwrap();
    assert_eq!(r15.text, write_support::R15_TEXT);
}

// spec: FS-WRITE-11
#[test]
fn fs_write_11_no_clarification_after_green_light() {
    let world = from_stage(verify(), Authored::new(), Settings::default());
    let rec = write_support::record(&world);
    assert!(write::may_clarify(&rec, false));
    let err = write::check_may_clarify(&rec, true).unwrap_err();
    assert_eq!(err.rule().as_deref(), Some("write/after-green-light"));
    assert_eq!(err.exit(), 5);
}

// spec: FS-WRITE-03
#[test]
fn fs_write_03_preflight_holds_no_file() {
    let mut extra = Authored::new();
    extra.insert(
        preflight_label(),
        json!({"ask": [r3_ask()], "files": [{"data": {}}]}),
    );
    extra.insert(
        format!("{}:2", preflight_label()),
        json!({"ask": [r3_ask()]}),
    );
    let world = from_stage(confirmed(), extra, Settings::default());
    next(&world.env(), &world.flow()).unwrap();
    assert!(
        prompt_of(&world, &format!("{}:2", preflight_label())).contains("model/output-invalid")
    );
    assert!(at_clarify(&world.status()));
}
