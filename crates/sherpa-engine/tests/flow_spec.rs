//! The spec flows on a frozen Lend (08): E04's intent, E05's rename, an asset change; park,
//! resume, close, behind and rebase. Every world is a copy of Lend after E01; model answers come
//! from the authored answers and the test's own, tools from the stand-in; nothing reaches a
//! model, Xcode or Gradle.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

mod flow_support;
mod g2_support;
mod interview_support;
mod write_support;

use sherpa_engine::flow::{self, Entry, Kind, State};
use sherpa_engine::interview::Act;
use sherpa_engine::interview::status::Phase;
use sherpa_ir::project::Snapshot;

use flow_support::{E04_INTENT, Flow, e04_over, project_files};
use interview_support::AUTHOR;

/// The approval records that name flow `id`.
fn approvals_of(f: &Flow, id: &sherpa_base::RecordId) -> usize {
    std::fs::read_dir(f.root().join(".sherpa/approvals")).map_or(0, |d| {
        d.filter_map(Result::ok)
            .filter(|e| {
                std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains(&id.to_string()))
            })
            .count()
    })
}

fn draft_version(f: &Flow, ir: &str) -> String {
    let snapshot = Snapshot::read(f.root()).unwrap();
    snapshot.working[ir].ir.header().version.to_string()
}

// spec: FS-FLOW-18, FS-FLOW-14, FS-FLOW-06
#[test]
fn fs_flow_18_intent_to_confirmation() {
    let f = Flow::after_e01(e04_over());
    let id = f.start_e04();
    let record = f.record();
    assert_eq!((record.kind, record.entry), (Kind::Spec, Entry::Intent));
    // FS-FLOW-06: the base lists the eight frozen files with their content hashes.
    assert_eq!(record.base.frozen.len(), 8, "{:?}", record.base);
    // FS-FLOW-14: the start opened the next minor version.
    assert_eq!(draft_version(&f, "lend.loans"), "0.2.0");
    let (_, st) = f.next().unwrap();
    let w = st.waiting.clone().unwrap();
    assert_eq!(w.acts, [Act::Answer, Act::Confirm], "{st:?}");
    assert!(w.packet.is_some());
    assert_eq!(st.phase, Phase::Ir);
    // The intent is in the record and in the brief's decision log.
    let record = f.record();
    assert_eq!(record.intents.len(), 1);
    assert_eq!(record.intents[0].text, E04_INTENT);
    assert_eq!(record.intents[0].scenarios, ["lendDrill"]);
    let log = std::fs::read_to_string(
        f.root()
            .join(sherpa_brief::write::decisions_path(&record.brief)),
    )
    .unwrap();
    assert!(
        log.contains(&id.to_string()) && log.contains("drill"),
        "{log}"
    );
}

// spec: FS-FLOW-19, FS-FLOW-11
#[test]
fn fs_flow_19_confirmation_is_not_an_approval() {
    let f = Flow::after_e01(e04_over());
    f.start_e04();
    f.run();
    let approvals =
        |f: &Flow| std::fs::read_dir(f.root().join(".sherpa/approvals")).map_or(0, Iterator::count);
    let before = approvals(&f);
    let packet = f.confirm();
    let record = f.record();
    let c = record.confirmations.last().unwrap();
    assert_eq!((c.packet, c.author.as_str()), (packet, AUTHOR));
    assert_eq!(approvals(&f), before);
}

// spec: FS-FLOW-19
#[test]
fn fs_flow_19_confirmation_on_stale_packet_is_refused() {
    let f = Flow::after_e01(e04_over());
    f.start_e04();
    let st = f.run();
    let packet = st.waiting.unwrap().packet.unwrap();
    // The draft changes: the scenario's title.
    let mut data = flow_support::after_e01_data("lend.loans");
    let snapshot = Snapshot::read(f.root()).unwrap();
    data.clone_from(&snapshot.working["lend.loans"].data);
    for s in data["scenarios"].as_array_mut().unwrap() {
        if s["id"] == "lendDrill" {
            s["title"] = serde_json::json!("Lending a drill shows it in the list");
        }
    }
    sherpa_ir::ops::record(
        f.root(),
        "lend.loans",
        Some(&snapshot.working["lend.loans"].data),
        &data,
        sherpa_ir::ops::By::Revise,
        sherpa_ir::ops::Provenance::default(),
    )
    .unwrap();
    let id = f.id();
    let err = f
        .with_env(|env| flow::spec::confirm(env, &id, &packet, AUTHOR))
        .unwrap_err();
    assert_eq!(err.exit(), 5, "{err:?}");
    assert!(format!("{err:?}").contains("packet/stale"), "{err:?}");
}

