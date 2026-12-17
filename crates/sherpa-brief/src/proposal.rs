//! The architect's proposals: the vocabulary the packs allow (FS-BRIEF-33), the program checks a
//! proposal passes before a person sees it (FS-BRIEF-34), and high risk by program (FS-BRIEF-35).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, RuleId};

use crate::id::{EntryId, LinkId, ProposalId};
use crate::model::Brief;
use crate::topic::{OptionKind, Phase, Topic};

/// A kind outside its topic's list, not offered by the packs, or a topic that takes no proposal.
pub const KIND: RuleId = RuleId::new("proposal/kind");
/// Options not in canonical order, or two of one kind.
pub const ORDER: RuleId = RuleId::new("proposal/order");
/// An option with an empty consequence or downside.
pub const CONSEQUENCE: RuleId = RuleId::new("proposal/consequence");
/// The longest consequence is more than 1.5 times the shortest.
pub const BALANCE: RuleId = RuleId::new("proposal/balance");
/// A `drivenBy` or `excludedBy` ID that is no statement of the brief.
pub const REF: RuleId = RuleId::new("proposal/ref");
/// The proposed option is excluded by the brief.
pub const EXCLUDED: RuleId = RuleId::new("proposal/excluded");
/// Fewer than two options.
pub const ALONE: RuleId = RuleId::new("proposal/alone");

/// One option of a proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalOption {
    /// Its kind, of the topic's list.
    pub kind: OptionKind,
    /// The option, in words a person reads.
    pub text: String,
    /// What it means for the person who uses the app.
    pub consequence: String,
    /// What it costs.
    pub downside: String,
    /// The statements of the brief that exclude it; it stays listed so the person sees why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_by: Vec<EntryId>,
}

/// One proposal of the architect (FS-BRIEF-32). A `highRisk` value in the model's answer is not a
/// field: high risk is computed by [`is_high_risk`] (FS-BRIEF-35).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    /// Its ID.
    pub id: ProposalId,
    /// The architecture topic.
    pub topic: Topic,
    /// The statements that drive it.
    #[serde(default)]
    pub driven_by: Vec<EntryId>,
    /// The options, in canonical order.
    pub options: Vec<ProposalOption>,
    /// The kind of the proposed option.
    pub proposed: OptionKind,
    /// Why it is proposed.
    pub why: String,
}

/// What the installed packs allow the architect and the architecture interviewer to offer
/// (FS-BRIEF-33): every kind of each architecture topic, but a kind that needs the packs only when
/// every target's pack can express it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Vocabulary {
    /// Per topic, the kinds offered, in canonical order.
    pub offered: BTreeMap<Topic, Vec<OptionKind>>,
}

impl Vocabulary {
    /// The vocabulary when every target's pack can express the pairs `expressible` (topic and
    /// kind) among those that need the packs. The packs' side of this is computed by the caller.
    #[must_use]
    pub fn from_packs(expressible: &BTreeSet<(Topic, OptionKind)>) -> Self {
        let offered = Phase::Architecture
            .topics()
            .iter()
            .filter(|t| !t.option_kinds().is_empty())
            .map(|topic| {
                let kinds = topic
                    .option_kinds()
                    .iter()
                    .copied()
                    .filter(|k| !topic.kind_needs_packs(*k) || expressible.contains(&(*topic, *k)))
                    .collect();
                (*topic, kinds)
            })
            .collect();
        Self { offered }
    }

    /// The vocabulary with every kind offered.
    #[must_use]
    pub fn all() -> Self {
        let every = Phase::Architecture
            .topics()
            .iter()
            .flat_map(|t| t.option_kinds().iter().map(move |k| (*t, *k)))
            .collect();
        Self::from_packs(&every)
    }

    /// Whether `kind` is offered on `topic`.
    #[must_use]
    pub fn offers(&self, topic: Topic, kind: OptionKind) -> bool {
        self.offered
            .get(&topic)
            .is_some_and(|kinds| kinds.contains(&kind))
    }
}

/// The hook of the packet language rule of [07-gates.md] (`packet/language`), which the gates
/// implement later: it checks one text a person will read and gives what it finds.
pub trait PacketLanguage {
    /// The diagnostics of `text` (rule `packet/language`), located by the caller.
    fn check(&self, text: &str) -> Vec<Diagnostic>;
}

/// No language rule: the hook until the gates provide `packet/language`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoLanguageRule;

impl PacketLanguage for NoLanguageRule {
    fn check(&self, _: &str) -> Vec<Diagnostic> {
        Vec::new()
    }
}

