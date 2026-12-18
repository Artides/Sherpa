//! The green light (FS-FLOW-31, FS-FLOW-33, FS-FLOW-66): the one approval a person gives per
//! attempt, on the green-light packet's hash, kept as one approval record
//! `.sherpa/approvals/GL-<uuid>.yaml`. The act only records; the apply is the next machine step.
//! An act cut after its approval record is finished when given again, never written twice.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId};
use sherpa_sign::{Act, ActKind, Author};

use super::packet::GreenLightPacket;
use super::{FlowRecord, OPEN_QUESTION};
use crate::interview::acts::Acted;
use crate::interview::status::Act as Allowed;
use crate::interview::{Env, InterviewError, NOT_WAITING, PACKET_UNSEEN};
use crate::release::g5::APPROVALS;

/// No identity names the person (13 FS-REL-16, exit 5).
pub const NO_AUTHOR: RuleId = sherpa_sign::NO_AUTHOR;

/// One IR version an approval names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    /// The IR file.
    pub ir: String,
    /// The version.
    pub version: String,
    /// Its content hash.
    pub hash: Hash,
}

/// A green light's approval record (FS-FLOW-31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    /// Its record ID, `GL-<uuid>`.
    pub id: RecordId,
    /// What a person reads beside the ID.
    pub title: String,
    /// The flow.
    pub flow: RecordId,
    /// The flow's title.
    pub flow_title: String,
    /// The attempt.
    pub attempt: u32,
    /// The packet's hash.
    pub packet: Hash,
    /// Each IR version with its content hash, in freeze order.
    pub irs: Vec<Named>,
    /// Each code hash, by `<ir>@<target>`.
    pub code: BTreeMap<String, Hash>,
    /// The targets.
    pub targets: Vec<String>,
    /// The confirmed brief's hash, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<Hash>,
    /// The act.
    pub act: Act,
}

/// The project-relative path of approval `id`.
#[must_use]
pub fn path(id: &RecordId) -> String {
    format!("{APPROVALS}/{id}.yaml")
}

/// Every green light's approval record of the project that reads, in ID order.
#[must_use]
pub fn all(root: &Path) -> Vec<Approval> {
    let Ok(dir) = std::fs::read_dir(root.join(APPROVALS)) else {
        return Vec::new();
    };
    let mut out: Vec<Approval> = dir
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            let yaml = Path::new(&name)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("yaml"));
            if !name.starts_with("GL-") || !yaml {
                return None;
            }
            let text = std::fs::read_to_string(e.path()).ok()?;
            let source = sherpa_text::read(&text, &name);
            let value = source.root.map(|n| n.to_json())?;
            serde_json::from_value(value).ok()
        })
        .collect();
    out.sort_by_key(|a| a.id);
    out
}

/// The approval record `id`, when it reads.
#[must_use]
pub fn read(root: &Path, id: &RecordId) -> Option<Approval> {
    all(root).into_iter().find(|a| a.id == *id)
}

fn refused(rule: RuleId) -> InterviewError {
    InterviewError::refused(Diagnostic::error(rule))
}

