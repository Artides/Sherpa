//! The code flow on a frozen Lend (08 FS-FLOW-38 to FS-FLOW-52, E06, E07): a person's edit of
//! one target's generated code, the reader, the intent, the checks on the person's code, the
//! cross-platform proposal, the backport, the exception packet and the code people keep. Model
//! answers come from the test's own and the authored answers, tools from the stand-in; nothing
//! reaches a model, Xcode or Gradle.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration tests fail by panicking"
)]

mod flow_support;
mod g2_support;
mod interview_support;
mod write_support;

use serde_json::{Value, json};
use sherpa_base::Hash;
use sherpa_engine::flow::{self, Kind, Source, State};
use sherpa_engine::gate::evaluator;
use sherpa_engine::interview::status::{Next, Phase};
use sherpa_engine::interview::{Act, InterviewError, Status};
use sherpa_ir::project::Snapshot;

use flow_support::{Flow, project_files};
use g2_support::{Over, by_prefix, keyed_judge_answer};
use interview_support::AUTHOR;

const LOAN_LIST: &str = "Sources/LendLoans/LoanListModel.swift";
const FRIEND_LIST: &str = "Sources/LendFriends/FriendListModel.swift";
const LINE: &str = "// a light tap when a loan is saved\n";

/// Appends the person's line to `path` of `target`, and returns the diff that says so.
fn edit(f: &Flow, target: &str, path: &str) -> String {
    let file = f.root().join("generated").join(target).join(path);
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.extend_from_slice(LINE.as_bytes());
    std::fs::write(&file, &bytes).unwrap();
    format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1,2 @@\n line\n+{LINE}")
}

fn request(target: &str, diff: String) -> flow::start::Request {
    flow::start::Request {
        kind: Some(Kind::Code),
        target: Some(target.to_owned()),
        diff: Some(diff),
        ..flow::start::Request::default()
    }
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

fn proposal() -> (&'static str, Value) {
    (
        "flow.crossPlatform:",
        json!({
            "notices": true,
            "behaviour": "A light tap is felt when a loan is saved.",
            "proposal": "When a loan is saved, the app gives a light tap."
        }),
    )
}

fn revise() -> (&'static str, Value) {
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
    )
}

/// E06's model answers: one reader question, the proposal, the reviser's change.
fn e06_over() -> Over {
    by_prefix(vec![reader(&one_question()), proposal(), revise()])
}

/// The neutral intent E06's person gives.
const E06_INTENT: &str = "Saving a loan should be felt as a light tap; nothing else changes.";

/// How a test answers each wait of a code flow.
struct Script<'a> {
    /// The answer to a flow question, by the question.
    answer: &'a dyn Fn(&flow::Question) -> String,
    /// The intent and whether it is neutral, by the round it opens.
    intent: &'a dyn Fn(u32) -> (String, bool),
}

/// What a driven flow stopped at.
#[derive(Debug)]
enum Stop {
    Packet(Hash),
    Exception,
    Waits(Box<Status>),
}

impl Flow {
    fn answer_question(&self, q: &str, text: &str) -> Result<(), InterviewError> {
        let id = self.id();
        self.with_env(|env| {
            flow::acts::answer(
                env,
                &id,
                &flow::acts::Answer {
                    question: Some(q.to_owned()),
                    text: text.to_owned(),
                    author: AUTHOR.to_owned(),
                },
            )
        })
        .map(|_| ())
    }

    fn intent(&self, text: &str, neutral: bool) -> Result<(), InterviewError> {
        let id = self.id();
        self.with_env(|env| flow::spec::intent(env, &id, text, neutral, AUTHOR))
            .map(|_| ())
    }

    /// Drives the flow with `script` until a packet, the exception packet, or a wait the script
    /// does not answer.
    fn drive(&self, script: &Script<'_>, stop_at: impl Fn(&Status) -> bool) -> Stop {
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..60 {
            let st = self.run();
            seen.push(format!(
                "{:?} {:?}",
                st.next,
                st.waiting.as_ref().map(|w| (&w.acts, &w.why))
            ));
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
                let record = self.record();
                let q = record.questions.iter().find(|x| x.id == q).unwrap();
                self.answer_question(&q.id.to_string(), &(script.answer)(q))
                    .unwrap();
                continue;
            }
            if w.acts == [Act::Decide] {
                let open = evaluator::open(self.root(), &self.id()).unwrap();
                if open.iter().any(|e| Some(e.id) == w.finding) {
                    self.decide(evaluator::YES, Some("It is intended."));
                } else {
                    self.decide("change", Some(&keyed_judge_answer()));
                }
                continue;
            }
            if w.acts.contains(&Act::Intent) {
                let round = u32::try_from(self.record().intents.len()).unwrap() + 1;
                let (text, neutral) = (script.intent)(round);
                self.intent(&text, neutral).unwrap();
                continue;
            }
            return Stop::Waits(Box::new(st));
        }
        panic!(
            "the flow did not stop: {:?}\n{}",
            self.status(),
            seen.join("\n")
        );
    }
}

