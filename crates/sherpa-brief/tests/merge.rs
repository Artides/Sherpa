//! The merge (FS-BRIEF-05, FS-BRIEF-07, FS-BRIEF-28, FS-BRIEF-29) and the brief diff
//! (FS-BRIEF-41), on Lend's E01 brief and links made after it.

#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{context, lend, rules};
use sherpa_brief::diff::{self, Flag, Frozen, State};
use sherpa_brief::id::{EntryId, LinkId, Section};
use sherpa_brief::merge::{Delta, Entry, Withdrawal, merge, update_chain};
use sherpa_brief::model::{
    Amendment, Answer, By, Link, LinkKind, OpenQuestion, Point, Question, Readback, Review,
    Statement,
};
use sherpa_brief::topic::Phase;
use sherpa_brief::write::to_text;
use sherpa_brief::{Brief, Turn, TurnBody};

const AUTHOR: &str = "Lend Developer <developer@lend.example>";
const FLOW: &str = "CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f";
const OTHER_FLOW: &str = "CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b40";

fn id(text: &str) -> EntryId {
    text.parse().unwrap()
}

fn at(n: u32) -> sherpa_base::Timestamp {
    format!("2027-01-05T10:{:02}:00Z", n % 60).parse().unwrap()
}

fn ask(n: u32, by: By, about: &[&str], text: &str) -> Turn {
    Turn {
        n,
        by,
        body: TurnBody::Question(Question {
            text: text.into(),
            topic: None,
            about: about.iter().map(|a| (*a).to_owned()).collect(),
            options: Vec::new(),
            proposed: None,
            settled: BTreeMap::new(),
            flag: None,
        }),
    }
}

fn answer(n: u32, text: &str) -> Turn {
    Turn {
        n,
        by: By::Developer,
        body: TurnBody::Answer(Answer {
            text: text.into(),
            chose: None,
            author: AUTHOR.into(),
            at: at(n),
        }),
    }
}

fn amend(n: u32, about: &[&str], text: &str) -> Turn {
    Turn {
        n,
        by: By::Developer,
        body: TurnBody::Amendment(Amendment {
            text: text.into(),
            about: about.iter().map(|a| id(a)).collect(),
            author: AUTHOR.into(),
            at: at(n),
        }),
    }
}

fn review(n: u32) -> Turn {
    Turn {
        n,
        by: By::Developer,
        body: TurnBody::Review(Review {
            text: "Review the functional phase.".into(),
            phase: Phase::Functional,
            author: AUTHOR.into(),
            at: at(n),
        }),
    }
}

fn link(n: u32, kind: LinkKind, flow: &str, from: u32, turns: Vec<Turn>) -> Link {
    Link {
        sherpa: sherpa_brief::model::Format::V1,
        record: sherpa_brief::model::LinkRecord::Marker,
        id: LinkId::new("lend", n),
        brief: "lend".into(),
        kind,
        flow: flow.parse().unwrap(),
        from,
        turns,
    }
}

fn statement(brief: &Brief, key: &str) -> Statement {
    let id = id(key);
    brief
        .results
        .iter()
        .chain(&brief.out_of_scope)
        .find(|s| s.id == id)
        .cloned()
        .unwrap()
}

/// E01's clarify link as FS-APP-41 describes it: asks about R-3 and about the due date with G-4.
fn clarify() -> Link {
    link(
        3,
        LinkKind::Clarify,
        FLOW,
        55,
        vec![
            ask(
                55,
                By::IrWriter,
                &["R-3"],
                "Is a loan due on its due date itself?",
            ),
            answer(56, "Yes: on the due date itself it's due."),
            ask(
                57,
                By::IrWriter,
                &["R-3", "G-4"],
                "Can the due date be pushed later?",
            ),
            answer(
                58,
                "Yes, I can push it later on a lent or due loan, and it's lent again; still at most 365 days after the day I lent it.",
            ),
        ],
    )
}

fn clarify_delta(brief: &Brief) -> Delta {
    let mut r3 = statement(brief, "R-3");
    r3.statement =
        "A loan is lent until its due date; on the due date itself the loan is due.".into();
    r3.turns = vec![5, 56];
    let mut g4 = brief.guardrails[3].clone();
    g4.statement =
        "The due date, also a new one, is not before the lent date and at most 365 days after it."
            .into();
    g4.turns = vec![27, 37, 58];
    let mut r15 = statement(brief, "R-3");
    r15.statement = "The user can push the due date later on a lent or due loan, and the loan is then lent again.".into();
    r15.turns = vec![58];
    Delta {
        new: vec![Entry::Result(r15)],
        changed: vec![Entry::Result(r3), Entry::Guardrail(g4)],
        ..Delta::default()
    }
}