/// `flow.greenLight {id, packet}` (FS-FLOW-31): checks the packet (FS-FLOW-11), writes exactly
/// one approval record, then records the green light in the flow record.
///
/// # Errors
///
/// `flow/finished`, `flow/not-waiting`, `packet/open-question`, `packet/unseen`, `packet/stale`,
/// `act/no-author` (exit 5); a write error.
pub fn give(
    env: &Env<'_>,
    id: &RecordId,
    packet: &Hash,
    author: &str,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.greenLight {id}"))?;
    let record = env.record(id)?;
    if record.finished() {
        return Err(refused(super::FINISHED));
    }
    let Some(person) = Author::parse(author) else {
        return Err(refused(NO_AUTHOR));
    };
    let n = record.attempt_number();
    // FS-FLOW-66: a green light cut after its approval record is finished, never written twice.
    if let Some(a) = record.attempt()
        && a.n == n
        && a.green_light.is_none()
        && let Some(gl) = a.approval
        && a.packet.as_ref() == Some(packet)
        && read(env.root, &gl).is_some_and(|approval| {
            // 13 FS-REL-19: an approval record that does not verify is written anew.
            env.acts
                .is_none_or(|acts| super::seal::approval_counts(acts, id, &approval))
        })
    {
        record_given(env, id, gl)?;
        return Ok(Acted::Written);
    }
    if record
        .attempt()
        .is_some_and(|a| a.n == n && a.green_light.is_some())
    {
        if record.attempt().and_then(|a| a.packet.as_ref()) == Some(packet) {
            return Ok(Acted::Repeated);
        }
        return Err(refused(NOT_WAITING));
    }
    let st = super::drive::status(env.root, &record, env.settings)?;
    if !st.allows(Allowed::GreenLight) {
        // FS-FLOW-30: a staged packet whose flow then gained an open question.
        let open = st.waiting.as_ref().is_some_and(|w| !w.list.is_empty())
            || !super::drive::brief_questions(env.root, &record)?.is_empty();
        if record.staged.contains(packet) && open {
            return Err(InterviewError::refused(
                Diagnostic::error(OPEN_QUESTION).with("packet", packet.to_string()),
            ));
        }
        if record.staged.contains(packet) && st.next.is_some() {
            return Err(InterviewError::refused(
                Diagnostic::error(crate::gate::packet::PACKET_STALE)
                    .with("packet", packet.to_string()),
            ));
        }
        return Err(refused(NOT_WAITING));
    }
    let waiting = st.waiting.and_then(|w| w.packet);
    if !record.staged.contains(packet) {
        return Err(InterviewError::refused(
            Diagnostic::error(PACKET_UNSEEN).with("packet", packet.to_string()),
        ));
    }
    if waiting.as_ref() != Some(packet) {
        return Err(InterviewError::refused(
            Diagnostic::error(crate::gate::packet::PACKET_STALE).with("packet", packet.to_string()),
        ));
    }
    let Some(shown) = super::packet::read(env.root, id, packet) else {
        return Err(InterviewError::refused(
            Diagnostic::error(PACKET_UNSEEN).with("packet", packet.to_string()),
        ));
    };
    let Some(gl) = record.attempt().and_then(|a| a.approval) else {
        return Err(refused(NOT_WAITING));
    };
    let approval = approval_of(&record, gl, &shown, packet, &person, env);
    rewrite(env.root, &approval)?;
    env.fail("green.approval")?;
    record_given(env, id, gl)?;
    Ok(Acted::Written)
}

/// Writes approval record `approval` at its path: the green light's, or its act signed in place
/// (13 FS-REL-17, [`super::seal`]).
///
/// # Errors
///
/// `record/encode` when it has no YAML form; a write error.
pub fn rewrite(root: &Path, approval: &Approval) -> Result<(), InterviewError> {
    let encode = |reason: String| {
        InterviewError::Record(Box::new(
            Diagnostic::error(RuleId::new("record/encode")).with("reason", reason),
        ))
    };
    let value = serde_json::to_value(approval).map_err(|e| encode(e.to_string()))?;
    let text = sherpa_text::to_yaml(&value).map_err(|e| encode(e.to_string()))?;
    sherpa_store::write_atomic(&root.join(path(&approval.id)), text.as_bytes())?;
    Ok(())
}

fn approval_of(
    record: &FlowRecord,
    gl: RecordId,
    shown: &GreenLightPacket,
    packet: &Hash,
    person: &Author,
    env: &Env<'_>,
) -> Approval {
    Approval {
        id: gl,
        title: format!("Green light for {}", record.title),
        flow: record.id,
        flow_title: record.title.clone(),
        attempt: shown.attempt,
        packet: *packet,
        irs: shown
            .freezes
            .iter()
            .map(|f| Named {
                ir: f.ir.clone(),
                version: f.version.clone(),
                hash: f.hash,
            })
            .collect(),
        code: shown.code.clone(),
        targets: shown.targets.clone(),
        brief: shown.brief,
        act: Act::new(
            ActKind::GreenLight,
            &record.id.to_string(),
            *packet,
            person,
            env.clock.now(),
        ),
    }
}

fn record_given(env: &Env<'_>, id: &RecordId, gl: RecordId) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    if let Some(a) = record.attempts.last_mut() {
        a.green_light = Some(gl);
    }
    super::write(env.root, &record)?;
    Ok(())
}
