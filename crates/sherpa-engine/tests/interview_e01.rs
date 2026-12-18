//! E01 from its request to architectural ready (05-interview-brief.md; 16-reference-app.md FS-APP-14,
//! FS-APP-16…24, FS-APP-30): the scripted developer, authored answers keyed by label, and the
//! records it leaves, which are Lend's brief fixture byte for byte.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

mod interview_support;

use std::collections::BTreeSet;

use interview_support::*;
use serde_json::{Value, json};
use sherpa_base::IdSource;
use sherpa_brief::model::{By, LinkKind, Then, TurnBody};
use sherpa_brief::{Phase, ProposalId};
use sherpa_engine::flow;
use sherpa_engine::interview::acts::{self, Accept, AcceptChange, Amend, Ready};
use sherpa_engine::interview::{self, Act, Next, propose, review};

const NAMES: [&str; 3] = [
    "lend.1.functional.yaml",
    "lend.2.architecture.yaml",
    "lend.brief.yaml",
];

fn rule(e: &interview::InterviewError) -> String {
    e.rule().unwrap_or_default()
}

/// E01 at its functional packet.
fn at_functional_packet() -> World {
    let world = World::new(e01_answers());
    run(&world, "e01", at_packet(Phase::Functional));
    world
}

/// E01 at its proposals packet.
fn at_proposals_packet() -> World {
    let world = World::new(e01_answers());
    run(&world, "e01", at_proposals);
    world
}

fn ready(
    world: &World,
    then: Option<Then>,
    packet: sherpa_base::Hash,
) -> Result<acts::Acted, interview::InterviewError> {
    acts::ready(
        &world.env(),
        &world.flow(),
        &Ready {
            phase: Phase::Functional,
            packet,
            then,
            author: AUTHOR.into(),
        },
    )
}

#[test]
fn e01_leaves_lend_brief_fixture() {
    let world = World::new(e01_answers());
    run(&world, "e01", confirmed);
    if std::env::var_os("SHERPA_BLESS").is_some() {
        for name in NAMES {
            std::fs::write(
                fixture().join(".sherpa/briefs").join(name),
                world.file(name),
            )
            .unwrap();
        }
    }
    for name in NAMES {
        assert!(
            world.file(name) == fixture_text(name),
            "{name} differs from the fixture"
        );
    }
}

// spec: FS-BRIEF-10
#[test]
fn fs_brief_10_request_is_turn_one() {
    let world = World::new(e01_answers());
    world.start();
    let link = world.link(1);
    let first = &link.turns[0];
    assert_eq!((first.n, first.by), (1, By::Developer));
    let TurnBody::Request(said) = &first.body else {
        panic!("not a request");
    };
    assert_eq!(said.text, REQUEST);
    // An empty request is refused (exit 2).
    let empty = acts::start(
        &world.env(),
        &acts::Start {
            brief: "other".into(),
            request: "  ".into(),
            author: AUTHOR.into(),
            kind: flow::Kind::Create,
        },
    )
    .unwrap_err();
    assert_eq!(empty.exit(), 2);
}

// spec: FS-BRIEF-11
#[test]
fn fs_brief_11_one_question_per_step_then_a_wait() {
    let world = World::new(e01_answers());
    world.start();
    let (ran, after) = interview::next(&world.env(), &world.flow()).unwrap();
    assert!(matches!(ran, interview::Ran::Step(Next::Ask { n: 2, .. })));
    assert_eq!(interview::exit_of(&after), 3);
    assert_eq!(world.link(1).last(), 2);
    // Waiting, a second `flow next` runs nothing.
    let (again, _) = interview::next(&world.env(), &world.flow()).unwrap();
    assert_eq!(again, interview::Ran::Waits);
    assert_eq!(world.calls().len(), 1);
}

// spec: FS-BRIEF-12
#[test]
fn fs_brief_12_labels_reach_only_the_rule() {
    let world = at_functional_packet();
    let prompts = captured(world.machine.path());
    let writer = prompts
        .iter()
        .find(|p| p["label"].as_str().unwrap().starts_with("brief.write:"))
        .unwrap();
    let text = writer["messages"].to_string();
    for label in [
        "settled",
        "flag",
        "topic:",
        "propose: true",
        "Every functional topic has been covered",
    ] {
        assert!(!text.contains(label), "the writer's prompt holds {label}");
    }
    // The link it reads is whole: the person's words are there.
    assert!(text.contains("Nothing more about that."));
}

// spec: FS-BRIEF-14
#[test]
fn fs_brief_14_answer_without_question_is_refused() {
    let world = World::new(e01_answers());
    world.start();
    let before = world.file("lend.1.functional.yaml");
    let e = acts::answer(&world.env(), &world.flow(), "A loan is a thing.", AUTHOR).unwrap_err();
    assert_eq!(e.exit(), 5);
    assert_eq!(world.file("lend.1.functional.yaml"), before);
}

// spec: FS-BRIEF-15
#[test]
fn fs_brief_15_card_number_answer_is_refused() {
    let world = World::new(e01_answers());
    world.start();
    interview::next(&world.env(), &world.flow()).unwrap();
    let before = world.file("lend.1.functional.yaml");
    let e = acts::answer(
        &world.env(),
        &world.flow(),
        "My card is 4111111111111111.",
        AUTHOR,
    )
    .unwrap_err();
    assert_eq!(e.exit(), 5);
    assert_eq!(rule(&e), "answer/leak");
    let interview::InterviewError::Leak(leaks) = &e else {
        panic!("not a leak");
    };
    assert_eq!(
        serde_json::to_value(leaks).unwrap(),
        json!([{"kind": "card-number", "line": 1, "column": 12}])
    );
    assert!(!e.to_string().contains("4111"));
    assert_eq!(world.file("lend.1.functional.yaml"), before);
}