// spec: FS-FLOW-73, FS-FLOW-10, FS-FLOW-70, FS-REL-25, FS-FLOW-77
#[test]
fn fs_flow_73_e04_end_to_end() {
    let f = Flow::after_e01(e04_over());
    let release = |f: &Flow| -> std::collections::BTreeMap<String, Vec<u8>> {
        project_files(f.root())
            .into_iter()
            .filter(|(p, _)| p.starts_with(".sherpa/release/"))
            .collect()
    };
    let release_before = release(&f);
    f.start_e04();
    f.run();
    f.confirm();
    f.to_done();
    let record = f.record();
    assert_eq!(record.state, State::Done);
    let mut phases: Vec<Phase> = Vec::new();
    for s in &record.steps {
        if phases.last() != Some(&s.phase) {
            phases.push(s.phase);
        }
    }
    assert_eq!(
        phases,
        [Phase::Ir, Phase::G2, Phase::GreenLight, Phase::Apply],
        "{:?}",
        record.steps
    );
    let snapshot = Snapshot::read(f.root()).unwrap();
    let loans = &snapshot.frozen["lend.loans"];
    assert!(loans.contains_key(&"0.2.0".parse().unwrap()), "{loans:?}");
    let st = f.status();
    assert!(st.next.is_none() && st.waiting.is_none());
    // FS-FLOW-70: one decision, the green light; the intent and the confirmation interactions.
    let counts = flow::inbox::counts(&record);
    assert_eq!(counts.decisions, 1, "{counts:?}");
    assert!(counts.interactions >= 2, "{counts:?}");
    // 13 FS-REL-25: a flow never writes the release record.
    assert_eq!(release(&f), release_before);
    // FS-FLOW-77: one approval for the one attempt; the confirmation wrote none.
    assert_eq!(approvals_of(&f, &record.id), 1);
}

fn ir_bytes(f: &Flow) -> std::collections::BTreeMap<String, Vec<u8>> {
    project_files(f.root())
        .into_iter()
        .filter(|(p, _)| p.starts_with(".sherpa/ir/") || p.starts_with(".sherpa/changes/"))
        .collect()
}

// spec: FS-FLOW-20, FS-FLOW-04
#[test]
fn fs_flow_20_preview_writes_nothing() {
    let f = Flow::after_e01(g2_support::none());
    let before = project_files(f.root());
    let p = flow::spec::preview(
        f.root(),
        f.w.context.targets.clone(),
        "lend.domain",
        "LoanLifecycle",
        "LoanLife",
    )
    .unwrap();
    assert_eq!(project_files(f.root()), before);
    let opens: Vec<(String, String, String)> = p
        .opens
        .iter()
        .map(|o| (o.ir.clone(), o.to.clone(), o.level.clone()))
        .collect();
    assert!(
        opens.contains(&("lend.domain".into(), "1.0.0".into(), "major".into())),
        "{opens:?}"
    );
    assert!(opens.iter().any(|o| o.0 == "lend.loans"), "{opens:?}");
    assert!(p.values.iter().any(|v| v.ir == "lend.loans"), "{p:?}");
    // FS-FLOW-04: a refused rename opens nothing.
    let err = f
        .start(flow::start::Request {
            kind: Some(Kind::Spec),
            ir: Some("lend.domain".to_owned()),
            element: Some("Loan".to_owned()),
            to: Some("Friend".to_owned()),
            ..flow::start::Request::default()
        })
        .unwrap_err();
    assert_eq!(err.exit(), 5, "{err:?}");
    assert!(
        format!("{err:?}").contains("ir/rename/collision"),
        "{err:?}"
    );
    // A derived name the preview did not offer.
    let err = f
        .start(flow::start::Request {
            kind: Some(Kind::Spec),
            ir: Some("lend.domain".to_owned()),
            element: Some("LoanLifecycle".to_owned()),
            to: Some("LoanLife".to_owned()),
            derived: vec!["LoanStatus".to_owned()],
            ..flow::start::Request::default()
        })
        .unwrap_err();
    assert!(format!("{err:?}").contains("rename/not-derived"), "{err:?}");
    assert_eq!(project_files(f.root()), before);
}

