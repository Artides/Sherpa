//! The architect's step (FS-BRIEF-32…35): one `architect` call proposes for the architecture
//! topics nobody settled; every proposal passes the program checks of FS-BRIEF-34 before a person
//! sees it, high risk is marked by program (FS-BRIEF-35), and the proposals packet is staged. No
//! proposal enters the brief before the accept act (FS-BRIEF-37).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, Hashed, RecordId, RuleId, hash_of};
use sherpa_brief::interview::{TopicState, topic_map};
use sherpa_brief::proposal::{self, Proposal, is_high_risk, topics_to_propose};
use sherpa_brief::{Brief, LinkId, Phase, Topic, load};
use sherpa_model::{Ask, Block, Context, Message, Role, Speaker};

use super::view::{self, View};
use super::{Env, InterviewError, prompt};
use crate::gate::LanguageRule;
use crate::gate::packet::packets_dir;

/// The architect proposed for other topics than those open (FS-BRIEF-32).
pub const TOPICS: RuleId = RuleId::new("proposal/topics");

/// One proposal as the packet shows it, with its high risk decided by program (FS-BRIEF-35).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marked {
    /// The proposal.
    #[serde(flatten)]
    pub proposal: Proposal,
    /// Whether accepting it needs the person to name it.
    pub high_risk: bool,
}

/// The hashed object of a proposals packet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalsPacket {
    /// The flow.
    pub flow: RecordId,
    /// The architecture link.
    pub link: LinkId,
    /// The link's last turn when it was staged.
    pub through: u32,
    /// The brief hash the proposals were made on.
    pub brief_hash: Hash,
    /// The brief's title, for the text.
    pub title: String,
    /// The proposals, in topic order of the architect's answer.
    pub proposals: Vec<Marked>,
}

impl Hashed for ProposalsPacket {
    const PURPOSE: &'static str = "proposals-packet/1";
}

impl ProposalsPacket {
    /// Its hash.
    ///
    /// # Errors
    ///
    /// [`sherpa_base::CanonicalError`] when it has no canonical form.
    pub fn hash(&self) -> Result<Hash, sherpa_base::CanonicalError> {
        hash_of(self)
    }

    /// The proposals marked high-risk.
    pub fn high_risk(&self) -> impl Iterator<Item = &Proposal> {
        self.proposals
            .iter()
            .filter(|m| m.high_risk)
            .map(|m| &m.proposal)
    }

    /// The proposal `id`.
    #[must_use]
    pub fn get(&self, id: sherpa_brief::ProposalId) -> Option<&Proposal> {
        self.proposals
            .iter()
            .map(|m| &m.proposal)
            .find(|p| p.id == id)
    }

    /// The packet's text, from the object alone; identifiers only in the References block.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = format!("# Proposals for \"{}\"\n", self.title);
        for m in &self.proposals {
            let p = &m.proposal;
            let _ = writeln!(out, "\n## {}\n", p.topic.name().replace('-', " "));
            if m.high_risk {
                out.push_str("High risk: accept it only by naming it.\n\n");
            }
            for (i, o) in p.options.iter().enumerate() {
                let mark = if o.kind == p.proposed {
                    " (proposed)"
                } else {
                    ""
                };
                let excluded = if o.excluded_by.is_empty() {
                    ""
                } else {
                    " The brief rules it out."
                };
                let _ = writeln!(
                    out,
                    "{}. {}{mark}: {}. Downside: {}.{excluded}",
                    i + 1,
                    o.text,
                    o.consequence,
                    o.downside
                );
            }
            let _ = writeln!(out, "\nWhy: {}", p.why);
        }
        out.push_str("\nReferences\n\n");
        let _ = writeln!(out, "- flow: {}", self.flow);
        let _ = writeln!(out, "- link: {} through turn {}", self.link, self.through);
        let _ = writeln!(out, "- brief hash: {}", self.brief_hash);
        for m in &self.proposals {
            let p = &m.proposal;
            let kinds: Vec<String> = p.options.iter().map(|o| o.kind.name()).collect();
            let driven: Vec<String> = p.driven_by.iter().map(ToString::to_string).collect();
            let _ = writeln!(
                out,
                "- {} {}: options {}; proposed {}; driven by {}{}",
                p.id,
                p.topic.name(),
                kinds.join(" "),
                p.proposed.name(),
                driven.join(" "),
                if m.high_risk { "; high risk" } else { "" }
            );
        }
        out
    }

    /// Stages the packet: writes `<hash>.json` and `<hash>.md` under the flow's packets folder.
    ///
    /// # Errors
    ///
    /// [`InterviewError`] when it has no canonical form or cannot be written.
    pub fn stage(&self, root: &Path) -> Result<Hash, InterviewError> {
        let hash = self.hash()?;
        let dir = packets_dir(&self.flow);
        let name = hash.short(64);
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| record_error(&format!("{dir}/{name}.json"), &e.to_string()))?
            + "\n";
        let text = self.text();
        for (ext, bytes) in [("json", json.as_bytes()), ("md", text.as_bytes())] {
            let path = root.join(format!("{dir}/{name}.{ext}"));
            if std::fs::read(&path).is_ok_and(|b| b == bytes) {
                continue;
            }
            sherpa_store::write_atomic(&path, bytes)
                .map_err(sherpa_brief::write::WriteError::from)?;
        }
        Ok(hash)
    }
}

