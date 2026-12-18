//! The apply (FS-FLOW-32…35): after the green light only programs run. The attempt's staging copy
//! is reused when the project is still what it was made from, else staged again from the caches;
//! the tool layers of G3 and G4 run again on the bytes to be applied; when every program passes
//! and every IR version and code hash is the approval's, the files the copy changed are applied to
//! the project in one journaled apply, the flow record first. A program that fails, or an approval
//! that does not name what would be applied, ends the attempt with a `failure` question and
//! changes nothing but the flow record.

use std::collections::BTreeMap;

use sherpa_base::{Diagnostic, Hash, RecordId};
use sherpa_store::Change;

use super::stage::{self, Approved, Built, Failure, Moment};
use super::{FlowRecord, Outcome, State};
use crate::interview::{Env, InterviewError};

/// Finishes an apply a stopped process left journaled (01 FS-REC-17, FS-FLOW-65): every write of
/// a flow starts here.
///
/// # Errors
///
/// [`InterviewError`] when the journal cannot be finished.
pub fn settle(env: &Env<'_>, _id: &RecordId) -> Result<(), InterviewError> {
    sherpa_store::apply::finish(env.root)?;
    Ok(())
}

fn approved(env: &Env<'_>, record: &FlowRecord) -> Result<(RecordId, Approved), InterviewError> {
    let gl = record
        .attempt()
        .and_then(|a| a.green_light)
        .ok_or_else(|| InterviewError::refused(Diagnostic::error(crate::interview::NOT_WAITING)))?;
    let approval = super::green::read(env.root, &gl).ok_or_else(|| {
        InterviewError::Record(Box::new(
            Diagnostic::error(super::UNREADABLE).with("approval", gl.to_string()),
        ))
    })?;
    // 13 FS-REL-19: an approval whose signature does not verify applies nothing.
    if let Some(acts) = env.acts
        && !super::seal::approval_counts(acts, &record.id, &approval)
    {
        return Err(super::seal::invalid(&gl.to_string()));
    }
    Ok((
        gl,
        Approved {
            packet: approval.packet,
            irs: approval
                .irs
                .iter()
                .map(|n| (n.ir.clone(), n.hash))
                .collect(),
            code: approval.code,
        },
    ))
}

/// Whether the copy of `record` can be reused: it exists, its freezes name `gl`, and every file
/// it was made from is unchanged in the project.
fn reusable(env: &Env<'_>, record: &FlowRecord, gl: RecordId) -> bool {
    let Some(base) = stage::base(env.root, &record.id) else {
        return false;
    };
    base.green_light == Some(gl)
        && env.root.join(stage::copy_dir(&record.id)).is_dir()
        && base.files.iter().all(|(rel, hash)| {
            std::fs::read(env.root.join(rel)).is_ok_and(|b| Hash::of_bytes(&b) == *hash)
        })
}

/// The files the copy changed, against the base it was made from: new or changed files are
/// written, files of the base the copy no longer has are removed.
fn changes(env: &Env<'_>, record: &FlowRecord) -> Result<Vec<Change>, InterviewError> {
    let base = stage::base(env.root, &record.id).unwrap_or_default();
    let copy = env.root.join(stage::copy_dir(&record.id));
    let now = stage::files(&copy)?;
    let mut out = Vec::new();
    for (rel, path) in &now {
        let bytes = std::fs::read(path)?;
        if base.files.get(rel) != Some(&Hash::of_bytes(&bytes)) {
            out.push(Change::write(rel.clone(), bytes));
        }
    }
    for rel in base.files.keys() {
        if !now.contains_key(rel) {
            out.push(Change::remove(rel.clone()));
        }
    }
    Ok(out)
}

fn fail(env: &Env<'_>, id: &RecordId, failure: &Failure) -> Result<(), InterviewError> {
    stage::ask_failure(env, id, failure, true)?;
    stage::remove(env.root, id);
    Ok(())
}

