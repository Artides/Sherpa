//! The phase packet (05 FS-BRIEF-24, FS-BRIEF-25, FS-BRIEF-27; 07 FS-GATE-48) and the packet
//! language rule (07 FS-GATE-49), on Lend's brief.

#![expect(clippy::unwrap_used, reason = "integration tests fail by panicking")]

mod gate_support;

use gate_support::{
    FLOW, answer_in, config, context, contradiction, g1, id, ids, lend, link_id, load_clean, rule,
    scripted, the_link,
};
use sherpa_base::RecordId;
use sherpa_brief::diff::{self, Frozen, State as DiffState};
use sherpa_brief::interview::{meter, topic_map};
use sherpa_brief::proposal::PacketLanguage;
use sherpa_brief::{Brief, Phase};
use sherpa_engine::gate::packet::{PhasePacket, Shown, packets_dir, shown_text};
use sherpa_engine::gate::{GateResult, LanguageRule, Status};
use sherpa_model::meter::PhaseMeter;

const R1: &str = "The user sees the loans that are lent or due";
const R14: &str = "Two friends cannot have the same name";

fn flow() -> RecordId {
    FLOW.parse().unwrap()
}

/// G1 on Lend with `rules`, then the architecture packet.
fn packet_after(
    dir: &std::path::Path,
    rules: Vec<gate_support::Rule>,
) -> (PhasePacket, GateResult) {
    let machine = tempfile::tempdir().unwrap();
    let (runner, _) = scripted(machine.path(), config(""), rules);
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let out = g1(dir, &runner, &ids, &ctx)
        .review("lend", &link_id(2))
        .unwrap();
    let (brief, _) = load_clean(dir);
    let link = the_link(dir, 2);
    let packet = PhasePacket::build(
        Phase::Architecture,
        flow(),
        &link,
        &brief,
        out.result.clone(),
        None,
    )
    .unwrap();
    (packet, out.result)
}

// spec: FS-BRIEF-24
#[test]
fn fs_brief_24_minutes_do_not_stale_a_packet() {
    let dir = lend();
    let (packet, _) = packet_after(dir.path(), Vec::new());
    let h = packet.hash().unwrap();
    let link = the_link(dir.path(), 1);
    let now = gate_support::at("2027-01-04T10:00:00Z");
    let later = gate_support::at("2027-01-04T10:10:00Z");
    let shown_now = Shown {
        topic_map: topic_map(&link, Phase::Functional),
        meter: meter(&link, &PhaseMeter::default(), Some(now)),
    };
    let shown_later = Shown {
        topic_map: topic_map(&link, Phase::Functional),
        meter: meter(&link, &PhaseMeter::default(), Some(later)),
    };
    let (brief, _) = load_clean(dir.path());
    let again = PhasePacket::build(
        Phase::Architecture,
        flow(),
        &the_link(dir.path(), 2),
        &brief,
        packet.g1.clone(),
        None,
    )
    .unwrap();
    assert_eq!(again.hash().unwrap(), h);
    assert_eq!(shown_later.meter.minutes, shown_now.meter.minutes + 10);
    assert_ne!(shown_text(&shown_later), shown_text(&shown_now));
}

// spec: FS-BRIEF-24
#[test]
fn fs_brief_24_second_packet_shows_the_diff() {
    let dir = lend();
    let (packet, g1) = packet_after(dir.path(), Vec::new());
    let before = packet.brief.clone();
    // An amendment of R-6 citing a new turn.
    let turn = answer_in(
        dir.path(),
        2,
        "The reminder comes at 10:00, not 09:00.",
        None,
    );
    let mut after: Brief = before.clone();
    let r6 = after
        .results
        .iter_mut()
        .find(|r| r.id == id("R-6"))
        .unwrap();
    r6.statement = r6.statement.replace("09:00", "10:00");
    r6.turns.push(turn);
    let d = diff::diff(&before, &after, &Frozen::default());
    let second = PhasePacket::build(
        Phase::Architecture,
        flow(),
        &the_link(dir.path(), 2),
        &after,
        g1,
        Some(d),
    )
    .unwrap();
    let object = serde_json::to_value(&second).unwrap();
    let listed = object["diff"].as_array().unwrap();
    let changed: Vec<&serde_json::Value> = listed
        .iter()
        .filter(|e| e["state"] != "unchanged")
        .collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0]["id"], "R-6");
    assert!(
        changed[0]["turns"]
            .as_array()
            .unwrap()
            .contains(&turn.into())
    );
    assert!(
        listed
            .iter()
            .filter(|e| e["id"] != "R-6")
            .all(|e| e["state"] == "unchanged")
    );
    assert_ne!(second.hash().unwrap(), packet.hash().unwrap());
    assert!(second.text().contains("What changed since you last looked"));
    let _ = DiffState::Changed;
}

