//! The review step (FS-BRIEF-23): write the brief from the link (the brief writer at the first
//! functional review of a creation flow, the delta writer and the merge otherwise, FS-BRIEF-28),
//! run G1 on it, and stage the phase packet (FS-BRIEF-24). A write or merge that is refused goes
//! back to the writer with the reasons, bounded by `limits.briefWriterAttempts`, and the brief on
//! disk is written only once, whole, when a merge holds (FS-BRIEF-30, FS-BRIEF-42).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sherpa_base::{Diagnostic, RecordId, RuleId};
use sherpa_brief::diff::{Frozen, diff};
use sherpa_brief::merge::{Delta, Entry, Withdrawal, merge};
use sherpa_brief::model::{
    ArchitectureEntry, BriefRecord, By, Domain, Format, Link, LinkKind, ProposalRef, Term, TurnBody,
};
use sherpa_brief::{Brief, EntryId, LinkId, ProposalId, Section, load};
use sherpa_model::{Ask, Block, Context, Gate, Message, Role, Speaker};

use super::propose::{self, ProposalsPacket};
use super::status::phase_of;
use super::view::{self, PacketKind, View};
use super::{Env, InterviewError, prompt};
use crate::flow::Kind;
use crate::gate::g1::G1;
use crate::gate::packet::{PhasePacket, packets_dir};
use crate::gate::records;
use crate::gate::result::{Mode, Provenance};

/// A writer's answer that does not have the shape of entries (exit 1 once the bound is reached).
pub const SHAPE: RuleId = RuleId::new("brief/writer-shape");

/// The last turn of `link` that is not a question of a gate: the turn the brief is written
/// through.
#[must_use]
pub fn through(link: &Link) -> u32 {
    link.turns
        .iter()
        .rev()
        .find(|t| !matches!(t.by, By::G1 | By::Harmonise))
        .map_or_else(|| link.last(), |t| t.n)
}

/// Runs the review step on the open link of flow `id`.
///
/// # Errors
///
/// [`InterviewError`] when the brief or a link does not read (`record/not-canonical` included), a
/// call stops, G1 fails, or a write fails. Reaching the writer's bound is not an error: the flow
/// then waits on a question to a person.
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let view = view::settle(env, &record)?;
    let Some(link) = view.open().cloned() else {
        return Ok(());
    };
    let brief_id = view.record.brief.clone();
    let exists = env
        .root
        .join(sherpa_brief::write::brief_path(&brief_id))
        .exists();
    let current = if exists {
        let loaded = load::load(env.root, &brief_id, env.context);
        if let Some(d) = loaded.diagnostics.into_iter().next() {
            return Err(InterviewError::Record(Box::new(d)));
        }
        loaded.brief
    } else {
        None
    };
    let n = through(&link);
    let written = current
        .as_ref()
        .and_then(|b| b.chain.iter().find(|c| c.link == link.id))
        .is_some_and(|c| c.last >= n);
    if !written {
        let first = current.is_none()
            && link.kind == LinkKind::Functional
            && view.record.kind == Kind::Create;
        let Some(brief) = write_brief(env, &view, &link, current.as_ref(), n, first, None)? else {
            return Ok(());
        };
        sherpa_brief::write::write_brief(env.root, &brief)?;
        env.fail("review.brief")?;
    }
    // A packet already staged on the link as it stands, for this brief, is this step's result: a
    // rerun stages nothing again (FS-BRIEF-42, FS-BRIEF-43).
    let loaded = load::load(env.root, &brief_id, env.context);
    if let Some(brief) = &loaded.brief {
        let hash = brief.hash()?;
        let staged = view.packets.iter().any(|p| {
            p.kind == PacketKind::Phase
                && p.link == link.id
                && p.through == link.last()
                && p.brief_hash == hash
        });
        if staged {
            return Ok(());
        }
    }
    let g1 = G1 {
        root: env.root,
        runner: env.runner,
        ids: env.ids,
        context: env.context,
        keep: BTreeSet::new(),
    };
    let mut result = g1.review(&brief_id, &link.id)?.result;
    env.fail("review.g1")?;
    recorded_provenance(env, &mut result)?;
    stage(env, &record, result)
}

/// Gives each replayed layer of `result` the provenance its verdict record holds, so a packet
/// staged after a stop shows what the uninterrupted run showed (FS-BRIEF-42, FS-GATE-21).
fn recorded_provenance(
    env: &Env<'_>,
    result: &mut crate::gate::GateResult,
) -> Result<(), InterviewError> {
    let Some(record) =
        records::read_verdict(env.root, Gate::G1, &result.subject, &result.subject_hash)?
    else {
        return Ok(());
    };
    let Some(stored) = record.results.get(&records::mode_key(Some(Mode::Review))) else {
        return Ok(());
    };
    for layer in &mut result.layers {
        if layer.provenance == Some(Provenance::Replayed)
            && let Some(before) = stored.layer(&layer.name)
        {
            layer.provenance = before.provenance;
        }
    }
    Ok(())
}

