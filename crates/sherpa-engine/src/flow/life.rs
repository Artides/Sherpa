//! Park, resume, close, behind and rebase (FS-FLOW-53…57, FS-FLOW-59): what a person does with a
//! flow as a whole while it waits for them. Parking keeps everything and runs nothing; resuming
//! returns to the wait it was parked at; closing reverts the flow's drafts in one journaled apply.
//! A flow whose base moved is behind: the read reports it, `flow.rebase` takes the new base.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId};
use sherpa_ir::model::Status as IrStatus;
use sherpa_ir::ops::{By, Provenance, log_path, working_path};
use sherpa_ir::project::Snapshot;
use sherpa_store::Change;

use super::{FlowRecord, State};
use crate::interview::acts::Acted;
use crate::interview::status::Act;
use crate::interview::{Env, InterviewError, NOT_WAITING};

/// A flow whose apply has started cannot be closed (FS-FLOW-55, exit 5).
pub const APPLIED: RuleId = RuleId::new("flow/applied");
/// A choice `flow.decide` does not know (exit 2).
pub const CHOICE: RuleId = RuleId::new("flow/choice");

/// The choices of `flow.decide` (FS-FLOW-48, FS-FLOW-53, FS-FLOW-55).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Go on from the exception packet.
    Continue,
    /// Park the flow.
    Park,
    /// Close the flow.
    Close,
}

impl std::str::FromStr for Choice {
    type Err = InterviewError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "continue" => Ok(Self::Continue),
            "park" => Ok(Self::Park),
            "close" => Ok(Self::Close),
            _ => Err(InterviewError::Usage(Box::new(
                Diagnostic::error(CHOICE).with("choice", s.to_owned()),
            ))),
        }
    }
}

fn refused(rule: RuleId) -> InterviewError {
    InterviewError::refused(Diagnostic::error(rule))
}

/// `flow.decide {id, choice, packet?}` (FS-FLOW-48, FS-FLOW-53, FS-FLOW-55): `park` and `close`
/// while any wait for a person is open; `continue` on the exception packet.
///
/// # Errors
///
/// `flow/finished`, `flow/not-waiting`, `flow/applied`, `packet/stale` (exit 5); a write error.
pub fn decide(
    env: &Env<'_>,
    id: &RecordId,
    choice: Choice,
    packet: Option<&Hash>,
    author: &str,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.decide {id}"))?;
    let record = env.record(id)?;
    if record.finished() {
        if choice == Choice::Close && record.state == State::Closed {
            return Ok(Acted::Repeated);
        }
        return Err(refused(super::FINISHED));
    }
    if sherpa_sign::Author::parse(author).is_none() {
        return Err(refused(sherpa_sign::NO_AUTHOR));
    }
    if record.state == State::Parked {
        return match choice {
            Choice::Park => Ok(Acted::Repeated),
            Choice::Close => close(env, id, author),
            Choice::Continue => Err(refused(NOT_WAITING)),
        };
    }
    if record.applying()
        || record
            .attempts
            .iter()
            .any(|a| a.outcome == Some(super::Outcome::Applied))
    {
        return Err(refused(APPLIED));
    }
    let st = super::drive::status(env.root, &record, env.settings)?;
    let Some(w) = st.waiting.clone() else {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("act", "flow.decide"),
        ));
    };
    match choice {
        Choice::Park => {
            let mut record = record;
            record.state = State::Parked;
            record.parked = Some(w.why.clone());
            record.decided.push(super::Decided {
                choice: "park".to_owned(),
                author: author.to_owned(),
                at: env.clock.now(),
            });
            super::write(env.root, &record)?;
            Ok(Acted::Written)
        }
        Choice::Close => close(env, id, author),
        Choice::Continue => {
            if !w.acts.contains(&Act::DecideFlow) {
                return Err(InterviewError::refused(
                    Diagnostic::error(NOT_WAITING).with("act", "flow.decide"),
                ));
            }
            if packet.is_some_and(|p| w.packet.as_ref() != Some(p)) {
                return Err(refused(crate::gate::packet::PACKET_STALE));
            }
            super::code::continued(env, id, author)
        }
    }
}