// spec: FS-FLOW-20, FS-FLOW-74, FS-FLOW-77
#[test]
fn fs_flow_74_e05_end_to_end() {
    let f = Flow::after_e01(g2_support::none());
    f.start_e05().unwrap();
    let calls = f.w.calls().len();
    // The rename step, then Verify on the programs alone: no model call (FS-FLOW-20).
    let st = f.run();
    let spent: Vec<String> = f.w.calls()[calls..].to_vec();
    assert!(
        spent.iter().all(|l| l.starts_with("g3.")),
        "{spent:?} at {st:?}"
    );
    let snapshot = Snapshot::read(f.root()).unwrap();
    assert_eq!(draft_version(&f, "lend.domain"), "1.0.0");
    assert!(snapshot.working["lend.loans"].ir.header().version > "0.1.0".parse().unwrap());
    let log =
        std::fs::read_to_string(f.root().join(sherpa_ir::ops::log_path("lend.loans"))).unwrap();
    assert!(log.contains("\"by\":\"rename\""), "{log}");
    f.to_done();
    let text = std::fs::read_to_string(f.root().join(".sherpa/ir/lend.loans.yaml")).unwrap();
    assert!(
        text.contains("domain.LoanLife\n") || text.contains("domain.LoanLife"),
        "{text}"
    );
    assert!(!text.contains("LoanLifecycle"), "{text}");
    for t in flow_support::TARGETS {
        let lock =
            std::fs::read_to_string(f.root().join(format!(".sherpa/locks/{t}.json"))).unwrap();
        assert_ne!(lock, "");
    }
    let record = f.record();
    assert_eq!(record.state, State::Done);
    assert_eq!(approvals_of(&f, &record.id), 1);
}

// spec: FS-FLOW-21
#[test]
fn fs_flow_21_changed_motion_token_is_a_patch() {
    let f = Flow::after_e01(g2_support::none());
    let path = f.root().join("tokens/motion.tokens.json");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\"value\": 300", "\"value\": 250");
    std::fs::write(&path, &text).unwrap();
    f.start(flow::start::Request {
        kind: Some(Kind::Spec),
        asset: Some("tokens/motion.tokens.json".to_owned()),
        ..flow::start::Request::default()
    })
    .unwrap();
    f.run();
    assert_eq!(draft_version(&f, "lend.loans"), "0.1.1");
    f.to_done();
    let snapshot = Snapshot::read(f.root()).unwrap();
    let (v, e) = snapshot.frozen["lend.loans"].last_key_value().unwrap();
    assert_eq!(v.to_string(), "0.1.1");
    let want = sherpa_base::Hash::of_bytes(text.as_bytes()).to_string();
    assert!(
        e.data["assets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["hash"] == want.as_str()),
        "{}",
        e.data["assets"]
    );
    // An asset no file binds is refused.
    let err = f
        .start(flow::start::Request {
            kind: Some(Kind::Spec),
            asset: Some("tokens/none.json".to_owned()),
            ..flow::start::Request::default()
        })
        .unwrap_err();
    assert_eq!(err.exit(), 5);
}

// spec: FS-FLOW-05, FS-FLOW-53, FS-FLOW-54
#[test]
fn fs_flow_53_parked_flow_holds_its_files() {
    let f = Flow::after_e01(e04_over());
    let e04 = f.start_e04();
    let st = f.run();
    let packet = st.waiting.unwrap().packet;
    f.decide_flow("park").unwrap();
    let record = f.record();
    assert_eq!(record.state, State::Parked);
    let st = f.status();
    assert_eq!(st.waiting.as_ref().unwrap().acts, [Act::Resume], "{st:?}");
    // `flow.next` runs nothing on a parked flow.
    let before = ir_bytes(&f);
    let (ran, _) = f.next().unwrap();
    assert_eq!(ran, sherpa_engine::interview::Ran::Waits);
    assert_eq!(ir_bytes(&f), before);
    // FS-FLOW-05: another flow on lend.loans is refused, naming the holder.
    let err = f
        .start(flow::start::Request {
            kind: Some(Kind::Spec),
            ir: Some("lend.loans".to_owned()),
            intent: Some(E04_INTENT.to_owned()),
            ..flow::start::Request::default()
        })
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    let words = format!("{err:?}");
    assert!(
        words.contains("flow/held") && words.contains(&e04.to_string()),
        "{words}"
    );
    *f.chosen.lock().unwrap() = Some(e04);
    // FS-FLOW-54: resume returns to the wait it was parked at.
    let id = f.id();
    f.with_env(|env| flow::life::resume(env, &id, AUTHOR))
        .unwrap();
    let st = f.status();
    let w = st.waiting.unwrap();
    assert!(w.acts.contains(&Act::Confirm), "{w:?}");
    assert_eq!(w.packet, packet);
}

