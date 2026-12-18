//! A backport's rounds (FS-FLOW-43): after an intent that is not neutral, the scenario writer
//! proposes scenarios; a program keeps only those that fail, or cannot run, on the last frozen
//! version and drops the rest, saying so. The first kept scenarios open the feature's next minor
//! version (FS-FLOW-14) and are added by a recorded operation; the round's scenarios packet then
//! waits for its confirmation (FS-FLOW-19), and the reviser makes the draft hold them.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::RecordId;
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_sem::scenarios::Prepared;

use super::{RungTried, cross};
use crate::flow::{Question, Source};
use crate::interview::{Env, InterviewError};

/// A scenario the writer proposed that a program dropped (FS-FLOW-43).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dropped {
    /// The round.
    pub round: u32,
    /// The scenario's ID as proposed.
    pub scenario: String,
    /// Why it was dropped.
    pub reason: String,
}

/// Whether `scenario` tells the intent apart from the last frozen version of `ir`: it fails, or
/// cannot run, on it.
#[must_use]
pub fn discriminates(root: &Path, snapshot: &Snapshot, ir: &str, scenario: &Value) -> bool {
    let Some(frozen) = snapshot.frozen.get(ir).and_then(|c| c.values().next_back()) else {
        return true;
    };
    let mut data = frozen.data.clone();
    let Some(o) = data.as_object_mut() else {
        return true;
    };
    o.insert("scenarios".into(), Value::Array(vec![scenario.clone()]));
    let Ok(text) = sherpa_text::to_yaml(&data) else {
        return true;
    };
    let loaded = sherpa_ir::load::load(&text, &frozen.path);
    let Some(file) = loaded.file else {
        return true;
    };
    if loaded
        .diagnostics
        .iter()
        .any(|d| d.severity == sherpa_base::Severity::Error)
    {
        return true;
    }
    let mut view = snapshot.clone();
    view.working.insert(
        ir.to_owned(),
        Entry {
            path: frozen.path.clone(),
            text,
            tree: loaded.tree,
            ir: file,
            data,
        },
    );
    let mut sink = Vec::new();
    let links = sherpa_ir::link::link(&view, &mut sink);
    let Some(entry) = view.working.get(ir) else {
        return true;
    };
    let prepared = Prepared::new(&view, &links, entry, Some(root));
    let prog = prepared.program();
    sherpa_sem::scenarios::run_all(&prog)
        .into_iter()
        .next()
        .is_none_or(|(_, r)| !r.passed())
}

/// The step `backport:<ir>:<round>`: the scenario writer in discriminating mode.
///
/// # Errors
///
/// [`InterviewError`] from the writer, the operation or the record.
pub fn run(env: &Env<'_>, id: &RecordId, ir: &str, round: u32) -> Result<(), InterviewError> {
    record_rungs(
        env,
        id,
        &[
            (
                "neutral",
                false,
                "Your intent changes what the app does, so the change is not neutral.",
            ),
            (
                "backport",
                true,
                "Your intent is taken back into the specification.",
            ),
        ],
    )?;
    crate::flow::spec::write_round(env, id, ir, round, true)
}

/// Records rungs tried, each once.
pub(crate) fn record_rungs(
    env: &Env<'_>,
    id: &RecordId,
    rungs: &[(&str, bool, &str)],
) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let Some(c) = record.code.as_mut() else {
        return Ok(());
    };
    let mut changed = false;
    for (rung, held, reason) in rungs {
        if c.rungs.iter().any(|r| r.rung == *rung) {
            continue;
        }
        c.rungs.push(RungTried {
            rung: (*rung).to_owned(),
            held: *held,
            reason: (*reason).to_owned(),
        });
        changed = true;
    }
    if changed {
        crate::flow::write(env.root, &record)?;
    }
    Ok(())
}

/// The step `open` of a code flow: the feature's next minor version; after an accepted
/// cross-platform proposal, the proposal becomes a change a person asked for on it (FS-FLOW-46).
///
/// # Errors
///
/// [`InterviewError`] from the bump or the record.
pub fn open(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<(), InterviewError> {
    crate::flow::spec::open(env, id, ir)?;
    let record = env.record(id)?;
    if !cross::accepted(&record) {
        return Ok(());
    }
    record_rungs(
        env,
        id,
        &[
            (
                "neutral",
                false,
                "The cross-platform proposal was accepted, so every platform changes.",
            ),
            (
                "backport",
                true,
                "The cross-platform proposal was accepted and is taken into the specification.",
            ),
        ],
    )?;
    let Some(q) = record
        .questions
        .iter()
        .rev()
        .find(|q| q.by == Source::CrossPlatform && q.step == "proposal")
        .cloned()
    else {
        return Ok(());
    };
    if upheld(env.root, id, ir, &q)? {
        return Ok(());
    }
    let proposal = record
        .code
        .as_ref()
        .and_then(|c| c.cross.as_ref())
        .and_then(|x| x.proposal.clone())
        .unwrap_or_default();
    let author = q
        .answer
        .as_ref()
        .map_or_else(String::new, |a| a.author.clone());
    crate::flow::acts::upheld_on(env, id, ir, &q.question, &proposal, &author)?;
    env.fail("open.proposal")?;
    Ok(())
}

/// Whether the accepted proposal is a change the reviser has not made yet: it goes to the
/// reviser before Verify reads the draft (FS-FLOW-46).
///
/// # Errors
///
/// A findings record that does not read.
pub fn proposal_pending(
    root: &Path,
    record: &crate::flow::FlowRecord,
    ir: &str,
) -> Result<bool, InterviewError> {
    proposal_entry(root, record, ir, true)
}

/// Whether the accepted proposal was made a change asked on the draft.
///
/// # Errors
///
/// A findings record that does not read.
pub fn proposal_upheld(
    root: &Path,
    record: &crate::flow::FlowRecord,
    ir: &str,
) -> Result<bool, InterviewError> {
    proposal_entry(root, record, ir, false)
}

fn proposal_entry(
    root: &Path,
    record: &crate::flow::FlowRecord,
    ir: &str,
    pending: bool,
) -> Result<bool, InterviewError> {
    let Some(q) = record
        .questions
        .iter()
        .rev()
        .find(|q| q.by == Source::CrossPlatform && q.step == "proposal")
    else {
        return Ok(false);
    };
    let found = crate::gate::records::read_findings(root, sherpa_model::Gate::G2, ir)?;
    Ok(found.is_some_and(|r| {
        r.findings.iter().any(|e| {
            e.flow == Some(record.id)
                && e.question.as_deref() == Some(q.question.as_str())
                && (!pending || (e.state == crate::gate::finding::State::ToChange && e.rounds == 0))
        })
    }))
}

fn upheld(root: &Path, id: &RecordId, ir: &str, q: &Question) -> Result<bool, InterviewError> {
    let found = crate::gate::records::read_findings(root, sherpa_model::Gate::G2, ir)?;
    Ok(found.is_some_and(|r| {
        r.findings
            .iter()
            .any(|e| e.flow == Some(*id) && e.question.as_deref() == Some(q.question.as_str()))
    }))
}
