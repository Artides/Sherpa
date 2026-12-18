//! The records of 05: the brief, its links, the decision log and the conventions, loaded and checked
//! on Lend's E01 fixture (FS-BRIEF-01…10, 37, 44, 45).

#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

mod common;

use std::collections::BTreeSet;
use std::path::Path;

use common::{copy, lend, load_at, root, rules, snapshot};
use sherpa_base::{FixedClock, RecordId, RecordKind, SeededIds, Timestamp};
use sherpa_brief::id::{EntryId, LinkId, ProposalId, Section};
use sherpa_brief::model::{
    Answer, By, Conventions, Decision, DecisionLog, DecisionSource, Side, TurnBody, TurnKind,
};
use sherpa_brief::topic::OptionKind;
use sherpa_brief::write::{self, append_turn, to_text, write_link};
use sherpa_brief::{Turn, load};

const BRIEF: &str = ".sherpa/briefs/lend.brief.yaml";
const LINK_1: &str = ".sherpa/briefs/lend.1.functional.yaml";
const LINK_2: &str = ".sherpa/briefs/lend.2.architecture.yaml";

fn edit(dir: &Path, path: &str, from: &str, to: &str) {
    let file = dir.join(path);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(from), "{from:?} not in {path}");
    std::fs::write(&file, text.replacen(from, to, 1)).unwrap();
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn ids(section: Section, n: u32) -> Vec<EntryId> {
    (1..=n).map(|i| EntryId::new(section, i)).collect()
}

// spec: FS-BRIEF-01
#[test]
fn fs_brief_01_links_number_through_the_chain() {
    let files = load::link_files(&root(), "lend").unwrap();
    let names: Vec<String> = files.keys().map(ToString::to_string).collect();
    assert_eq!(names, ["lend.1", "lend.2"]);
    let (_, links) = lend();
    assert_eq!(links[0].from, 1);
    assert_eq!(links[1].from, links[0].last() + 1);
    assert_eq!(links[1].flow, links[0].flow);
}

// spec: FS-BRIEF-01
#[test]
fn fs_brief_01_turn_on_a_closed_link_is_refused() {
    let dir = copy();
    let before = std::fs::read(dir.path().join(LINK_1)).unwrap();
    let (_, links) = lend();
    let mut closed = links[0].clone();
    let turn = Turn {
        n: closed.last() + 1,
        by: By::Developer,
        body: TurnBody::Answer(Answer {
            text: "One more thing.".into(),
            chose: None,
            author: "Lend Developer <developer@lend.example>".into(),
            at: at("2027-01-04T11:00:00Z"),
        }),
    };
    let refused = append_turn(dir.path(), &mut closed, turn).unwrap_err();
    assert!(
        matches!(&refused, write::WriteError::Refused(d) if d.rule.as_str() == "link/closed"),
        "{refused:?}"
    );
    assert_eq!(std::fs::read(dir.path().join(LINK_1)).unwrap(), before);
    assert_eq!(closed, links[0]);
}

// spec: FS-BRIEF-02
#[test]
fn fs_brief_02_turn_fields_by_kind() {
    let (_, links) = lend();
    for link in &links {
        let data = serde_json::to_value(link).unwrap();
        for (turn, json) in link.turns.iter().zip(data["turns"].as_array().unwrap()) {
            let keys: BTreeSet<&str> = json
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            let allowed: &[&str] = match turn.kind() {
                TurnKind::Request | TurnKind::Propose => &["author", "at"],
                TurnKind::Question => &["topic", "about", "options", "proposed", "settled", "flag"],
                TurnKind::Readback => &["points", "settled"],
                TurnKind::Answer => &["chose", "author", "at"],
                TurnKind::Review => &["phase", "author", "at"],
                TurnKind::Ready => &["phase", "packet", "then", "author", "at"],
                TurnKind::Accept => &["packet", "accepts", "author", "at"],
                TurnKind::Change => &["proposal", "option", "author", "at"],
                TurnKind::Amendment => &["about", "author", "at"],
            };
            for key in &keys {
                assert!(
                    ["n", "by", "kind", "text"].contains(key) || allowed.contains(key),
                    "turn {} holds {key}",
                    turn.n
                );
            }
            if turn.is_person() {
                assert!(
                    keys.contains("author") && keys.contains("at"),
                    "turn {}",
                    turn.n
                );
            }
        }
    }
    // A field of another kind, or a person's turn with no author, is refused by the schema.
    let dir = copy();
    edit(
        dir.path(),
        LINK_1,
        "    kind: answer\n",
        "    kind: answer\n    topic: terms\n",
    );
    edit(
        dir.path(),
        LINK_2,
        "    author: Lend Developer <developer@lend.example>\n",
        "",
    );
    let found = load_at(dir.path()).diagnostics;
    assert!(
        found
            .iter()
            .any(|d| d.rule.as_str() == "schema/additionalProperties"
                && d.file.as_deref() == Some(LINK_1)
                && d.pointer.as_deref() == Some("/turns/2/topic")),
        "{found:#?}"
    );
    assert!(
        found.iter().any(|d| d.rule.as_str() == "schema/required"
            && d.file.as_deref() == Some(LINK_2)
            && d.params.get("property").map(String::as_str) == Some("author")),
        "{found:#?}"
    );
}

