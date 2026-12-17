//! The exception packet (FS-FLOW-48): what a code flow shows when it cannot go on by itself, in
//! words (why, what stays open, the choices), with the choices `continue`, `park` and `close`. It
//! is raised by structure (code of no feature or of several) or by a spent model-only bound (the
//! reader's reads, the scenario writer's attempts with nothing kept), never by a number of rounds
//! or questions.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, Hashed, RecordId, RuleId};

use crate::flow::FlowRecord;
use crate::gate::packet::packets_dir;
use crate::interview::{Env, InterviewError};

/// Why a code flow could not go on by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exception {
    /// Why, in words.
    pub reason: String,
    /// Whether a person decided `continue`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continued: bool,
}

/// The exception packet's object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionPacket {
    /// The flow.
    pub flow: RecordId,
    /// What the packet is: `exception`.
    pub packet: String,
    /// Why the flow cannot go on by itself.
    pub reason: String,
    /// What stays open, in words.
    pub open: Vec<String>,
}

impl Hashed for ExceptionPacket {
    const PURPOSE: &'static str = "exception-packet/1";
}

impl ExceptionPacket {
    /// Its text, in words.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::from("# The change cannot go on by itself\n\nWhy\n\n");
        let _ = writeln!(out, "{}\n", self.reason.trim());
        out.push_str("What stays open\n\n");
        for o in &self.open {
            let _ = writeln!(out, "- {o}");
        }
        out.push_str(
            "\nYour choices\n\n- continue: the flow goes on; with no draft of the specification, your change stays on this platform only if you keep it.\n- park: the flow keeps everything and waits until you resume it.\n- close: the flow ends, its drafts go back, and your files stay as they are.\n",
        );
        out
    }

    /// Its hash.
    ///
    /// # Errors
    ///
    /// When it has no canonical form.
    pub fn hash(&self) -> Result<Hash, InterviewError> {
        Ok(sherpa_base::hash_of(self)?)
    }

    fn path(&self, root: &Path, hash: &Hash, ext: &str) -> PathBuf {
        root.join(format!(
            "{}/{}.{ext}",
            packets_dir(&self.flow),
            hash.short(64)
        ))
    }

    /// Whether it is staged in the flow's packets.
    #[must_use]
    pub fn staged(&self, root: &Path) -> bool {
        self.hash()
            .is_ok_and(|h| self.path(root, &h, "json").exists())
    }

    /// Writes its object and text; writing it again changes nothing.
    ///
    /// # Errors
    ///
    /// A write error.
    pub fn stage(&self, root: &Path) -> Result<Hash, InterviewError> {
        let hash = self.hash()?;
        let json = serde_json::to_string_pretty(self).map_err(|e| {
            InterviewError::Record(Box::new(
                Diagnostic::error(RuleId::new("record/encode")).with("reason", e.to_string()),
            ))
        })? + "\n";
        for (ext, bytes) in [
            ("json", json.into_bytes()),
            ("md", self.text().into_bytes()),
        ] {
            let path = self.path(root, &hash, ext);
            if std::fs::read(&path).is_ok_and(|b| b == bytes) {
                continue;
            }
            sherpa_store::write_atomic(&path, &bytes)?;
        }
        Ok(hash)
    }
}

/// The exception packet of `record` as it stands.
#[must_use]
pub fn packet(record: &FlowRecord) -> ExceptionPacket {
    let mut open = Vec::new();
    if let Some(c) = &record.code {
        for p in c.files.keys() {
            open.push(format!("Your change of {p} on {}.", c.target));
        }
    }
    if !record.irs.is_empty() {
        open.push(format!(
            "The draft{} of {}.",
            if record.irs.len() == 1 { "" } else { "s" },
            record
                .irs
                .iter()
                .map(|h| h.ir.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    ExceptionPacket {
        flow: record.id,
        packet: "exception".to_owned(),
        reason: record
            .code
            .as_ref()
            .and_then(|c| c.exception.as_ref())
            .map_or_else(String::new, |e| e.reason.clone()),
        open,
    }
}

/// The step `exception`: stages the packet.
///
/// # Errors
///
/// A write error.
pub fn stage(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    packet(&record).stage(env.root)?;
    Ok(())
}

/// Raises the exception packet for a spent model-only bound (FS-FLOW-48).
///
/// # Errors
///
/// A write error.
pub fn raise(env: &Env<'_>, id: &RecordId, reason: String) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    if let Some(c) = record.code.as_mut() {
        c.exception = Some(Exception {
            reason,
            continued: false,
        });
    }
    crate::flow::write(env.root, &record)?;
    Ok(())
}
