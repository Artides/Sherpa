//! `flow.acceptScenarios` (FS-FLOW-24, FS-FLOW-25): one act per file on its proposals packet,
//! taking proposed scenarios, declaring survivors equivalent, or asking for a change.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sherpa_base::{Diagnostic, Hash, RecordId};

use crate::gate::Gate;
use crate::gate::finding::{CHANGE, KEEP, State};
use crate::gate::g2::program::{self, PROPOSALS, SURVIVOR};
use crate::gate::mutants::{self, Declared};
use crate::gate::records::{self, Given, ProgramEvidence};
use crate::interview::acts::Acted;
use crate::interview::{Env, InterviewError, NOT_WAITING};
use crate::write::record::working_data;

/// The proposals the act takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accept {
    /// Every proposal of the packet.
    All,
    /// The proposals named, by their IDs; none is an empty list.
    These(Vec<String>),
}

/// The act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenariosAct {
    /// The file.
    pub ir: String,
    /// The hash of the packet the person read.
    pub packet: Hash,
    /// The proposals taken.
    pub accept: Accept,
    /// The ID and title a person gives a taken proposal, by the proposal's ID.
    pub names: BTreeMap<String, (String, String)>,
    /// The survivors declared equivalent, each with its reason.
    pub equivalent: BTreeMap<String, String>,
    /// The person's words when the specification itself must change.
    pub change: Option<String>,
    /// Who acts.
    pub author: String,
}

/// A file's proposals packet (FS-FLOW-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// Its hash, which the act names.
    pub hash: Hash,
    /// The mutation evidence it shows: the proposals in rank order, the unkilled survivors and
    /// the declarations a walk refuted.
    pub evidence: ProgramEvidence,
}

/// The packet waiting on `ir`, when G2 last asked for one on its current draft.
///
/// # Errors
///
/// [`InterviewError`] when a record does not read.
pub fn packet(root: &std::path::Path, ir: &str) -> Result<Option<Packet>, InterviewError> {
    let Some(data) = working_data(root, ir) else {
        return Ok(None);
    };
    let hash = sherpa_ir::hash::data_hash(&data)?;
    let Some(evidence) = records::read_verdict(root, Gate::G2, ir, &hash)?.and_then(|v| v.program)
    else {
        return Ok(None);
    };
    if evidence.proposals.is_empty() && evidence.unkilled.is_empty() && evidence.refuted.is_empty()
    {
        return Ok(None);
    }
    Ok(Some(Packet {
        hash: program::packet_hash(&evidence),
        evidence,
    }))
}

fn proposal_id(p: &Value) -> Option<&str> {
    p.get("id").and_then(Value::as_str)
}

fn option_error(what: &str, value: &str) -> InterviewError {
    InterviewError::Usage(Box::new(
        Diagnostic::error(super::OPTION).with(what, value.to_owned()),
    ))
}