// spec: FS-BRIEF-02
#[test]
fn fs_brief_02_changed_earlier_turn_is_found() {
    let dir = copy();
    let (_, links) = lend();
    let mut changed = links[0].clone();
    if let TurnBody::Answer(a) = &mut changed.turns[2].body {
        a.text = "A loan is something I lent.".into();
    }
    write_link(dir.path(), &changed).unwrap();
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/link-changed"], "{found:#?}");
    assert_eq!(found[0].file.as_deref(), Some(BRIEF));
    assert_eq!(found[0].pointer.as_deref(), Some("/chain/0/hash"));
    assert_eq!(found[0].params["link"], "lend.1");
}

// spec: FS-BRIEF-03
#[test]
fn fs_brief_03_lend_brief_has_every_section() {
    let text = std::fs::read_to_string(root().join(BRIEF)).unwrap();
    let tree = sherpa_text::read(&text, BRIEF).root.unwrap();
    let sherpa_text::Value::Map(entries) = &tree.value else {
        panic!("not a map");
    };
    let keys: Vec<&str> = entries.iter().map(|(k, _)| k.text.as_str()).collect();
    assert_eq!(
        keys,
        [
            "sherpa",
            "record",
            "id",
            "title",
            "chain",
            "domain",
            "results",
            "guardrails",
            "outOfScope",
            "nonFunctional",
            "architecture",
            "openQuestions",
            "withdrawn"
        ]
    );
    let (brief, _) = lend();
    let of = |v: Vec<EntryId>| v;
    assert_eq!(
        of(brief.results.iter().map(|e| e.id).collect()),
        ids(Section::Results, 14)
    );
    assert_eq!(
        of(brief.guardrails.iter().map(|e| e.id).collect()),
        ids(Section::Guardrails, 5)
    );
    assert!(
        brief
            .guardrails
            .iter()
            .all(|g| !g.criterion.metric.is_empty())
    );
    assert_eq!(
        of(brief.architecture.iter().map(|e| e.id).collect()),
        ids(Section::Architecture, 9)
    );
}

// spec: FS-BRIEF-03
#[test]
fn fs_brief_03_guardrail_without_criterion_is_invalid() {
    let dir = copy();
    edit(
        dir.path(),
        BRIEF,
        "    criterion:\n      metric: save duration\n      operator: <=\n      value: 5000\n      unit: ms\n",
        "",
    );
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["schema/required"], "{found:#?}");
    assert_eq!(found[0].pointer.as_deref(), Some("/guardrails/4"));
    assert_eq!(found[0].params["property"], "criterion");
    assert!(found[0].span.is_some());
}