fn entry_texts(brief: &Brief) -> BTreeMap<EntryId, String> {
    brief
        .entries()
        .iter()
        .map(|e| (e.id(), to_text(&e.to_json()).unwrap()))
        .collect()
}

// spec: FS-BRIEF-28
#[test]
fn fs_brief_28_merge_replaces_in_place_and_appends_new() {
    let (brief, mut links) = lend();
    links.push(clarify());
    let merged = merge(
        &brief,
        &links,
        &LinkId::new("lend", 3),
        &clarify_delta(&brief),
        &context(),
    )
    .unwrap();
    let before = entry_texts(&brief);
    let after = entry_texts(&merged);
    let changed: BTreeSet<String> = after
        .iter()
        .filter(|(k, v)| before.get(*k) != Some(*v))
        .map(|(k, _)| k.to_string())
        .collect();
    assert_eq!(changed, ["G-4", "R-15", "R-3"].map(String::from).into());
    let r3 = &merged.results[2];
    assert_eq!(
        (r3.id, &r3.added, &r3.link),
        (id("R-3"), &LinkId::new("lend", 1), &LinkId::new("lend", 3))
    );
    let r15 = merged.results.last().unwrap();
    assert_eq!((r15.id, &r15.added), (id("R-15"), &LinkId::new("lend", 3)));
    let item = merged.chain.last().unwrap();
    assert_eq!(
        (item.link.n, item.kind, item.last, item.ready),
        (3, LinkKind::Clarify, 58, false)
    );
    assert_eq!(merged.domain, brief.domain);
}

// spec: FS-BRIEF-28
#[test]
fn fs_brief_28_entry_citing_no_new_turn_is_refused() {
    let (brief, mut links) = lend();
    links.push(clarify());
    let mut r6 = statement(&brief, "R-6");
    r6.turns = vec![8];
    let delta = Delta {
        changed: vec![Entry::Result(r6)],
        ..Delta::default()
    };
    let refused = merge(&brief, &links, &LinkId::new("lend", 3), &delta, &context()).unwrap_err();
    assert!(
        rules(&refused).contains(&"merge/no-new-turn"),
        "{refused:#?}"
    );
    assert!(
        refused.iter().all(|d| d.params["entry"] == "R-6"),
        "{refused:#?}"
    );
}

// spec: FS-BRIEF-28
#[test]
fn fs_brief_28_empty_merge_only_where_accepted() {
    let (brief, mut links) = lend();
    links.push(clarify());
    let clarified = merge(
        &brief,
        &links,
        &LinkId::new("lend", 3),
        &Delta::default(),
        &context(),
    )
    .unwrap();
    assert_eq!(clarified.results, brief.results);
    // A review whose new turns answered a question must change something.
    let mut functional = links[0].clone();
    functional.turns.truncate(51);
    let mut open = brief.clone();
    open.chain.truncate(1);
    open.chain[0].ready = false;
    open.architecture.clear();
    functional
        .turns
        .push(answer(52, "Also, loans have a colour."));
    functional.turns.push(review(53));
    let refused = merge(
        &open,
        &[functional.clone()],
        &LinkId::new("lend", 1),
        &Delta::default(),
        &context(),
    )
    .unwrap_err();
    assert_eq!(rules(&refused), ["merge/empty"]);
    // One whose new turns only confirmed a read-back may change nothing.
    functional.turns.truncate(51);
    functional.turns.push(Turn {
        n: 52,
        by: By::Interviewer,
        body: TurnBody::Readback(Readback {
            text: "Here is what I understood.".into(),
            points: vec![Point {
                text: "Loans have notes.".into(),
                turns: vec![7],
            }],
            settled: BTreeMap::new(),
        }),
    });
    functional.turns.push(answer(53, "Yes, that's right."));
    functional.turns.push(review(54));
    assert!(
        merge(
            &open,
            &[functional],
            &LinkId::new("lend", 1),
            &Delta::default(),
            &context()
        )
        .is_ok()
    );
}

// spec: FS-BRIEF-29
#[test]
fn fs_brief_29_unnamed_earlier_entry_is_refused() {
    let (brief, links) = lend();
    let mut r2 = statement(&brief, "R-2");
    r2.turns.push(53);
    let delta = Delta {
        changed: vec![Entry::Result(r2)],
        ..Delta::default()
    };
    let refused = merge(&brief, &links, &LinkId::new("lend", 2), &delta, &context()).unwrap_err();
    assert_eq!(rules(&refused), ["merge/unnamed"]);
    assert_eq!(refused[0].params["entry"], "R-2");
}