// spec: FS-BRIEF-15
#[test]
fn fs_brief_15_allowed_address_is_written() {
    let world = World::with(
        e01_answers(),
        "redaction: {allow: [support@lend.example]}\n",
        interview::Settings::default(),
    );
    world.start();
    interview::next(&world.env(), &world.flow()).unwrap();
    let text = "Loans; questions go to support@lend.example.";
    acts::answer(&world.env(), &world.flow(), text, AUTHOR).unwrap();
    assert_eq!(world.link(1).turns.last().unwrap().text(), text);
    // Any other address is a leak.
    interview::next(&world.env(), &world.flow()).unwrap();
    let e = acts::answer(
        &world.env(),
        &world.flow(),
        "Ask me at me@home.example.",
        AUTHOR,
    )
    .unwrap_err();
    assert_eq!(rule(&e), "answer/leak");
}

// spec: FS-BRIEF-16
#[test]
fn fs_brief_16_read_back_after_four_answers() {
    let mut answers = e01_answers();
    answers.insert(
        "interview.readback:lend.1:10:1",
        json!({
            "kind": "readback", "question": "Here is what I understood; is it right?",
            "topic": "terms", "settled": {"steps": "new"},
            "points": [
                {"text": "A loan is one thing lent to one friend.", "turns": [3]},
                {"text": "A loan goes from lent to due, then returned or lost.", "turns": [5]},
                {"text": "A loan may have a note.", "turns": [7]},
                {"text": "The list shows what is out, due first.", "turns": [9]}
            ]
        }),
    );
    let settings = interview::Settings {
        read_back: Some(4),
        ..interview::Settings::default()
    };
    let world = World::with(answers, "", settings);
    run(&world, "e01", |st| {
        st.waiting.as_ref().and_then(|w| w.question) == Some(10)
    });
    let link = world.link(1);
    let TurnBody::Readback(r) = &link.turn(10).unwrap().body else {
        panic!("turn 10 is not a read-back");
    };
    let four: BTreeSet<u32> = [3, 5, 7, 9].into();
    assert!(
        r.points
            .iter()
            .all(|p| p.turns.iter().all(|t| four.contains(t)))
    );
    assert_eq!(r.points.len(), 4);
}

// spec: FS-BRIEF-16
#[test]
fn fs_brief_16_point_citing_a_question_is_left_out() {
    let mut answers = e01_answers();
    let read_back = json!({
        "kind": "readback", "question": "Here is what I understood; is it right?",
        "topic": "terms", "settled": {"steps": "new"},
        "points": [
            {"text": "A loan is one thing lent to one friend.", "turns": [3]},
            {"text": "You were asked what the app keeps.", "turns": [2]},
            {"text": "A loan may have a note.", "turns": [7]}
        ]
    });
    answers.insert("interview.readback:lend.1:10:1", read_back.clone());
    answers.insert("interview.readback:lend.1:10:2", read_back);
    let settings = interview::Settings {
        read_back: Some(4),
        ..interview::Settings::default()
    };
    let world = World::with(answers, "", settings);
    run(&world, "e01", |st| {
        st.waiting.as_ref().and_then(|w| w.question) == Some(10)
    });
    let link = world.link(1);
    let TurnBody::Readback(r) = &link.turn(10).unwrap().body else {
        panic!("turn 10 is not a read-back");
    };
    let cited: Vec<Vec<u32>> = r.points.iter().map(|p| p.turns.clone()).collect();
    assert_eq!(cited, [vec![3], vec![7]]);
    let calls = world.calls();
    assert!(calls.contains(&"interview.readback:lend.1:10:2".to_owned()));
}

// spec: FS-BRIEF-18
#[test]
fn fs_brief_18_e01_interview_labels() {
    let world = World::new(e01_answers());
    run(&world, "e01", confirmed);
    let forms = [
        regex::Regex::new(r"^interview\.turn:lend\.\d+:\d+(:\d+)?$").unwrap(),
        regex::Regex::new(r"^interview\.readback:lend\.\d+:\d+:\d+$").unwrap(),
        regex::Regex::new(r"^brief\.write:lend\.\d+:\d+:\d+$").unwrap(),
        regex::Regex::new(r"^brief\.merge:lend\.\d+:\d+:\d+$").unwrap(),
        regex::Regex::new(r"^architecture\.propose:lend:[0-9a-f]{8}(:\d+)?$").unwrap(),
    ];
    let labels: Vec<String> = world
        .calls()
        .into_iter()
        .filter(|l| !l.starts_with("g1."))
        .collect();
    assert_eq!(labels.len(), 26 + 3);
    for l in &labels {
        assert!(forms.iter().any(|f| f.is_match(l)), "{l}");
        assert!(!l.contains("2027"), "{l} holds a time");
    }
    // The same chain in an equal copy makes the same calls with the same labels.
    let copy = World::new(e01_answers());
    run(&copy, "e01", confirmed);
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    assert_eq!(sorted(copy.calls()), sorted(world.calls()));
}

// spec: FS-BRIEF-20
#[test]
fn fs_brief_20_banner_is_shown_beside_the_question() {
    let world = World::new(e01_answers());
    run(&world, "e01", |st| {
        st.waiting.as_ref().and_then(|w| w.question) == Some(44)
    });
    let banner = world.status().waiting.unwrap().banner.unwrap();
    assert_eq!(
        serde_json::to_value(&banner.why).unwrap(),
        json!(["redundancy"])
    );
    // The developer declines while non-functional has unreleased items (FS-APP-22); the cool-down
    // keeps the next questions bare until the flagged question 52.
    run(&world, "e01", |st| {
        st.waiting.as_ref().and_then(|w| w.question) == Some(52)
    });
    let link = world.link(1);
    assert_eq!(
        link.turn(45).unwrap().kind(),
        sherpa_brief::model::TurnKind::Answer
    );
    assert!(world.status().waiting.unwrap().banner.is_some());
}

