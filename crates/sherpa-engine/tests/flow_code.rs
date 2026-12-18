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

const LOAN_DETAIL: &str = "Sources/LendLoans/LoanDetailModel.swift";
const ADD_LOAN: &str = "Sources/LendLoans/AddLoanModel.swift";

/// A neutral code flow that keeps `paths` of `target` as person units, rung `unit`, reason
/// `platform-quirk`, through its green light (FS-FLOW-47, FS-FLOW-50); stops at the packet, or at
/// the first wait `stop_at` names.
fn keep_neutral(f: &Flow, target: &str, paths: &[&str], stop_at: impl Fn(&Status) -> bool) -> Stop {
    let diff: String = paths.iter().map(|p| edit(f, target, p)).collect();
    f.start(request(target, diff)).unwrap();
    let answer = |q: &flow::Question| -> String {
        match (q.by, q.step.as_str()) {
            (Source::PersonCode, "fate") => "keep".to_owned(),
            (Source::PersonCode, "rung") => "unit platform-quirk".to_owned(),
            _ => proposed(q),
        }
    };
    let script = Script {
        answer: &answer,
        intent: &|_| (E06_INTENT.to_owned(), true),
    };
    f.drive(&script, stop_at)
}

fn neutral_over() -> Over {
    by_prefix(vec![
        reader(&one_question()),
        ("flow.crossPlatform:", json!({"notices": false})),
    ])
}

/// E09's first half: Lend after E01 with the iOS loan list's model kept as a person unit, made
/// once per test binary by the engine and copied for each test.
fn adopted_stage() -> &'static write_support::Stage {
    static ADOPTED: std::sync::OnceLock<write_support::Stage> = std::sync::OnceLock::new();
    ADOPTED.get_or_init(|| {
        let f = Flow::after_e01(neutral_over());
        let Stop::Packet(packet) = keep_neutral(&f, "ios", &[LOAN_LIST], |_| false) else {
            panic!("no packet: {:?}", f.status());
        };
        f.green_light(&packet);
        assert_eq!(f.run().phase, Phase::Done);
        f.into_stage()
    })
}

/// A private copy of [`adopted_stage`].
fn after_adoption(over: Over) -> Flow {
    Flow::after(adopted_stage(), 9, over)
}

fn person_units(f: &Flow, target: &str) -> sherpa_engine::generate::person::UnitsRecord {
    sherpa_engine::generate::person::read(f.root(), target)
        .unwrap()
        .unwrap()
}

/// E09's intent on `lend.loans`: E04's, and a judge's guess on the loan list that the reviser
/// settles by changing what the list says, so the adopted unit's slice changes.
fn e09_over() -> Over {
    g2_support::combine(
        flow_support::e04_over(),
        std::sync::Arc::new(|r: &sherpa_model::Request| {
            let l = r.label.as_str();
            if l == "g2.probe:lend.loans:ios:yaml" && !g2_support::text(r).contains("a light tap") {
                return Some(json!({
                    "predictions": [],
                    "guesses": [{"element": "LoanList", "why": "Whether saving a loan is felt.", "blocking": false}]
                }));
            }
            if l.starts_with("ir.revise:lend.loans:") {
                let mut patch = revise().1;
                patch["answers"] = json!([{"finding": "g2.guess:LoanList", "answer": "patch"}]);
                return Some(patch);
            }
            None
        }),
    )
}

/// Runs an intent flow on `lend.loans` whose new version fails the adopted unit's contract
/// (iOS tests of `lend.loans` fail) to its staging; returns the `personCode` question.
fn e09_escalated(f: &Flow) -> flow::Question {
    f.start_e04();
    f.run();
    f.confirm();
    f.lab
        .test_fails
        .lock()
        .unwrap()
        .insert("lend.loans@ios".to_owned(), u32::MAX);
    for _ in 0..20 {
        let st = f.run();
        let w = st.waiting.unwrap();
        assert!(!w.acts.contains(&Act::GreenLight), "a packet waits: {w:?}");
        if let Some(q) = w.flow_question {
            let record = f.record();
            return record.questions.into_iter().find(|x| x.id == q).unwrap();
        }
        assert_eq!(w.acts, [Act::Decide], "{w:?}");
        let open = evaluator::open(f.root(), &f.id()).unwrap();
        if open.iter().any(|e| Some(e.id) == w.finding) {
            f.decide(evaluator::YES, Some("It is intended."));
        } else {
            f.decide("change", Some(&keyed_judge_answer()));
        }
    }
    panic!("no escalation: {:?}", f.status());
}