fn record_error(path: &str, reason: &str) -> InterviewError {
    InterviewError::Record(Box::new(
        Diagnostic::error(load::UNREADABLE)
            .at(path.to_owned(), None)
            .with("reason", reason),
    ))
}

/// Reads the staged proposals packet `hash` of flow `flow`.
///
/// # Errors
///
/// [`InterviewError::Record`] when it does not read.
pub fn read_packet(
    root: &Path,
    flow: &RecordId,
    hash: &Hash,
) -> Result<ProposalsPacket, InterviewError> {
    let path = format!("{}/{}.json", packets_dir(flow), hash.short(64));
    let text = std::fs::read_to_string(root.join(&path))
        .map_err(|e| record_error(&path, &e.to_string()))?;
    serde_json::from_str(&text).map_err(|e| record_error(&path, &e.to_string()))
}

/// What the architect reads, hashed for its label (FS-BRIEF-32).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Inputs<'a> {
    brief: Hash,
    settled: Vec<&'a sherpa_brief::model::ArchitectureEntry>,
    vocabulary: &'a proposal::Vocabulary,
    rules: Vec<String>,
    topics: &'a [Topic],
}

impl Hashed for Inputs<'_> {
    const PURPOSE: &'static str = "architect-inputs/1";
}

/// The topics the architect proposes for in the open link `link`: every architecture topic but
/// `team-rule` that has no `A-n` entry of this flow and that the link's interview did not settle.
#[must_use]
pub fn topics(view: &View, brief: &Brief, link: &sherpa_brief::Link) -> Vec<Topic> {
    let flow_links: BTreeSet<LinkId> = view.flow_links().map(|l| l.id.clone()).collect();
    let map = topic_map(link, Phase::Architecture);
    topics_to_propose(brief, &flow_links)
        .into_iter()
        .filter(|t| {
            !map.iter()
                .any(|(topic, s)| topic == t && *s == TopicState::Settled)
        })
        .collect()
}