// spec: FS-BRIEF-22
#[test]
fn fs_brief_22_meter_never_in_a_prompt() {
    let world = at_proposals_packet();
    let prompts = captured(world.machine.path());
    let architect = prompts
        .iter()
        .find(|p| {
            p["label"]
                .as_str()
                .unwrap()
                .starts_with("architecture.propose:")
        })
        .unwrap()
        .to_string();
    for word in [
        "costUsd",
        "inputTokens",
        "outputTokens",
        "minutes",
        "notional",
        "readBacks",
    ] {
        assert!(!architect.contains(word), "{word}");
    }
}

// spec: FS-BRIEF-23
#[test]
fn fs_brief_23_review_stages_a_packet() {
    let world = at_functional_packet();
    let brief = world.brief();
    assert_eq!(brief.results.len(), 14);
    assert_eq!(brief.guardrails.len(), 5);
    assert_eq!(brief.architecture.len(), 0);
    assert!(world.root().join(".sherpa/verdicts").exists(), "G1 ran");
    let st = world.status();
    assert_eq!(interview::exit_of(&st), 3);
    let w = st.waiting.unwrap();
    assert_eq!(w.acts, [Act::Ready, Act::Amend]);
    let hash = w.packet.unwrap();
    let packet: Value = serde_json::from_str(
        &std::fs::read_to_string(world.root().join(format!(
            ".sherpa/changes/{FLOW}/packets/{}.json",
            hash.short(64)
        )))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(packet["phase"], "functional");
    assert_eq!(packet["through"], 53);
}

// spec: FS-BRIEF-23
#[test]
fn fs_brief_23_second_review_keeps_unchanged_entries() {
    let fixture_brief = yaml(&fixture_text("lend.brief.yaml"));
    let mut r6 = fixture_brief["results"][5].clone();
    r6["statement"] = json!(r6["statement"].as_str().unwrap().replace("09:00", "08:00"));
    r6["turns"] = json!([13, 15, 54]);
    let mut answers = e01_answers();
    answers.insert(
        "interview.turn:lend.1:55",
        json!({"kind": "question", "question": "At what time should the reminder come?",
               "topic": "steps", "settled": {}}),
    );
    answers.insert("brief.merge:lend.1:56:1", json!({"results": [r6]}));
    let world = World::with(answers, "", interview::Settings::default());
    run(&world, "e01", at_packet(Phase::Functional));
    let before = world.brief();
    world.clock.turn(54);
    acts::amend(
        &world.env(),
        &world.flow(),
        &Amend {
            text: "Remind me at eight in the morning, not nine.".into(),
            about: Vec::new(),
            packet: None,
            author: AUTHOR.into(),
        },
    )
    .unwrap();
    interview::next(&world.env(), &world.flow()).unwrap();
    // At the next question the developer reviews instead of answering.
    world.clock.turn(56);
    acts::review(&world.env(), &world.flow(), Phase::Functional, AUTHOR).unwrap();
    interview::next(&world.env(), &world.flow()).unwrap();
    let after = world.brief();
    let changed: Vec<String> = before
        .entries()
        .iter()
        .zip(after.entries().iter())
        .filter(|(a, b)| a.to_json() != b.to_json())
        .map(|(a, _)| a.id().to_string())
        .collect();
    assert_eq!(changed, ["R-6"]);
    assert_eq!(after.results[5].turns, [13, 15, 54]);
    assert_eq!(after.entries().len(), before.entries().len());
    assert!(at_packet(Phase::Functional)(&world.status()));
}

// spec: FS-BRIEF-25
#[test]
fn fs_brief_25_functional_ready_without_then() {
    let world = at_functional_packet();
    let before = world.file("lend.1.functional.yaml");
    let packet = packet_of(&world.status()).unwrap();
    let e = ready(&world, None, packet).unwrap_err();
    assert_eq!(e.exit(), 2);
    assert_eq!(world.file("lend.1.functional.yaml"), before);
    assert!(at_packet(Phase::Functional)(&world.status()));
}

// spec: FS-BRIEF-25
#[test]
fn fs_brief_25_unchanged_in_creation_is_usage() {
    let world = at_functional_packet();
    let packet = packet_of(&world.status()).unwrap();
    assert_eq!(
        ready(&world, Some(Then::Unchanged), packet)
            .unwrap_err()
            .exit(),
        2
    );
}

// spec: FS-BRIEF-25
#[test]
fn fs_brief_25_stale_packet_is_refused() {
    let world = at_functional_packet();
    let packet = packet_of(&world.status()).unwrap();
    world.clock.turn(54);
    acts::amend(
        &world.env(),
        &world.flow(),
        &Amend {
            text: "Loans can also be lent for a weekend.".into(),
            about: Vec::new(),
            packet: Some(packet),
            author: AUTHOR.into(),
        },
    )
    .unwrap();
    let e = ready(&world, Some(Then::Propose), packet).unwrap_err();
    assert_eq!((e.exit(), rule(&e).as_str()), (5, "packet/stale"));
    // A hash no packet of the flow had is unseen.
    let unseen: sherpa_base::Hash = format!("sha256:{}", "ab".repeat(32)).parse().unwrap();
    let e = ready(&world, Some(Then::Propose), unseen).unwrap_err();
    assert_eq!((e.exit(), rule(&e).as_str()), (5, "packet/unseen"));
    // An amendment on the stale packet is refused too.
    let e = acts::amend(
        &world.env(),
        &world.flow(),
        &Amend {
            text: "And for a month.".into(),
            about: Vec::new(),
            packet: Some(packet),
            author: AUTHOR.into(),
        },
    )
    .unwrap_err();
    assert_eq!(rule(&e), "packet/stale");
}

// spec: FS-BRIEF-26
#[test]
fn fs_brief_26_ready_architecture_confirms() {
    let world = World::new(e01_answers());
    run(&world, "e01", at_packet(Phase::Architecture));
    let packet = packet_of(&world.status()).unwrap();
    let brief_hash = world.brief().hash().unwrap();
    run(&world, "e01", confirmed);
    let record = flow::read(world.root(), &world.flow()).unwrap();
    let c = record.confirmed.unwrap();
    assert_eq!((c.brief, c.packet, c.turn), (brief_hash, packet, 56));
    assert_eq!(c.link.to_string(), "lend.2");
    assert_eq!(world.status().next, Some(Next::Clarify));
    // Ready is an answer, not an approval: nothing is written to approvals.
    assert!(!world.root().join(".sherpa/approvals").exists());
}

// spec: FS-BRIEF-27
#[test]
fn fs_brief_27_open_g1_question_blocks_ready() {
    let mut answers = e01_answers();
    answers.insert(
        "g1.contradictions:*",
        json!({"contradictions": [{
            "a": "R-1", "b": "R-14",
            "quoteA": "due ones first", "quoteB": "cannot have the same name",
            "why": "The order of the list and the friends' names disagree."
        }]}),
    );
    let world = World::with(answers, "", interview::Settings::default());
    run(&world, "e01", |st| {
        st.waiting
            .as_ref()
            .is_some_and(|w| w.acts == [Act::Answer, Act::Amend])
    });
    let packet = world
        .root()
        .join(format!(".sherpa/changes/{FLOW}/packets"))
        .read_dir()
        .unwrap()
        .filter_map(Result::ok)
        .find_map(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".json"))
                .map(|h| format!("sha256:{h}").parse::<sherpa_base::Hash>().unwrap())
        })
        .unwrap();
    let e = ready(&world, Some(Then::Propose), packet).unwrap_err();
    assert_eq!((e.exit(), rule(&e).as_str()), (5, "ready/not-passing"));
    let interview::InterviewError::Refused(d) = &e else {
        panic!()
    };
    assert!(
        d.params["findings"].contains("g1.contradiction:R-1~R-14"),
        "{}",
        d.params["findings"]
    );
}