/// `flow.resume {id}` (FS-FLOW-54): a parked flow returns to the wait it was parked at.
///
/// # Errors
///
/// `flow/finished`, `flow/not-waiting` (exit 5); a write error.
pub fn resume(env: &Env<'_>, id: &RecordId, author: &str) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.resume {id}"))?;
    let record = env.record(id)?;
    if record.finished() {
        return Err(refused(super::FINISHED));
    }
    if sherpa_sign::Author::parse(author).is_none() {
        return Err(refused(sherpa_sign::NO_AUTHOR));
    }
    if record.state != State::Parked {
        return if record.state == State::Open {
            Ok(Acted::Repeated)
        } else {
            Err(refused(NOT_WAITING))
        };
    }
    let mut record = record;
    record.state = State::Open;
    record.parked = None;
    super::write(env.root, &record)?;
    Ok(Acted::Written)
}

/// The data of the last frozen version of `ir`, if any.
fn frozen_data(snapshot: &Snapshot, ir: &str) -> Option<Value> {
    snapshot
        .frozen
        .get(ir)
        .and_then(|c| c.values().next_back())
        .map(|e| e.data.clone())
}

/// Closes flow `id` (FS-FLOW-55) in one journaled apply: every held draft back to its last frozen
/// version by a recorded operation, a draft never frozen removed with its log, the record closed.
fn close(env: &Env<'_>, id: &RecordId, author: &str) -> Result<Acted, InterviewError> {
    let record = env.record(id)?;
    let snapshot = Snapshot::read(env.root)?;
    let mut changes: Vec<Change> = Vec::new();
    let mut reverted = Vec::new();
    for ir in super::start::holds(env.root, &record) {
        let Some(entry) = snapshot.working.get(&ir) else {
            continue;
        };
        if entry.ir.header().status == IrStatus::Frozen {
            continue;
        }
        if let Some(frozen) = frozen_data(&snapshot, &ir) {
            let (line, text) = revert_line(env, id, &ir, &entry.data, &frozen)?;
            let mut log = std::fs::read(env.root.join(log_path(&ir))).unwrap_or_default();
            log.extend_from_slice(line.as_bytes());
            changes.push(Change::write(log_path(&ir), log));
            changes.push(Change::write(working_path(&ir), text.into_bytes()));
        } else {
            changes.push(Change::remove(working_path(&ir)));
            changes.push(Change::remove(log_path(&ir)));
        }
        reverted.push(ir);
    }
    let mut closed = record.clone();
    closed.state = State::Closed;
    closed.decided.push(super::Decided {
        choice: "close".to_owned(),
        author: author.to_owned(),
        at: env.clock.now(),
    });
    closed.parked = None;
    closed.running = None;
    closed.outcome = Some(if reverted.is_empty() {
        format!("Closed by {author}; nothing was changed.")
    } else {
        format!(
            "Closed by {author}; {} draft(s) went back to their last frozen version or were removed.",
            reverted.len()
        )
    });
    let mut all = vec![Change::write(
        super::record_path(id),
        sherpa_brief::write::to_text(&closed)?.into_bytes(),
    )];
    all.extend(changes);
    sherpa_store::apply::stage(env.root, &all)?;
    env.fail("close.journal")?;
    sherpa_store::apply::finish(env.root)?;
    super::stage::remove(env.root, id);
    Ok(Acted::Written)
}

/// The operation line that takes draft `ir` from `before` back to `frozen`, and the file's text.
fn revert_line(
    env: &Env<'_>,
    id: &RecordId,
    ir: &str,
    before: &Value,
    frozen: &Value,
) -> Result<(String, String), InterviewError> {
    let op = sherpa_ir::ops::Operation::between(
        Some(before),
        frozen,
        By::Revert,
        Provenance {
            run: Some(id.to_string()),
            at: Some(env.clock.now().to_string()),
            ..Provenance::default()
        },
    )?;
    let mut line = String::from_utf8(sherpa_base::to_canonical_bytes(&op)?).unwrap_or_default();
    line.push('\n');
    let text = sherpa_ir::ops::in_model_order(frozen)
        .and_then(|d| sherpa_text::to_yaml(&d).ok())
        .ok_or_else(|| {
            InterviewError::Record(Box::new(
                Diagnostic::error(RuleId::new("ir/emit")).with("ir", ir.to_owned()),
            ))
        })?;
    Ok((line, text))
}