// spec: FS-FLOW-36, FS-FLOW-50
#[test]
fn fs_flow_36_escalation_asks_per_file() {
    let f = after_adoption(e09_over());
    // The adoption: a person unit with its reason, its act the green light.
    let units = person_units(&f, "ios");
    assert_eq!(
        units.units[LOAN_LIST].reason.as_deref(),
        Some("platform-quirk")
    );
    let q = e09_escalated(&f);
    assert_eq!((q.by, q.step.as_str()), (Source::PersonCode, "escalation"));
    let options: Vec<&str> = q.options.iter().map(|o| o.text.as_str()).collect();
    assert_eq!(options, ["keep", "accept", "adapt"]);
    assert_eq!(q.proposed.as_deref(), Some("keep"));
    assert!(q.about.iter().any(|a| a.contains(LOAN_LIST)), "{q:?}");
    // One question for the one escalated file; no packet.
    let record = f.record();
    assert_eq!(
        record
            .questions
            .iter()
            .filter(|x| x.by == Source::PersonCode && x.step == "escalation")
            .count(),
        1
    );
    assert!(record.attempts.iter().all(|a| a.packet.is_none()));
}

// spec: FS-FLOW-36
#[test]
fn fs_flow_36_accept_takes_the_proposal() {
    let f = after_adoption(e09_over());
    let q = e09_escalated(&f);
    // The implementer's proposal, written from the person's bytes, kept with the flow.
    let proposal = std::fs::read(f.root().join(flow::stage::proposal_kept(
        &f.id(),
        "ios",
        LOAN_LIST,
    )))
    .unwrap();
    f.answer_question(&q.id.to_string(), "accept").unwrap();
    // The engine's code passes its tests.
    f.lab.test_fails.lock().unwrap().clear();
    let packet = f.to_packet();
    let p = packet_of(&f, &packet);
    assert!(
        !p.fates
            .iter()
            .any(|x| x.path == LOAN_LIST && x.fate == "kept"),
        "{:?}",
        p.fates
    );
    f.green_light(&packet);
    assert_eq!(f.run().phase, Phase::Done);
    let lock = sherpa_engine::generate::lock::read(f.root(), "ios")
        .unwrap()
        .unwrap();
    assert_ne!(
        lock.files[LOAN_LIST].origin,
        sherpa_engine::generate::lock::Origin::Person
    );
    // The proposal's bytes, under the unit's header line.
    let now = std::fs::read(f.root().join("generated/ios").join(LOAN_LIST)).unwrap();
    assert!(
        now.ends_with(&proposal),
        "{}",
        String::from_utf8_lossy(&now)
    );
    let units = person_units(&f, "ios");
    assert!(!units.units.contains_key(LOAN_LIST));
    assert!(
        units.retired.iter().any(|r| r.path == LOAN_LIST),
        "{:?}",
        units.retired
    );
}

/// E09 after the adoption, and a `generate` on iOS outside a flow that escalated the adopted
/// unit with `contract`: a new implementer prompt changes every key, and the adopted unit no
/// longer passes its tests. Returns the bytes on disk before it.
fn escalated_outside(f: &mut Flow) -> Vec<u8> {
    // A regeneration outside a flow: a new implementer prompt changes every key, and the adopted
    // unit no longer passes its tests.
    f.plan
        .process
        .prompts
        .insert("implementer".to_owned(), "2".to_owned());
    f.lab
        .test_fails
        .lock()
        .unwrap()
        .insert("lend.loans@ios".to_owned(), u32::MAX);
    let before = std::fs::read(f.root().join("generated/ios").join(LOAN_LIST)).unwrap();
    let snapshot = Snapshot::read(f.root()).unwrap();
    let out = sherpa_engine::generate::run::generate(
        &sherpa_engine::generate::run::Generation {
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
        },
        "ios",
    )
    .unwrap();
    let sherpa_engine::generate::run::Outcome::Waiting(_, why) = out else {
        panic!("{out:?}");
    };
    assert!(format!("{why:?}").contains("contract"), "{why:?}");
    assert_eq!(
        std::fs::read(f.root().join("generated/ios").join(LOAN_LIST)).unwrap(),
        before
    );
    before
}