// spec: FS-BRIEF-27
#[test]
fn fs_brief_27_open_q_does_not_block_ready() {
    let world = World::new(e01_answers());
    run(&world, "e01", at_packet(Phase::Architecture));
    assert_eq!(world.brief().open_questions[0].id.to_string(), "Q-1");
    let packet = packet_of(&world.status()).unwrap();
    world.clock.turn(56);
    acts::ready(
        &world.env(),
        &world.flow(),
        &Ready {
            phase: Phase::Architecture,
            packet,
            then: None,
            author: AUTHOR.into(),
        },
    )
    .unwrap();
}

// spec: FS-BRIEF-30
#[test]
fn fs_brief_30_bound_waits_for_a_person() {
    let mut answers = e01_answers();
    let good = answers.get("brief.merge:lend.2:55:1").unwrap().clone();
    let broken = json!({"results": [{"id": "R-2", "statement": "Lend a thing.", "turns": [55]}]});
    for k in 1..=3 {
        answers.insert(format!("brief.merge:lend.2:55:{k}"), broken.clone());
    }
    answers.insert("brief.merge:lend.2:55:4", good);
    let world = World::with(answers, "", interview::Settings::default());
    run(&world, "e01", |st| {
        st.waiting
            .as_ref()
            .is_some_and(|w| w.flow_question.is_some())
    });
    let st = world.status();
    assert_eq!(interview::exit_of(&st), 3);
    let why = st.waiting.unwrap().why;
    assert!(
        why.contains("briefWriterAttempts") && why.contains("lend.2"),
        "{why}"
    );
    assert!(
        world.brief().architecture.is_empty(),
        "the brief is unchanged"
    );
    assert!(
        !world
            .calls()
            .contains(&"brief.merge:lend.2:55:4".to_owned())
    );
    // "Try again" grants a new bound: attempt 4 holds.
    acts::answer(&world.env(), &world.flow(), "Try again.", AUTHOR).unwrap();
    run(&world, "e01", at_packet(Phase::Architecture));
    assert_eq!(world.brief().architecture.len(), 9);
}

// spec: FS-BRIEF-32
#[test]
fn fs_brief_32_e01_proposes_nine_topics() {
    let world = at_proposals_packet();
    let hash = packet_of(&world.status()).unwrap();
    let packet = propose::read_packet(world.root(), &world.flow(), &hash).unwrap();
    let ids: Vec<String> = packet
        .proposals
        .iter()
        .map(|m| m.proposal.id.to_string())
        .collect();
    assert_eq!(
        ids,
        [
            "P-1", "P-2", "P-3", "P-4", "P-5", "P-6", "P-7", "P-8", "P-9"
        ]
    );
    assert!(
        packet
            .proposals
            .iter()
            .all(|m| m.proposal.topic != sherpa_brief::Topic::TeamRule)
    );
}

// spec: FS-BRIEF-34
#[test]
fn fs_brief_34_missing_downside_is_refused() {
    let mut answers = e01_answers();
    let mut bad = answers.get("architecture.propose:lend:*").unwrap().clone();
    let good = bad.clone();
    bad["proposals"][6]["options"][1]["downside"] = json!("");
    answers.insert("architecture.propose:lend:*", bad);
    answers.insert("architecture.propose:lend:*:2", good);
    let world = World::with(answers, "", interview::Settings::default());
    run(&world, "e01", at_proposals);
    let calls: Vec<String> = world
        .calls()
        .into_iter()
        .filter(|l| l.starts_with("architecture.propose:"))
        .collect();
    assert_eq!(calls.len(), 2);
    assert!(calls[1].ends_with(":2"));
    let retry = captured(world.machine.path())
        .into_iter()
        .find(|p| p["label"].as_str() == Some(calls[1].as_str()))
        .unwrap();
    assert!(
        retry["messages"]
            .to_string()
            .contains("proposal/consequence")
    );
}