/// The step `apply` (FS-FLOW-32).
///
/// # Errors
///
/// [`InterviewError`]: `packet/stale` when a draft is not what the green light names (07
/// FS-GATE-36), a cancellation (exit 4, nothing applied), a record that does not read or cannot
/// be written. A program's failure returns normally with the flow waiting on its question.
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let (gl, approved) = approved(env, &record)?;
    if reusable(env, &record, gl) {
        // 07 FS-GATE-36: the drafts must still be what the green light names.
        let snapshot = sherpa_ir::project::Snapshot::read(env.root)?;
        let held = stage::held(env.root, &record)?;
        for (ir, named) in approved.irs.iter().filter(|(ir, _)| held.contains(ir)) {
            let shown = snapshot
                .working
                .get(ir)
                .map(|e| sherpa_ir::hash::content_hash(&e.data))
                .transpose()?;
            if shown.as_ref() != Some(named) {
                return Err(InterviewError::refused(
                    Diagnostic::error(crate::gate::packet::PACKET_STALE).with("ir", ir.clone()),
                ));
            }
        }
    } else {
        // Staged again from the caches: no model call is paid twice (FS-FLOW-32).
        match stage::prepare(env, &record, gl, Some(&approved))? {
            Ok(_) => {}
            Err(Built::Failed(f)) => return fail(env, id, &f),
            Err(Built::Escalated(_) | Built::Ready(_) | Built::Asked) => {
                return fail(
                    env,
                    id,
                    &Failure {
                        what: "Code people own would be rewritten after the green light.".into(),
                        about: Vec::new(),
                        proposed: "hand",
                    },
                );
            }
        }
        if let Built::Failed(f) = stage::programs(env, &record, gl, Moment::Staging, None)? {
            return fail(env, id, &f);
        }
    }
    env.fail("apply.copy")?;
    let checked = match stage::programs(
        env,
        &record,
        gl,
        Moment::Apply {
            packet: approved.packet,
        },
        Some(&approved),
    )? {
        Built::Ready(c) => c,
        Built::Failed(f) => return fail(env, id, &f),
        Built::Escalated(_) | Built::Asked => return Ok(()),
    };
    // FS-FLOW-33: the approval authorizes only what it names.
    let mismatched: Vec<String> = approved
        .code
        .iter()
        .filter(|(k, h)| checked.code.get(*k) != Some(*h))
        .map(|(k, _)| k.clone())
        .chain(
            checked
                .code
                .keys()
                .filter(|k| !approved.code.contains_key(*k))
                .cloned(),
        )
        .collect();
    if !mismatched.is_empty() {
        let mut about = vec![super::APPROVAL_MISMATCH.to_string()];
        about.extend(mismatched);
        return fail(
            env,
            id,
            &Failure {
                what: "The code to be applied is not the code the green light named.".into(),
                about,
                proposed: "pack",
            },
        );
    }
    env.fail("apply.checked")?;
    let mut done = env.record(id)?;
    if let Some(a) = done.attempts.last_mut() {
        a.outcome = Some(Outcome::Applied);
        a.froze = approved_froze(env, &approved)?;
    }
    done.state = State::Done;
    done.outcome = Some(format!(
        "Applied: {} file(s) frozen and {} code part(s) generated.",
        approved.irs.len(),
        approved.code.len()
    ));
    let mut all = vec![Change::write(
        super::record_path(id),
        sherpa_brief::write::to_text(&done)?.into_bytes(),
    )];
    all.extend(changes(env, &record)?);
    sherpa_store::apply::stage(env.root, &all)?;
    env.fail("apply.journal")?;
    sherpa_store::apply::finish(env.root)?;
    stage::remove(env.root, id);
    Ok(())
}

fn approved_froze(env: &Env<'_>, approved: &Approved) -> Result<Vec<super::Froze>, InterviewError> {
    let snapshot = sherpa_ir::project::Snapshot::read(env.root)?;
    let mut by_ir: BTreeMap<&String, &Hash> = BTreeMap::new();
    by_ir.extend(approved.irs.iter());
    Ok(by_ir
        .into_iter()
        .map(|(ir, hash)| super::Froze {
            ir: ir.clone(),
            version: snapshot
                .working
                .get(ir)
                .map_or_else(String::new, |e| e.ir.header().version.to_string()),
            hash: *hash,
        })
        .collect())
}