fn proposed(q: &flow::Question) -> String {
    q.proposed
        .clone()
        .unwrap_or_else(|| q.options[0].text.clone())
}

fn e06_script() -> (
    impl Fn(&flow::Question) -> String,
    impl Fn(u32) -> (String, bool),
) {
    (proposed, |_| (E06_INTENT.to_owned(), true))
}

fn generated(f: &Flow, target: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    let prefix = format!("generated/{target}/");
    project_files(f.root())
        .into_iter()
        .filter(|(p, _)| p.starts_with(&prefix))
        .collect()
}

fn packet_of(f: &Flow, hash: &Hash) -> flow::packet::GreenLightPacket {
    flow::packet::read(f.root(), &f.id(), hash).unwrap()
}

// spec: FS-FLOW-75, FS-FLOW-40, FS-FLOW-42, FS-FLOW-44, FS-FLOW-46, FS-FLOW-47, FS-FLOW-49, FS-FLOW-77
#[test]
fn fs_flow_75_e06_end_to_end() {
    let f = Flow::after_e01(e06_over());
    let android_before = generated(&f, "android");
    let diff = edit(&f, "ios", LOAN_LIST);
    let person = std::fs::read_to_string(f.root().join("generated/ios").join(LOAN_LIST)).unwrap();
    f.start(request("ios", diff)).unwrap();
    let (answer, intent) = e06_script();
    let script = Script {
        answer: &answer,
        intent: &intent,
    };
    let Stop::Packet(packet) = f.drive(&script, |_| false) else {
        panic!("no packet: {:?}", f.status());
    };
    let record = f.record();
    let code = record.code.clone().unwrap();
    // FS-FLOW-40: the token rung refused with its reason, then neutral, then the backport the
    // accepted proposal made.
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
    // FS-FLOW-42: the reader's one question, answered; the intent kept.
    assert!(
        record
            .questions
            .iter()
            .any(|q| q.by == Source::Reader && q.answer.is_some())
    );
    // FS-FLOW-46: the proposal accepted.
    assert!(
        record
            .questions
            .iter()
            .any(|q| q.by == Source::CrossPlatform && q.answer.as_ref().unwrap().text == "accept")
    );
    // FS-FLOW-44: the frozen version held on the person's code, then the draft: C2, C3, walks.
    let last = code.checks.last().unwrap();
    assert!(last.passed && last.c2 && last.c3 && last.walks, "{last:?}");
    assert!(code.checks.len() >= 2, "{:?}", code.checks);
    // FS-FLOW-47: the packet shows the edited file's fate `start`.
    let p = packet_of(&f, &packet);
    assert!(
        p.fates
            .iter()
            .any(|x| x.path == LOAN_LIST && x.target == "ios" && x.fate == "start"),
        "{:?}",
        p.fates
    );
    f.green_light(&packet);
    let st = f.run();
    assert_eq!(st.phase, Phase::Done, "{st:?}");
    let snapshot = Snapshot::read(f.root()).unwrap();
    assert!(
        snapshot.frozen["lend.loans"].contains_key(&"0.2.0".parse().unwrap()),
        "{:?}",
        snapshot.frozen["lend.loans"].keys()
    );
    // The Android loans unit changed; the iOS file was written starting from the person's bytes.
    let android = generated(&f, "android");
    assert_ne!(
        android[&format!("generated/android/{LOAN_LIST}")],
        android_before[&format!("generated/android/{LOAN_LIST}")]
    );
    let previous = f.writer.previous.lock().unwrap().clone();
    assert!(
        previous.iter().any(|(p, prev)| p == LOAN_LIST
            && prev
                .as_deref()
                .is_some_and(|b| b.contains(LINE.trim()) && person.contains(b.trim()))),
        "{previous:?}"
    );
    // FS-FLOW-77: one approval for the one attempt.
    let approvals = std::fs::read_dir(f.root().join(".sherpa/approvals"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains(&record.id.to_string()))
        })
        .count();
    assert_eq!(approvals, 1);
}