// spec: FS-FLOW-55, FS-FLOW-59
#[test]
fn fs_flow_55_close_reverts_drafts() {
    let f = Flow::after_e01(e04_over());
    let e04 = f.start_e04();
    f.run();
    f.decide_flow("close").unwrap();
    let record = f.record();
    assert_eq!(record.state, State::Closed);
    let snapshot = Snapshot::read(f.root()).unwrap();
    let loans = &snapshot.working["lend.loans"];
    assert_eq!(loans.ir.header().version.to_string(), "0.1.0");
    assert_eq!(loans.ir.header().status, sherpa_ir::model::Status::Frozen);
    let log =
        std::fs::read_to_string(f.root().join(sherpa_ir::ops::log_path("lend.loans"))).unwrap();
    assert!(
        log.lines().last().unwrap().contains("\"by\":\"revert\""),
        "{log}"
    );
    // FS-FLOW-59: a closed flow refuses acts.
    let err = f
        .with_env(|env| flow::spec::intent(env, &e04, "More.", false, AUTHOR))
        .unwrap_err();
    assert!(format!("{err:?}").contains("flow/finished"), "{err:?}");
    // A new flow on lend.loans may start.
    f.start_e04();
}

// spec: FS-FLOW-55
#[test]
fn fs_flow_55_closed_creation_removes_new_drafts() {
    let f = Flow::e01();
    // E01 waiting at Verify on its judge question: every draft written.
    let st = f.run();
    assert!(st.waiting.is_some(), "{st:?}");
    let brief_before: std::collections::BTreeMap<String, Vec<u8>> = project_files(f.root())
        .into_iter()
        .filter(|(p, _)| p.starts_with(".sherpa/briefs/"))
        .collect();
    f.decide_flow("close").unwrap();
    assert_eq!(f.record().state, State::Closed);
    assert!(!f.root().join(".sherpa/ir/lend.domain.yaml").exists());
    assert!(
        !f.root()
            .join(sherpa_ir::ops::log_path("lend.domain"))
            .exists()
    );
    let brief_after: std::collections::BTreeMap<String, Vec<u8>> = project_files(f.root())
        .into_iter()
        .filter(|(p, _)| p.starts_with(".sherpa/briefs/"))
        .collect();
    assert_eq!(brief_before, brief_after);
}

/// A new patch version of `lend.domain` frozen outside the flow, as a merge brings it.
fn merge_domain_patch(f: &Flow) {
    let root = f.root();
    let snapshot = Snapshot::read(root).unwrap();
    sherpa_ir::lifecycle::bump(
        root,
        &snapshot,
        "lend.domain",
        sherpa_ir::version::Level::Patch,
        sherpa_ir::ops::Provenance::default(),
    )
    .unwrap();
    let snapshot = Snapshot::read(root).unwrap();
    let entry = &snapshot.working["lend.domain"];
    let shown = sherpa_ir::hash::content_hash(&entry.data).unwrap();
    let ctx = sherpa_ir::check::Context {
        root: Some(root.to_owned()),
        targets: f.w.context.targets.clone(),
        ..sherpa_ir::check::Context::default()
    };
    sherpa_ir::lifecycle::freeze(
        root,
        &snapshot,
        &ctx,
        "lend.domain",
        "GL-00000000-0000-4000-8000-000000000001",
        "2027-02-02T10:00:00Z",
        &shown,
    )
    .unwrap();
}

// spec: FS-FLOW-56, FS-FLOW-57, FS-FLOW-06
#[test]
fn fs_flow_56_moved_base_is_behind() {
    let f = Flow::after_e01(e04_over());
    f.start_e04();
    f.run();
    f.confirm();
    merge_domain_patch(&f);
    let before = project_files(f.root());
    let st = f.status();
    assert_eq!(st.behind, ["lend.domain"], "{st:?}");
    assert_eq!(st.waiting.as_ref().unwrap().acts, [Act::Rebase]);
    assert_eq!(project_files(f.root()), before);
    // FS-FLOW-57: the rebase takes the new base and moves the draft's requirement.
    let id = f.id();
    f.with_env(|env| flow::life::rebase(env, &id, AUTHOR))
        .unwrap();
    let record = f.record();
    assert!(
        record.base.frozen.contains_key("lend.domain@0.1.1"),
        "{:?}",
        record.base
    );
    let st = f.status();
    assert!(st.behind.is_empty(), "{st:?}");
    let snapshot = Snapshot::read(f.root()).unwrap();
    let req = snapshot.working["lend.loans"]
        .ir
        .header()
        .requires
        .iter()
        .find(|r| r.ir == "lend.domain")
        .unwrap()
        .version
        .to_string();
    assert_eq!(req, "^0.1.1");
    let log =
        std::fs::read_to_string(f.root().join(sherpa_ir::ops::log_path("lend.loans"))).unwrap();
    assert!(log.contains("\"by\":\"rebase\""), "{log}");
}