// spec: FS-BRIEF-35
#[test]
fn fs_brief_35_lend_high_risk_is_p1_to_p4() {
    let world = at_proposals_packet();
    let hash = packet_of(&world.status()).unwrap();
    let packet = propose::read_packet(world.root(), &world.flow(), &hash).unwrap();
    let high: Vec<String> = packet.high_risk().map(|p| p.id.to_string()).collect();
    assert_eq!(high, ["P-1", "P-2", "P-3", "P-4"]);
}

fn accept(
    world: &World,
    named: &[u32],
    change: Vec<AcceptChange>,
) -> Result<acts::Acted, interview::InterviewError> {
    let packet = packet_of(&world.status()).unwrap();
    world.clock.turn(55);
    acts::accept(
        &world.env(),
        &world.flow(),
        &Accept {
            packet,
            all: true,
            named: named.iter().map(|n| ProposalId(*n)).collect(),
            change,
            author: AUTHOR.into(),
        },
    )
}

// spec: FS-BRIEF-36
#[test]
fn fs_brief_36_accept_all_without_names_is_refused() {
    let world = at_proposals_packet();
    let before = world.file("lend.2.architecture.yaml");
    let e = accept(&world, &[], Vec::new()).unwrap_err();
    assert_eq!(
        (e.exit(), rule(&e).as_str()),
        (5, "accept/high-risk-unnamed")
    );
    let interview::InterviewError::Refused(d) = &e else {
        panic!()
    };
    assert_eq!(d.params["proposals"], "P-1, P-2, P-3, P-4");
    assert_eq!(world.file("lend.2.architecture.yaml"), before);
}

// spec: FS-BRIEF-36
#[test]
fn fs_brief_36_accept_naming_high_risk() {
    let world = at_proposals_packet();
    accept(&world, &[1, 2, 3, 4], Vec::new()).unwrap();
    let link = world.link(2);
    assert_eq!(link.turns.len(), 1);
    let TurnBody::Accept(a) = &link.turns[0].body else {
        panic!()
    };
    assert_eq!(a.accepts.len(), 9);
    assert_eq!(a.text.lines().count(), 10);
    assert!(
        a.text
            .contains("P-1 (data): On this device only. Loans never leave the phone.")
    );
    run(&world, "e01", at_packet(Phase::Architecture));
    let ids: Vec<String> = world
        .brief()
        .architecture
        .iter()
        .map(|e| e.id.to_string())
        .collect();
    assert_eq!(
        ids,
        [
            "A-1", "A-2", "A-3", "A-4", "A-5", "A-6", "A-7", "A-8", "A-9"
        ]
    );
}

// spec: FS-BRIEF-36
#[test]
fn fs_brief_36_change_in_words_is_interviewed() {
    let mut answers = e01_answers();
    answers.insert(
        "interview.turn:lend.2:57",
        json!({"kind": "question", "question": "Which two phones should share the list?",
               "topic": "sync", "settled": {}}),
    );
    let world = World::with(answers, "", interview::Settings::default());
    run(&world, "e01", at_proposals);
    accept(
        &world,
        &[1, 2, 3],
        vec![AcceptChange::Words {
            id: ProposalId(4),
            text: "sync between my two phones".into(),
        }],
    )
    .unwrap();
    let link = world.link(2);
    let TurnBody::Change(c) = &link.turns[1].body else {
        panic!()
    };
    assert_eq!((c.proposal, c.option), (ProposalId(4), None));
    assert!(matches!(world.status().next, Some(Next::Ask { n: 57, .. })));
    interview::next(&world.env(), &world.flow()).unwrap();
    let link = world.link(2);
    let TurnBody::Question(q) = &link.turn(57).unwrap().body else {
        panic!()
    };
    assert_eq!(q.topic, Some(sherpa_brief::Topic::Sync));
}

// spec: FS-BRIEF-37
#[test]
fn fs_brief_37_no_proposal_before_accept() {
    let world = at_proposals_packet();
    let brief = world.file("lend.brief.yaml");
    for text in [
        "On this device only",
        "Through the platform's own cloud",
        "Pick one contact",
    ] {
        assert!(!brief.contains(text), "{text}");
    }
    assert_eq!(world.brief().architecture.len(), 0);
    assert!(!world.root().join(".sherpa/ir").exists());
}

// spec: FS-BRIEF-37
#[test]
fn fs_brief_37_accepted_entry_names_its_proposal() {
    let world = World::new(e01_answers());
    run(&world, "e01", confirmed);
    let a1 = &world.brief().architecture[0];
    let p = a1.proposal.unwrap();
    assert_eq!((p.id, p.kind.name().as_str()), (ProposalId(1), "device"));
    assert_eq!(a1.turns, [55]);
    let link = world.link(2);
    let TurnBody::Accept(accept) = &link.turn(55).unwrap().body else {
        panic!()
    };
    assert_eq!(accept.author, AUTHOR);
}

// spec: FS-BRIEF-38
#[test]
fn fs_brief_38_amendment_after_write_is_refused() {
    let world = World::new(e01_answers());
    run(&world, "e01", confirmed);
    // The IR writer's first call is recorded by the IR phase (M8); set it as that phase will.
    let mut record = flow::read(world.root(), &world.flow()).unwrap();
    record.ir_started = true;
    flow::write(world.root(), &record).unwrap();
    let before = snapshot(world.root());
    let e = acts::amend(
        &world.env(),
        &world.flow(),
        &Amend {
            text: "Remind me at eight.".into(),
            about: vec!["R-6".parse().unwrap()],
            packet: None,
            author: AUTHOR.into(),
        },
    )
    .unwrap_err();
    assert_eq!((e.exit(), rule(&e).as_str()), (5, "amend/after-write"));
    assert_eq!(snapshot(world.root()), before);
}

