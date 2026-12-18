//! The reference scenarios through both fronts (14-protocol.md FS-PROTO-42, 16-reference-app.md
//! FS-APP-50): every scenario the engine's own tests run end to end runs again here, every step
//! and act a protocol call, once through the command line (in this process) and once through the
//! server (over its socket), each on a fresh private host built the same way (same seed, same
//! clock). Both projects must end byte-identical, with the same exits and gap-free seqs on the
//! wire, and the engine test's own final assertions must hold on each. The starting states are
//! built fresh by the engine's test support in this run; models are scripted, tools stood in by
//! the engine's `Lab`. Nothing reaches a model, Xcode or Gradle.

#![expect(clippy::unwrap_used, clippy::panic, reason = "tests fail by panicking")]
#![allow(
    dead_code,
    unused_imports,
    reason = "the engine's support modules are shared whole"
)]

mod e2e_support;
#[path = "../../sherpa-engine/tests/flow_support/mod.rs"]
mod flow_support;
#[path = "../../sherpa-engine/tests/g2_support/mod.rs"]
mod g2_support;
#[path = "../../sherpa-engine/tests/interview_support/mod.rs"]
mod interview_support;
#[path = "../../sherpa-server/tests/support/mod.rs"]
mod support;
#[path = "../../sherpa-engine/tests/write_support/mod.rs"]
mod write_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use e2e_support::{
    Both, Dev, Developer, FlowHost, Front, Line, Wire, both, hash, produced, reference,
};
use flow_support::{Flow, TARGETS, project_files};
use g2_support::{Over, by_prefix, keyed_judge_answer};
use interview_support::{AUTHOR, World};
use serde_json::{Value, json};
use sherpa_base::{Hash, IdSource as _, RecordId};
use sherpa_brief::model::{LinkKind, TurnBody};
use sherpa_engine::flow::{self, Outcome as AttemptOutcome, Source, State};
use sherpa_engine::gate::evaluator;
use sherpa_engine::interview::status::{Next, Phase};
use sherpa_engine::interview::{Act, Settings, Status};
use sherpa_ir::project::Snapshot;
use sherpa_protocol::dispatch::Host as _;
use sherpa_testkit::authored::Authored;
use write_support::Stage;

// ---------------------------------------------------------------------------------------------
// Shared checks of the engine's tests.
// ---------------------------------------------------------------------------------------------

/// E01's three brief files, as the interview leaves them.
const NAMES: [&str; 3] = [
    "lend.1.functional.yaml",
    "lend.2.architecture.yaml",
    "lend.brief.yaml",
];

/// The eight files of Lend, in freeze order.
const FREEZE_ORDER: [&str; 8] = [
    "lend.domain",
    "lend.clock",
    "lend.contacts",
    "lend.loan-store",
    "lend.reminders",
    "lend.friends",
    "lend.loans",
    "lend.app",
];

/// The phases a record's steps passed, in order (FS-FLOW-10).
fn phases(record: &flow::FlowRecord) -> Vec<Phase> {
    let mut out: Vec<Phase> = Vec::new();
    for s in &record.steps {
        if out.last() != Some(&s.phase) {
            out.push(s.phase);
        }
    }
    out
}