// spec: FS-FLOW-67
#[test]
fn fs_flow_67_open_waits_are_listed() {
    let f = Flow::after_e01(e04_over());
    let e04 = f.start_e04();
    f.run();
    f.decide_flow("park").unwrap();
    let before = project_files(f.root());
    let listed = flow::inbox::workspace(f.root(), &f.w.settings).unwrap();
    assert_eq!(project_files(f.root()), before);
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].id, e04);
    assert_eq!(listed[0].state, State::Parked);
    assert_eq!(listed[0].waiting.as_ref().unwrap().acts, [Act::Resume]);
}

// spec: FS-FLOW-68
#[test]
fn fs_flow_68_inbox_groups_by_subject() {
    let f = Flow::e01();
    let st = f.run();
    assert!(st.waiting.is_some(), "{st:?}");
    let before = project_files(f.root());
    let now: sherpa_base::Timestamp = "2027-01-20T10:00:00Z".parse().unwrap();
    let groups = flow::inbox::list(f.root(), &f.w.settings, now).unwrap();
    assert_eq!(project_files(f.root()), before);
    assert_ne!(groups.len(), 0);
    for g in &groups {
        assert!(g.items.iter().all(|i| i.question.subject == g.subject));
        assert!(g.items.iter().all(|i| i.flow == f.id()));
    }
    let judge = groups
        .iter()
        .flat_map(|g| g.items.iter())
        .find(|i| i.question.by == "judge");
    assert!(judge.is_some(), "{groups:?}");
}

const LOAN_LIST: &str = "Sources/LendLoans/LoanListModel.swift";

fn diff_of(path: &str) -> String {
    format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1,2 @@\n line\n+// the person's line\n")
}

fn code_request(diff: String) -> flow::start::Request {
    flow::start::Request {
        kind: Some(Kind::Code),
        target: Some("ios".to_owned()),
        diff: Some(diff),
        ..flow::start::Request::default()
    }
}

// spec: FS-FLOW-38, FS-FLOW-02, FS-FLOW-03
#[test]
fn fs_flow_38_diff_finds_its_feature() {
    let f = Flow::after_e01(g2_support::none());
    let file = f.root().join("generated/ios").join(LOAN_LIST);
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.extend_from_slice(b"// the person's line\n");
    std::fs::write(&file, &bytes).unwrap();
    let id = f.start(code_request(diff_of(LOAN_LIST))).unwrap();
    let record = f.record();
    assert_eq!((record.kind, record.entry), (Kind::Code, Entry::Diff));
    let code = record.code.unwrap();
    assert_eq!(code.target, "ios");
    assert_eq!(code.irs, ["lend.loans"]);
    // The person's bytes, as they are on disk.
    assert_eq!(code.files[LOAN_LIST], sherpa_base::Hash::of_bytes(&bytes));
    assert!(
        f.root()
            .join(format!(".sherpa/changes/{id}/diff.patch"))
            .exists()
    );
    // FS-FLOW-40: the token rung is the first step.
    assert_eq!(
        f.status().next,
        Some(sherpa_engine::interview::status::Next::Token)
    );
}

// spec: FS-FLOW-38
#[test]
fn fs_flow_38_test_only_diff_is_refused() {
    let f = Flow::after_e01(g2_support::none());
    let err = f
        .start(code_request(diff_of("Tests/LendLoans/vectors.json")))
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert!(format!("{err:?}").contains("diff/no-unit"), "{err:?}");
    assert!(flow::all(f.root()).iter().all(|r| r.kind != Kind::Code));
}

// spec: FS-FLOW-04, FS-FLOW-02
#[test]
fn fs_flow_04_diff_outside_target_is_refused() {
    let f = Flow::after_e01(g2_support::none());
    let before = project_files(f.root());
    let err = f
        .start(code_request(diff_of("native/ios/Extra.swift")))
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert!(format!("{err:?}").contains("diff/paths"), "{err:?}");
    assert_eq!(project_files(f.root()), before);
    // FS-FLOW-02: parameters of two entries are refused before anything is written.
    let err = f
        .start(flow::start::Request {
            kind: Some(Kind::Spec),
            ir: Some("lend.loans".to_owned()),
            intent: Some(E04_INTENT.to_owned()),
            diff: Some(diff_of(LOAN_LIST)),
            ..flow::start::Request::default()
        })
        .unwrap_err();
    assert_eq!(err.exit(), 2);
    assert!(format!("{err:?}").contains("flow/entry"), "{err:?}");
    assert_eq!(project_files(f.root()), before);
}