// spec: FS-BRIEF-29
#[test]
fn fs_brief_29_amendment_about_r6_changes_r6_after_ready() {
    let (brief, mut links) = lend();
    links.push(link(
        3,
        LinkKind::Amendment,
        FLOW,
        55,
        vec![amend(
            55,
            &["R-6"],
            "Remind me at eight in the morning, not nine.",
        )],
    ));
    let mut r6 = statement(&brief, "R-6");
    r6.statement = r6.statement.replace("09:00", "08:00");
    r6.turns = vec![13, 15, 55];
    let delta = Delta {
        changed: vec![Entry::Result(r6)],
        ..Delta::default()
    };
    let merged = merge(&brief, &links, &LinkId::new("lend", 3), &delta, &context()).unwrap();
    let r6 = &merged.results[5];
    assert!(r6.statement.contains("08:00"));
    assert!(r6.turns.contains(&55));
    assert_eq!(r6.link, LinkId::new("lend", 3));
}

// spec: FS-BRIEF-29
#[test]
fn fs_brief_29_earlier_flow_entry_is_never_withdrawn() {
    let (brief, mut links) = lend();
    links.push(link(
        3,
        LinkKind::Functional,
        OTHER_FLOW,
        55,
        vec![amend(55, &["X-3"], "Money loans are fine now.")],
    ));
    let delta = Delta {
        withdraw: vec![Withdrawal {
            id: id("X-3"),
            turns: vec![55],
        }],
        ..Delta::default()
    };
    let refused = merge(&brief, &links, &LinkId::new("lend", 3), &delta, &context()).unwrap_err();
    assert_eq!(rules(&refused), ["merge/withdraw-earlier-flow"]);
    assert_eq!(refused[0].params["entry"], "X-3");
}

// spec: FS-BRIEF-05
#[test]
fn fs_brief_05_new_entry_skips_withdrawn_ids() {
    let (brief, mut links) = lend();
    links.push(link(
        3,
        LinkKind::Amendment,
        FLOW,
        55,
        vec![amend(55, &["X-3"], "Money loans are fine after all.")],
    ));
    let withdraw = Delta {
        withdraw: vec![Withdrawal {
            id: id("X-3"),
            turns: vec![55],
        }],
        ..Delta::default()
    };
    let first = merge(
        &brief,
        &links,
        &LinkId::new("lend", 3),
        &withdraw,
        &context(),
    )
    .unwrap();
    links.push(link(
        4,
        LinkKind::Amendment,
        FLOW,
        56,
        vec![amend(56, &[], "And no videos.")],
    ));
    let mut x = statement(&brief, "X-4");
    x.statement = "No videos.".into();
    x.turns = vec![56];
    let add = Delta {
        new: vec![Entry::OutOfScope(x)],
        ..Delta::default()
    };
    let second = merge(&first, &links, &LinkId::new("lend", 4), &add, &context()).unwrap();
    assert_eq!(second.out_of_scope.last().unwrap().id, id("X-6"));
    let gone = &second.withdrawn[0];
    assert_eq!(
        (gone.id, gone.turns.as_slice(), &gone.link),
        (id("X-3"), &[55][..], &LinkId::new("lend", 3))
    );
    assert!(second.out_of_scope.iter().all(|e| e.id != id("X-3")));
}

// spec: FS-BRIEF-07
#[test]
fn fs_brief_07_answer_merged_withdraws_question() {
    let (brief, links) = lend();
    let mut functional = links[0].clone();
    functional.turns.truncate(51);
    let mut open = brief.clone();
    open.chain.truncate(1);
    open.chain[0].ready = false;
    open.architecture.clear();
    open.open_questions.push(OpenQuestion {
        id: id("Q-2"),
        question: "May a loan be lent to two friends at once?".into(),
        owner: "the developer".into(),
        closes_at: sherpa_brief::model::Gate::G1,
        proposed: None,
        high_risk: false,
        about: vec![id("R-2")],
        topic: None,
        turns: vec![9],
        added: LinkId::new("lend", 1),
        link: LinkId::new("lend", 1),
    });
    functional.turns.push(ask(
        52,
        By::G1,
        &["Q-2"],
        "May a loan be lent to two friends at once?",
    ));
    functional
        .turns
        .push(answer(53, "No, one friend per loan."));
    functional.turns.push(review(54));
    let mut r15 = statement(&brief, "R-2");
    r15.statement = "A loan is lent to exactly one friend.".into();
    r15.turns = vec![53];
    let delta = Delta {
        new: vec![Entry::Result(r15)],
        withdraw: vec![Withdrawal {
            id: id("Q-2"),
            turns: vec![53],
        }],
        ..Delta::default()
    };
    let merged = merge(
        &open,
        &[functional],
        &LinkId::new("lend", 1),
        &delta,
        &context(),
    )
    .unwrap();
    assert_eq!(merged.withdrawn[0].id, id("Q-2"));
    assert_eq!(merged.withdrawn[0].turns, [53]);
    assert_eq!(merged.results.last().unwrap().turns, [53]);
    assert_eq!(merged.open_questions.len(), 1);
}

