//! E02's interview (16-reference-app.md FS-APP-15, FS-APP-28): the architecture interviewed after
//! the functional phase, the `offline` topic left open by "I don't know", the architect proposing
//! what is still open, and the amendment about R-6 planted after architectural ready.

mod interview_support;

use interview_support::*;
use sherpa_brief::Phase;
use sherpa_brief::interview::{TopicState, topic_map};
use sherpa_brief::model::{LinkKind, Then, TurnBody};
use sherpa_engine::flow;
use sherpa_engine::interview::{self, Next};

/// E02 run to its end: confirmed again after the amendment's link.
fn e02() -> World {
    let world = World::new(e02_answers());
    run(&world, "e02", |_| false);
    world
}

// spec: FS-BRIEF-25
#[test]
fn fs_brief_25_then_interview_opens_the_architecture_interview() {
    let world = World::new(e02_answers());
    run(&world, "e02", |st| {
        st.waiting.as_ref().is_some_and(|w| w.question == Some(55))
    });
    let link1 = world.link(1);
    let TurnBody::Ready(r) = &link1.turns.last().unwrap().body else {
        panic!("link 1 does not end with ready")
    };
    assert_eq!(r.then, Some(Then::Interview));
    let link2 = world.link(2);
    assert_eq!((link2.kind, link2.from), (LinkKind::Architecture, 55));
    let TurnBody::Question(q) = &link2.turns[0].body else {
        panic!("turn 55 is not a question")
    };
    assert_eq!(q.topic.map(sherpa_brief::Topic::name), Some("data"));
}

// spec: FS-BRIEF-17
#[test]
fn fs_brief_17_architecture_reads_brief_not_link() {
    let world = World::new(e02_answers());
    run(&world, "e02", |st| {
        st.waiting.as_ref().is_some_and(|w| w.question == Some(57))
    });
    let prompts = captured(world.machine.path());
    let q57 = prompts
        .iter()
        .find(|p| p["label"] == "interview.turn:lend.2:57")
        .unwrap()
        .to_string();
    // The functional link's words are not given; the brief it became is.
    assert!(!q57.contains("Nothing more about that."));
    assert!(q57.contains("R-6"));
    // The architecture link so far is.
    assert!(q57.contains("Where should the loans and friends be kept?"));
}

// spec: FS-BRIEF-19
#[test]
fn fs_brief_19_unknown_offline_is_open() {
    let world = World::new(e02_answers());
    run(&world, "e02", at_proposals);
    let map = topic_map(&world.link(2), Phase::Architecture);
    let offline = map.iter().find(|(t, _)| t.name() == "offline").unwrap();
    assert_eq!(offline.1, TopicState::Open);
    assert!(
        map.iter()
            .filter(|(t, _)| t.name() != "offline")
            .all(|(_, s)| *s == TopicState::Settled),
        "{map:?}"
    );
}

// spec: FS-BRIEF-32
#[test]
fn fs_brief_32_partial_propose_covers_open_topics() {
    let world = World::new(e02_answers());
    run(&world, "e02", at_proposals);
    let hash = packet_of(&world.status()).unwrap();
    let packet = interview::propose::read_packet(world.root(), &world.flow(), &hash).unwrap();
    let topics: Vec<&str> = packet
        .proposals
        .iter()
        .map(|m| m.proposal.topic.name())
        .collect();
    assert_eq!(topics, ["offline"]);
}

// spec: FS-BRIEF-38
#[test]
fn fs_brief_38_e02_amendment_opens_a_link() {
    let world = World::new(e02_answers());
    run(&world, "e02", confirmed);
    let before = world.file("lend.2.architecture.yaml");
    let opened = world.root().join(".sherpa/briefs/lend.3.amendment.yaml");
    run(&world, "e02", |_| opened.exists());
    let link3 = world.link(3);
    assert_eq!((link3.kind, link3.from), (LinkKind::Amendment, 81));
    let TurnBody::Amendment(a) = &link3.turns[0].body else {
        panic!("turn 81 is not an amendment")
    };
    assert_eq!(
        a.about.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["R-6"]
    );
    // The closed link is unchanged; the record's confirmation is cleared.
    assert_eq!(world.file("lend.2.architecture.yaml"), before);
    let record = flow::read(world.root(), &world.flow()).unwrap();
    assert!(record.confirmed.is_none());
}

// spec: FS-BRIEF-29
#[test]
fn fs_brief_29_amendment_about_r6_changes_r6() {
    let world = e02();
    let brief = world.brief();
    let r6 = brief
        .results
        .iter()
        .find(|r| r.id.to_string() == "R-6")
        .unwrap();
    assert!(r6.statement.contains("08:00"), "{}", r6.statement);
    assert_eq!(r6.turns, [13, 15, 81]);
    let chain: Vec<String> = brief.chain.iter().map(|c| c.link.to_string()).collect();
    assert_eq!(chain, ["lend.1", "lend.2", "lend.3"]);
    // E02 ends confirmed again, on the amended brief.
    let st = world.status();
    assert_eq!(st.next, Some(Next::Clarify));
    let record = flow::read(world.root(), &world.flow()).unwrap();
    let c = record.confirmed.unwrap();
    assert_eq!(c.link.to_string(), "lend.3");
    assert_eq!(c.brief, brief.hash().unwrap());
}

#[test]
fn e02_architecture_link_is_interviewed_then_accepted() {
    let world = e02();
    let link2 = world.link(2);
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
    assert!(at_packet(Phase::Architecture)(&world.status()) || confirmed(&world.status()));
    let ids: Vec<String> = world
        .brief()
        .architecture
        .iter()
        .map(|e| e.id.to_string())
        .collect();
    assert_eq!(ids.len(), 10);
}