fn reference_e04() -> Flow {
    let f = Flow::after_e01(e04_over());
    f.start_e04();
    f.run();
    f.confirm();
    f.to_done();
    f
}

// spec: FS-FLOW-65, FS-FLOW-64, FS-FLOW-66
#[test]
fn fs_flow_65_kill_at_every_failpoint_each_kind() {
    // E04, the intent.
    let reference = reference_e04();
    let f = Flow::after_e01(e04_over());
    let stopped = f.drive_killed(|f| {
        f.start(flow::start::Request {
            kind: Some(Kind::Spec),
            ir: Some("lend.loans".to_owned()),
            intent: Some(E04_INTENT.to_owned()),
            ..flow::start::Request::default()
        })
    });
    for point in [
        "start.record",
        "step.running",
        "intent.operation",
        "stage.frozen",
        "apply.journal",
    ] {
        assert!(stopped.iter().any(|p| p == point), "{point}: {stopped:?}");
    }
    flow_support::same_end(f.root(), reference.root());
    let calls: std::collections::BTreeSet<String> = f.w.calls().into_iter().collect();
    let want: std::collections::BTreeSet<String> = reference.w.calls().into_iter().collect();
    assert_eq!(calls, want);
}

// spec: FS-FLOW-65
#[test]
fn fs_flow_65_kill_at_every_failpoint_rename() {
    let reference = Flow::after_e01(g2_support::none());
    reference.start_e05().unwrap();
    reference.run();
    reference.to_done();
    let f = Flow::after_e01(g2_support::none());
    let stopped = f.drive_killed(Flow::start_e05);
    for point in [
        "start.record",
        "rename.journal",
        "stage.frozen",
        "apply.journal",
    ] {
        assert!(stopped.iter().any(|p| p == point), "{point}: {stopped:?}");
    }
    flow_support::same_end(f.root(), reference.root());
}

// spec: FS-FLOW-01
#[test]
fn fs_flow_01_start_writes_one_record() {
    let w = interview_support::World::new(interview_support::e01_answers());
    let id = flow::start::start(
        &w.env(),
        &flow::start::Request {
            kind: Some(Kind::Create),
            brief: Some("lend".to_owned()),
            request: Some(interview_support::REQUEST.to_owned()),
            author: AUTHOR.to_owned(),
            ..flow::start::Request::default()
        },
    )
    .unwrap();
    let records: Vec<String> = std::fs::read_dir(w.root().join(".sherpa/changes"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            std::path::Path::new(n)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("yaml"))
        })
        .collect();
    assert_eq!(records, [format!("{id}.yaml")]);
    assert!(id.to_string().starts_with("CH-"));
    assert_eq!(
        flow::read(w.root(), &id).unwrap().title,
        interview_support::REQUEST
    );
}

// spec: FS-FLOW-01
#[test]
fn fs_flow_01_unknown_flow_is_usage() {
    let w = interview_support::World::new(interview_support::e01_answers());
    let unknown: sherpa_base::RecordId = "CH-0193a4f2-7c1e-7d3a-9b2f-000000000000".parse().unwrap();
    let err = flow::drive::next(&w.env(), &unknown).unwrap_err();
    assert_eq!(err.exit(), 2, "{err:?}");
    assert!(format!("{err:?}").contains("flow/unknown"), "{err:?}");
}

// spec: FS-FLOW-14
#[test]
fn fs_flow_14_major_needs_the_person() {
    let f = Flow::after_e01(e04_over());
    f.start_e04();
    f.run();
    f.confirm();
    // The revised draft no longer provides `openFriends`.
    let snapshot = Snapshot::read(f.root()).unwrap();
    let before = snapshot.working["lend.loans"].data.clone();
    let mut after = before.clone();
    after["provides"] = serde_json::json!(["main"]);
    sherpa_ir::ops::record(
        f.root(),
        "lend.loans",
        Some(&before),
        &after,
        sherpa_ir::ops::By::Revise,
        sherpa_ir::ops::Provenance::default(),
    )
    .unwrap();
    let st = f.run();
    let w = st.waiting.unwrap();
    let record = f.record();
    let q = record
        .questions
        .iter()
        .find(|q| Some(q.id) == w.flow_question)
        .unwrap_or_else(|| panic!("{w:?}"));
    assert_eq!(q.by, flow::Source::Version);
    assert!(q.proposed.is_none());
    assert_eq!(
        q.options
            .iter()
            .map(|o| o.text.as_str())
            .collect::<Vec<_>>(),
        ["yes", "no"]
    );
    assert_eq!(draft_version(&f, "lend.loans"), "0.2.0");
    let id = f.id();
    f.with_env(|env| {
        flow::acts::answer(
            env,
            &id,
            &flow::acts::Answer {
                question: Some(q.id.to_string()),
                text: "yes".to_owned(),
                author: AUTHOR.to_owned(),
            },
        )
    })
    .unwrap();
    assert_eq!(draft_version(&f, "lend.loans"), "1.0.0");
}