// spec: FS-FLOW-51, FS-FLOW-02
#[test]
fn fs_flow_51_escalation_flow_accepts() {
    let mut f = after_adoption(g2_support::none());
    let _ = escalated_outside(&mut f);
    // The person settles it with a code flow on that file.
    f.start(flow::start::Request {
        kind: Some(Kind::Code),
        target: Some("ios".to_owned()),
        path: Some(LOAN_LIST.to_owned()),
        ..flow::start::Request::default()
    })
    .unwrap();
    assert_eq!(f.record().entry, flow::Entry::Unit);
    let st = f.run();
    let q = st.waiting.unwrap().flow_question.unwrap();
    let record = f.record();
    let q = record.questions.iter().find(|x| x.id == q).unwrap();
    assert_eq!((q.by, q.step.as_str()), (Source::PersonCode, "escalation"));
    f.answer_question(&q.id.to_string(), "accept").unwrap();
    f.lab.test_fails.lock().unwrap().clear();
    let packet = f.to_packet();
    f.green_light(&packet);
    assert_eq!(f.run().phase, Phase::Done);
    let lock = sherpa_engine::generate::lock::read(f.root(), "ios")
        .unwrap()
        .unwrap();
    assert_ne!(
        lock.files[LOAN_LIST].origin,
        sherpa_engine::generate::lock::Origin::Person
    );
    let units = person_units(&f, "ios");
    assert!(units.retired.iter().any(|r| r.path == LOAN_LIST));
    // No version of `lend.loans` was opened.
    let snapshot = Snapshot::read(f.root()).unwrap();
    let loans = &snapshot.working["lend.loans"];
    assert_eq!(loans.ir.header().version.to_string(), "0.1.0");
    assert_eq!(loans.ir.header().status, sherpa_ir::model::Status::Frozen);
}

// spec: FS-FLOW-52
#[test]
fn fs_flow_52_third_unit_asks() {
    // Lend with two person units of `lend.loans` on iOS (the adopted list and the detail).
    let f = after_adoption(neutral_over());
    let Stop::Packet(packet) = keep_neutral(&f, "ios", &[LOAN_DETAIL], |_| false) else {
        panic!("no packet: {:?}", f.status());
    };
    f.green_light(&packet);
    assert_eq!(f.run().phase, Phase::Done);
    assert_eq!(person_units(&f, "ios").units.len(), 2);
    // A third: the staging asks the cap question, with no proposed answer.
    *f.chosen.lock().unwrap() = None;
    let is_cap = |st: &Status| {
        st.waiting
            .as_ref()
            .and_then(|w| w.flow_question)
            .is_some_and(|q| {
                f.record()
                    .questions
                    .iter()
                    .any(|x| x.id == q && x.by == Source::Cap)
            })
    };
    let stop = keep_neutral(&f, "ios", &[ADD_LOAN], is_cap);
    let Stop::Waits(st) = stop else {
        panic!("{stop:?}");
    };
    let q = st.waiting.unwrap().flow_question.unwrap();
    let record = f.record();
    let q = record.questions.iter().find(|x| x.id == q).unwrap();
    assert!(q.proposed.is_none(), "{q:?}");
    assert!(q.question.contains('3'), "{}", q.question);
    f.answer_question(&q.id.to_string(), "yes").unwrap();
    let Stop::Packet(packet) = f.drive(
        &Script {
            answer: &proposed,
            intent: &|_| (E06_INTENT.to_owned(), true),
        },
        |_| false,
    ) else {
        panic!("no packet: {:?}", f.status());
    };
    f.green_light(&packet);
    assert_eq!(f.run().phase, Phase::Done);
    let units = person_units(&f, "ios");
    assert_eq!(units.units.len(), 3);
    assert_eq!(units.caps["lend.loans"].n, 3);
}