/// The program checks of FS-BRIEF-34 on `proposal` against `brief` and `vocabulary`; `language`
/// is the hook of `packet/language`. Each diagnostic names the proposal and points inside it.
#[must_use]
pub fn check(
    proposal: &Proposal,
    brief: &Brief,
    vocabulary: &Vocabulary,
    language: &dyn PacketLanguage,
) -> Vec<Diagnostic> {
    let id = proposal.id.to_string();
    let found = |rule: RuleId, pointer: String| {
        Diagnostic::error(rule)
            .pointer(pointer)
            .with("proposal", id.clone())
    };
    let mut out = Vec::new();
    let list = proposal.topic.option_kinds();
    if list.is_empty() {
        out.push(found(KIND, "/topic".into()).with("topic", proposal.topic.name()));
    }
    let mut previous: Option<usize> = None;
    for (i, option) in proposal.options.iter().enumerate() {
        let at = format!("/options/{i}");
        let position = list.iter().position(|k| *k == option.kind);
        match position {
            Some(p) if vocabulary.offers(proposal.topic, option.kind) => {
                if previous.is_some_and(|q| p <= q) && !out.iter().any(|d| d.rule == ORDER) {
                    out.push(found(ORDER, format!("{at}/kind")).with("kind", option.kind.name()));
                }
                previous = Some(p);
            }
            _ => out.push(found(KIND, format!("{at}/kind")).with("kind", option.kind.name())),
        }
        for (field, text) in [
            ("consequence", &option.consequence),
            ("downside", &option.downside),
        ] {
            if text.trim().is_empty() {
                out.push(found(CONSEQUENCE, format!("{at}/{field}")));
            }
        }
        for (j, e) in option.excluded_by.iter().enumerate() {
            if !is_statement(brief, *e) {
                out.push(found(REF, format!("{at}/excludedBy/{j}")).with("entry", e.to_string()));
            }
        }
        for text in [&option.text, &option.consequence, &option.downside] {
            out.extend(
                language
                    .check(text)
                    .into_iter()
                    .map(|d| d.pointer(at.clone())),
            );
        }
    }
    for (j, e) in proposal.driven_by.iter().enumerate() {
        if !is_statement(brief, *e) {
            out.push(found(REF, format!("/drivenBy/{j}")).with("entry", e.to_string()));
        }
    }
    let lengths: Vec<usize> = proposal
        .options
        .iter()
        .map(|o| o.consequence.trim().chars().count())
        .filter(|n| *n > 0)
        .collect();
    if let (Some(shortest), Some(longest)) = (lengths.iter().min(), lengths.iter().max())
        && longest * 2 > shortest * 3
    {
        out.push(found(BALANCE, "/options".into()));
    }
    match proposal
        .options
        .iter()
        .find(|o| o.kind == proposal.proposed)
    {
        None => out.push(found(KIND, "/proposed".into()).with("kind", proposal.proposed.name())),
        Some(o) if !o.excluded_by.is_empty() => out.push(found(EXCLUDED, "/proposed".into())),
        Some(_) => {}
    }
    if proposal.options.len() < 2 {
        out.push(found(ALONE, "/options".into()));
    }
    out.extend(
        language
            .check(&proposal.why)
            .into_iter()
            .map(|d| d.pointer("/why")),
    );
    out
}

fn is_statement(brief: &Brief, id: EntryId) -> bool {
    id.is_statement() && brief.entry(id).is_some()
}

/// Whether a proposal is high-risk (FS-BRIEF-35): its topic is `personal-data`, `auth` or `sync`;
/// or `data` offering any kind but `device`; or `port` offering `third-party`.
#[must_use]
pub fn is_high_risk(proposal: &Proposal) -> bool {
    let offers = |kind: OptionKind| proposal.options.iter().any(|o| o.kind == kind);
    match proposal.topic {
        Topic::PersonalData | Topic::Auth | Topic::Sync => true,
        Topic::Data => proposal
            .options
            .iter()
            .any(|o| o.kind != OptionKind::Device),
        Topic::Port => offers(OptionKind::ThirdParty),
        _ => false,
    }
}

/// The architecture topics the architect proposes for (FS-BRIEF-32): every one but `team-rule`
/// that has no `A-n` entry added by a link of this flow (`flow_links`).
#[must_use]
pub fn topics_to_propose(brief: &Brief, flow_links: &BTreeSet<LinkId>) -> Vec<Topic> {
    Phase::Architecture
        .required()
        .filter(|t| {
            !brief
                .architecture
                .iter()
                .any(|a| a.topic == *t && flow_links.contains(&a.added))
        })
        .collect()
}