/// Runs the architect's step on the open architecture link of flow `id`.
///
/// # Errors
///
/// [`InterviewError`] when the brief does not read, a call stops or a write fails. Reaching the
/// bound is not an error: the flow then waits on a question to a person.
#[expect(
    clippy::too_many_lines,
    reason = "the architect step: inputs, bounded calls, checks and the packet, in order"
)]
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let view = view::settle(env, &record)?;
    let Some(link) = view.open().cloned() else {
        return Ok(());
    };
    let loaded = load::load(env.root, &record.brief, env.context);
    if let Some(d) = loaded.diagnostics.into_iter().next() {
        return Err(InterviewError::Record(Box::new(d)));
    }
    let Some(brief) = loaded.brief else {
        return Ok(());
    };
    let flow_links: BTreeSet<LinkId> = view.flow_links().map(|l| l.id.clone()).collect();
    let wanted = topics(&view, &brief, &link);
    let settled: Vec<_> = brief
        .architecture
        .iter()
        .filter(|a| flow_links.contains(&a.added))
        .collect();
    let rules = prompt::rule_blocks(env.root);
    let rule_texts: Vec<String> = rules
        .iter()
        .filter_map(|b| match b {
            Block::Data { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    let input_hash = hash_of(&Inputs {
        brief: brief.hash()?,
        settled: settled.clone(),
        vocabulary: env.vocabulary,
        rules: rule_texts,
        topics: &wanted,
    })?;
    let base = format!("architecture.propose:{}:{}", brief.id, input_hash.short(8));
    let mut blocks = vec![
        Block::Text {
            text: "The brief:".into(),
        },
        prompt::brief_block(&brief)?,
        Block::Text {
            text: "The option kinds the installed packs offer, per topic, in order:".into(),
        },
        prompt::vocabulary_block(env.vocabulary),
    ];
    if !rules.is_empty() {
        blocks.push(Block::Text {
            text: "The team's rules:".into(),
        });
        blocks.extend(rules);
    }
    let names: Vec<&str> = wanted.iter().map(|t| t.name()).collect();
    blocks.push(Block::Text {
        text: format!(
            "Propose for these topics, one proposal each: {}. The architecture entries already settled are in the brief.",
            names.join(", ")
        ),
    });
    let bound = env.settings.brief_writer_attempts;
    let start = super::rounds_answered(&view.record, &base) * bound + 1;
    let language = LanguageRule::for_brief(&brief);
    let mut reasons: Vec<String> = Vec::new();
    for k in start..start + bound {
        let label = if k > 1 {
            format!("{base}:{k}")
        } else {
            base.clone()
        };
        let mut message = blocks.clone();
        if !reasons.is_empty() {
            message.push(Block::Text {
                text: prompt::reasons_text(&reasons),
            });
        }
        let ask = Ask {
            label: prompt::label(&label)?,
            role: Role::Architect,
            system: prompt::system("architect.md"),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks: message,
            }],
            tools: Vec::new(),
            schema: Some(prompt::architect_schema()),
        };
        let ctx = Context {
            gate: None,
            phase: Some("architecture".into()),
            cold: false,
        };
        let output = match env.runner.call(&ask, &ctx) {
            Ok(a) => a.answer.output.unwrap_or(Value::Null),
            Err(stop) if stop.kind.is_attempt_failure() => {
                reasons = vec![stop.diagnostic.rule.to_string()];
                continue;
            }
            Err(stop) => return Err(stop.into()),
        };
        match checked(&output, &brief, &wanted, env, &language) {
            Ok(proposals) => {
                env.fail("propose.answered")?;
                let packet = ProposalsPacket {
                    flow: record.id,
                    link: link.id.clone(),
                    through: link.last(),
                    brief_hash: brief.hash()?,
                    title: brief.title.clone(),
                    proposals,
                };
                let text = packet.text();
                let problems = language.check_text(&text);
                if problems.is_empty() {
                    packet.stage(env.root)?;
                    env.fail("propose.packet")?;
                    return Ok(());
                }
                reasons = problems.iter().map(prompt::reason).collect();
            }
            Err(found) => reasons = found.iter().map(prompt::reason).collect(),
        }
    }
    super::ask_person(
        env,
        &view.record,
        &link,
        &base,
        "briefWriterAttempts",
        bound,
        &reasons,
    )
}

/// The architect's proposals, marked, when every check of FS-BRIEF-34 passes and they cover
/// exactly the topics asked.
fn checked(
    output: &Value,
    brief: &Brief,
    wanted: &[Topic],
    env: &Env<'_>,
    language: &LanguageRule,
) -> Result<Vec<Marked>, Vec<Diagnostic>> {
    let list = output
        .get("proposals")
        .cloned()
        .unwrap_or(Value::Array(Vec::new()));
    let proposals: Vec<Proposal> = serde_json::from_value(list).map_err(|e| {
        vec![Diagnostic::error(RuleId::new("model/output-invalid")).with("reason", e.to_string())]
    })?;
    let mut found = Vec::new();
    let got: Vec<Topic> = proposals.iter().map(|p| p.topic).collect();
    let unique: BTreeSet<Topic> = got.iter().copied().collect();
    let asked: BTreeSet<Topic> = wanted.iter().copied().collect();
    if unique != asked || unique.len() != got.len() {
        let names = |ts: &[Topic]| ts.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ");
        found.push(
            Diagnostic::error(TOPICS)
                .with("expected", names(wanted))
                .with("got", names(&got)),
        );
    }
    for p in &proposals {
        found.extend(proposal::check(p, brief, env.vocabulary, language));
    }
    if found.is_empty() {
        Ok(proposals
            .into_iter()
            .map(|proposal| Marked {
                high_risk: is_high_risk(&proposal),
                proposal,
            })
            .collect())
    } else {
        Err(found)
    }
}