/// Why a flow is behind (FS-FLOW-56): the frozen files of its base that moved, by ID; none when it
/// is not. A flow whose apply is done, and a closed flow, are never behind.
///
/// # Errors
///
/// [`InterviewError`] when the project does not read.
pub fn behind(root: &std::path::Path, record: &FlowRecord) -> Result<Vec<String>, InterviewError> {
    if record.finished() || record.base.frozen.is_empty() {
        return Ok(Vec::new());
    }
    let snapshot = Snapshot::read(root)?;
    let mut moved = Vec::new();
    for (key, hash) in &record.base.frozen {
        let Some((ir, version)) = key.rsplit_once('@') else {
            continue;
        };
        let latest = snapshot
            .frozen
            .get(ir)
            .and_then(|c| c.last_key_value())
            .map(|(v, e)| (v.to_string(), sherpa_ir::hash::content_hash(&e.data)));
        let same = matches!(&latest, Some((v, Ok(h))) if v == version && h == hash);
        if !same {
            moved.push(ir.to_owned());
        }
    }
    if record.params.branch
        && let Some(c) = &record.base.commit
        && super::start::head_commit(root).as_ref() != Some(c)
        && moved.is_empty()
    {
        moved.push("HEAD".to_owned());
    }
    Ok(moved)
}

/// `flow.rebase {id}` (FS-FLOW-57): the current frozen files become the base; each draft's
/// requirements move to the new versions by operations `by: rebase`; the confirmations of the
/// moved files and the staged packet no longer count.
///
/// # Errors
///
/// `flow/finished`, `flow/not-waiting` (exit 5); a write error.
pub fn rebase(env: &Env<'_>, id: &RecordId, author: &str) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.rebase {id}"))?;
    let record = env.record(id)?;
    if record.finished() {
        return Err(refused(super::FINISHED));
    }
    if sherpa_sign::Author::parse(author).is_none() {
        return Err(refused(sherpa_sign::NO_AUTHOR));
    }
    let moved = behind(env.root, &record)?;
    if moved.is_empty() {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("act", "flow.rebase"),
        ));
    }
    let snapshot = Snapshot::read(env.root)?;
    let latest: BTreeMap<String, String> = snapshot
        .frozen
        .iter()
        .filter_map(|(ir, c)| c.keys().next_back().map(|v| (ir.clone(), v.to_string())))
        .collect();
    let ctx = sherpa_ir::check::Context {
        root: Some(env.root.to_owned()),
        targets: env.context.targets.clone(),
        ..sherpa_ir::check::Context::default()
    };
    for ir in super::start::holds(env.root, &record) {
        let snapshot = Snapshot::read(env.root)?;
        let Some(entry) = snapshot.working.get(&ir) else {
            continue;
        };
        if entry.ir.header().status != IrStatus::Draft {
            continue;
        }
        let mut data = entry.data.clone();
        let mut changed = false;
        if let Some(reqs) = data.get_mut("requires").and_then(Value::as_array_mut) {
            for r in reqs {
                let Some(target) = r.get("ir").and_then(Value::as_str).map(str::to_owned) else {
                    continue;
                };
                if !moved.contains(&target) {
                    continue;
                }
                if let Some(v) = latest.get(&target) {
                    let range = format!("^{v}");
                    if r.get("version").and_then(Value::as_str) != Some(range.as_str()) {
                        r["version"] = json!(range);
                        changed = true;
                    }
                }
            }
        }
        if changed {
            let data = super::stage::repin(&snapshot, &ctx, &ir, data);
            sherpa_ir::ops::record(
                env.root,
                &ir,
                Some(&entry.data),
                &data,
                By::Rebase,
                Provenance {
                    run: Some(id.to_string()),
                    at: Some(env.clock.now().to_string()),
                    ..Provenance::default()
                },
            )?;
            env.fail("rebase.operation")?;
        }
    }
    let mut record = env.record(id)?;
    record.base = super::start::base_of(env.root)?;
    // The confirmations of the moved files and the staged packet no longer count.
    record.confirmations.retain(|c| !moved.contains(&c.ir));
    if let Some(a) = record.attempts.last_mut()
        && a.outcome.is_none()
        && a.green_light.is_none()
    {
        a.packet = None;
        a.inputs = None;
        a.approval = None;
    }
    super::write(env.root, &record)?;
    Ok(Acted::Written)
}