/// Records the act on file `ir` of flow `id` (FS-FLOW-24, FS-FLOW-25): the taken proposals are
/// added in one operation `by: scenario`, the declarations written to `.sherpa/mutants/<ir>.yaml`,
/// and a change handed to the reviser; Verify runs again at the next step.
///
/// # Errors
///
/// `flow/empty-act` (exit 2) for an act that takes, declares and asks nothing; `flow/option`
/// (exit 2) for a proposal or survivor the packet does not hold; `mutant/reason` (exit 5) for a
/// declaration with no reason; `flow/not-waiting` (exit 5) when no packet with that hash waits on
/// the file; a write error.
pub fn accept_scenarios(
    env: &Env<'_>,
    id: &RecordId,
    act: &ScenariosAct,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.acceptScenarios {id}"))?;
    let taking = !matches!(&act.accept, Accept::These(v) if v.is_empty());
    let change = act
        .change
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if !taking && act.equivalent.is_empty() && change.is_none() {
        return Err(InterviewError::usage(super::EMPTY_ACT));
    }
    if sherpa_sign::Author::parse(&act.author).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(
            sherpa_sign::NO_AUTHOR,
        )));
    }
    if act.equivalent.values().any(|r| r.trim().is_empty()) {
        return Err(InterviewError::refused(Diagnostic::error(mutants::REASON)));
    }
    let record = env.record(id)?;
    if record.finished() {
        return Err(InterviewError::refused(Diagnostic::error(super::FINISHED)));
    }
    if !crate::write::verify::drafts(&record).contains(&act.ir)
        && !record.irs.iter().any(|h| h.ir == act.ir)
    {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("ir", act.ir.clone()),
        ));
    }
    let Some(packet) = packet(env.root, &act.ir)?.filter(|p| p.hash == act.packet) else {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING)
                .with("ir", act.ir.clone())
                .with("packet", act.packet.to_string()),
        ));
    };
    let proposals = &packet.evidence.proposals;
    let taken: Vec<(Value, Option<(String, String)>)> = match &act.accept {
        Accept::All => proposals.iter().map(|p| p.scenario.clone()).collect(),
        Accept::These(ids) => {
            let mut out = Vec::new();
            for wanted in ids {
                let Some(p) = proposals
                    .iter()
                    .find(|p| proposal_id(&p.scenario) == Some(wanted))
                else {
                    return Err(option_error("proposal", wanted));
                };
                out.push(p.scenario.clone());
            }
            out
        }
    }
    .into_iter()
    .map(|s| {
        let name = proposal_id(&s).and_then(|i| act.names.get(i)).cloned();
        (s, name)
    })
    .collect();
    for mutant in act.equivalent.keys() {
        if !packet.evidence.survivors.contains(mutant) {
            return Err(option_error("mutant", mutant));
        }
    }
    let version = working_data(env.root, &act.ir)
        .and_then(|d| d.get("version").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default();
    if !act.equivalent.is_empty() {
        let at = env.clock.now().to_string();
        mutants::declare(
            env.root,
            &act.ir,
            act.equivalent
                .iter()
                .map(|(mutant, reason)| Declared {
                    mutant: mutant.clone(),
                    version: version.clone(),
                    reason: reason.trim().to_owned(),
                    by: act.author.clone(),
                    at: at.clone(),
                    packet: packet.hash,
                })
                .collect(),
        )?;
    }
    env.fail("scenarios.declared")?;
    if !taken.is_empty() {
        crate::write::scenarios::accept(env, id, &act.ir, &taken)?;
    }
    settle_findings(env, act, change, !taken.is_empty())?;
    Ok(Acted::Written)
}

/// The packet's questions answered by the act: the group taken, kept, or sent to the reviser
/// with the person's words; each survivor declared equivalent answered so.
fn settle_findings(
    env: &Env<'_>,
    act: &ScenariosAct,
    change: Option<&str>,
    took: bool,
) -> Result<(), InterviewError> {
    let Some(mut findings) = records::read_findings(env.root, Gate::G2, &act.ir)? else {
        return Ok(());
    };
    let open: Vec<(String, Hash)> = findings
        .findings
        .iter()
        .filter(|e| matches!(e.state, State::Open | State::Asked))
        .filter(|e| matches!(e.finding.key.check(), PROPOSALS | SURVIVOR))
        .map(|e| (e.finding.key.to_string(), e.element_hash))
        .collect();
    for (key, element_hash) in open {
        let survivor = key.strip_prefix(SURVIVOR).and_then(|k| k.strip_prefix(':'));
        let (chose, reason) = match survivor {
            Some(m) => match (act.equivalent.get(m), change) {
                (Some(r), _) => (program::EQUIVALENT.to_owned(), Some(r.clone())),
                (None, Some(words)) => (CHANGE.to_owned(), Some(words.to_owned())),
                (None, None) => continue,
            },
            None => match change {
                Some(words) => (CHANGE.to_owned(), Some(words.to_owned())),
                None if took => (program::ADD.to_owned(), None),
                None => (
                    KEEP.to_owned(),
                    Some(
                        json!({"declared": act.equivalent.keys().collect::<Vec<_>>()}).to_string(),
                    ),
                ),
            },
        };
        findings.decide(
            &key,
            Given {
                turn: None,
                chose: Some(chose),
                element_hash,
                reason,
                author: Some(act.author.clone()),
                id: Some(RecordId::draw(sherpa_base::RecordKind::Act, env.ids)),
            },
        );
    }
    records::write_findings(env.root, &findings)?;
    Ok(())
}