// spec: FS-BRIEF-41
#[test]
fn fs_brief_41_clarify_diff_lists_three_entries() {
    let (brief, mut links) = lend();
    links.push(clarify());
    let after = merge(
        &brief,
        &links,
        &LinkId::new("lend", 3),
        &clarify_delta(&brief),
        &context(),
    )
    .unwrap();
    let entries = diff::diff(&brief, &after, &Frozen::default());
    let by_state = |state: State| -> Vec<&str> {
        entries
            .iter()
            .filter(|e| e.state == state)
            .map(|e| e.id.as_str())
            .collect()
    };
    assert_eq!(by_state(State::Changed), ["R-3", "G-4"]);
    assert_eq!(by_state(State::Added), ["R-15"]);
    assert_eq!(by_state(State::Withdrawn), Vec::<&str>::new());
    assert_eq!(by_state(State::Unchanged).len(), entries.len() - 3);
    let r3 = entries.iter().find(|e| e.id == "R-3").unwrap();
    assert_eq!(r3.old.as_deref(), Some(brief.results[2].statement.as_str()));
    assert_eq!(r3.turns, [5, 56]);
    assert!(entries.iter().all(|e| e.flag.is_none()));
}

// spec: FS-BRIEF-41
#[test]
fn fs_brief_41_changed_entry_cited_by_frozen_ir_is_flagged() {
    let (brief, mut links) = lend();
    links.push(link(
        3,
        LinkKind::Clarify,
        OTHER_FLOW,
        55,
        vec![
            ask(
                55,
                By::IrWriter,
                &["A-6", "R-6"],
                "Does the store also keep reminders?",
            ),
            answer(56, "Yes, the store keeps the reminder times too."),
        ],
    ));
    let mut a6 = brief.architecture[5].clone();
    a6.statement
        .push_str(" The store also keeps the reminder times.");
    a6.turns = vec![53, 56];
    let mut r6 = statement(&brief, "R-6");
    r6.turns.push(56);
    let delta = Delta {
        changed: vec![Entry::Architecture(a6), Entry::Result(r6)],
        ..Delta::default()
    };
    let after = merge(&brief, &links, &LinkId::new("lend", 3), &delta, &context()).unwrap();
    let frozen = Frozen {
        cited: [id("A-6"), id("R-6")].into(),
        flow_links: [LinkId::new("lend", 3)].into(),
    };
    let entries = diff::diff(&brief, &after, &frozen);
    let flag = |key: &str| entries.iter().find(|e| e.id == key).unwrap().flag;
    assert_eq!(flag("A-6"), Some(Flag::ChangesApprovedArchitecture));
    assert_eq!(flag("R-6"), Some(Flag::ChangesApprovedBehaviour));
    assert_eq!(
        serde_json::to_value(Flag::ChangesApprovedArchitecture).unwrap(),
        "changes approved architecture"
    );
    // The same change in the flow that added the entry is not flagged.
    let own = Frozen {
        cited: frozen.cited.clone(),
        flow_links: [
            LinkId::new("lend", 1),
            LinkId::new("lend", 2),
            LinkId::new("lend", 3),
        ]
        .into(),
    };
    assert!(
        diff::diff(&brief, &after, &own)
            .iter()
            .all(|e| e.flag.is_none())
    );
}

#[test]
fn update_chain_adds_then_moves_the_item() {
    let (mut brief, links) = lend();
    let mut more = clarify();
    update_chain(&mut brief, &more).unwrap();
    assert_eq!(brief.chain.len(), 3);
    more.turns
        .push(ask(59, By::IrWriter, &["R-1"], "One more?"));
    update_chain(&mut brief, &more).unwrap();
    assert_eq!((brief.chain.len(), brief.chain[2].last), (3, 59));
    assert_eq!(links.len(), 2);
    assert!(brief.entry(EntryId::new(Section::Results, 1)).is_some());
}

// spec: FS-BRIEF-41
#[test]
fn fs_brief_41_frozen_citations_come_from_the_trace_matrix() {
    let dir = sherpa_testkit::lend::frozen().unwrap();
    let snapshot = sherpa_ir::project::Snapshot::read(dir.path()).unwrap();
    let (brief, _) = lend();
    let statements = brief
        .statement_ids()
        .iter()
        .map(ToString::to_string)
        .collect();
    let matrix = sherpa_ir::trace::matrix(&snapshot, &statements);
    let cited = diff::frozen_citations(&snapshot, &matrix);
    assert!(
        cited.contains(&id("A-6")) && cited.contains(&id("R-6")),
        "{cited:?}"
    );
}