/// E04 whose bumped dependent `lend.app` gets an intent judge's question: a brief entry nothing in
/// the composition says (decision 0210).
fn e04_with_a_dependent_question() -> Flow {
    let f = Flow::after_e01(g2_support::combine(
        e04_over(),
        g2_support::by_prefix(vec![(
            "g2.intent:lend.app:",
            serde_json::json!({"entries": [{
                "entry": "R-13", "verdict": "absent",
                "quoteBrief": "the lend form says to add a friend first",
                "why": "Nothing says it."
            }]}),
        )]),
    ));
    f.start_e04();
    f.run();
    f.confirm();
    f
}

/// Runs the flow until it waits on a judge question about `ir`, answering the others as
/// `to_packet` does. Returns the question's finding.
fn to_judge_question_on(f: &Flow, ir: &str) -> sherpa_base::RecordId {
    for _ in 0..20 {
        let st = f.run();
        let w = st.waiting.unwrap();
        assert!(
            !w.acts.contains(&Act::GreenLight),
            "no question on {ir} before the packet"
        );
        assert_eq!(w.acts, [Act::Decide], "{w:?}");
        let finding = w.finding.unwrap();
        let asked = w.list.iter().find(|a| a.id == finding.to_string()).unwrap();
        if asked.subject == ir {
            assert_eq!(asked.by, "judge");
            return finding;
        }
        let open = sherpa_engine::gate::evaluator::open(f.root(), &f.id()).unwrap();
        if open.iter().any(|e| e.id == finding) {
            f.decide(sherpa_engine::gate::evaluator::YES, Some("It is intended."));
        } else {
            f.decide("change", Some(&g2_support::keyed_judge_answer()));
        }
    }
    panic!("no judge question on {ir}: {:?}", f.status());
}

// spec: FS-FLOW-28, FS-FLOW-23, FS-FLOW-26
#[test]
fn fs_flow_28_bumped_dependent_runs_the_g2_judges() {
    let f = e04_with_a_dependent_question();
    let finding = to_judge_question_on(&f, "lend.app");
    // The judges ran on the bumped composition; no packet waits while its question is open.
    let calls = f.w.calls();
    assert!(
        calls.iter().any(|l| l.starts_with("g2.intent:lend.app:")),
        "{calls:?}"
    );
    let record = f.record();
    assert_eq!(record.dependents, ["lend.app"]);
    assert!(record.attempts.iter().all(|a| a.packet.is_none()));
    let snapshot = Snapshot::read(f.root()).unwrap();
    assert_eq!(draft_version(&f, "lend.app"), "0.1.0");
    assert_eq!(
        snapshot.working["lend.app"].ir.header().status,
        sherpa_ir::model::Status::Frozen
    );
    // Kept: the staging goes on and the packet freezes the dependent at its new minor version.
    let st = f.status();
    assert_eq!(st.waiting.unwrap().finding, Some(finding));
    f.decide("keep", Some("The composition need not say it."));
    let packet = f.to_packet();
    let p = flow::packet::read(f.root(), &f.id(), &packet).unwrap();
    let app = p.freezes.iter().find(|x| x.ir == "lend.app").unwrap();
    assert_eq!(app.version, "0.2.0");
    assert_eq!(app.level.as_deref(), Some("minor"));
    f.green_light(&packet);
    assert_eq!(f.run().phase, Phase::Done);
    let snapshot = Snapshot::read(f.root()).unwrap();
    assert!(snapshot.frozen["lend.app"].contains_key(&"0.2.0".parse().unwrap()));
}