// spec: FS-FLOW-48
#[test]
fn fs_flow_48_many_rounds_raise_no_exception() {
    let f = Flow::after_e01(e06_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    f.start(request("ios", diff)).unwrap();
    let (answer, intent) = e06_script();
    let script = Script {
        answer: &answer,
        intent: &intent,
    };
    let at_cross = |st: &Status| {
        st.waiting
            .as_ref()
            .and_then(|w| w.flow_question)
            .is_some_and(|q| {
                f.record()
                    .questions
                    .iter()
                    .any(|x| x.id == q && x.by == Source::CrossPlatform)
            })
    };
    let Stop::Waits(st) = f.drive(&script, at_cross) else {
        panic!("{:?}", f.status());
    };
    // The person's code differs from the draft in every round that follows.
    *f.lab.diverge.lock().unwrap() =
        Some(("LoanDetail".to_owned(), "state".to_owned(), Vec::new()));
    f.answer_question(
        &st.waiting.unwrap().flow_question.unwrap().to_string(),
        "accept",
    )
    .unwrap();
    for round in 1..=5 {
        let at_divergence = |st: &Status| {
            st.waiting
                .as_ref()
                .and_then(|w| w.flow_question)
                .is_some_and(|q| {
                    f.record()
                        .questions
                        .iter()
                        .any(|x| x.id == q && x.by == Source::Divergence && x.answer.is_none())
                })
        };
        let stop = f.drive(&script, at_divergence);
        let Stop::Waits(st) = stop else {
            panic!("round {round}: {stop:?}");
        };
        let q = st.waiting.unwrap().flow_question.unwrap();
        f.answer_question(&q.to_string(), "code").unwrap();
        // Every group of the round answered `code`.
        let mut st = f.run();
        while let Some(q) = st.waiting.as_ref().and_then(|w| w.flow_question) {
            let record = f.record();
            let x = record.questions.iter().find(|x| x.id == q).unwrap();
            assert_eq!(x.by, Source::Divergence, "round {round}: {x:?}");
            f.answer_question(&q.to_string(), "code").unwrap();
            st = f.run();
        }
        // No exception packet: the round asks for the grown intent.
        let w = st.waiting.unwrap();
        assert_eq!(w.acts, [Act::Intent], "round {round}: {w:?}");
        assert!(f.record().code.unwrap().exception.is_none());
        f.intent(
            &format!("Round {round}: the code's way of showing a loan's state is what I mean."),
            true,
        )
        .unwrap();
    }
    assert!(f.record().code.unwrap().exception.is_none());
}

/// E09's model answers: E06's, and the reviser's variance when the person says the code holds on
/// one platform only.
fn e09_platform_over() -> Over {
    g2_support::combine(
        std::sync::Arc::new(|r: &sherpa_model::Request| {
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

// spec: FS-FLOW-50, FS-FLOW-45
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "E09 from the edit, through the divergence answered `platform`, to the adoption"
)]
fn fs_flow_50_e09_adopts_the_due_badge_text() {
    let f = Flow::after_e01(e09_platform_over());
    let diff = edit(&f, "ios", LOAN_LIST);
    let person = std::fs::read(f.root().join("generated/ios").join(LOAN_LIST)).unwrap();
    f.start(request("ios", diff)).unwrap();
    let answer = |q: &flow::Question| -> String {
        match (q.by, q.step.as_str()) {
            (Source::Divergence, _) => "platform".to_owned(),
            (Source::PersonCode, "rung") => "unit platform-quirk".to_owned(),
            _ => proposed(q),
        }
    };
    let script = Script {
        answer: &answer,
        intent: &|_| (E06_INTENT.to_owned(), true),
    };
    let at_cross = |st: &Status| {
        st.waiting
            .as_ref()
            .and_then(|w| w.flow_question)
            .is_some_and(|q| {
                f.record()
                    .questions
                    .iter()
                    .any(|x| x.id == q && x.by == Source::CrossPlatform)
            })
    };
    let Stop::Waits(st) = f.drive(&script, at_cross) else {
        panic!("{:?}", f.status());
    };
    // The backport's check finds the person's code differing on the loan detail.
    *f.lab.diverge.lock().unwrap() = Some((
        "LoanDetail".to_owned(),
        "state".to_owned(),
        vec!["loseOne".to_owned()],
    ));
    f.answer_question(
        &st.waiting.unwrap().flow_question.unwrap().to_string(),
        "accept",
    )
    .unwrap();
    let at_divergence = |st: &Status| {
        st.waiting
            .as_ref()
            .and_then(|w| w.flow_question)
            .is_some_and(|q| {
                f.record()
                    .questions
                    .iter()
                    .any(|x| x.id == q && x.by == Source::Divergence)
            })
    };
    let Stop::Waits(st) = f.drive(&script, at_divergence) else {
        panic!("{:?}", f.status());
    };
    // `platform`: on iOS the code holds as it is, and the tests read it so from now on.
    f.answer_question(
        &st.waiting.unwrap().flow_question.unwrap().to_string(),
        "platform",
    )
    .unwrap();
    *f.lab.diverge.lock().unwrap() = None;
    let Stop::Packet(packet) = f.drive(&script, |_| false) else {
        panic!("no packet: {:?}", f.status());
    };
    let record = f.record();
    assert!(
        record.questions.iter().any(|q| q.by == Source::Divergence
            && q.answer.as_ref().is_some_and(|a| a.text == "platform")),
        "{:?}",
        record.questions
    );
    let p = packet_of(&f, &packet);
    assert!(
        p.fates
            .iter()
            .any(|x| x.path == LOAN_LIST && x.fate == "kept"),
        "{:?}",
        p.fates
    );
    f.green_light(&packet);
    assert_eq!(f.run().phase, Phase::Done);
    // The variance is in the new version; the file is a person unit adopted by the green light.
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
    let units = person_units(&f, "ios");
    let u = &units.units[LOAN_LIST];
    assert_eq!(u.reason.as_deref(), Some("platform-quirk"));
    let gl = f.record().attempts.last().unwrap().green_light.unwrap();
    assert_eq!(u.act, gl);
    let canonical = std::fs::read(
        f.root()
            .join(sherpa_engine::generate::person::canonical_path(
                "ios", LOAN_LIST,
            )),
    )
    .unwrap();
    assert!(
        person.ends_with(&canonical) || canonical == person,
        "canonical copy"
    );
}

// spec: FS-FLOW-65, FS-FLOW-64
#[test]
fn fs_flow_65_kill_at_every_failpoint_neutral_kept() {
    let run = |killed: bool| -> (Flow, Vec<String>) {
        let f = Flow::after_e01(neutral_over());
        if killed {
            *f.code_intent.lock().unwrap() = Some((E06_INTENT.to_owned(), true));
            f.code_answers.lock().unwrap().extend([
                ("fate".to_owned(), "keep".to_owned()),
                ("rung".to_owned(), "unit platform-quirk".to_owned()),
            ]);
            let diff = edit(&f, "ios", LOAN_LIST);
            let stopped = f.drive_killed(|f| f.start(request("ios", diff.clone())));
            (f, stopped)
        } else {
            let Stop::Packet(packet) = keep_neutral(&f, "ios", &[LOAN_LIST], |_| false) else {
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
        "stage.frozen",
        "apply.journal",
    ] {
        assert!(stopped.iter().any(|p| p == point), "{point}: {stopped:?}");
    }
    flow_support::same_end(f.root(), reference.root());
    let units = person_units(&f, "ios");
    assert!(units.units.contains_key(LOAN_LIST));
}

/// The code flow with entry `unit` on the escalated loan list.
fn unit_request() -> flow::start::Request {
    flow::start::Request {
        kind: Some(Kind::Code),
        target: Some("ios".to_owned()),
        path: Some(LOAN_LIST.to_owned()),
        ..flow::start::Request::default()
    }
}

// spec: FS-FLOW-65, FS-FLOW-51, FS-FLOW-36
#[test]
fn fs_flow_65_kill_at_every_failpoint_escalation() {
    let run = |killed: bool| -> (Flow, Vec<String>) {
        let mut f = after_adoption(g2_support::none());
        let _ = escalated_outside(&mut f);
        f.code_answers
            .lock()
            .unwrap()
            .insert("escalation".to_owned(), "accept".to_owned());
        *f.fails_cleared_on.lock().unwrap() = Some("escalation".to_owned());
        if killed {
            let stopped = f.drive_killed(|f| f.start(unit_request()));
            (f, stopped)
        } else {
            f.drive_clean(|f| f.start(unit_request()));
            (f, Vec::new())
        }
    };
    let (reference, _) = run(false);
    let (f, stopped) = run(true);
    for point in [
        "start.record",
        "step.running",
        "stage.frozen",
        "apply.journal",
    ] {
        assert!(stopped.iter().any(|p| p == point), "{point}: {stopped:?}");
    }
    flow_support::same_end(f.root(), reference.root());
    let units = person_units(&f, "ios");
    assert!(units.retired.iter().any(|r| r.path == LOAN_LIST));
}

/// A worktree folder beside the project, named after it so parallel tests do not meet; given
/// relative to the project's root, as a person gives it.
fn beside(f: &Flow) -> (String, std::path::PathBuf) {
    let name = format!("{}-e06", f.root().file_name().unwrap().to_string_lossy());
    let folder = format!("../{name}");
    let path = f.root().parent().unwrap().join(&name);
    (folder, path)
}

// spec: FS-FLOW-61
#[test]
fn fs_flow_61_worktree_from_head_with_a_stub() {
    let f = Flow::after_e01(e06_over());
    let head = flow_support::committed(f.root());
    let diff = edit(&f, "ios", LOAN_LIST);
    let person = std::fs::read(f.root().join("generated/ios").join(LOAN_LIST)).unwrap();
    let (folder, wt) = beside(&f);
    let id = f
        .start(flow::start::Request {
            worktree: Some(folder.clone()),
            ..request("ios", diff.clone())
        })
        .unwrap();
    // The worktree on `flow/<id>` from `HEAD`, the edit applied under the target's root.
    let branch = flow_support::git(&wt, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(branch.trim(), format!("flow/{id}"));
    let base = flow_support::git(&wt, &["rev-parse", "HEAD"]);
    assert_eq!(base.trim(), head);
    assert_eq!(
        std::fs::read(wt.join("generated/ios").join(LOAN_LIST)).unwrap(),
        person
    );
    // Its `.sherpa/changes/` holds the flow, open, with the applied patch beside it.
    let record = flow::read(&wt, &id).unwrap();
    assert_eq!(record.state, State::Open);
    assert_eq!(record.base.commit.as_deref(), Some(head.as_str()));
    let patch = wt
        .join(flow::record_path(&id))
        .with_extension("")
        .join("diff.patch");
    assert_eq!(std::fs::read_to_string(patch).unwrap(), diff);
    // The main tree holds the stub `elsewhere` naming the folder, holding the flow's files.
    let stub = flow::read(f.root(), &id).unwrap();
    assert_eq!(stub.state, State::Elsewhere);
    assert_eq!(stub.worktree.as_deref(), Some(folder.as_str()));
    assert_eq!(stub.title, record.title);
    assert!(stub.questions.is_empty() && stub.steps.is_empty());
    assert!(
        !f.root()
            .join(flow::record_path(&id))
            .with_extension("")
            .exists(),
        "the main tree holds more than the stub"
    );
    let holder = flow::start::holder(f.root(), "lend.loans").unwrap();
    assert_eq!(holder.id, id);
    // FS-FLOW-08: the stub waits for the worktree.
    let st = flow::drive::status(f.root(), &stub, &f.w.settings).unwrap();
    assert!(st.next.is_none());
    assert!(st.waiting.unwrap().why.contains(&folder));
    std::fs::remove_dir_all(&wt).unwrap();
}

// spec: FS-FLOW-61, FS-FLOW-01
#[test]
fn fs_flow_61_uncommitted_work_is_refused() {
    let f = Flow::after_e01(e06_over());
    flow_support::committed(f.root());
    // This project's settings are not in a file: a new one, not committed, is the change.
    let config = f.root().join(".sherpa/config.yaml");
    assert!(!config.exists());
    std::fs::write(&config, "# a change not committed\n").unwrap();
    let diff = edit(&f, "ios", LOAN_LIST);
    let (folder, wt) = beside(&f);
    let before = project_files(f.root());
    let Err(e) = f.start(flow::start::Request {
        worktree: Some(folder.clone()),
        ..request("ios", diff.clone())
    }) else {
        panic!("a worktree from uncommitted work started");
    };
    assert_eq!(e.exit(), 5, "{e}");
    let InterviewError::Refused(d) = &e else {
        panic!("{e}");
    };
    assert_eq!(d.rule.as_str(), "worktree/uncommitted");
    assert_eq!(d.params["files"], ".sherpa/config.yaml", "{d:?}");
    assert!(!wt.exists(), "a worktree was created");
    assert_eq!(project_files(f.root()), before, "a refused start wrote");
    let worktrees = flow_support::git(f.root(), &["worktree", "list"]);
    assert_eq!(worktrees.lines().count(), 1, "{worktrees}");
    // The folder that exists is refused too, and the worktree outside a code flow.
    std::fs::create_dir_all(&wt).unwrap();
    std::fs::remove_file(&config).unwrap();
    let Err(e) = f.start(flow::start::Request {
        worktree: Some(folder),
        ..request("ios", diff)
    }) else {
        panic!("a worktree over an existing folder started");
    };
    let InterviewError::Refused(d) = &e else {
        panic!("{e}");
    };
    assert_eq!(d.rule.as_str(), "worktree/exists");
    std::fs::remove_dir_all(&wt).unwrap();
}