fn approvals_of(f: &Flow, id: &RecordId) -> usize {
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

fn generated(f: &Flow, target: &str) -> BTreeMap<String, Vec<u8>> {
    let prefix = format!("generated/{target}/");
    project_files(f.root())
        .into_iter()
        .filter(|(p, _)| p.starts_with(&prefix))
        .collect()
}

/// `fs_flow_71_e01_end_to_end`'s end: done, one applied attempt, the eight files frozen at 0.1.0
/// as the reference Lend's, both trees, one approval, no staging copy left.
fn e01_done(f: &Flow) {
    let record = f.record();
    assert_eq!(record.state, State::Done);
    assert_eq!(record.attempts.len(), 1);
    assert_eq!(record.attempts[0].outcome, Some(AttemptOutcome::Applied));
    assert_eq!(
        phases(&record),
        [
            Phase::Interview,
            Phase::Ir,
            Phase::G2,
            Phase::GreenLight,
            Phase::Apply
        ],
    );
    let snapshot = Snapshot::read(f.root()).unwrap();
    for ir in FREEZE_ORDER {
        let versions = snapshot.frozen.get(ir).unwrap();
        assert_eq!(
            versions.keys().map(ToString::to_string).collect::<Vec<_>>(),
            ["0.1.0"],
            "{ir}"
        );
        let (_, entry) = versions.last_key_value().unwrap();
        let mut got = entry.data.clone();
        let mut want = write_support::fixture_data(ir);
        for d in [&mut got, &mut want] {
            let o = d.as_object_mut().unwrap();
            o.remove("status");
            o.remove("frozen");
        }
        assert_eq!(got, want, "{ir}");
    }
    for t in TARGETS {
        assert!(
            f.root().join(format!(".sherpa/locks/{t}.json")).exists(),
            "{t}"
        );
        assert!(f.root().join(format!("generated/{t}")).is_dir(), "{t}");
    }
    assert_eq!(flow::green::all(f.root()).len(), 1);
    let st = f.status();
    assert!(st.next.is_none() && st.waiting.is_none());
    assert!(!f.root().join(flow::stage::copy_dir(&f.id())).exists());
}

/// The interview's brief files are Lend's fixture, byte for byte.
fn e01_briefs(w: &World) {
    for name in NAMES {
        assert!(
            w.file(name) == interview_support::fixture_text(name),
            "{name} differs from the fixture"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// E01 in full.
// ---------------------------------------------------------------------------------------------

/// An empty Lend with the person's motion tokens, a project (an empty `.sherpa/`, which the
/// command line looks for, FS-PROTO-31) and nothing in it yet: E01's interview and IR answers, then E01's
/// Verify-on answers (the judge's guess, the reviser's patch), then "nothing found" for every
/// judge, as `Flow::e01` answers on its Verify stage.
fn empty_lend() -> Flow {
    let base = write_support::answerer(write_support::e01_ir_answers());
    let over = g2_support::combine(g2_support::none(), flow_support::e01_over());
    let w = World::with_answerer(
        Box::new(move |r: &sherpa_model::Request| {
            over(r)
                .or_else(|| base(r))
                .or_else(|| g2_support::nothing(r.label.as_str()))
        }),
        "",
        Settings::default(),
    );
    interview_support::copy_dir(
        &write_support::ir_fixture().join("tokens"),
        &w.root().join("tokens"),
    );
    std::fs::create_dir(w.root().join(".sherpa")).unwrap();
    Flow::from_world(w)
}

/// Verify to `done` as the engine's E01 tests drive it: the judges' and the evaluator's
/// questions answered, the one green light on the staged packet.
fn verify_to_done(d: &mut Dev<'_>) {
    d.reach_done();
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-71, FS-FLOW-37, FS-FLOW-10, FS-BRIEF-18, FS-WRITE-12, FS-APP-12
#[test]
fn fs_proto_42_e01_in_full_over_both_fronts() {
    let ran = both(empty_lend, |d| {
        d.interview(&mut Developer::of("e01"), interview_support::confirmed);
        // e01_leaves_lend_brief_fixture: the interview leaves Lend's brief files.
        e01_briefs(&d.f.w);
        d.ir_phase();
        // e01_writing_reproduces_lend's stage: the IR phase reached Verify.
        assert!(write_support::at_verify(&d.status()));
        verify_to_done(d);
    });
    ran.announced_done();
    let reference = flow_support::done_stage().root.path();
    for f in ran.each() {
        e01_done(f);
        // The trees are those of E01 driven by the engine from its Verify stage.
        for t in TARGETS {
            let prefix = format!("generated/{t}/");
            let want: BTreeMap<String, Vec<u8>> = project_files(reference)
                .into_iter()
                .filter(|(p, _)| p.starts_with(&prefix))
                .collect();
            assert_eq!(generated(f, t), want, "{t}");
        }
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

/// The helpers on `w`, its root made a project (an empty `.sherpa/`, FS-PROTO-31).
fn project(w: World) -> Flow {
    std::fs::create_dir(w.root().join(".sherpa")).unwrap();
    Flow::from_world(w)
}

// ---------------------------------------------------------------------------------------------
// E02, E03.
// ---------------------------------------------------------------------------------------------

// spec: FS-PROTO-42, FS-PROTO-39, FS-BRIEF-38, FS-BRIEF-29, FS-BRIEF-25, FS-APP-15, FS-APP-28
#[test]
fn fs_proto_42_e02_over_both_fronts() {
    let ran = both(
        || project(World::new(interview_support::e02_answers())),
        |d| {
            let mut dev = Developer::of("e02");
            d.interview(&mut dev, interview_support::confirmed);
            let before = d.f.w.file("lend.2.architecture.yaml");
            let opened = d.f.root().join(".sherpa/briefs/lend.3.amendment.yaml");
            d.interview(&mut dev, |_| opened.exists());
            // fs_brief_38: the amendment opens link 3 about R-6; the closed link is unchanged;
            // the confirmation is cleared.
            let link3 = d.f.w.link(3);
            assert_eq!((link3.kind, link3.from), (LinkKind::Amendment, 81));
            let TurnBody::Amendment(a) = &link3.turns[0].body else {
                panic!("turn 81 is not an amendment")
            };
            assert_eq!(
                a.about.iter().map(ToString::to_string).collect::<Vec<_>>(),
                ["R-6"]
            );
            assert_eq!(d.f.w.file("lend.2.architecture.yaml"), before);
            assert!(d.f.record().confirmed.is_none());
            d.interview(&mut dev, |_| false);
        },
    );
    for f in ran.each() {
        let w = &f.w;
        // fs_brief_29: R-6 amended, the chain of three links, confirmed again on the new brief.
        let brief = w.brief();
        let r6 = brief
            .results
            .iter()
            .find(|r| r.id.to_string() == "R-6")
            .unwrap();
        assert!(r6.statement.contains("08:00"), "{}", r6.statement);
        assert_eq!(r6.turns, [13, 15, 81]);
        let chain: Vec<String> = brief.chain.iter().map(|c| c.link.to_string()).collect();
        assert_eq!(chain, ["lend.1", "lend.2", "lend.3"]);
        assert_eq!(w.status().next, Some(Next::Clarify));
        let c = f.record().confirmed.unwrap();
        assert_eq!(c.link.to_string(), "lend.3");
        assert_eq!(c.brief, brief.hash().unwrap());
        // e02_architecture_link_is_interviewed_then_accepted.
        let link2 = w.link(2);
        let questions = link2
            .turns
            .iter()
            .filter(|t| matches!(t.body, TurnBody::Question(_)))
            .count();
        assert_eq!(questions, 12);
        assert!(
            link2
                .turns
                .iter()
                .any(|t| matches!(t.body, TurnBody::Accept(_)))
        );
        assert_eq!(brief.architecture.len(), 10);
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

/// Lend's confirmed brief (the fixture's links) with E03's interviewer answers; E01's flow ID is
/// taken by the fixture's links (`fs_brief_39_e03_unchanged_opens_no_architecture_link`).
fn e03_lend() -> Flow {
    let mut answers = interview_support::e01_answers();
    answers.insert(
        "interview.turn:lend.3:58",
        json!({"kind": "question", "question": "Who is in a group?", "topic": "terms",
               "settled": {"steps": "new"}}),
    );
    answers.insert(
        "brief.merge:lend.3:59:1",
        json!({"results": [{"id": "new",
                            "statement": "I can lend one thing to a group of friends.",
                            "turns": [57]}]}),
    );
    let w = World::with(answers, "", Settings::default());
    interview_support::copy_dir(
        &interview_support::fixture().join(".sherpa"),
        &w.root().join(".sherpa"),
    );
    let _ = w.ids.next();
    Flow::from_world(w)
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-BRIEF-39
#[test]
fn fs_proto_42_e03_functional_phase_over_both_fronts() {
    let ran = both(e03_lend, |d| {
        d.f.w.clock.turn(57);
        let id = d
            .start(json!({
                "kind": "spec",
                "brief": "lend",
                "request": "Let me lend one thing to a group of friends.",
            }))
            .unwrap()
            .to_string();
        d.act("flow.next", json!({"id": id}));
        d.f.w.clock.turn(59);
        d.act("flow.review", json!({"id": id}));
        d.act("flow.next", json!({"id": id}));
        let packet = interview_support::packet_of(&d.status()).unwrap();
        d.f.w.clock.turn(60);
        d.act(
            "flow.ready",
            json!({"id": id, "phase": "functional", "packet": hash(&packet), "then": "unchanged"}),
        );
    });
    for f in ran.each() {
        let files = sherpa_brief::load::link_files(f.root(), "lend").unwrap();
        assert_eq!(files.len(), 3, "{files:?}");
        let record = f.record();
        let c = record.confirmed.clone().unwrap();
        assert_eq!((c.link.to_string(), c.turn), ("lend.3".to_owned(), 60));
        assert_eq!(f.status().next, Some(Next::Clarify));
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

// ---------------------------------------------------------------------------------------------
// E04, E05.
// ---------------------------------------------------------------------------------------------

/// E04's intent on `lend.loans`.
fn e04_start() -> Value {
    json!({"kind": "spec", "ir": "lend.loans", "intent": flow_support::E04_INTENT})
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-73, FS-FLOW-10, FS-FLOW-70, FS-REL-25, FS-FLOW-77
#[test]
fn fs_proto_42_e04_over_both_fronts() {
    let release = |f: &Flow| -> BTreeMap<String, Vec<u8>> {
        project_files(f.root())
            .into_iter()
            .filter(|(p, _)| p.starts_with(".sherpa/release/"))
            .collect()
    };
    let make = || Flow::after_e01(flow_support::e04_over());
    let release_before = release(&make());
    let ran = both(make, |d| {
        d.start(e04_start()).unwrap();
        d.run();
        d.confirm();
        d.reach_done();
    });
    ran.announced_done();
    for f in ran.each() {
        let record = f.record();
        assert_eq!(record.state, State::Done);
        assert_eq!(
            phases(&record),
            [Phase::Ir, Phase::G2, Phase::GreenLight, Phase::Apply],
            "{:?}",
            record.steps
        );
        let snapshot = Snapshot::read(f.root()).unwrap();
        let loans = &snapshot.frozen["lend.loans"];
        assert!(loans.contains_key(&"0.2.0".parse().unwrap()), "{loans:?}");
        let st = f.status();
        assert!(st.next.is_none() && st.waiting.is_none());
        let counts = flow::inbox::counts(&record);
        assert_eq!(counts.decisions, 1, "{counts:?}");
        assert!(counts.interactions >= 2, "{counts:?}");
        assert_eq!(release(f), release_before);
        assert_eq!(approvals_of(f, &record.id), 1);
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-74, FS-FLOW-20, FS-FLOW-77
#[test]
fn fs_proto_42_e05_over_both_fronts() {
    let ran = both(
        || Flow::after_e01(g2_support::none()),
        |d| {
            d.start(json!({"kind": "spec", "ir": "lend.domain", "element": "LoanLifecycle", "to": "LoanLife"}))
                .unwrap();
            let calls = d.f.w.calls().len();
            let st = d.run();
            // The rename step, then Verify on the programs alone: no model call (FS-FLOW-20).
            let spent: Vec<String> = d.f.w.calls()[calls..].to_vec();
            assert!(
                spent.iter().all(|l| l.starts_with("g3.")),
                "{spent:?} at {st:?}"
            );
            d.reach_done();
        },
    );
    ran.announced_done();
    for f in ran.each() {
        let snapshot = Snapshot::read(f.root()).unwrap();
        assert_eq!(draft_version(f, "lend.domain"), "1.0.0");
        assert!(snapshot.working["lend.loans"].ir.header().version > "0.1.0".parse().unwrap());
        let log =
            std::fs::read_to_string(f.root().join(sherpa_ir::ops::log_path("lend.loans"))).unwrap();
        assert!(log.contains("\"by\":\"rename\""), "{log}");
        let text = std::fs::read_to_string(f.root().join(".sherpa/ir/lend.loans.yaml")).unwrap();
        assert!(text.contains("domain.LoanLife"), "{text}");
        assert!(!text.contains("LoanLifecycle"), "{text}");
        for t in TARGETS {
            let lock =
                std::fs::read_to_string(f.root().join(format!(".sherpa/locks/{t}.json"))).unwrap();
            assert_ne!(lock, "");
        }
        let record = f.record();
        assert_eq!(record.state, State::Done);
        assert_eq!(approvals_of(f, &record.id), 1);
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

// ---------------------------------------------------------------------------------------------
// The code flows: E06, E07, E09 (flow_code.rs's helpers).
// ---------------------------------------------------------------------------------------------

const LOAN_LIST: &str = "Sources/LendLoans/LoanListModel.swift";
const FRIEND_LIST: &str = "Sources/LendFriends/FriendListModel.swift";
const LINE: &str = "// a light tap when a loan is saved\n";
const E06_INTENT: &str = "Saving a loan should be felt as a light tap; nothing else changes.";

/// Appends the person's line to `path` of `target`, and returns the diff that says so.
fn edit(f: &Flow, target: &str, path: &str) -> String {
    let file = f.root().join("generated").join(target).join(path);
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.extend_from_slice(LINE.as_bytes());
    std::fs::write(&file, &bytes).unwrap();
    format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1,2 @@\n line\n+{LINE}")
}

fn code_start(target: &str, diff: &str) -> Value {
    json!({"kind": "code", "target": target, "diff": diff})
}

fn reader(questions: &Value) -> (&'static str, Value) {
    ("flow.read:", json!({ "questions": questions }))
}

fn one_question() -> Value {
    json!([{
        "question": "What should a person notice when a loan is saved?",
        "options": ["A light tap under the finger", "Nothing new"],
        "proposed": "A light tap under the finger"
    }])
}

fn e06_over() -> Over {
    by_prefix(vec![
        reader(&one_question()),
        (
            "flow.crossPlatform:",
            json!({
                "notices": true,
                "behaviour": "A light tap is felt when a loan is saved.",
                "proposal": "When a loan is saved, the app gives a light tap."
            }),
        ),
        (
            "ir.revise:lend.loans:",
            json!({
                "operations": [{
                    "file": "lend.loans",
                    "op": "replace",
                    "at": "screens/LoanList/description",
                    "value": "The loans that are lent or due, due ones first; a light tap is felt when a loan is saved."
                }],
                "answers": [{"finding": "failure/spec:lend.loans", "answer": "patch"}]
            }),
        ),
    ])
}

fn e07_over() -> Over {
    by_prefix(vec![(
        "flow.crossPlatform:",
        json!({
            "notices": true,
            "behaviour": "Each row shows a little more space around it.",
            "gap": "A way to say how much space a list row keeps around it."
        }),
    )])
}

fn e09_over() -> Over {
    g2_support::combine(
        Arc::new(|r: &sherpa_model::Request| {
            if !r.label.as_str().starts_with("ir.revise:lend.loans:")
                || !g2_support::text(r).contains("add a variance")
            {
                return None;
            }
            Some(json!({
                "operations": [{
                    "file": "lend.loans",
                    "op": "add",
                    "at": "variances",
                    "value": [{
                        "id": "dueBadgeText",
                        "title": "The due badge's words",
                        "description": "The due badge says when a loan is due in the platform's own words.",
                        "element": "LoanDetail",
                        "targets": {"ios": "The due badge reads as a short phrase."},
                        "reason": "Each platform words the due badge in its own style."
                    }]
                }],
                "answers": [{"finding": "failure/spec:lend.loans", "answer": "patch"}]
            }))
        }),
        e06_over(),
    )
}

fn proposed(q: &flow::Question) -> String {
    q.proposed
        .clone()
        .unwrap_or_else(|| q.options[0].text.clone())
}

fn packet_of(f: &Flow, h: &Hash) -> flow::packet::GreenLightPacket {
    flow::packet::read(f.root(), &f.id(), h).unwrap()
}

/// What a driven code flow stopped at.
#[derive(Debug)]
enum Stop {
    Packet(Hash),
    Exception,
    Waits(Box<Status>),
}

/// How a code flow's waits are answered: a flow question by the question, the intent by its
/// round.
struct CodeScript<'s> {
    answer: &'s dyn Fn(&flow::Question) -> String,
    intent: &'s dyn Fn(u32) -> (String, bool),
}

impl Dev<'_> {
    /// Drives a code flow with `script` until a packet, the exception packet, or a wait the
    /// script does not answer (`Flow::drive` of `flow_code.rs`).
    fn drive(&mut self, script: &CodeScript<'_>, stop_at: impl Fn(&Status) -> bool) -> Stop {
        for _ in 0..60 {
            let st = self.run();
            if stop_at(&st) {
                return Stop::Waits(Box::new(st));
            }
            let Some(w) = st.waiting.clone() else {
                return Stop::Waits(Box::new(st));
            };
            if w.acts.contains(&Act::GreenLight) {
                return Stop::Packet(w.packet.unwrap());
            }
            if w.acts.contains(&Act::DecideFlow) {
                return Stop::Exception;
            }
            if w.acts.contains(&Act::Confirm) {
                self.confirm();
                continue;
            }
            if let Some(q) = w.flow_question {
                let record = self.f.record();
                let q = record.questions.iter().find(|x| x.id == q).unwrap();
                let text = (script.answer)(q);
                self.answer_question(&q.id.to_string(), &text);
                continue;
            }
            if w.acts == [Act::Decide] {
                self.decide_as_tests(w.finding);
                continue;
            }
            if w.acts.contains(&Act::Intent) {
                let round = u32::try_from(self.f.record().intents.len()).unwrap() + 1;
                let (text, neutral) = (script.intent)(round);
                self.intent(&text, neutral);
                continue;
            }
            return Stop::Waits(Box::new(st));
        }
        panic!("the flow did not stop: {:?}", self.f.status());
    }
}

fn e06_answer(q: &flow::Question) -> String {
    proposed(q)
}

fn e06_intent(_: u32) -> (String, bool) {
    (E06_INTENT.to_owned(), true)
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-75, FS-FLOW-40, FS-FLOW-42, FS-FLOW-44, FS-FLOW-46, FS-FLOW-47, FS-FLOW-49, FS-FLOW-77
#[test]
fn fs_proto_42_e06_over_both_fronts() {
    let make = || Flow::after_e01(e06_over());
    let android_before = generated(&make(), "android");
    let ran = both(make, |d| {
        let diff = edit(d.f, "ios", LOAN_LIST);
        d.start(code_start("ios", &diff)).unwrap();
        let script = CodeScript {
            answer: &e06_answer,
            intent: &e06_intent,
        };
        let Stop::Packet(packet) = d.drive(&script, |_| false) else {
            panic!("no packet: {:?}", d.f.status());
        };
        // FS-FLOW-47: the packet shows the edited file's fate `start`.
        let p = packet_of(d.f, &packet);
        assert!(
            p.fates
                .iter()
                .any(|x| x.path == LOAN_LIST && x.target == "ios" && x.fate == "start"),
            "{:?}",
            p.fates
        );
        d.green_light(&packet);
        assert_eq!(d.run().phase, Phase::Done);
    });
    ran.announced_done();
    for f in ran.each() {
        let person = std::fs::read_to_string(
            flow_support::done_stage()
                .root
                .path()
                .join("generated/ios")
                .join(LOAN_LIST),
        )
        .unwrap()
            + LINE;
        let record = f.record();
        let code = record.code.clone().unwrap();
        let rungs: Vec<(&str, bool)> = code
            .rungs
            .iter()
            .map(|r| (r.rung.as_str(), r.held))
            .collect();
        assert_eq!(
            rungs,
            [("token", false), ("neutral", true), ("backport", true)],
            "{:?}",
            code.rungs
        );
        assert!(code.rungs.iter().all(|r| !r.reason.is_empty()));
        assert!(
            record
                .questions
                .iter()
                .any(|q| q.by == Source::Reader && q.answer.is_some())
        );
        assert!(
            record
                .questions
                .iter()
                .any(|q| q.by == Source::CrossPlatform
                    && q.answer.as_ref().unwrap().text == "accept")
        );
        let last = code.checks.last().unwrap();
        assert!(last.passed && last.c2 && last.c3 && last.walks, "{last:?}");
        assert!(code.checks.len() >= 2, "{:?}", code.checks);
        let snapshot = Snapshot::read(f.root()).unwrap();
        assert!(
            snapshot.frozen["lend.loans"].contains_key(&"0.2.0".parse().unwrap()),
            "{:?}",
            snapshot.frozen["lend.loans"].keys()
        );
        let android = generated(f, "android");
        let key = format!("generated/android/{LOAN_LIST}");
        assert_ne!(android[&key], android_before[&key]);
        let previous = f.writer.previous.lock().unwrap().clone();
        assert!(
            previous.iter().any(|(p, prev)| p == LOAN_LIST
                && prev
                    .as_deref()
                    .is_some_and(|b| b.contains(LINE.trim()) && person.contains(b.trim()))),
            "{previous:?}"
        );
        assert_eq!(approvals_of(f, &record.id), 1);
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

/// E07's Android edit: model units of both features.
fn e07_diff(f: &Flow) -> String {
    let a = edit(f, "android", LOAN_LIST);
    let b = edit(f, "android", FRIEND_LIST);
    format!("{a}{b}")
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-76, FS-FLOW-48, FS-FLOW-46, FS-FLOW-50, FS-FLOW-53, FS-FLOW-54, FS-FLOW-77
#[test]
fn fs_proto_42_e07_over_both_fronts() {
    let make = || Flow::after_e01(e07_over());
    let ios_before = generated(&make(), "ios");
    let ran = both(make, |d| {
        let diff = e07_diff(d.f);
        d.start(code_start("android", &diff)).unwrap();
        let st = d.run();
        assert_eq!(st.waiting.unwrap().acts, [Act::DecideFlow]);
        // Parked, resumed, decided `continue`.
        d.decide_flow("park");
        assert_eq!(d.f.record().state, State::Parked);
        let id = d.id();
        d.act("flow.resume", json!({"id": id}));
        assert_eq!(d.status().waiting.unwrap().acts, [Act::DecideFlow]);
        d.decide_flow("continue");
        let rung = |q: &flow::Question| -> String {
            match (q.by, q.step.as_str()) {
                (Source::CrossPlatform, "gap") => "keep".to_owned(),
                (Source::PersonCode, "rung") => "unit platform-quirk".to_owned(),
                _ => proposed(q),
            }
        };
        let script = CodeScript {
            answer: &rung,
            intent: &e06_intent,
        };
        let Stop::Packet(packet) = d.drive(&script, |_| false) else {
            panic!("no packet: {:?}", d.f.status());
        };
        let p = packet_of(d.f, &packet);
        assert_eq!(
            p.fates.iter().filter(|x| x.fate == "kept").count(),
            2,
            "{:?}",
            p.fates
        );
        d.green_light(&packet);
        assert_eq!(d.run().phase, Phase::Done);
    });
    ran.announced_done();
    for f in ran.each() {
        assert_eq!(generated(f, "ios"), ios_before);
        let lock = sherpa_engine::generate::lock::read(f.root(), "android")
            .unwrap()
            .unwrap();
        let units = sherpa_engine::generate::person::read(f.root(), "android")
            .unwrap()
            .unwrap();
        let record = f.record();
        let gl = record.attempts.last().unwrap().green_light.unwrap();
        for path in [LOAN_LIST, FRIEND_LIST] {
            let before = std::fs::read(
                flow_support::done_stage()
                    .root
                    .path()
                    .join("generated/android")
                    .join(path),
            )
            .unwrap();
            let mut person = before;
            person.extend_from_slice(LINE.as_bytes());
            assert_eq!(
                lock.files[path].origin,
                sherpa_engine::generate::lock::Origin::Person
            );
            let u = &units.units[path];
            assert_eq!(u.reason.as_deref(), Some("platform-quirk"));
            assert_eq!(u.act, gl);
            assert_eq!(
                std::fs::read(f.root().join("generated/android").join(path)).unwrap(),
                person
            );
            assert!(
                f.root()
                    .join(sherpa_engine::generate::person::canonical_path(
                        "android", path
                    ))
                    .exists()
            );
        }
        let followup =
            std::fs::read_to_string(f.root().join(flow::code::cross::followup_path(&record.id)))
                .unwrap();
        assert!(followup.contains("space a list row keeps"), "{followup}");
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

/// Whether the flow waits on a question by `by`.
fn waits_on(f: &Flow, st: &Status, by: Source) -> bool {
    st.waiting
        .as_ref()
        .and_then(|w| w.flow_question)
        .is_some_and(|q| f.record().questions.iter().any(|x| x.id == q && x.by == by))
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-50, FS-FLOW-45
#[test]
fn fs_proto_42_e09_over_both_fronts() {
    let ran = both(
        || Flow::after_e01(e09_over()),
        |d| {
            let diff = edit(d.f, "ios", LOAN_LIST);
            d.start(code_start("ios", &diff)).unwrap();
            let answer = |q: &flow::Question| -> String {
                match (q.by, q.step.as_str()) {
                    (Source::Divergence, _) => "platform".to_owned(),
                    (Source::PersonCode, "rung") => "unit platform-quirk".to_owned(),
                    _ => proposed(q),
                }
            };
            let script = CodeScript {
                answer: &answer,
                intent: &e06_intent,
            };
            let f = d.f;
            let Stop::Waits(st) = d.drive(&script, |st| waits_on(f, st, Source::CrossPlatform))
            else {
                panic!("{:?}", d.f.status());
            };
            // The backport's check finds the person's code differing on the loan detail.
            *d.f.lab.diverge.lock().unwrap() = Some((
                "LoanDetail".to_owned(),
                "state".to_owned(),
                vec!["loseOne".to_owned()],
            ));
            d.answer_question(
                &st.waiting.unwrap().flow_question.unwrap().to_string(),
                "accept",
            );
            let Stop::Waits(st) = d.drive(&script, |st| waits_on(f, st, Source::Divergence)) else {
                panic!("{:?}", d.f.status());
            };
            // `platform`: on iOS the code holds as it is.
            d.answer_question(
                &st.waiting.unwrap().flow_question.unwrap().to_string(),
                "platform",
            );
            *d.f.lab.diverge.lock().unwrap() = None;
            let Stop::Packet(packet) = d.drive(&script, |_| false) else {
                panic!("no packet: {:?}", d.f.status());
            };
            let p = packet_of(d.f, &packet);
            assert!(
                p.fates
                    .iter()
                    .any(|x| x.path == LOAN_LIST && x.fate == "kept"),
                "{:?}",
                p.fates
            );
            d.green_light(&packet);
            assert_eq!(d.run().phase, Phase::Done);
        },
    );
    ran.announced_done();
    for f in ran.each() {
        let mut person = std::fs::read(
            flow_support::done_stage()
                .root
                .path()
                .join("generated/ios")
                .join(LOAN_LIST),
        )
        .unwrap();
        person.extend_from_slice(LINE.as_bytes());
        let record = f.record();
        assert!(
            record.questions.iter().any(|q| q.by == Source::Divergence
                && q.answer.as_ref().is_some_and(|a| a.text == "platform")),
            "{:?}",
            record.questions
        );
        let snapshot = Snapshot::read(f.root()).unwrap();
        let loans = &snapshot.working["lend.loans"].data;
        assert_eq!(loans["variances"][0]["element"], "LoanDetail", "{loans}");
        let lock = sherpa_engine::generate::lock::read(f.root(), "ios")
            .unwrap()
            .unwrap();
        assert_eq!(
            lock.files[LOAN_LIST].origin,
            sherpa_engine::generate::lock::Origin::Person
        );
        let units = sherpa_engine::generate::person::read(f.root(), "ios")
            .unwrap()
            .unwrap();
        let u = &units.units[LOAN_LIST];
        assert_eq!(u.reason.as_deref(), Some("platform-quirk"));
        let gl = record.attempts.last().unwrap().green_light.unwrap();
        assert_eq!(u.act, gl);
        let canonical = std::fs::read(f.root().join(
            sherpa_engine::generate::person::canonical_path("ios", LOAN_LIST),
        ))
        .unwrap();
        assert!(
            person.ends_with(&canonical) || canonical == person,
            "canonical copy"
        );
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

// ---------------------------------------------------------------------------------------------
// E08.
// ---------------------------------------------------------------------------------------------

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-34, FS-FLOW-33, FS-FLOW-77
#[test]
fn fs_proto_42_e08_over_both_fronts() {
    let ran = both(Flow::e01, |d| {
        let first = d.reach_packet();
        d.green_light(&first);
        // E08: the Android test of the friends feature passes at staging and fails at the apply.
        d.f.lab
            .test_fails
            .lock()
            .unwrap()
            .insert("lend.friends@android".to_owned(), u32::MAX);
        let before = project_files(d.f.root());
        assert_eq!(d.status().next, Some(Next::Apply));
        let (exit, _) = d.next();
        assert_eq!(exit, 3);
        assert_eq!(project_files(d.f.root()), before, "the project changed");
        // fs_flow_34_failure_after_green_light_is_a_question.
        let st = d.status();
        let w = st.waiting.unwrap();
        let q = d.f.record().questions.last().cloned().unwrap();
        assert_eq!(q.by, Source::Failure);
        assert_eq!(w.flow_question, Some(q.id));
        assert!(q.about.iter().any(|a| a == "lend.friends@android"), "{q:?}");
        assert_eq!(
            q.options
                .iter()
                .map(|o| o.text.as_str())
                .collect::<Vec<_>>(),
            ["spec", "hand", "pack"]
        );
        assert!(q.proposed.is_some());
        assert_eq!(
            d.f.record().attempts[0].outcome,
            Some(AttemptOutcome::Failed)
        );
        assert_ne!(d.status().next, Some(Next::Apply));
        // fs_flow_34_second_attempt_needs_a_second_green_light: the person's fix.
        d.f.lab.test_fails.lock().unwrap().clear();
        let id = d.id();
        d.act("flow.answer", json!({"id": id, "text": "hand"}));
        let st = d.run();
        let w = st.waiting.unwrap();
        assert_eq!(w.acts, [Act::GreenLight]);
        let second = w.packet.unwrap();
        assert_ne!(second, first);
        let (exit, v) = d.call("flow.greenLight", json!({"id": id, "packet": hash(&first)}));
        assert_eq!(exit, 5, "{v}");
        d.green_light(&second);
        assert_eq!(d.run().phase, Phase::Done);
    });
    ran.announced_done();
    for f in ran.each() {
        let id = f.id();
        let mine: Vec<_> = flow::green::all(f.root())
            .into_iter()
            .filter(|a| a.flow == id)
            .collect();
        assert_eq!(mine.len(), 2);
        assert_eq!(
            mine.iter().map(|a| a.attempt).collect::<BTreeSet<_>>(),
            BTreeSet::from([1, 2])
        );
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

// ---------------------------------------------------------------------------------------------
// E14: E01 and E06 under every failpoint.
// ---------------------------------------------------------------------------------------------

/// The failpoints stopped at.
fn stopped(f: &Flow) -> BTreeSet<String> {
    f.w.kill.stopped().into_iter().map(|(p, _)| p).collect()
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-BRIEF-42, FS-FLOW-65
#[test]
fn fs_proto_42_e14_e01_interview_under_failpoints() {
    let ran = both(
        || project(World::new(interview_support::e01_answers())),
        |d| {
            d.killing = true;
            d.f.w.kill.every_site();
            d.interview(&mut Developer::of("e01"), interview_support::confirmed);
            d.f.w.kill.off();
        },
    );
    for f in ran.each() {
        let points = stopped(f);
        for p in [
            "start.record",
            "settle.link",
            "ask.answered",
            "ask.turn",
            "answer.turn",
            "review.turn",
            "review.brief",
            "review.g1",
            "review.packet",
            "ready.turn",
            "propose.answered",
            "propose.packet",
            "accept.turn",
        ] {
            assert!(points.contains(p), "never stopped at {p}");
        }
        assert!(
            f.w.kill.stopped().len() > 60,
            "{}",
            f.w.kill.stopped().len()
        );
        e01_briefs(&f.w);
        let calls = f.w.calls();
        let unique: BTreeSet<&String> = calls.iter().collect();
        assert_eq!(unique.len(), calls.len(), "a call was made twice");
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

/// E01 at its brief's confirmation, kept once per test binary (`confirmed` of `write_e01.rs`).
fn confirmed_stage() -> &'static Stage {
    static CONFIRMED: OnceLock<Stage> = OnceLock::new();
    CONFIRMED.get_or_init(|| write_support::stage(interview_support::confirmed))
}

fn at_confirmed() -> Flow {
    Flow::from_world(write_support::from_stage(
        confirmed_stage(),
        Authored::new(),
        Settings::default(),
    ))
}

/// The IR phase to Verify.
fn ir_phase(d: &mut Dev<'_>) {
    d.ir_phase();
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-WRITE-32, FS-FLOW-65
#[test]
fn fs_proto_42_e14_e01_writing_under_failpoints() {
    let plain = reference(at_confirmed, ir_phase);
    let plain = &plain.0;
    let ran = both(at_confirmed, |d| {
        d.killing = true;
        d.f.w.kill.every_site();
        ir_phase(d);
        d.f.w.kill.off();
    });
    let sorted = |mut c: Vec<String>| {
        c.sort();
        c
    };
    let a = write_support::files_under(plain.root(), &[".sherpa", "strings"]);
    for f in ran.each() {
        assert_ne!(f.w.kill.stopped(), Vec::new());
        let b = write_support::files_under(f.root(), &[".sherpa", "strings"]);
        assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
        for (k, v) in &a {
            assert_eq!(Some(v), b.get(k), "{k}");
        }
        assert_eq!(sorted(plain.w.calls()), sorted(f.w.calls()));
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

/// E01 from Verify to `done` as `fs_flow_65_kill_at_every_failpoint_creation` drives it: each
/// wait answered, every other turn `flow.next`, whatever a failpoint stopped.
fn verify_to_done_killed(d: &mut Dev<'_>) {
    for _ in 0..2000 {
        let st = d.status();
        if st.phase == Phase::Done {
            return;
        }
        let id = d.id();
        match st.waiting {
            Some(w) if w.acts.contains(&Act::GreenLight) => {
                d.act(
                    "flow.greenLight",
                    json!({"id": id, "packet": hash(&w.packet.unwrap())}),
                );
            }
            Some(w) => d.decide_as_tests(w.finding),
            None => {
                d.next();
            }
        }
    }
    panic!("E01 did not reach done: {:?}", d.f.status());
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-65, FS-FLOW-64
#[test]
fn fs_proto_42_e14_e01_verify_to_done_under_failpoints() {
    // The reference end: E01 from Verify to `done` with no failpoint.
    let reference = reference(Flow::e01, verify_to_done_killed);
    let reference = &reference.0;
    let reference_files = project_files(reference.root());
    let reference_calls: BTreeSet<String> = reference.w.calls().into_iter().collect();
    let ran = both(Flow::e01, |d| {
        d.killing = true;
        d.f.w.kill.every_site();
        verify_to_done_killed(d);
        d.f.w.kill.off();
        assert_eq!(d.status().phase, Phase::Done);
    });
    ran.announced_done();
    for f in ran.each() {
        let points = stopped(f);
        for point in [
            "step.running",
            "stage.frozen",
            "stage.generated",
            "stage.g3",
            "stage.packet",
            "green.approval",
            "apply.copy",
            "apply.checked",
            "apply.journal",
        ] {
            assert!(points.contains(point), "{point} never reached: {points:?}");
        }
        let files = project_files(f.root());
        let named = |m: &BTreeMap<String, Vec<u8>>| {
            m.keys()
                .filter(|p| !p.starts_with(".sherpa/approvals/") && !p.starts_with(".sherpa/run/"))
                .cloned()
                .collect::<BTreeSet<_>>()
        };
        let (got, want) = (named(&files), named(&reference_files));
        assert_eq!(
            got.symmetric_difference(&want).collect::<Vec<_>>(),
            Vec::<&String>::new()
        );
        assert_eq!(flow::green::all(f.root()).len(), 1);
        for t in TARGETS {
            let dir = format!("generated/{t}/");
            for (p, bytes) in files.iter().filter(|(p, _)| p.starts_with(&dir)) {
                assert_eq!(Some(bytes), reference_files.get(p), "{p}");
            }
        }
        let calls = f.w.calls();
        let unique: BTreeSet<String> = calls.iter().cloned().collect();
        assert_eq!(unique, reference_calls);
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

impl Dev<'_> {
    /// Starts a flow with `start` and drives it to `done`, with every failpoint stopping once
    /// when `kill`, as `Flow::drive_killed` and `Flow::drive_clean` do: a stopped start is taken up from the record it wrote; each
    /// wait answered as the reference run answers it.
    fn drive_killed(&mut self, start: &Value, kill: bool) {
        let known: Vec<RecordId> = flow::all(self.f.root()).iter().map(|r| r.id).collect();
        if kill {
            self.killing = true;
            self.f.w.kill.every_site();
        }
        loop {
            if self.start(start.clone()).is_ok() {
                break;
            }
            if let Some(r) = flow::all(self.f.root())
                .into_iter()
                .find(|r| !known.contains(&r.id))
            {
                *self.f.chosen.lock().unwrap() = Some(r.id);
                break;
            }
        }
        for _ in 0..3000 {
            let st = self.status();
            if st.phase == Phase::Done {
                break;
            }
            let id = self.id();
            match st.waiting {
                Some(w) if w.acts.contains(&Act::GreenLight) => {
                    self.act(
                        "flow.greenLight",
                        json!({"id": id, "packet": hash(&w.packet.unwrap())}),
                    );
                }
                Some(w) if w.acts.contains(&Act::Confirm) => {
                    self.act(
                        "flow.confirm",
                        json!({"id": id, "packet": hash(&w.packet.unwrap())}),
                    );
                }
                Some(w) if w.flow_question.is_some() => {
                    let record = self.f.record();
                    let q = record
                        .questions
                        .iter()
                        .find(|q| Some(q.id) == w.flow_question)
                        .unwrap();
                    let text = self
                        .f
                        .code_answers
                        .lock()
                        .unwrap()
                        .get(&q.step)
                        .cloned()
                        .unwrap_or_else(|| proposed(q));
                    self.answer_question(&q.id.to_string(), &text);
                }
                Some(w) if w.acts.contains(&Act::Intent) => {
                    let (text, neutral) = self.f.code_intent.lock().unwrap().clone().unwrap();
                    self.intent(&text, neutral);
                }
                Some(w) => {
                    assert_eq!(w.acts, [Act::Decide], "{w:?}");
                    self.decide_as_tests(w.finding);
                }
                None => {
                    self.next();
                }
            }
        }
        self.f.w.kill.off();
        assert_eq!(self.f.status().phase, Phase::Done);
    }
}

// spec: FS-PROTO-42, FS-PROTO-39, FS-FLOW-65, FS-FLOW-64
#[test]
fn fs_proto_42_e14_e06_under_failpoints() {
    let e06 = || {
        let f = Flow::after_e01(e06_over());
        *f.code_intent.lock().unwrap() = Some((E06_INTENT.to_owned(), true));
        f
    };
    // The reference end, with no failpoint.
    let reference = reference(e06, |d| {
        let diff = edit(d.f, "ios", LOAN_LIST);
        d.drive_killed(&code_start("ios", &diff), false);
    });
    let ran = both(e06, |d| {
        let diff = edit(d.f, "ios", LOAN_LIST);
        d.drive_killed(&code_start("ios", &diff), true);
    });
    ran.announced_done();
    for f in ran.each() {
        let points = stopped(f);
        for point in [
            "start.record",
            "step.running",
            "read.call",
            "cross.call",
            "check.frozen",
            "check.ran",
            "open.bump",
            "open.proposal",
            "stage.frozen",
            "apply.journal",
        ] {
            assert!(points.contains(point), "{point}: {points:?}");
        }
        flow_support::same_end(f.root(), reference.root());
    }
    // FS-PROTO-39 on this scenario's own end.
    ran.gc_agrees();
}

// ---------------------------------------------------------------------------------------------
// E06 in a worktree, driven through the main tree's server (08-flows.md FS-FLOW-61, FS-FLOW-62).
// ---------------------------------------------------------------------------------------------

/// Drives flow `id` from its waits alone, through `front`, as E06's person: the proposed answer
/// to each question, the neutral intent, the tests' answers to G2's and the evaluator's
/// questions, each packet confirmed and the green light given; then to `done`. `tree` is where
/// the flow's own records are read (the worktree).
fn drive_e06(front: &mut dyn Front, id: &RecordId, tree: &Path) -> Value {
    for _ in 0..400 {
        let (exit, v) = front.call("flow.status", json!({"id": id}));
        assert_eq!(exit, 0, "flow.status: {v}");
        let Some(w) = v.get("waiting").filter(|w| !w.is_null()) else {
            if v["next"].is_null() {
                return v;
            }
            let (exit, out) = front.call("flow.next", json!({"id": id}));
            assert!(exit == 0 || exit == 3, "flow.next: {out}");
            continue;
        };
        let acts: Vec<&str> = w["acts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        let (method, params) = if acts.contains(&"greenLight") {
            ("flow.greenLight", json!({"id": id, "packet": w["packet"]}))
        } else if acts.contains(&"confirm") {
            ("flow.confirm", json!({"id": id, "packet": w["packet"]}))
        } else if let Some(q) = w["flowQuestion"].as_str() {
            let record = flow::read(tree, id).unwrap();
            let q = record
                .questions
                .iter()
                .find(|x| x.id.to_string() == q)
                .unwrap();
            (
                "flow.answer",
                json!({"id": id, "question": q.id.to_string(), "text": proposed(q)}),
            )
        } else if acts == ["decide"] {
            let finding = w["finding"].as_str().unwrap();
            let open = evaluator::open(tree, id).unwrap();
            let (chose, reason) = if open.iter().any(|e| e.id.to_string() == finding) {
                (evaluator::YES.to_owned(), "It is intended.".to_owned())
            } else {
                ("change".to_owned(), keyed_judge_answer())
            };
            (
                "finding.decide",
                json!({"flow": id, "finding": finding, "chose": chose, "reason": reason}),
            )
        } else if acts.contains(&"intent") {
            (
                "flow.intent",
                json!({"id": id, "text": E06_INTENT, "neutral": true}),
            )
        } else {
            panic!("a wait E06's person does not answer: {w}");
        };
        let (exit, out) = front.call(method, params);
        assert!(exit == 0 || exit == 3, "{method}: exit {exit}: {out}");
    }
    panic!("E06 in the worktree did not end");
}

// spec: FS-FLOW-62, FS-FLOW-61
#[test]
fn fs_flow_62_one_server_drives_the_worktree_flow() {
    let host = Arc::new(FlowHost(Flow::after_e01(e06_over())));
    let root = host.root().to_owned();
    flow_support::committed(&root);
    let diff = edit(&host.0, "ios", LOAN_LIST);
    let name = format!("{}-e06", root.file_name().unwrap().to_string_lossy());
    let folder = format!("../{name}");
    let wt = root.parent().unwrap().join(&name);

    let server = sherpa_server::listen(
        Arc::clone(&host) as Arc<dyn sherpa_protocol::dispatch::Host>,
        e2e_support::options(),
    )
    .unwrap();
    let mut wire = Wire(support::Client::hello(&server.socket));
    let mut start = code_start("ios", &diff);
    start["worktree"] = json!(folder);
    let (exit, v) = wire.call("flow.start", start);
    assert!(exit == 0 || exit == 3, "{v}");
    let id: RecordId = produced(exit, &v)["id"].as_str().unwrap().parse().unwrap();
    let main_before = project_files(&root);

    let end = drive_e06(&mut wire, &id, &wt);
    assert_eq!(end["phase"], "done", "{end}");
    // Every write landed in the worktree: its record is done, `lend.loans` 0.2.0 froze there, its
    // Android code was regenerated; the main tree changed in nothing.
    let record = flow::read(&wt, &id).unwrap();
    assert_eq!(record.state, State::Done);
    let v2: sherpa_ir::version::Version = "0.2.0".parse().unwrap();
    let theirs = Snapshot::read(&wt).unwrap();
    let ours = Snapshot::read(&root).unwrap();
    assert!(theirs.frozen["lend.loans"].contains_key(&v2));
    assert!(!ours.frozen["lend.loans"].contains_key(&v2));
    let android = |t: &Path| std::fs::read(t.join("generated/android").join(LOAN_LIST)).unwrap();
    assert_ne!(android(&wt), android(&root));
    let mut after = project_files(&root);
    let mut before = main_before;
    for m in [&mut after, &mut before] {
        m.retain(|k, _| !k.starts_with(".sherpa/run/") && k != ".sherpa/.gitignore");
    }
    assert_eq!(after, before, "the main tree changed beyond its stub");
    let stub = flow::read(&root, &id).unwrap();
    assert_eq!(stub.state, State::Elsewhere);
    // `ir.read {flow}` returns the worktree's file.
    let (exit, v) = wire.call("ir.read", json!({"id": "lend.loans", "flow": id}));
    assert_eq!(exit, 0, "{v}");
    assert_ne!(
        theirs.working["lend.loans"].data, ours.working["lend.loans"].data,
        "E06 changed nothing in the worktree's lend.loans"
    );
    let text = std::fs::read_to_string(wt.join(".sherpa/ir/lend.loans.yaml")).unwrap();
    assert_eq!(v["text"].as_str(), Some(text.as_str()), "{v}");
    server.stop();
    std::fs::remove_dir_all(&wt).unwrap();
}

// ---------------------------------------------------------------------------------------------
// E11: signed acts on a copy, over both fronts (16-reference-app.md FS-APP-53).
// ---------------------------------------------------------------------------------------------

/// A copy whose host names its own settings folder, made to sign by `approvers.simulate` through
/// `front`; the simulated key's path.
fn simulate(front: &mut dyn Front, f: &Flow, home: &Path) -> String {
    f.vars
        .lock()
        .unwrap()
        .insert("SHERPA_HOME".to_owned(), home.display().to_string());
    let (exit, v) = front.call("approvers.simulate", json!({}));
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["person"], "simulated-owner");
    v["key"].as_str().unwrap().to_owned()
}

/// Runs `check` with the project's release context: its settings folder and environment.
fn with_release<T>(f: &Flow, check: impl FnOnce(&sherpa_engine::release::Release<'_>) -> T) -> T {
    let vars = f.vars.lock().unwrap().clone();
    let home = sherpa_engine::release::Home::from_env(&vars);
    let packs = BTreeMap::new();
    let tools = sherpa_tools::ProcessRunner::new(f.root());
    let clock = sherpa_base::FixedClock::new(sherpa_base::Clock::now(&f.w.clock));
    let cancel = sherpa_base::Cancel::new();
    let ctx = sherpa_engine::release::Release {
        root: f.root(),
        home: home.as_ref(),
        env: &vars,
        packs: &packs,
        tools: &tools,
        local: &tools,
        clock: &clock,
        ids: &sherpa_base::SystemIds,
        cancel: &cancel,
        allow_env: false,
        key: None,
    };
    check(&ctx)
}

/// Every act E04 gave on `f` is sealed, and each seal and the green light verify under the
/// trusted chain, whose one person is `simulated-owner`.
fn every_act_verifies(f: &Flow) {
    let record = flow::read(f.root(), &f.id()).unwrap();
    let mut given = flow::seal::entries(&record);
    given.extend(flow::seal::decisions(f.root(), &record));
    assert!(given.len() >= 3, "{given:?}");
    let kinds: BTreeSet<&str> = given
        .iter()
        .map(|e| {
            e.about
                .split('#')
                .nth(1)
                .unwrap()
                .split(':')
                .next()
                .unwrap()
        })
        .collect();
    assert!(
        kinds.contains("intent") && kinds.contains("confirmation") && kinds.contains("decision"),
        "{kinds:?}"
    );
    with_release(f, |ctx| {
        let chain = sherpa_engine::release::acts::chain(ctx).unwrap();
        let v1 = std::fs::read_to_string(f.root().join(".sherpa/approvers/0001.yaml")).unwrap();
        assert!(v1.contains("simulated-owner"), "{v1}");
        for e in &given {
            let seal = record
                .acts
                .iter()
                .rev()
                .find(|a| a.about == e.about)
                .unwrap_or_else(|| panic!("{} has no seal", e.about));
            assert_eq!(seal.hash, e.hash, "{}", e.about);
            assert_eq!(format!("{:?}", seal.kind), "Answer");
            // FS-REL-17, FS-REL-18: under the answer's namespace, the key given with the act.
            let signature = seal.signature.as_ref().unwrap();
            assert_eq!(signature.namespace, "sherpa-answer");
            assert_eq!(serde_json::to_value(signature.key_source).unwrap(), "given");
            chain
                .verify(seal)
                .unwrap_or_else(|d| panic!("{}: {d:?}", e.about));
        }
        let gl = record.attempts.last().unwrap().approval.unwrap();
        let approval = flow::green::read(f.root(), &gl).unwrap();
        assert_eq!(format!("{:?}", approval.act.kind), "GreenLight");
        assert_eq!(
            approval.act.signature.as_ref().unwrap().namespace,
            "sherpa-approval"
        );
        chain.verify(&approval.act).unwrap();
    });
}

/// E06's reader question answered with the key, then the answer altered on disk: the flow waits
/// for it again. A key given as key material is refused and writes nothing.
fn altered_answer_waits_again(front: &mut dyn Front, f: &Flow, key: &str) {
    let diff = edit(f, "ios", LOAN_LIST);
    let mut start = code_start("ios", &diff);
    start["key"] = json!(key);
    let (exit, v) = front.call("flow.start", start);
    assert!(exit == 0 || exit == 3, "{v}");
    let id: RecordId = produced(exit, &v)["id"].as_str().unwrap().parse().unwrap();
    let question = loop {
        let (exit, st) = front.call("flow.status", json!({"id": id}));
        assert_eq!(exit, 0, "{st}");
        if let Some(q) = st["waiting"]["flowQuestion"].as_str() {
            break q.to_owned();
        }
        assert!(st["next"].is_object(), "no question: {st}");
        let (exit, out) = front.call("flow.next", json!({"id": id}));
        assert!(exit == 0 || exit == 3, "{out}");
    };
    // FS-PROTO-04: key material in `key` is refused before anything runs.
    let before = project_files(f.root());
    let (exit, v) = front.call(
        "flow.answer",
        json!({"id": id, "question": question, "text": "A light tap under the finger",
               "key": "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\n-----END OPENSSH PRIVATE KEY-----"}),
    );
    assert_eq!(exit, 2, "{v}");
    assert_eq!(project_files(f.root()), before, "key material wrote");
    let (exit, v) = front.call(
        "flow.answer",
        json!({"id": id, "question": question, "text": "A light tap under the finger", "key": key}),
    );
    assert!(exit == 0 || exit == 3, "{v}");
    let (_, st) = front.call("flow.status", json!({"id": id}));
    assert_ne!(
        st["waiting"]["flowQuestion"].as_str(),
        Some(question.as_str()),
        "{st}"
    );
    // The answer altered on disk after it was signed counts as absent.
    let path = f.root().join(flow::record_path(&id));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("A light tap under the finger"));
    std::fs::write(
        &path,
        text.replace("A light tap under the finger", "Nothing new"),
    )
    .unwrap();
    let (exit, st) = front.call("flow.status", json!({"id": id}));
    assert_eq!(exit, 0, "{st}");
    assert_eq!(
        st["waiting"]["flowQuestion"].as_str(),
        Some(question.as_str()),
        "the altered answer still counts: {st}"
    );
}

// spec: FS-APP-53, FS-REL-17, FS-REL-18, FS-REL-19, FS-REL-22, FS-PROTO-04
#[test]
fn fs_app_53_e11_signed_on_both_fronts() {
    // E04 with every act signed by the simulated key given as a path, on each front.
    let line_host = Arc::new(FlowHost(Flow::after_e01(flow_support::e04_over())));
    let wire_host = Arc::new(FlowHost(Flow::after_e01(flow_support::e04_over())));
    let homes = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let mut line = Line {
        host: Arc::clone(&line_host),
    };
    let server = sherpa_server::listen(
        Arc::clone(&wire_host) as Arc<dyn sherpa_protocol::dispatch::Host>,
        e2e_support::options(),
    )
    .unwrap();
    let mut wire = Wire(support::Client::hello(&server.socket));
    let fronts: [(&mut dyn Front, &Arc<FlowHost>); 2] =
        [(&mut line, &line_host), (&mut wire, &wire_host)];
    for ((front, host), home) in fronts.into_iter().zip(&homes) {
        let key = simulate(front, &host.0, home.path());
        let mut d = Dev::new(front, &host.0);
        d.key = Some(key);
        d.start(e04_start()).unwrap();
        d.run();
        d.confirm();
        d.reach_done();
        assert_eq!(host.0.record().state, State::Done);
        every_act_verifies(&host.0);
    }
    server.stop();

    // One answer altered on disk after it was signed, and key material refused, on each front.
    let line_host = Arc::new(FlowHost(Flow::after_e01(e06_over())));
    let wire_host = Arc::new(FlowHost(Flow::after_e01(e06_over())));
    let homes = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let mut line = Line {
        host: Arc::clone(&line_host),
    };
    let server = sherpa_server::listen(
        Arc::clone(&wire_host) as Arc<dyn sherpa_protocol::dispatch::Host>,
        e2e_support::options(),
    )
    .unwrap();
    let mut wire = Wire(support::Client::hello(&server.socket));
    let fronts: [(&mut dyn Front, &Arc<FlowHost>); 2] =
        [(&mut line, &line_host), (&mut wire, &wire_host)];
    for ((front, host), home) in fronts.into_iter().zip(&homes) {
        let key = simulate(front, &host.0, home.path());
        altered_answer_waits_again(front, &host.0, &key);
    }
    server.stop();
}

// spec: FS-REL-19
#[test]
fn fs_rel_19_tampered_act_counts_as_absent() {
    let host = Arc::new(FlowHost(Flow::after_e01(flow_support::e04_over())));
    let home = tempfile::tempdir().unwrap();
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let key = simulate(&mut line, &host.0, home.path());
    let mut d = Dev::new(&mut line, &host.0);
    d.key = Some(key);
    d.start(e04_start()).unwrap();
    d.run();
    d.confirm();
    let packet = d.reach_packet();
    d.green_light(&packet);
    let id = d.id();
    // The approval record's packet hash changed on disk after the green light was signed.
    let record = flow::read(host.root(), &host.0.id()).unwrap();
    let gl = record.attempts.last().unwrap().green_light.unwrap();
    let path = host.root().join(flow::green::path(&gl));
    let text = std::fs::read_to_string(&path).unwrap();
    let other = Hash::of_bytes(b"another packet").to_string();
    let tampered = text.replacen(&packet.to_string(), &other, 1);
    assert_ne!(tampered, text);
    std::fs::write(&path, tampered).unwrap();
    let before = project_files(host.root());
    // The flow waits for a green light, and no apply is offered.
    let (exit, st) = line.call("flow.status", json!({"id": id}));
    assert_eq!(exit, 0, "{st}");
    let acts = st["waiting"]["acts"].as_array().unwrap();
    assert!(acts.contains(&json!("greenLight")), "{st}");
    assert!(st["next"].is_null(), "{st}");
    let generated = |p: &BTreeMap<String, Vec<u8>>| {
        p.iter()
            .filter(|(k, _)| k.starts_with("generated/") || k.starts_with(".sherpa/ir/"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Vec<_>>()
    };
    let (_, _) = line.call("flow.next", json!({"id": id}));
    assert_eq!(
        generated(&project_files(host.root())),
        generated(&before),
        "an apply ran"
    );
}

// spec: FS-REL-15, FS-REL-19
#[test]
fn fs_rel_19_link_turns_are_sealed_and_a_tampered_one_stops_the_interview() {
    // E03's functional phase in a project that signs: every person's turn is sealed in the flow.
    let host = Arc::new(FlowHost(e03_lend()));
    let home = tempfile::tempdir().unwrap();
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let key = simulate(&mut line, &host.0, home.path());
    let mut d = Dev::new(&mut line, &host.0);
    d.key = Some(key);
    d.f.w.clock.turn(57);
    let id = d
        .start(json!({
            "kind": "spec",
            "brief": "lend",
            "request": "Let me lend one thing to a group of friends.",
        }))
        .unwrap()
        .to_string();
    d.act("flow.next", json!({"id": id}));
    d.f.w.clock.turn(59);
    d.act("flow.review", json!({"id": id}));
    let record = flow::read(host.root(), &host.0.id()).unwrap();
    let turns = flow::seal::turns(host.root(), &record);
    assert_eq!(turns.len(), 2, "the request and the review: {turns:?}");
    with_release(&host.0, |ctx| {
        let chain = sherpa_engine::release::acts::chain(ctx).unwrap();
        for t in &turns {
            let seal = record.acts.iter().rev().find(|a| a.about == t.about);
            let seal = seal.unwrap_or_else(|| panic!("no seal for {}", t.about));
            assert_eq!(seal.hash, t.hash);
            assert!(chain.verify(seal).is_ok(), "{} does not verify", t.about);
        }
    });
    // The request's words altered in the link after they were signed: every read and act of the
    // flow is refused, naming the turn, and nothing is written.
    let files = sherpa_brief::load::link_files(host.root(), "lend").unwrap();
    let (path, text) = files
        .iter()
        .map(|(link, kind)| {
            host.root()
                .join(sherpa_brief::write::link_path(link, *kind))
        })
        .map(|p| (p.clone(), std::fs::read_to_string(&p).unwrap()))
        .find(|(_, t)| t.contains("Let me lend one thing to a group of friends."))
        .unwrap();
    let tampered = text.replacen("a group of friends", "a group of strangers", 1);
    assert_ne!(tampered, text);
    std::fs::write(&path, tampered).unwrap();
    let before = project_files(host.root());
    let (exit, st) = line.call("flow.status", json!({"id": id}));
    assert_eq!(exit, 5, "{st}");
    assert!(st.to_string().contains("signing/invalid"), "{st}");
    assert!(st.to_string().contains("#turn:"), "{st}");
    let (exit, out) = line.call("flow.next", json!({"id": id}));
    assert_eq!(exit, 5, "{out}");
    assert_eq!(project_files(host.root()), before, "a refused flow wrote");
}

// spec: FS-REL-19, FS-GATE-14
#[test]
fn fs_rel_19_a_tampered_decision_is_not_read_by_the_gates() {
    // E04 signed to done: its decisions on findings are sealed in the flow record.
    let host = Arc::new(FlowHost(Flow::after_e01(flow_support::e04_over())));
    let home = tempfile::tempdir().unwrap();
    let mut line = Line {
        host: Arc::clone(&host),
    };
    let key = simulate(&mut line, &host.0, home.path());
    let mut d = Dev::new(&mut line, &host.0);
    d.key = Some(key);
    d.start(e04_start()).unwrap();
    d.run();
    d.confirm();
    d.reach_done();
    let flow = host.0.id();
    let decided = |root: &Path| -> Vec<(String, usize, String)> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(root.join(".sherpa/findings")).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".yaml") else {
                continue;
            };
            let (gate, subject) = stem.split_once('-').unwrap();
            let gate = match gate {
                "G2" => sherpa_model::Gate::G2,
                "G3" => sherpa_model::Gate::G3,
                _ => continue,
            };
            let Some(r) = sherpa_engine::gate::records::read_findings(root, gate, subject).unwrap()
            else {
                continue;
            };
            for e in r.findings.iter().filter(|e| e.flow == Some(flow)) {
                out.push((name.clone(), e.answers.len(), format!("{:?}", e.state)));
            }
        }
        out
    };
    let read = decided(host.root());
    // Sealed, the flow's decisions are read.
    let (file, _, _) = read
        .iter()
        .find(|(_, n, _)| *n > 0)
        .cloned()
        .expect("a decision of the flow");
    // The decision's reason altered on disk after it was sealed: the gates read no answer, and
    // the finding stands as it did before it.
    let path = host.root().join(".sherpa/findings").join(&file);
    let text = std::fs::read_to_string(&path).unwrap();
    let raw: Value =
        serde_json::to_value(sherpa_text::read(&text, &file).root.unwrap().to_json()).unwrap();
    let given = raw["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["flow"] == json!(flow.to_string()))
        .flat_map(|e| e["answers"].as_array().cloned().unwrap_or_default())
        .find(|a| a["turn"].is_null())
        .unwrap();
    let chose = given["chose"].as_str().unwrap();
    let tampered = text.replacen(&format!("chose: {chose}"), "chose: other", 1);
    assert_ne!(tampered, text, "{text}");
    std::fs::write(&path, tampered).unwrap();
    let after = decided(host.root());
    let in_file = |all: &[(String, usize, String)]| -> Vec<(usize, String)> {
        all.iter()
            .filter(|(f, _, _)| *f == file)
            .map(|(_, n, s)| (*n, s.clone()))
            .collect()
    };
    let (was, now) = (in_file(&read), in_file(&after));
    let changed: Vec<_> = was.iter().zip(&now).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1, "{was:?} {now:?}");
    let ((n_was, _), (n_now, state)) = changed[0];
    assert_eq!(*n_now, n_was - 1, "{now:?}");
    assert!(*n_now > 0 || state == "Asked" || state == "Open", "{now:?}");
}
