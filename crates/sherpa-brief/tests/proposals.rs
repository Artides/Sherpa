//! The architect's proposals: what is proposed for (FS-BRIEF-32), the vocabulary and canonical
//! order (FS-BRIEF-33), the program checks (FS-BRIEF-34) and high risk (FS-BRIEF-35), on E01's
//! authored proposals.

mod common;

use std::collections::BTreeSet;

use common::{lend, proposals, rules};
use sherpa_brief::id::LinkId;
use sherpa_brief::proposal::{
    NoLanguageRule, PacketLanguage, Vocabulary, check, is_high_risk, topics_to_propose,
};
use sherpa_brief::{OptionKind, Phase, Topic};

fn checked(index: usize, edit: impl FnOnce(&mut sherpa_brief::proposal::Proposal)) -> Vec<String> {
    let (brief, _) = lend();
    let mut proposal = proposals().remove(index);
    edit(&mut proposal);
    check(&proposal, &brief, &Vocabulary::all(), &NoLanguageRule)
        .iter()
        .map(|d| d.rule.to_string())
        .collect()
}

// spec: FS-BRIEF-32
#[test]
fn fs_brief_32_proposals_cover_topics_unsettled_in_this_flow() {
    let (brief, _) = lend();
    let all: Vec<Topic> = Phase::Architecture.required().collect();
    assert_eq!(topics_to_propose(&brief, &BTreeSet::new()), all);
    let this_flow: BTreeSet<LinkId> = [LinkId::new("lend", 1), LinkId::new("lend", 2)].into();
    assert_eq!(topics_to_propose(&brief, &this_flow), []);
    let mut partial = brief.clone();
    partial.architecture.retain(|a| a.topic != Topic::Offline);
    assert_eq!(topics_to_propose(&partial, &this_flow), [Topic::Offline]);
    let authored: BTreeSet<Topic> = proposals().iter().map(|p| p.topic).collect();
    assert_eq!(authored, all.into_iter().collect());
}

// spec: FS-BRIEF-33
#[test]
fn fs_brief_33_order_is_by_kind() {
    let found = checked(0, |p| p.options.swap(0, 2));
    assert_eq!(found, ["proposal/order"]);
    let twice = checked(0, |p| p.options[1].kind = OptionKind::Device);
    assert_eq!(twice, ["proposal/order"]);
}

// spec: FS-BRIEF-33
#[test]
fn fs_brief_33_library_not_offered_without_its_block() {
    let every = |topic: Topic| topic.option_kinds().iter().map(move |k| (topic, *k));
    let expressible: BTreeSet<(Topic, OptionKind)> = Phase::Architecture
        .topics()
        .iter()
        .flat_map(|t| every(*t))
        .filter(|pair| *pair != (Topic::Delivery, OptionKind::Library))
        .collect();
    let vocabulary = Vocabulary::from_packs(&expressible);
    assert_eq!(vocabulary.offered[&Topic::Delivery], [OptionKind::App]);
    assert_eq!(
        vocabulary.offered[&Topic::Dependency],
        [OptionKind::None, OptionKind::Library]
    );
    let (brief, _) = lend();
    let p8 = proposals().remove(7);
    assert_eq!(
        rules(&check(&p8, &brief, &vocabulary, &NoLanguageRule)),
        ["proposal/kind"]
    );
}

// spec: FS-BRIEF-34
#[test]
fn fs_brief_34_lend_proposals_pass() {
    let (brief, _) = lend();
    for proposal in proposals() {
        let found = check(&proposal, &brief, &Vocabulary::all(), &NoLanguageRule);
        assert!(found.is_empty(), "{}: {found:#?}", proposal.id);
    }
    let p5 = &proposals()[4];
    let online = p5
        .options
        .iter()
        .find(|o| o.kind == OptionKind::Online)
        .unwrap();
    assert_eq!(online.excluded_by, ["N-1".parse().unwrap()]);
}

// spec: FS-BRIEF-34
#[test]
fn fs_brief_34_each_check_refuses() {
    assert_eq!(
        checked(6, |p| p.options[1].downside.clear()),
        ["proposal/consequence"]
    );
    assert_eq!(
        checked(6, |p| p.options[1].consequence = "fewer parts".into()),
        ["proposal/balance"]
    );
    assert_eq!(
        checked(0, |p| p.driven_by.push("R-40".parse().unwrap())),
        ["proposal/ref"]
    );
    assert_eq!(
        checked(0, |p| p.options[3].excluded_by.push("Q-1".parse().unwrap())),
        ["proposal/ref"]
    );
    assert_eq!(
        checked(4, |p| p.proposed = OptionKind::Online),
        ["proposal/excluded"]
    );
    assert_eq!(checked(4, |p| p.options.truncate(1)), ["proposal/alone"]);
    assert_eq!(
        checked(0, |p| p.options[0].kind = OptionKind::Full),
        ["proposal/kind", "proposal/kind"],
        "the option's kind, and the proposed kind no option has"
    );
    assert_eq!(
        checked(0, |p| p.proposed = OptionKind::Online),
        ["proposal/kind"]
    );
}

struct Forbids(&'static str);

impl PacketLanguage for Forbids {
    fn check(&self, text: &str) -> Vec<sherpa_base::Diagnostic> {
        if text.contains(self.0) {
            vec![sherpa_base::Diagnostic::error(sherpa_base::RuleId::new(
                "packet/language",
            ))]
        } else {
            Vec::new()
        }
    }
}

// spec: FS-BRIEF-34
#[test]
fn fs_brief_34_language_rule_is_a_hook() {
    let (brief, _) = lend();
    let p9 = proposals().remove(8);
    let found = check(&p9, &brief, &Vocabulary::all(), &Forbids("storage"));
    assert_eq!(rules(&found), ["packet/language"]);
    assert_eq!(found[0].pointer.as_deref(), Some("/options/1"));
}

// spec: FS-BRIEF-35
#[test]
fn fs_brief_35_lend_high_risk_is_computed_as_p1_to_p4() {
    let authored = std::fs::read_to_string(common::root().join("proposals.json")).unwrap();
    assert!(authored.contains("\"highRisk\": false"));
    let high: Vec<String> = proposals()
        .iter()
        .filter(|p| is_high_risk(p))
        .map(|p| p.id.to_string())
        .collect();
    assert_eq!(high, ["P-1", "P-2", "P-3", "P-4"]);
    let mut port = proposals().remove(5);
    port.options[1].kind = OptionKind::ThirdParty;
    assert!(is_high_risk(&port));
    let mut data = proposals().remove(0);
    data.options.truncate(1);
    assert!(!is_high_risk(&data));
}