// spec: FS-FLOW-42
#[test]
fn fs_flow_42_reader_questions_are_bounded_and_clean() {
    let mut questions: Vec<Value> = (1..=6)
        .map(|i| {
            json!({
                "question": format!("Should the list say more about each loan, case {}?", ["one", "two", "three", "four", "five", "six"][i - 1]),
                "options": ["Yes", "No"],
                "proposed": "No"
            })
        })
        .collect();
    questions.insert(
        1,
        json!({
            "question": "Is a loan due on the 4th of January?",
            "options": ["Yes", "No"],
            "proposed": "Yes"
        }),
    );
    let f = Flow::after_e01(by_prefix(vec![reader(&Value::Array(questions))]));
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    let st = f.run();
    assert!(st.waiting.is_some(), "{st:?}");
    let record = f.record();
    let asked: Vec<&flow::Question> = record
        .questions
        .iter()
        .filter(|q| q.by == Source::Reader)
        .collect();
    assert_eq!(asked.len(), 5, "{asked:?}");
    assert!(asked.iter().all(|q| !q.question.contains("4th")));
    let refused = &record.code.as_ref().unwrap().refused;
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(
        refused
            .iter()
            .any(|r| r.question.contains("4th") && r.reason.contains("data"))
    );
    assert!(refused.iter().any(|r| r.reason.contains("at most")));
}

/// Answers every reader question with its proposed answer.
fn answer_reader(f: &Flow) {
    loop {
        let st = f.run();
        let Some(q) = st.waiting.and_then(|w| w.flow_question) else {
            return;
        };
        let record = f.record();
        let q = record.questions.iter().find(|x| x.id == q).unwrap();
        if q.by != Source::Reader {
            return;
        }
        f.answer_question(&q.id.to_string(), &proposed(q)).unwrap();
    }
}