/// Stages the phase packet of the open link as it stands, with G1's result.
fn stage(
    env: &Env<'_>,
    record: &crate::flow::FlowRecord,
    result: crate::gate::GateResult,
) -> Result<(), InterviewError> {
    let view = View::load(env.root, record)?;
    let Some(link) = view.open() else {
        return Ok(());
    };
    let loaded = load::load(env.root, &record.brief, env.context);
    let Some(brief) = loaded.brief else {
        return Err(InterviewError::Record(Box::new(
            loaded
                .diagnostics
                .into_iter()
                .next()
                .unwrap_or_else(|| Diagnostic::error(load::UNREADABLE)),
        )));
    };
    // The last packet shown before this one: a packet staged on the link as it stands is this one,
    // staged again after a stop (FS-BRIEF-42).
    let previous = view
        .packets
        .iter()
        .rfind(|p| p.kind == PacketKind::Phase && !(p.link == link.id && p.through == link.last()))
        .map(|p| shown_brief(env, &record.id, &p.hash))
        .transpose()?;
    let frozen = Frozen {
        cited: BTreeSet::new(),
        flow_links: view.flow_links().map(|l| l.id.clone()).collect(),
    };
    let changes = previous.map(|from| diff(&from, &brief, &frozen));
    let packet = PhasePacket::build(phase_of(link), record.id, link, &brief, result, changes)?;
    packet.stage(env.root)?;
    env.fail("review.packet")?;
    Ok(())
}

/// The brief a staged phase packet showed.
fn shown_brief(
    env: &Env<'_>,
    flow: &RecordId,
    hash: &sherpa_base::Hash,
) -> Result<Brief, InterviewError> {
    let path = format!("{}/{}.json", packets_dir(flow), hash.short(64));
    let bad = |reason: String| {
        InterviewError::Record(Box::new(
            Diagnostic::error(load::UNREADABLE)
                .at(path.clone(), None)
                .with("reason", reason),
        ))
    };
    let text = std::fs::read_to_string(env.root.join(&path)).map_err(|e| bad(e.to_string()))?;
    let value: Value = serde_json::from_str(&text).map_err(|e| bad(e.to_string()))?;
    serde_json::from_value(value.get("brief").cloned().unwrap_or(Value::Null))
        .map_err(|e| bad(e.to_string()))
}

/// Calls the writer until a merge holds, or asks a person at the bound (then `None`).
#[expect(
    clippy::too_many_lines,
    reason = "the writer or merge step with its bounded retries, in order"
)]
pub(crate) fn write_brief(
    env: &Env<'_>,
    view: &View,
    link: &Link,
    current: Option<&Brief>,
    n: u32,
    first: bool,
    check: Option<&BriefCheck<'_>>,
) -> Result<Option<Brief>, InterviewError> {
    let base = if first {
        format!("brief.write:{}:{n}", link.id)
    } else {
        format!("brief.merge:{}:{n}", link.id)
    };
    let bound = env.settings.brief_writer_attempts;
    let start = super::rounds_answered(&view.record, &base) * bound + 1;
    let links: Vec<Link> = view
        .links
        .iter()
        .filter(|l| l.id.n <= link.id.n)
        .cloned()
        .collect();
    let mut inputs = Vec::new();
    if let Some(brief) = current {
        inputs.push(Block::Text {
            text: "The brief as it is:".into(),
        });
        inputs.push(prompt::brief_block(brief)?);
    }
    inputs.push(Block::Text {
        text: format!(
            "The link {} to write the brief from, through turn {n}:",
            link.id
        ),
    });
    inputs.push(prompt::link_block(&through_turn(link, n)));
    let rules = prompt::rule_blocks(env.root);
    if !rules.is_empty() {
        inputs.push(Block::Text {
            text: "The team's rules:".into(),
        });
        inputs.extend(rules);
    }
    let accepted = accepted_proposals(env, view, link)?;
    let mut reasons: Vec<String> = Vec::new();
    for k in start..start + bound {
        let mut blocks = inputs.clone();
        blocks.push(Block::Text {
            text: if first {
                "Write the brief: its title, summary, terms and every functional section.".into()
            } else {
                "Return only what this link adds, changes or withdraws.".into()
            },
        });
        if !reasons.is_empty() {
            blocks.push(Block::Text {
                text: prompt::reasons_text(&reasons),
            });
        }
        let ask = Ask {
            label: prompt::label(&format!("{base}:{k}"))?,
            role: Role::Interviewer,
            system: prompt::system(if first {
                "brief-writer.md"
            } else {
                "brief-delta-writer.md"
            }),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks,
            }],
            tools: Vec::new(),
            schema: Some(prompt::writer_schema(first)),
        };
        let ctx = Context {
            gate: None,
            phase: Some(phase_name(link)),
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
        let result = parse(&output, &link.id, current, &accepted).and_then(|(delta, head)| {
            let skeleton;
            let onto = match (current, head) {
                (Some(b), _) => b,
                (None, Some((title, summary))) => {
                    skeleton = Brief {
                        sherpa: Format::V1,
                        record: BriefRecord::Marker,
                        id: view.record.brief.clone(),
                        title,
                        chain: Vec::new(),
                        domain: Domain {
                            summary,
                            terms: Vec::new(),
                        },
                        results: Vec::new(),
                        guardrails: Vec::new(),
                        out_of_scope: Vec::new(),
                        non_functional: Vec::new(),
                        architecture: Vec::new(),
                        open_questions: Vec::new(),
                        withdrawn: Vec::new(),
                    };
                    &skeleton
                }
                (None, None) => {
                    return Err(vec![
                        Diagnostic::error(SHAPE).with("missing", "title, summary"),
                    ]);
                }
            };
            merge(onto, &links, &link.id, &delta, env.context)
        });
        let result = result.and_then(|brief| {
            let found = match (check, current) {
                (Some(check), Some(before)) => check(before, &brief),
                _ => Vec::new(),
            };
            if found.is_empty() {
                Ok(brief)
            } else {
                Err(found)
            }
        });
        match result {
            Ok(brief) => return Ok(Some(brief)),
            Err(found) => reasons = found.iter().map(prompt::reason).collect(),
        }
    }
    super::ask_person(
        env,
        &view.record,
        link,
        &base,
        "briefWriterAttempts",
        bound,
        &reasons,
    )?;
    Ok(None)
}