// spec: FS-BRIEF-04
#[test]
fn fs_brief_04_entry_citing_only_a_question_is_refused() {
    let dir = copy();
    edit(
        dir.path(),
        BRIEF,
        "  - id: R-7\n    statement: From the loan list the user opens Friends, which lists friends in alphabetical order.\n    turns:\n      - 11\n",
        "  - id: R-7\n    statement: From the loan list the user opens Friends, which lists friends in alphabetical order.\n    turns:\n      - 14\n",
    );
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/untraced-turns"], "{found:#?}");
    assert_eq!(found[0].params["entry"], "R-7");
    assert_eq!(found[0].pointer.as_deref(), Some("/results/6"));
}

// spec: FS-BRIEF-04
#[test]
fn fs_brief_04_accept_turn_traces_architecture() {
    let (brief, links) = lend();
    let accept = links[1]
        .turns
        .iter()
        .find(|t| t.kind() == TurnKind::Accept)
        .unwrap();
    assert!(brief.architecture[0].turns.contains(&accept.n));
    assert!(accept.is_citable_person_turn());
}

// spec: FS-BRIEF-04
#[test]
fn fs_brief_04_number_outside_the_chain_is_a_turn_error() {
    let dir = copy();
    edit(
        dir.path(),
        BRIEF,
        "    turns:\n      - 29\n",
        "    turns:\n      - 29\n      - 99\n",
    );
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/turn"], "{found:#?}");
    assert_eq!(found[0].params["turn"], "99");
}

// spec: FS-BRIEF-05
#[test]
fn fs_brief_05_two_entries_of_one_id_are_refused() {
    let dir = copy();
    edit(dir.path(), BRIEF, "  - id: X-4\n", "  - id: X-3\n");
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/ids"], "{found:#?}");
    assert_eq!(found[0].params["entry"], "X-3");
}

// spec: FS-BRIEF-06
#[test]
fn fs_brief_06_port_entry_needs_owner() {
    let dir = copy();
    edit(dir.path(), BRIEF, "    owner: us\n", "");
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/owner"], "{found:#?}");
    assert_eq!(found[0].params["entry"], "A-6");
}

// spec: FS-BRIEF-06
#[test]
fn fs_brief_06_readied_architecture_without_offline_is_reported() {
    let dir = copy();
    edit(
        dir.path(),
        BRIEF,
        "    topic: offline\n",
        "    topic: data\n",
    );
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/topic-missing"], "{found:#?}");
    assert_eq!(found[0].params["topic"], "offline");
}

// spec: FS-BRIEF-06
#[test]
fn fs_brief_06_delivery_names_every_target() {
    let dir = copy();
    edit(dir.path(), BRIEF, "      android: app\n", "");
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/delivery"], "{found:#?}");
    assert_eq!(found[0].params["entry"], "A-8");
    assert_eq!(found[0].params["target"], "android");
}

// spec: FS-BRIEF-07
#[test]
fn fs_brief_07_lend_q1_is_kept_for_g5() {
    let (brief, links) = lend();
    let q1 = &brief.open_questions[0];
    assert_eq!(q1.id.to_string(), "Q-1");
    assert_eq!(serde_json::to_value(q1.closes_at).unwrap(), "G5");
    assert_eq!(q1.proposed.as_deref(), Some("kept on the phone, not shown"));
    let cited = links[0].turn(q1.turns[0]).unwrap();
    assert!(cited.is_citable_person_turn());
    assert!(cited.text().contains("I don't know yet"));
}

// spec: FS-BRIEF-08
#[test]
fn fs_brief_08_checks_are_a_read() {
    let dir = copy();
    let before = snapshot(dir.path());
    let first = load_at(dir.path());
    let second = load_at(dir.path());
    assert!(first.diagnostics.is_empty() && second.diagnostics.is_empty());
    assert_eq!(first.brief, second.brief);
    assert_eq!(snapshot(dir.path()), before);
}

// spec: FS-BRIEF-08
#[test]
fn fs_brief_08_missing_link_is_reported() {
    let dir = copy();
    std::fs::remove_file(dir.path().join(LINK_2)).unwrap();
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/link-missing"], "{found:#?}");
    assert_eq!(found[0].pointer.as_deref(), Some("/chain/1"));
    assert_eq!(found[0].params["link"], "lend.2");
    assert!(found[0].span.is_some());
}

// spec: FS-BRIEF-08
#[test]
fn fs_brief_08_link_numbering_and_kind() {
    let dir = copy();
    edit(
        dir.path(),
        LINK_2,
        "  - n: 56\n    by: developer\n",
        "  - n: 57\n    by: interviewer\n",
    );
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["link/numbering", "link/kind"], "{found:#?}");
    assert!(found.iter().all(|d| d.file.as_deref() == Some(LINK_2)));
}

// spec: FS-BRIEF-08
#[test]
fn fs_brief_08_about_names_a_statement() {
    let dir = copy();
    edit(
        dir.path(),
        BRIEF,
        "    about:\n      - R-5\n",
        "    about:\n      - R-50\n",
    );
    let found = load_at(dir.path()).diagnostics;
    assert_eq!(rules(&found), ["brief/about"], "{found:#?}");
    assert_eq!(found[0].params["about"], "R-50");
}

// spec: FS-BRIEF-08
#[test]
fn fs_brief_08_id_is_the_file_name() {
    let dir = copy();
    edit(dir.path(), BRIEF, "id: lend\n", "id: lent\n");
    let found = load_at(dir.path()).diagnostics;
    assert!(rules(&found).contains(&"brief/id"), "{found:#?}");
}

// spec: FS-BRIEF-09
#[test]
fn fs_brief_09_reindented_brief_is_not_canonical() {
    let dir = copy();
    let file = dir.path().join(BRIEF);
    let text = std::fs::read_to_string(&file).unwrap();
    let data = sherpa_text::read(&text, BRIEF).root.unwrap().to_json();
    let reindented = serde_json::to_string_pretty(&data).unwrap();
    std::fs::write(&file, reindented).unwrap();
    let loaded = load_at(dir.path());
    assert_eq!(rules(&loaded.diagnostics), ["record/not-canonical"]);
    assert_eq!(loaded.diagnostics[0].file.as_deref(), Some(BRIEF));
    assert!(loaded.brief.is_some() && loaded.usable().is_none());
    assert_eq!(to_text(loaded.brief.as_ref().unwrap()).unwrap(), text);
}

// spec: FS-BRIEF-10
#[test]
fn fs_brief_10_request_is_turn_one() {
    const REQUEST: &str = "I want a small app to keep track of the things I lend to friends: what I lent, to whom, and when it should come back. Remind me when something is due, and let me pick the friend from my phone's contacts. It's for iPhone and Android.";
    let (_, links) = lend();
    let first = &links[0].turns[0];
    assert_eq!(
        (first.n, first.by, first.kind()),
        (1, By::Developer, TurnKind::Request)
    );
    assert_eq!(first.text(), REQUEST);
}

// spec: FS-BRIEF-37
#[test]
fn fs_brief_37_accepted_entry_names_its_proposal() {
    let (brief, links) = lend();
    let a1 = &brief.architecture[0];
    let proposal = a1.proposal.unwrap();
    assert_eq!(
        (proposal.id, proposal.kind),
        (ProposalId(1), OptionKind::Device)
    );
    let accept = links[1].turn(a1.turns[0]).unwrap();
    assert_eq!(accept.kind(), TurnKind::Accept);
    assert_eq!(a1.added, LinkId::new("lend", 2));
}

fn decision(
    ids: &SeededIds<FixedClock>,
    closes: Option<&str>,
    supersedes: Option<RecordId>,
) -> Decision {
    Decision {
        id: RecordId::draw(RecordKind::Decision, ids),
        title: "Returned and lost loans".into(),
        decision: "Keep them on the phone for a year, shown in a history screen.".into(),
        source: DecisionSource::Gate,
        side: Side::Spec,
        touches: Vec::new(),
        requirements: vec![EntryId::new(Section::Results, 5)],
        closes: closes.map(str::to_owned),
        supersedes,
        flow: Some("CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f".parse().unwrap()),
        author: "Lend Developer <developer@lend.example>".into(),
        at: at("2027-02-01T10:00:00Z"),
    }
}

// spec: FS-BRIEF-44
#[test]
fn fs_brief_44_append_keeps_earlier_entries() {
    let dir = tempfile::tempdir().unwrap();
    let ids = SeededIds::new(FixedClock::new(at("2027-02-01T10:00:00Z")), 7);
    let mut log = DecisionLog::new("lend");
    let first = decision(&ids, None, None);
    log.append(first.clone()).unwrap();
    write::write_decisions(dir.path(), &log).unwrap();
    let path = write::decisions_path("lend");
    let before = std::fs::read_to_string(dir.path().join(&path)).unwrap();
    log.append(decision(&ids, Some("Q-1"), Some(first.id)))
        .unwrap();
    write::write_decisions(dir.path(), &log).unwrap();
    let after = std::fs::read_to_string(dir.path().join(&path)).unwrap();
    let read = load::read_decisions(&after, &path);
    assert!(read.diagnostics.is_empty(), "{:#?}", read.diagnostics);
    let read = read.value.unwrap();
    assert_eq!(read.entries.len(), 2);
    assert_eq!(read.closing("Q-1").map(|d| d.id), Some(read.entries[1].id));
    // The earlier entry is the same bytes: the old text is a prefix of the new one.
    assert!(after.starts_with(before.trim_end()));
    // An entry that supersedes nothing earlier, or reuses an ID, is refused.
    assert!(
        log.append(decision(
            &ids,
            None,
            Some(RecordId::draw(RecordKind::Decision, &ids))
        ))
        .is_err()
    );
    assert!(log.append(first).is_err());
}

// spec: FS-BRIEF-45
#[test]
fn fs_brief_45_convention_numbers_and_cites_its_decision() {
    let ids = SeededIds::new(FixedClock::new(at("2027-02-01T10:00:00Z")), 9);
    let mut conventions = Conventions::default();
    let from = RecordId::draw(RecordKind::Decision, &ids);
    let c1 = conventions
        .add(
            "Dates are shown in the phone's format",
            from,
            at("2027-02-01T10:00:00Z"),
            None,
        )
        .unwrap();
    assert_eq!(c1.to_string(), "C-1");
    assert_eq!(conventions.entries[0].from, from);
    let c2 = conventions
        .add(
            "Dates are shown as day and month",
            from,
            at("2027-02-02T10:00:00Z"),
            Some(c1),
        )
        .unwrap();
    assert_eq!(c2.to_string(), "C-2");
    let flow = RecordId::draw(RecordKind::Flow, &ids);
    assert!(
        conventions
            .add("x", flow, at("2027-02-02T10:00:00Z"), None)
            .is_err()
    );
    let text = to_text(&conventions).unwrap();
    let read = load::read_conventions(&text, write::CONVENTIONS);
    assert!(read.diagnostics.is_empty(), "{:#?}", read.diagnostics);
    assert_eq!(read.value.unwrap(), conventions);
}

// spec: FS-BRIEF-02
#[test]
fn fs_brief_02_append_keeps_earlier_turns() {
    let dir = copy();
    let (_, links) = lend();
    let mut open = links[1].clone();
    let before = std::fs::read_to_string(dir.path().join(LINK_2)).unwrap();
    let question = |n: u32, by: By| Turn {
        n,
        by,
        body: TurnBody::Question(sherpa_brief::model::Question {
            text: "Is a loan due on its due date itself?".into(),
            topic: None,
            about: vec!["R-3".into()],
            affects: Vec::new(),
            options: Vec::new(),
            proposed: None,
            settled: std::collections::BTreeMap::new(),
            flag: None,
        }),
    };
    let numbering = append_turn(dir.path(), &mut open, question(59, By::IrWriter)).unwrap_err();
    assert!(
        matches!(&numbering, write::WriteError::Refused(d) if d.rule.as_str() == "link/numbering")
    );
    let kind = append_turn(dir.path(), &mut open, question(57, By::Developer)).unwrap_err();
    assert!(matches!(&kind, write::WriteError::Refused(d) if d.rule.as_str() == "link/kind"));
    assert_eq!(
        std::fs::read_to_string(dir.path().join(LINK_2)).unwrap(),
        before
    );
    append_turn(dir.path(), &mut open, question(57, By::IrWriter)).unwrap();
    let after = std::fs::read_to_string(dir.path().join(LINK_2)).unwrap();
    assert!(after.starts_with(&before), "earlier turns keep their bytes");
    assert_eq!(open.last(), 57);
    assert_eq!(rules(&load_at(dir.path()).diagnostics), Vec::<&str>::new());
}