// spec: FS-BRIEF-25
#[test]
fn fs_brief_25_stale_packet_is_refused() {
    let dir = lend();
    let (packet, _) = packet_after(dir.path(), Vec::new());
    assert!(packet.check_ready(&the_link(dir.path(), 2)).is_ok());
    answer_in(dir.path(), 2, "One more thing.", None);
    let link = the_link(dir.path(), 2);
    assert!(packet.is_stale(&link));
    let err = packet.check_ready(&link).unwrap_err();
    assert_eq!(err.rule.as_str(), "packet/stale");
}

// spec: FS-BRIEF-27
#[test]
fn fs_brief_27_open_g1_question_blocks_ready() {
    let dir = lend();
    let rules = vec![rule(
        "g1.contradictions:",
        "#s1",
        contradiction("R-1", "R-14", "invented", R14, "Both cannot hold."),
    )];
    let (packet, result) = packet_after(dir.path(), rules);
    assert_eq!(result.status, Status::Waits);
    let err = packet.check_ready(&the_link(dir.path(), 2)).unwrap_err();
    assert_eq!(err.rule.as_str(), "ready/not-passing");
    assert_eq!(
        err.params.get("findings").map(String::as_str),
        Some("g1.contradiction:R-1~R-14")
    );
    let _ = R1;
}

// spec: FS-BRIEF-27
#[test]
fn fs_brief_27_open_q_does_not_block_ready() {
    let dir = lend();
    let (packet, result) = packet_after(dir.path(), Vec::new());
    assert_eq!(result.status, Status::Pass);
    assert_eq!(packet.open_questions, [id("Q-1")]);
    assert!(packet.check_ready(&the_link(dir.path(), 2)).is_ok());
}

/// The phase packet's text is rendered from its object alone and stored by hash.
// spec: FS-GATE-48
#[test]
fn phase_packet_text_follows_from_object() {
    let dir = lend();
    let (packet, _) = packet_after(dir.path(), Vec::new());
    let staged = packet.stage(dir.path()).unwrap();
    assert_eq!(staged.hash, packet.hash().unwrap());
    let name = staged.hash.short(64);
    let stored = std::fs::read_to_string(
        dir.path()
            .join(format!("{}/{name}.md", packets_dir(&flow()))),
    )
    .unwrap();
    assert_eq!(stored, staged.text);
    assert_eq!(packet.text(), stored);
    let object = std::fs::read_to_string(
        dir.path()
            .join(format!("{}/{name}.json", packets_dir(&flow()))),
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&object).unwrap();
    assert_eq!(value["briefHash"], serde_json::json!(packet.brief_hash));
    // The body is in words: identifiers are only in the References block.
    let body = sherpa_engine::gate::language::body(&staged.text);
    assert!(!body.contains("R-1"));
    assert!(staged.text.contains("References"));
}

// spec: FS-GATE-49
#[test]
fn fs_gate_49_catalogue_quotes_pass() {
    let text = "On the due date, the phone says that the thing \"is due back from\" the friend.";
    let rule = LanguageRule::new().with_catalogue(["is due back from".to_owned()]);
    assert_eq!(rule.check_text(text).len(), 0);
    // A catalogue text that would fail on its own passes once masked.
    let quoted = "The reminder reads \"{thing.name} is due\".";
    let plain = LanguageRule::new();
    assert_ne!(plain.check_text(quoted).len(), 0);
    let masked = LanguageRule::new().with_catalogue(["{thing.name} is due".to_owned()]);
    assert_eq!(masked.check_text(quoted).len(), 0);
}

// spec: FS-GATE-49
#[test]
fn language_rule_refuses_every_kind() {
    let rule = LanguageRule::new().with_identifiers(["lend.loans".to_owned(), "R-14".to_owned()]);
    let kinds = |text: &str| -> Vec<String> {
        rule.check_text(text)
            .iter()
            .map(|d| d.params["kind"].clone())
            .collect()
    };
    assert_eq!(kinds("status: lent\n"), ["yaml"]);
    assert_eq!(kinds("It is {due: true} now."), ["yaml"]);
    assert_eq!(kinds("Pick one of [lent, due]."), ["flow-list"]);
    assert_eq!(kinds("When a && b holds."), ["cel"]);
    assert_eq!(kinds("Only if !returned."), ["cel"]);
    assert_eq!(kinds("When size(loans) is zero."), ["cel"]);
    assert_eq!(kinds("Read loan.dueDate first."), ["dotted-path"]);
    assert_eq!(kinds("As the entry R-14 says."), ["identifier"]);
    assert_eq!(kinds("Two friends cannot have the same name!").len(), 0);
    assert_eq!(kinds("A plain sentence, in words: nothing else.").len(), 0);
    // The References block is exempt.
    assert_eq!(
        kinds("A plain sentence.\n\nReferences\n\n- entry R-14, lend.loans\n").len(),
        0
    );
    // Position: line and column of the fragment.
    let d = &rule.check_text("Fine.\nThen a == b.")[0];
    assert_eq!(
        (d.params["line"].as_str(), d.params["column"].as_str()),
        ("2", "8")
    );
    // The brief's proposals use the same rule through the hook.
    let hook: &dyn PacketLanguage = &rule;
    assert_eq!(hook.check("x == y").len(), 1);
}