// spec: FS-FLOW-42
#[test]
fn fs_flow_42_copied_intent_is_refused() {
    let f = Flow::after_e01(e06_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    answer_reader(&f);
    let err = f
        .intent(
            "I think what should a person notice when a loan is saved matters.",
            false,
        )
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert!(format!("{err:?}").contains("intent/copied"), "{err:?}");
    // Quoted, the same words are the person's own.
    f.intent(
        "On \"what should a person notice when a loan is saved\": a light tap.",
        true,
    )
    .unwrap();
}

// spec: FS-FLOW-13
#[test]
fn fs_flow_13_free_answer_is_kept() {
    let f = Flow::after_e01(e06_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    let st = f.run();
    let q = st.waiting.unwrap().flow_question.unwrap();
    let words = "A short buzz, the kind a phone gives for a message.";
    f.answer_question(&q.to_string(), words).unwrap();
    let record = f.record();
    let q = record.questions.iter().find(|x| x.id == q).unwrap();
    assert_eq!(q.answer.as_ref().unwrap().text, words);
    let st = f.run();
    assert!(st.waiting.unwrap().acts.contains(&Act::Intent));
}

// spec: FS-FLOW-39
#[test]
fn fs_flow_39_changed_edit_asks() {
    let f = Flow::after_e01(e06_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    answer_reader(&f);
    assert_eq!(f.record().code.unwrap().reads, 1);
    // The person edits the held file again.
    let file = f.root().join("generated/ios").join(LOAN_LIST);
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.extend_from_slice(b"// and a sound\n");
    std::fs::write(&file, &bytes).unwrap();
    let st = f.status();
    assert_eq!(st.next, Some(Next::Edit), "{st:?}");
    let st = f.run();
    let w = st.waiting.unwrap();
    let record = f.record();
    let q = record
        .questions
        .iter()
        .find(|x| Some(x.id) == w.flow_question)
        .unwrap();
    assert_eq!(q.by, Source::Edit);
    assert!(q.proposed.is_none());
    f.answer_question(&q.id.to_string(), "yes").unwrap();
    let code = f.record().code.unwrap();
    assert_eq!(code.files[LOAN_LIST], Hash::of_bytes(&bytes));
    // The reader runs again on the new bytes.
    assert_eq!(f.status().next, Some(Next::Read));
    f.next().unwrap();
    assert_eq!(f.record().code.unwrap().reads, 2);
}

// spec: FS-FLOW-39
#[test]
fn fs_flow_39_generation_leaves_held_files() {
    let f = Flow::after_e01(e06_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    let person = std::fs::read(f.root().join("generated/ios").join(LOAN_LIST)).unwrap();
    f.start(request("ios", diff)).unwrap();
    let snapshot = Snapshot::read(f.root()).unwrap();
    let g = sherpa_engine::generate::run::Generation {
        root: f.root(),
        snapshot: &snapshot,
        pack: &f.packs["ios"],
        settings: &f.plan,
        recipe_settings: std::collections::BTreeMap::new(),
        tools: &f.lab,
        implementer: &f.writer,
        escalation: &f.writer,
        limits: sherpa_engine::generate::run::Limits::default(),
        cancel: &f.cancel,
    };
    let out = sherpa_engine::generate::run::generate(&g, "ios").unwrap();
    assert!(
        matches!(out, sherpa_engine::generate::run::Outcome::Applied(_)),
        "{out:?}"
    );
    assert_eq!(
        std::fs::read(f.root().join("generated/ios").join(LOAN_LIST)).unwrap(),
        person
    );
}

// spec: FS-FLOW-47
#[test]
fn fs_flow_47_neutral_fate_is_asked() {
    let f = Flow::after_e01(by_prefix(vec![
        reader(&one_question()),
        ("flow.crossPlatform:", json!({"notices": false})),
    ]));
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    answer_reader(&f);
    f.intent(E06_INTENT, true).unwrap();
    let st = f.run();
    let w = st.waiting.unwrap();
    let record = f.record();
    let q = record
        .questions
        .iter()
        .find(|x| Some(x.id) == w.flow_question)
        .unwrap();
    assert_eq!((q.by, q.step.as_str()), (Source::PersonCode, "fate"));
    assert!(q.proposed.is_none(), "{q:?}");
    assert!(q.question.contains("ios"), "{}", q.question);
}

/// E07's Android edit: model units of both features.
fn e07_diff(f: &Flow) -> String {
    let a = edit(f, "android", LOAN_LIST);
    let b = edit(f, "android", FRIEND_LIST);
    format!("{a}{b}")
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

// spec: FS-FLOW-48
#[test]
fn fs_flow_48_code_of_two_features_goes_to_the_exception_packet() {
    let f = Flow::after_e01(e07_over());
    let diff = e07_diff(&f);
    f.start(request("android", diff)).unwrap();
    let code = f.record().code.unwrap();
    assert_eq!(code.irs.len(), 2, "{:?}", code.irs);
    let st = f.run();
    let w = st.waiting.unwrap();
    assert_eq!(w.acts, [Act::DecideFlow], "{w:?}");
    let hash = w.packet.unwrap();
    let text = std::fs::read_to_string(f.root().join(format!(
        ".sherpa/changes/{}/packets/{}.md",
        f.id(),
        hash.short(64)
    )))
    .unwrap();
    assert!(text.contains("2 features"), "{text}");
}

// spec: FS-FLOW-76, FS-FLOW-48, FS-FLOW-46, FS-FLOW-50, FS-FLOW-53, FS-FLOW-54, FS-FLOW-77
#[test]
fn fs_flow_76_e07_end_to_end() {
    let f = Flow::after_e01(e07_over());
    let ios_before = generated(&f, "ios");
    let diff = e07_diff(&f);
    let person: Vec<Vec<u8>> = [LOAN_LIST, FRIEND_LIST]
        .iter()
        .map(|p| std::fs::read(f.root().join("generated/android").join(p)).unwrap())
        .collect();
    f.start(request("android", diff)).unwrap();
    let st = f.run();
    assert_eq!(st.waiting.unwrap().acts, [Act::DecideFlow]);
    // Parked, resumed, decided `continue`.
    f.decide_flow("park").unwrap();
    assert_eq!(f.record().state, State::Parked);
    let id = f.id();
    f.with_env(|env| flow::life::resume(env, &id, AUTHOR))
        .unwrap();
    assert_eq!(f.status().waiting.unwrap().acts, [Act::DecideFlow]);
    f.decide_flow("continue").unwrap();
    let rung = |q: &flow::Question| -> String {
        match (q.by, q.step.as_str()) {
            (Source::CrossPlatform, "gap") => "keep".to_owned(),
            (Source::PersonCode, "rung") => "unit platform-quirk".to_owned(),
            _ => proposed(q),
        }
    };
    let script = Script {
        answer: &rung,
        intent: &|_| (E06_INTENT.to_owned(), true),
    };
    let Stop::Packet(packet) = f.drive(&script, |_| false) else {
        panic!("no packet: {:?}", f.status());
    };
    let p = packet_of(&f, &packet);
    assert_eq!(
        p.fates.iter().filter(|x| x.fate == "kept").count(),
        2,
        "{:?}",
        p.fates
    );
    f.green_light(&packet);
    assert_eq!(f.run().phase, Phase::Done);
    // The iOS tree is byte-identical; each Android file is a person unit, platform-quirk.
    assert_eq!(generated(&f, "ios"), ios_before);
    let lock = sherpa_engine::generate::lock::read(f.root(), "android")
        .unwrap()
        .unwrap();
    let units = sherpa_engine::generate::person::read(f.root(), "android")
        .unwrap()
        .unwrap();
    let record = f.record();
    let gl = record.attempts.last().unwrap().green_light.unwrap();
    for (path, bytes) in [LOAN_LIST, FRIEND_LIST].iter().zip(&person) {
        assert_eq!(
            lock.files[*path].origin,
            sherpa_engine::generate::lock::Origin::Person
        );
        let u = &units.units[*path];
        assert_eq!(u.reason.as_deref(), Some("platform-quirk"));
        assert_eq!(u.act, gl);
        assert_eq!(
            &std::fs::read(f.root().join("generated/android").join(path)).unwrap(),
            bytes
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

// spec: FS-FLOW-50
#[test]
fn fs_flow_50_ir_gap_is_refused() {
    let f = Flow::after_e01(e07_over());
    let diff = e07_diff(&f);
    f.start(request("android", diff)).unwrap();
    f.run();
    f.decide_flow("continue").unwrap();
    let answer = |q: &flow::Question| -> String {
        match (q.by, q.step.as_str()) {
            (Source::CrossPlatform, "gap") => "keep".to_owned(),
            _ => proposed(q),
        }
    };
    let script = Script {
        answer: &answer,
        intent: &|_| (E06_INTENT.to_owned(), true),
    };
    let stop = f.drive(&script, |st| {
        st.waiting
            .as_ref()
            .and_then(|w| w.flow_question)
            .is_some_and(|q| {
                f.record()
                    .questions
                    .iter()
                    .any(|x| x.id == q && x.step == "rung")
            })
    });
    let Stop::Waits(st) = stop else {
        panic!("{stop:?}");
    };
    let q = st.waiting.unwrap().flow_question.unwrap();
    let record = f.record();
    assert!(
        record
            .questions
            .iter()
            .find(|x| x.id == q)
            .unwrap()
            .proposed
            .is_none()
    );
    let err = f
        .answer_question(&q.to_string(), "unit ir-gap")
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert!(format!("{err:?}").contains("hand/ir-gap"), "{err:?}");
    assert!(
        f.record()
            .questions
            .iter()
            .find(|x| x.id == q)
            .unwrap()
            .answer
            .is_none()
    );
}

/// A scenario of `lend.loans` that the frozen version fails: a loan due three weeks out.
fn three_weeks() -> Value {
    let one = flow_support::e04_scenario();
    let text = serde_json::to_string(&one)
        .unwrap()
        .replace("2027-01-18T10:00:00Z", "2027-01-25T10:00:00Z");
    let mut s: Value = serde_json::from_str(&text).unwrap();
    s["id"] = json!("lendThreeWeeks");
    s["title"] = json!("A loan is due three weeks after it starts");
    s
}

// spec: FS-FLOW-43
#[test]
fn fs_flow_43_non_discriminating_scenarios_are_dropped() {
    let f = Flow::after_e01(by_prefix(vec![
        reader(&one_question()),
        (
            "scenario.write:lend.loans:",
            json!({"scenarios": [flow_support::e04_scenario(), three_weeks()]}),
        ),
    ]));
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    answer_reader(&f);
    f.intent("A loan should be due three weeks after it starts.", false)
        .unwrap();
    let st = f.run();
    assert!(st.waiting.unwrap().acts.contains(&Act::Confirm));
    let record = f.record();
    let code = record.code.unwrap();
    assert_eq!(code.dropped.len(), 1, "{:?}", code.dropped);
    assert_eq!(code.dropped[0].scenario, "lendDrill");
    assert_eq!(record.intents[0].scenarios, ["lendThreeWeeks"]);
    let snapshot = Snapshot::read(f.root()).unwrap();
    assert_eq!(
        snapshot.working["lend.loans"]
            .ir
            .header()
            .version
            .to_string(),
        "0.2.0"
    );
}

// spec: FS-FLOW-45, FS-FLOW-49
#[test]
fn fs_flow_45_one_question_per_group() {
    let f = Flow::after_e01(e06_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    let (answer, intent) = e06_script();
    let script = Script {
        answer: &answer,
        intent: &intent,
    };
    // To the cross-platform question, past the check on the frozen version.
    let stop = f.drive(&script, |st| {
        st.waiting
            .as_ref()
            .and_then(|w| w.flow_question)
            .is_some_and(|q| {
                f.record()
                    .questions
                    .iter()
                    .any(|x| x.id == q && x.by == Source::CrossPlatform)
            })
    });
    let Stop::Waits(st) = stop else {
        panic!("{stop:?}");
    };
    // The backport's check on the draft finds the person's code differing.
    *f.lab.diverge.lock().unwrap() = Some((
        "LoanDetail".to_owned(),
        "state".to_owned(),
        vec![
            "dueAtLatest".to_owned(),
            "loseOne".to_owned(),
            "returnOne".to_owned(),
        ],
    ));
    let q = st.waiting.unwrap().flow_question.unwrap();
    f.answer_question(&q.to_string(), "accept").unwrap();
    let st = f.drive(&script, |st| {
        st.waiting
            .as_ref()
            .is_some_and(|w| w.flow_question.is_some())
    });
    *f.lab.diverge.lock().unwrap() = None;
    let Stop::Waits(st) = st else {
        panic!("{st:?}");
    };
    let record = f.record();
    let asked: Vec<&flow::Question> = record
        .questions
        .iter()
        .filter(|q| q.by == Source::Divergence)
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].proposed.as_deref(), Some("intent"));
    assert_eq!(asked[0].about, ["dueAtLatest", "loseOne", "returnOne"]);
    // FS-FLOW-49: the open group holds the packet; the wait lists it.
    let w = st.waiting.unwrap();
    assert_eq!(w.flow_question, Some(asked[0].id));
    assert!(w.packet.is_none());
    assert!(w.list.iter().any(|a| a.by == "divergence"), "{:?}", w.list);
    // `intent` closes the group, and the check passes on the next run.
    f.answer_question(&asked[0].id.to_string(), "intent")
        .unwrap();
    let Stop::Packet(_) = f.drive(&script, |_| false) else {
        panic!("no packet: {:?}", f.status());
    };
    let code = f.record().code.unwrap();
    assert_eq!(code.groups[0].closed.as_deref(), Some("intent"));
}

// spec: FS-FLOW-03
#[test]
fn fs_flow_03_code_record_holds_no_machine_values() {
    let f = Flow::after_e01(e06_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    answer_reader(&f);
    f.intent(E06_INTENT, true).unwrap();
    f.run();
    let text = std::fs::read_to_string(f.root().join(flow::record_path(&f.id()))).unwrap();
    let root = f.root().to_string_lossy().to_string();
    assert!(!text.contains(&root), "{text}");
    for machine in [
        "/Users/",
        "/home/",
        "/tmp/",
        "/private/",
        "claude-opus",
        "scripted",
    ] {
        assert!(!text.contains(machine), "{machine}: {text}");
    }
    // The record holds the target, the files and their hashes, the rungs and the reads.
    assert!(text.contains("target: ios"), "{text}");
    assert!(text.contains(LOAN_LIST), "{text}");
}

// spec: FS-FLOW-65, FS-FLOW-64
#[test]
fn fs_flow_65_kill_at_every_failpoint_code() {
    let run = |killed: bool| -> (Flow, Vec<String>) {
        let f = Flow::after_e01(e06_over());
        *f.code_intent.lock().unwrap() = Some((E06_INTENT.to_owned(), true));
        let diff = edit(&f, "ios", LOAN_LIST);
        if killed {
            let stopped = f.drive_killed(|f| f.start(request("ios", diff.clone())));
            (f, stopped)
        } else {
            f.start(request("ios", diff)).unwrap();
            let (answer, intent) = e06_script();
            let script = Script {
                answer: &answer,
                intent: &intent,
            };
            let Stop::Packet(packet) = f.drive(&script, |_| false) else {
                panic!("no packet: {:?}", f.status());
            };
            f.green_light(&packet);
            assert_eq!(f.run().phase, Phase::Done);
            (f, Vec::new())
        }
    };
    let (reference, _) = run(false);
    let (f, stopped) = run(true);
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
        assert!(stopped.iter().any(|p| p == point), "{point}: {stopped:?}");
    }
    flow_support::same_end(f.root(), reference.root());
}