// spec: FS-FLOW-23
#[test]
fn fs_flow_23_change_on_a_dependent_joins_the_flow() {
    let f = e04_with_a_dependent_question();
    to_judge_question_on(&f, "lend.app");
    f.decide("change", Some("Say that a friend is added first."));
    let st = f.status();
    assert_eq!(
        st.next,
        Some(sherpa_engine::interview::status::Next::Join {
            ir: "lend.app".to_owned()
        }),
        "{st:?}"
    );
    f.next().unwrap();
    // Held by the flow at its next minor version, requiring the new `lend.loans`; then its reviser.
    assert_eq!(draft_version(&f, "lend.app"), "0.2.0");
    let record = f.record();
    assert!(record.irs.iter().any(|h| h.ir == "lend.app"), "{record:?}");
    let snapshot = Snapshot::read(f.root()).unwrap();
    assert!(
        snapshot.working["lend.app"]
            .ir
            .header()
            .requires
            .iter()
            .filter(|r| r.ir == "lend.loans")
            .all(|r| r.version.to_string() == "^0.2.0")
    );
    let held = flow::start::holder(f.root(), "lend.app").unwrap();
    assert_eq!(held.id, f.id());
}

// spec: FS-FLOW-60, FS-FLOW-06
#[test]
fn fs_flow_60_branch_is_created() {
    let f = Flow::after_e01(e04_over());
    let commit = flow_support::committed(f.root());
    let id = f
        .start(flow::start::Request {
            kind: Some(Kind::Spec),
            ir: Some("lend.loans".to_owned()),
            intent: Some(E04_INTENT.to_owned()),
            branch: true,
            ..flow::start::Request::default()
        })
        .unwrap();
    let head = flow_support::git(f.root(), &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(head.trim(), format!("flow/{id}"));
    let record = f.record();
    assert!(record.params.branch);
    assert_eq!(record.base.commit.as_deref(), Some(commit.as_str()));
    // The engine never commits, merges or moves another branch.
    let main = flow_support::git(f.root(), &["rev-parse", "main"]);
    assert_eq!(main.trim(), commit);
}

// spec: FS-FLOW-60
#[test]
fn fs_flow_60_branch_outside_git_is_refused() {
    let f = Flow::after_e01(e04_over());
    let before = project_files(f.root());
    let e = f
        .start(flow::start::Request {
            kind: Some(Kind::Spec),
            ir: Some("lend.loans".to_owned()),
            intent: Some(E04_INTENT.to_owned()),
            branch: true,
            ..flow::start::Request::default()
        })
        .unwrap_err();
    assert_eq!((e.exit(), e.rule().as_deref()), (5, Some("flow/no-git")));
    assert_eq!(project_files(f.root()), before);
}

/// E04 with the intent judge's question on the bumped `lend.app` until its draft says a friend is
/// added first, and the reviser that says so (FS-FLOW-23).
fn join_over() -> g2_support::Over {
    g2_support::combine(
        e04_over(),
        std::sync::Arc::new(|r: &sherpa_model::Request| {
            let l = r.label.as_str();
            if l.starts_with("g2.intent:lend.app:") && !g2_support::text(r).contains("added first")
            {
                return Some(serde_json::json!({"entries": [{
                    "entry": "R-13", "verdict": "absent",
                    "quoteBrief": "the lend form says to add a friend first",
                    "why": "Nothing says it."
                }]}));
            }
            l.starts_with("ir.revise:lend.app:").then(|| {
                serde_json::json!({
                    "operations": [{"file": "lend.app", "op": "replace", "at": "description",
                        "value": "The Lend app. A friend is added first."}],
                    "answers": []
                })
            })
        }),
    )
}

fn e04_request() -> flow::start::Request {
    flow::start::Request {
        kind: Some(Kind::Spec),
        ir: Some("lend.loans".to_owned()),
        intent: Some(E04_INTENT.to_owned()),
        ..flow::start::Request::default()
    }
}

// spec: FS-FLOW-65, FS-FLOW-23, FS-FLOW-28
#[test]
fn fs_flow_65_kill_at_every_failpoint_join() {
    let run = |killed: bool| -> (Flow, Vec<String>) {
        let f = Flow::after_e01(join_over());
        if killed {
            let stopped = f.drive_killed(|f| f.start(e04_request()));
            (f, stopped)
        } else {
            f.drive_clean(|f| f.start(e04_request()));
            (f, Vec::new())
        }
    };
    let (reference, _) = run(false);
    // The dependent joined the flow and froze at its next minor version.
    assert_eq!(draft_version(&reference, "lend.app"), "0.2.0");
    assert!(reference.record().irs.iter().any(|h| h.ir == "lend.app"));
    let (f, stopped) = run(true);
    for point in [
        "start.record",
        "step.running",
        "join.bump",
        "stage.frozen",
        "apply.journal",
    ] {
        assert!(stopped.iter().any(|p| p == point), "{point}: {stopped:?}");
    }
    flow_support::same_end(f.root(), reference.root());
}