/// A program check of a merge's result against the brief before it: its diagnostics go back to
/// the writer as an attempt's reasons (06 FS-WRITE-07).
pub(crate) type BriefCheck<'a> = dyn Fn(&Brief, &Brief) -> Vec<Diagnostic> + 'a;

fn phase_name(link: &Link) -> String {
    if link.kind == LinkKind::Clarify {
        return "ir".into();
    }
    match phase_of(link) {
        sherpa_brief::Phase::Functional => "functional".into(),
        sherpa_brief::Phase::Architecture => "architecture".into(),
    }
}

/// `link` with its turns through `n`.
fn through_turn(link: &Link, n: u32) -> Link {
    let mut out = link.clone();
    out.turns.retain(|t| t.n <= n);
    out
}

/// A proposal accepted in a turn, with its topic and the kind of the option taken.
type Chosen = (ProposalId, sherpa_brief::Topic, sherpa_brief::OptionKind);

/// The brief's name and summary, as the first writer gave them.
type Named = (String, String);

/// The proposals accepted or changed to a listed option in `link`, by the turn that settled them:
/// what the merge marks on an `A-n` entry that cites that turn (FS-BRIEF-37).
fn accepted_proposals(
    env: &Env<'_>,
    view: &View,
    link: &Link,
) -> Result<BTreeMap<u32, Vec<Chosen>>, InterviewError> {
    let mut out: BTreeMap<u32, Vec<_>> = BTreeMap::new();
    let packets: Vec<ProposalsPacket> = view
        .packets
        .iter()
        .filter(|p| p.kind == PacketKind::Proposals && p.link == link.id)
        .map(|p| propose::read_packet(env.root, &view.record.id, &p.hash))
        .collect::<Result<_, _>>()?;
    let find = |packet: &sherpa_base::Hash, id: ProposalId| {
        packets
            .iter()
            .find(|p| p.hash().ok().as_ref() == Some(packet))
            .and_then(|p| p.proposals.iter().find(|m| m.proposal.id == id))
            .map(|m| m.proposal.clone())
    };
    let mut last_packet = None;
    for turn in &link.turns {
        match &turn.body {
            TurnBody::Accept(a) => {
                last_packet = Some(a.packet);
                for id in &a.accepts {
                    if let Some(p) = find(&a.packet, *id) {
                        out.entry(turn.n)
                            .or_default()
                            .push((p.id, p.topic, p.proposed));
                    }
                }
            }
            TurnBody::Change(c) => {
                if let (Some(kind), Some(packet)) = (c.option, last_packet)
                    && let Some(p) = find(&packet, c.proposal)
                {
                    out.entry(turn.n).or_default().push((p.id, p.topic, kind));
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

type Accepted = BTreeMap<u32, Vec<(ProposalId, sherpa_brief::Topic, sherpa_brief::OptionKind)>>;

/// The writer's answer as a delta, and the brief writer's title and summary.
fn parse(
    output: &Value,
    link: &LinkId,
    current: Option<&Brief>,
    accepted: &Accepted,
) -> Result<(Delta, Option<Named>), Vec<Diagnostic>> {
    let mut delta = Delta::default();
    let mut found = Vec::new();
    for section in Section::ALL {
        let items = output
            .get(section.key())
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (i, item) in items.into_iter().enumerate() {
            let pointer = format!("/{}/{i}", section.key());
            match entry(section, item, link) {
                Ok((mut e, new)) => {
                    if let Entry::Architecture(a) = &mut e {
                        mark_proposal(a, accepted, current);
                    }
                    if new {
                        delta.new.push(e);
                    } else {
                        delta.changed.push(e);
                    }
                }
                Err(reason) => found.push(
                    Diagnostic::error(SHAPE)
                        .pointer(pointer)
                        .with("reason", reason),
                ),
            }
        }
    }
    if let Some(terms) = output.get("terms").and_then(Value::as_array) {
        for (i, t) in terms.iter().enumerate() {
            match serde_json::from_value::<Term>(t.clone()) {
                Ok(term) => delta.terms.push(term),
                Err(e) => found.push(
                    Diagnostic::error(SHAPE)
                        .pointer(format!("/terms/{i}"))
                        .with("reason", e.to_string()),
                ),
            }
        }
    }
    if let Some(list) = output.get("withdraw").and_then(Value::as_array) {
        for (i, w) in list.iter().enumerate() {
            let id = w
                .get("id")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<EntryId>().ok());
            let turns: Option<Vec<u32>> = w
                .get("turns")
                .and_then(|t| serde_json::from_value(t.clone()).ok());
            match (id, turns) {
                (Some(id), Some(turns)) => delta.withdraw.push(Withdrawal { id, turns }),
                _ => found.push(Diagnostic::error(SHAPE).pointer(format!("/withdraw/{i}"))),
            }
        }
    }
    if !found.is_empty() {
        return Err(found);
    }
    let head = match (
        output.get("title").and_then(Value::as_str),
        output.get("summary").and_then(Value::as_str),
    ) {
        (Some(t), Some(s)) => Some((t.to_owned(), s.to_owned())),
        _ => None,
    };
    Ok((delta, head))
}

/// One returned entry of `section`: the entry and whether it is new.
fn entry(section: Section, item: Value, link: &LinkId) -> Result<(Entry, bool), String> {
    let Value::Object(mut map) = item else {
        return Err("not an object".into());
    };
    let given = map
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let new = given == "new";
    let id = if new {
        EntryId::new(section, 1)
    } else {
        given
            .parse::<EntryId>()
            .ok()
            .filter(|id| id.section == section)
            .ok_or_else(|| format!("`{given}` is not an ID of {}", section.key()))?
    };
    // The engine owns the ID, the provenance and the proposal reference (FS-BRIEF-37).
    map.remove("proposal");
    map.insert("id".into(), Value::String(id.to_string()));
    map.insert("added".into(), Value::String(link.to_string()));
    map.insert("link".into(), Value::String(link.to_string()));
    let value = Value::Object(map);
    let e = |r: serde_json::Error| r.to_string();
    let entry = match section {
        Section::Results => Entry::Result(serde_json::from_value(value).map_err(e)?),
        Section::Guardrails => Entry::Guardrail(serde_json::from_value(value).map_err(e)?),
        Section::OutOfScope => Entry::OutOfScope(serde_json::from_value(value).map_err(e)?),
        Section::NonFunctional => Entry::NonFunctional(serde_json::from_value(value).map_err(e)?),
        Section::Architecture => Entry::Architecture(serde_json::from_value(value).map_err(e)?),
        Section::OpenQuestions => Entry::OpenQuestion(serde_json::from_value(value).map_err(e)?),
    };
    Ok((entry, new))
}

/// Sets the proposal an architecture entry was accepted from: the proposal of its topic settled
/// by a turn it cites; an entry citing none keeps the reference it had.
fn mark_proposal(entry: &mut ArchitectureEntry, accepted: &Accepted, current: Option<&Brief>) {
    let found = entry
        .turns
        .iter()
        .filter_map(|n| accepted.get(n))
        .flatten()
        .find(|(_, topic, _)| *topic == entry.topic)
        .map(|(id, _, kind)| ProposalRef {
            id: *id,
            kind: *kind,
        });
    entry.proposal = found.or_else(|| {
        current
            .and_then(|b| b.architecture.iter().find(|a| a.id == entry.id))
            .and_then(|a| a.proposal)
    });
}