// spec: FS-BRIEF-09
#[test]
fn fs_brief_09_reindented_brief_is_refused() {
    let world = World::new(e01_answers());
    run(&world, "e01", |st| {
        matches!(st.next, Some(Next::Propose { .. }))
    });
    let path = world.root().join(".sherpa/briefs/lend.brief.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replacen("title: Lend", "title:    Lend", 1)).unwrap();
    let e = interview::next(&world.env(), &world.flow()).unwrap_err();
    assert_eq!(e.exit(), 1);
    assert_eq!(rule(&e), "record/not-canonical");
    assert!(
        world
            .calls()
            .iter()
            .all(|l| !l.starts_with("architecture."))
    );
}

// spec: FS-BRIEF-40
#[test]
fn fs_brief_40_second_flow_on_a_busy_brief_is_refused() {
    let world = World::new(e01_answers());
    world.start();
    let e = acts::start(
        &world.env(),
        &acts::Start {
            brief: "lend".into(),
            request: "Add a way to lend to a group.".into(),
            author: AUTHOR.into(),
            kind: flow::Kind::Spec,
        },
    )
    .unwrap_err();
    assert_eq!((e.exit(), rule(&e).as_str()), (5, "brief/busy"));
    let interview::InterviewError::Refused(d) = &e else {
        panic!()
    };
    assert_eq!(d.params["flow"], FLOW);
}

// spec: FS-BRIEF-40
#[test]
fn fs_brief_40_second_feature_flow_is_refused() {
    // E03 in its functional phase: a new-feature flow on Lend's confirmed brief.
    let world = World::new(e01_answers());
    copy_dir(&fixture().join(".sherpa"), &world.root().join(".sherpa"));
    // E01's flow ID is taken by the fixture's links.
    let _ = world.ids.next();
    let e03 = acts::start(
        &world.env(),
        &acts::Start {
            brief: "lend".into(),
            request: "Let me lend one thing to a group of friends.".into(),
            author: AUTHOR.into(),
            kind: flow::Kind::Spec,
        },
    )
    .unwrap();
    // Its request opens the chain's next functional link.
    let link = world.link(3);
    assert_eq!(
        (link.kind, link.from, link.flow),
        (LinkKind::Functional, 57, e03)
    );
    let e = acts::start(
        &world.env(),
        &acts::Start {
            brief: "lend".into(),
            request: "Add a dark theme.".into(),
            author: AUTHOR.into(),
            kind: flow::Kind::Spec,
        },
    )
    .unwrap_err();
    assert_eq!((e.exit(), rule(&e).as_str()), (5, "brief/busy"));
    let interview::InterviewError::Refused(d) = &e else {
        panic!()
    };
    assert_eq!(d.params["flow"], e03.to_string());
}

// spec: FS-BRIEF-42
#[test]
fn fs_brief_42_e01_interview_under_failpoints() {
    let world = World::new(e01_answers());
    world.kill.every_site();
    run(&world, "e01", confirmed);
    world.kill.off();
    let stopped = world.kill.stopped();
    let points: BTreeSet<&str> = stopped.iter().map(|(p, _)| p.as_str()).collect();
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
    assert!(stopped.len() > 60, "{}", stopped.len());
    for name in NAMES {
        assert!(
            world.file(name) == fixture_text(name),
            "{name} differs after the stops"
        );
    }
    let calls = world.calls();
    let unique: BTreeSet<&String> = calls.iter().collect();
    assert_eq!(unique.len(), calls.len(), "a call was made twice");
}

// spec: FS-BRIEF-42
#[test]
fn fs_brief_42_repeated_accept_writes_once() {
    let world = at_proposals_packet();
    let packet = packet_of(&world.status()).unwrap();
    let act = Accept {
        packet,
        all: true,
        named: (1..=4).map(ProposalId).collect(),
        change: Vec::new(),
        author: AUTHOR.into(),
    };
    world.clock.turn(55);
    world.kill.every_site();
    let first = acts::accept(&world.env(), &world.flow(), &act);
    world.kill.off();
    assert!(matches!(
        first,
        Err(interview::InterviewError::Killed("accept.turn"))
    ));
    assert_eq!(
        acts::accept(&world.env(), &world.flow(), &act).unwrap(),
        acts::Acted::Repeated
    );
    let accepts = world
        .link(2)
        .turns
        .iter()
        .filter(|t| matches!(t.body, TurnBody::Accept(_)))
        .count();
    assert_eq!(accepts, 1);
}

// spec: FS-BRIEF-43
#[test]
fn fs_brief_43_rerun_review_is_free() {
    let world = at_functional_packet();
    let copy = World::new(sherpa_testkit::authored::Authored::new());
    copy_dir(&world.root().join(".sherpa"), &copy.root().join(".sherpa"));
    let before = snapshot(copy.root());
    review::run(&copy.env(), &copy.flow()).unwrap();
    assert!(copy.calls().is_empty(), "{:?}", copy.calls());
    let after = snapshot(copy.root());
    let changed: Vec<_> = after
        .iter()
        .filter(|f| !before.contains(f))
        .map(|(p, _)| p.clone())
        .collect();
    assert!(changed.is_empty(), "{changed:?}");
}

// spec: FS-BRIEF-01
#[test]
fn fs_brief_01_closed_link_takes_no_turn() {
    let world = World::new(e01_answers());
    run(&world, "e01", confirmed);
    let before = world.file("lend.1.functional.yaml");
    let e = acts::answer(&world.env(), &world.flow(), "One more thing.", AUTHOR).unwrap_err();
    assert_eq!(e.exit(), 5);
    assert_eq!(world.file("lend.1.functional.yaml"), before);
}

// spec: FS-APP-14
#[test]
fn fs_app_14_accept_all_without_high_risk_names_is_refused() {
    let world = at_proposals_packet();
    assert_eq!(accept(&world, &[], Vec::new()).unwrap_err().exit(), 5);
    assert_eq!(world.link(2).turns.len(), 0);
}

// spec: FS-APP-24
#[test]
fn fs_app_24_developer_names_every_high_risk_id() {
    let world = World::new(e01_answers());
    run(&world, "e01", confirmed);
    let link = world.link(2);
    let TurnBody::Accept(a) = &link.turn(55).unwrap().body else {
        panic!()
    };
    assert_eq!(a.accepts.len(), 9);
    assert!(a.accepts.contains(&ProposalId(4)));
}

// spec: FS-APP-19
#[test]
fn fs_app_19_off_list_question_never_reaches_the_developer() {
    let mut answers = e01_answers();
    answers.insert(
        "interview.turn:lend.1:2",
        json!({"kind": "question", "question": "Which screen layout do you like?", "topic": "layout"}),
    );
    answers.insert(
        "interview.turn:lend.1:2:2",
        json!({"kind": "question", "question": "Which screen do you open first?", "topic": "data"}),
    );
    let good = e01_answers()
        .get("interview.turn:lend.1:2")
        .unwrap()
        .clone();
    answers.insert("interview.turn:lend.1:2:3", good);
    let world = World::with(answers, "", interview::Settings::default());
    world.start();
    interview::next(&world.env(), &world.flow()).unwrap();
    let link = world.link(1);
    assert_eq!(link.turns.len(), 2);
    let TurnBody::Question(q) = &link.turns[1].body else {
        panic!()
    };
    assert_eq!(q.topic, Some(sherpa_brief::Topic::Terms));
    assert_eq!(world.calls().len(), 3);
}

#[test]
fn bound_of_refused_questions_ends_in_a_question_to_a_person() {
    // spec: FS-BRIEF-13
    let mut answers = e01_answers();
    for label in [
        "interview.turn:lend.1:2",
        "interview.turn:lend.1:2:2",
        "interview.turn:lend.1:2:3",
    ] {
        answers.insert(
            label,
            json!({"kind": "question", "question": "Which layout?", "topic": "layout"}),
        );
    }
    let world = World::with(answers, "", interview::Settings::default());
    world.start();
    interview::next(&world.env(), &world.flow()).unwrap();
    let st = world.status();
    let w = st.waiting.unwrap();
    assert!(w.flow_question.is_some());
    assert!(w.why.contains("questionRetries"), "{}", w.why);
    assert_eq!(world.link(1).turns.len(), 1);
    assert_eq!(world.calls().len(), 3);
}

// spec: FS-BRIEF-11
#[test]
fn fs_brief_11_question_limit_key_is_unknown() {
    let config: Value =
        serde_json::from_value(json!({"limits": {"interviewQuestions": 40}})).unwrap();
    let (_, diagnostics) = interview::Settings::load(&config);
    let rules: Vec<String> = diagnostics.iter().map(|d| d.rule.to_string()).collect();
    assert_eq!(rules, ["config/unknown-key"]);
    assert_eq!(
        diagnostics[0].pointer.as_deref(),
        Some("/limits/interviewQuestions")
    );
}

// spec: FS-BRIEF-13
#[test]
fn fs_brief_13_framework_word_is_refused() {
    let android = sherpa_testkit::pack::engine_loaded("android")
        .unwrap()
        .pack
        .unwrap();
    let framework = android.manifest.platform.words.first().unwrap().clone();
    let mut answers = e01_answers();
    answers.insert(
        "interview.turn:lend.1:2",
        json!({"kind": "question", "topic": "data",
               "question": format!("Should the list be kept with {framework}?")}),
    );
    let good = e01_answers()
        .get("interview.turn:lend.1:2")
        .unwrap()
        .clone();
    answers.insert("interview.turn:lend.1:2:2", good);
    let mut world = World::with(answers, "", interview::Settings::default());
    world.platform = interview::platform_words(&[&android.manifest.platform]);
    world.start();
    interview::next(&world.env(), &world.flow()).unwrap();
    assert_eq!(
        world.calls(),
        ["interview.turn:lend.1:2", "interview.turn:lend.1:2:2"]
    );
    let retry = captured(world.machine.path())
        .into_iter()
        .find(|p| p["label"] == "interview.turn:lend.1:2:2")
        .unwrap()
        .to_string();
    assert!(retry.contains("interview/platform-word"), "{retry}");
    assert!(!world.file("lend.1.functional.yaml").contains(&framework));
}

// spec: FS-BRIEF-13
#[test]
fn fs_brief_13_off_list_topic_is_sent_back() {
    let mut answers = e01_answers();
    answers.insert(
        "interview.turn:lend.1:2",
        json!({"kind": "question", "question": "Which screen layout do you like?", "topic": "layout"}),
    );
    let good = e01_answers()
        .get("interview.turn:lend.1:2")
        .unwrap()
        .clone();
    answers.insert("interview.turn:lend.1:2:2", good);
    let world = World::with(answers, "", interview::Settings::default());
    world.start();
    interview::next(&world.env(), &world.flow()).unwrap();
    assert_eq!(
        world.calls(),
        ["interview.turn:lend.1:2", "interview.turn:lend.1:2:2"]
    );
    let retry = captured(world.machine.path())
        .into_iter()
        .find(|p| p["label"] == "interview.turn:lend.1:2:2")
        .unwrap()
        .to_string();
    assert!(retry.contains("interview/off-topic"), "{retry}");
    // The developer is shown the second question only.
    let w = world.status().waiting.unwrap();
    assert_eq!(w.question, Some(2));
    assert!(!world.file("lend.1.functional.yaml").contains("layout"));
}

// spec: FS-BRIEF-17
#[test]
fn fs_brief_17_whole_link_every_call() {
    let world = World::new(e01_answers());
    run(&world, "e01", |st| {
        st.waiting.as_ref().and_then(|w| w.question) == Some(52)
    });
    let link = world.link(1);
    let call = captured(world.machine.path())
        .into_iter()
        .find(|p| p["label"] == "interview.turn:lend.1:52")
        .unwrap()
        .to_string();
    // Every turn before the question is in the call, the first and the last included.
    for n in [1, 2, 3, 26, 50, 51] {
        let text = serde_json::to_string(link.turn(n).unwrap().text()).unwrap();
        let text = text.trim_matches('"');
        assert!(call.contains(text), "turn {n} missing");
    }
}

// spec: FS-BRIEF-20
#[test]
fn fs_brief_20_no_banner_before_coverage() {
    let mut answers = e01_answers();
    for n in (2..=40).step_by(2) {
        let label = format!("interview.turn:lend.1:{n}");
        if let Some(mut a) = answers.get(&label).cloned() {
            a["flag"] = json!({"propose": true, "why": "Every functional topic has been covered."});
            answers.insert(label, a);
        }
    }
    let world = World::with(answers, "", interview::Settings::default());
    let shown = std::sync::Mutex::new(Vec::new());
    run(&world, "e01", |st| {
        let untouched = st.topic_map.iter().any(|(t, s)| {
            t.name() == "non-functional" && *s == sherpa_brief::interview::TopicState::Untouched
        });
        if let Some(w) = &st.waiting
            && untouched
            && w.question.is_some()
        {
            shown.lock().unwrap().push((w.question, w.banner.is_some()));
        }
        st.waiting.as_ref().and_then(|w| w.question) == Some(40)
    });
    let shown = shown.into_inner().unwrap();
    assert!(shown.len() > 10, "{shown:?}");
    assert!(shown.iter().all(|(_, banner)| !banner), "{shown:?}");
}

// spec: FS-BRIEF-39
#[test]
fn fs_brief_39_e03_unchanged_opens_no_architecture_link() {
    let mut answers = e01_answers();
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
    let world = World::with(answers, "", interview::Settings::default());
    copy_dir(&fixture().join(".sherpa"), &world.root().join(".sherpa"));
    let _ = world.ids.next();
    world.clock.turn(57);
    let e03 = acts::start(
        &world.env(),
        &acts::Start {
            brief: "lend".into(),
            request: "Let me lend one thing to a group of friends.".into(),
            author: AUTHOR.into(),
            kind: flow::Kind::Spec,
        },
    )
    .unwrap();
    interview::next(&world.env(), &e03).unwrap();
    world.clock.turn(59);
    acts::review(&world.env(), &e03, Phase::Functional, AUTHOR).unwrap();
    let (_, st) = interview::next(&world.env(), &e03).unwrap();
    let packet = packet_of(&st).unwrap();
    world.clock.turn(60);
    acts::ready(
        &world.env(),
        &e03,
        &Ready {
            phase: Phase::Functional,
            packet,
            then: Some(Then::Unchanged),
            author: AUTHOR.into(),
        },
    )
    .unwrap();
    let files = sherpa_brief::load::link_files(world.root(), "lend").unwrap();
    assert_eq!(files.len(), 3, "{files:?}");
    let record = flow::read(world.root(), &e03).unwrap();
    let c = record.confirmed.clone().unwrap();
    assert_eq!((c.link.to_string(), c.turn), ("lend.3".to_owned(), 60));
    assert_eq!(
        interview::status(world.root(), &record, &world.settings)
            .unwrap()
            .next,
        Some(Next::Clarify)
    );
}

// spec: FS-FLOW-15
#[test]
fn fs_flow_15_ready_architecture_moves_to_ir() {
    let world = World::new(e01_answers());
    run(&world, "e01", at_packet(Phase::Architecture));
    let st = world.status();
    assert_eq!(st.phase, sherpa_engine::interview::status::Phase::Interview);
    let packet = packet_of(&st).unwrap();
    let brief_hash = world.brief().hash().unwrap();
    // The developer's ready on the architecture packet is the brief's confirmation.
    run(&world, "e01", confirmed);
    let record = flow::read(world.root(), &world.flow()).unwrap();
    let c = record.confirmed.unwrap();
    assert_eq!((c.brief, c.packet), (brief_hash, packet));
    let st = world.status();
    assert_eq!(st.phase, sherpa_engine::interview::status::Phase::Ir);
    assert_eq!(st.next, Some(Next::Clarify));
}

// spec: FS-FLOW-15, FS-PRIN-12
#[test]
fn fs_flow_15_long_interview_never_stops() {
    // An interviewer that always asks one more question, each in new words: E01's first
    // question, reworded.
    let link = sherpa_brief::load::read_link(&fixture_text("lend.1.functional.yaml"), "x")
        .value
        .unwrap();
    let first = link.turns.iter().find_map(interviewer_answer).unwrap();
    let world = World::with_answerer(
        Box::new(move |r: &sherpa_model::Request| {
            let n = r.label.as_str().strip_prefix("interview.turn:lend.1:")?;
            let mut v = first.clone();
            v["question"] = json!(format!("What else should a loan record, point {n}?"));
            Some(v)
        }),
        "",
        interview::Settings::default(),
    );
    world.start();
    for i in 0..200u32 {
        let (ran, st) = interview::next(&world.env(), &world.flow()).unwrap();
        assert!(
            matches!(ran, interview::Ran::Step(Next::Ask { .. })),
            "{i}: {ran:?}"
        );
        assert_eq!(interview::exit_of(&st), 3, "{i}");
        assert_eq!(st.interview, Some(Phase::Functional), "{i}");
        assert!(
            st.waiting.as_ref().is_some_and(|w| w.question.is_some()),
            "{i}: {st:?}"
        );
        let last = world.link(1).last();
        world.clock.turn(last + 1);
        acts::answer(
            &world.env(),
            &world.flow(),
            &format!("Its note, number {i}."),
            AUTHOR,
        )
        .unwrap();
    }
    let st = world.status();
    assert_eq!(st.phase, sherpa_engine::interview::status::Phase::Interview);
    assert_eq!(world.calls().len(), 200);
}
