//! The committed records of a gate: the findings record of a subject (FS-GATE-07, FS-GATE-14) and
//! the verdict records of its subject hashes (FS-GATE-20…22). Both are canonical YAML (FS-REC-05)
//! and hold no time.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, IdSource, RecordId, RecordKind, RuleId};
use sherpa_brief::LinkId;
use sherpa_model::Gate;

use super::finding::{Finding, Severity, State};
use super::judge::CheckEntry;
use super::result::{GateResult, Mode};
use super::{FINDINGS_DIR, GateError, VERDICTS_DIR};

/// A record that does not read as the record it should be.
pub const RECORD_UNREADABLE: RuleId = RuleId::new("record/unreadable");

/// The kind tag of a findings record.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindingsTag {
    /// `findings`.
    #[default]
    Findings,
}

/// The kind tag of a verdict record.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerdictTag {
    /// `verdict`.
    #[default]
    Verdict,
}

/// Where a question was asked: a turn of a link of the brief.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    /// The link.
    pub link: LinkId,
    /// The question's turn.
    pub turn: u32,
}

/// A person's answer to a finding's question.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Given {
    /// The answer's turn, in the link the question was asked in.
    pub turn: u32,
    /// The option chosen, when one was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chose: Option<String>,
    /// The element hash the answer was given on.
    pub element_hash: Hash,
}

/// One entry of a findings record.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// The record ID, drawn once (FS-REC-11).
    pub id: RecordId,
    /// Its title, in words (FS-REC-12).
    pub title: String,
    /// The finding as last raised.
    pub finding: Finding,
    /// Where it stands.
    pub state: State,
    /// The element hash it was last raised on.
    pub element_hash: Hash,
    /// Where its question was last asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Asked>,
    /// Its answers, oldest first: the history kept when it is asked again or gone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Given>,
}

impl Entry {
    /// The answer that holds: the last, when it was given on `element_hash` (FS-GATE-14).
    #[must_use]
    pub fn holding(&self, element_hash: Hash) -> Option<&Given> {
        self.answers
            .last()
            .filter(|a| a.element_hash == element_hash)
    }
}

/// The findings of a gate on a subject, `.sherpa/findings/<gate>-<subject>.yaml` (FS-GATE-07).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindingsRecord {
    /// The record kind.
    pub record: FindingsTag,
    /// The gate.
    pub gate: Gate,
    /// The subject.
    pub subject: String,
    /// The subject hash of the last run.
    pub subject_hash: Hash,
    /// One entry per key, in the order keys were first raised.
    pub findings: Vec<Entry>,
}

impl FindingsRecord {
    /// An empty record.
    #[must_use]
    pub fn new(gate: Gate, subject: &str, subject_hash: Hash) -> Self {
        Self {
            record: FindingsTag::Findings,
            gate,
            subject: subject.to_owned(),
            subject_hash,
            findings: Vec::new(),
        }
    }

    /// The entry of `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.findings.iter().find(|e| e.finding.key.as_str() == key)
    }

    /// Takes in the findings of a run on `subject_hash` (FS-GATE-07, FS-GATE-14). A key raised
    /// before keeps its record ID and history; its answer holds while its element hash is
    /// unchanged, so the finding is not asked again; once the element changes it is open again.
    /// A key raised for the first time draws an ID and is open. A key no longer raised is
    /// `resolved` when it had been answered `change`, `gone` otherwise. Sets each finding's ID,
    /// state and element hash.
    pub fn reconcile(
        &mut self,
        subject_hash: Hash,
        findings: &mut [&mut Finding],
        element_hash: &dyn Fn(&Finding) -> Hash,
        title: &dyn Fn(&Finding) -> String,
        ids: &dyn IdSource,
    ) {
        self.subject_hash = subject_hash;
        let raised: BTreeSet<String> = findings.iter().map(|f| f.key.to_string()).collect();
        for f in findings.iter_mut() {
            let hash = element_hash(f);
            let at = self.findings.iter().position(|e| e.finding.key == f.key);
            let entry = if let Some(i) = at {
                let e = &mut self.findings[i];
                let same = e.element_hash == hash;
                e.state = if let Some(given) = e.holding(hash) {
                    answered_state(given)
                } else if same && e.asked.is_some() {
                    State::Asked
                } else {
                    e.asked = None;
                    State::Open
                };
                e.element_hash = hash;
                e
            } else {
                self.findings.push(Entry {
                    id: RecordId::draw(RecordKind::Finding, ids),
                    title: String::new(),
                    finding: (**f).clone(),
                    state: State::Open,
                    element_hash: hash,
                    asked: None,
                    answers: Vec::new(),
                });
                let last = self.findings.len() - 1;
                &mut self.findings[last]
            };
            if f.severity == Severity::Blocking && entry.state == State::Kept {
                // A blocking finding still raised is not cleared by an answer.
                entry.state = State::Asked;
            }
            entry.finding = f.as_verdict();
            entry.title = title(f);
            f.id = Some(entry.id);
            f.state = Some(entry.state);
            f.element_hash = Some(hash);
        }
        for e in &mut self.findings {
            if raised.contains(e.finding.key.as_str()) {
                continue;
            }
            e.state = match (e.state, e.answers.last()) {
                (State::ToChange | State::Resolved, _) => State::Resolved,
                (_, Some(g)) if g.chose.as_deref() == Some(super::finding::CHANGE) => {
                    State::Resolved
                }
                _ => State::Gone,
            };
        }
    }

    /// Records that the finding of `key` was asked at `asked`.
    pub fn mark_asked(&mut self, key: &str, asked: Asked) {
        if let Some(e) = self
            .findings
            .iter_mut()
            .find(|e| e.finding.key.as_str() == key)
        {
            e.state = State::Asked;
            e.asked = Some(asked);
        }
    }

    /// Records an answer to the finding of `key`, given on its current element hash.
    pub fn answer(&mut self, key: &str, turn: u32, chose: Option<String>) {
        if let Some(e) = self
            .findings
            .iter_mut()
            .find(|e| e.finding.key.as_str() == key)
        {
            let given = Given {
                turn,
                chose,
                element_hash: e.element_hash,
            };
            if e.answers.last() != Some(&given) {
                e.answers.push(given);
            }
            if let Some(g) = e.answers.last() {
                e.state = answered_state(g);
            }
        }
    }
}

fn answered_state(given: &Given) -> State {
    if given.chose.as_deref() == Some(super::finding::CHANGE) {
        State::ToChange
    } else {
        State::Kept
    }
}

/// A verdict record, `.sherpa/verdicts/<gate>-<subject>-<hash12>.yaml` (FS-GATE-20).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerdictRecord {
    /// The record kind.
    pub record: VerdictTag,
    /// The gate.
    pub gate: Gate,
    /// The subject.
    pub subject: String,
    /// The subject hash.
    pub subject_hash: Hash,
    /// The result of each mode run on the hash (one for gates with no mode).
    pub results: BTreeMap<String, GateResult>,
    /// Whether G1's harmonise pass on this hash was clean (FS-GATE-28).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harmonise: Option<Clean>,
    /// The judge checks, in run order.
    #[serde(default)]
    pub checks: Vec<CheckEntry>,
    /// The reason an independence rule was relaxed (FS-MODEL-05, FS-MODEL-06).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub independence: Option<String>,
}

/// The outcome of a harmonise pass.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Clean {
    /// No blocking finding and no question.
    Clean,
    /// Something was found.
    NotClean,
}

/// The name of a mode's result in a verdict record.
#[must_use]
pub fn mode_key(mode: Option<Mode>) -> String {
    match mode {
        Some(Mode::Review) => "review".into(),
        Some(Mode::Harmonise) => "harmonise".into(),
        None => "run".into(),
    }
}

/// The project-relative path of the findings record of `gate` on `subject`.
#[must_use]
pub fn findings_path(gate: Gate, subject: &str) -> String {
    format!("{FINDINGS_DIR}/{}-{subject}.yaml", gate.as_str())
}

/// The project-relative path of the verdict record of `gate` on `subject` at `hash`.
#[must_use]
pub fn verdict_path(gate: Gate, subject: &str, hash: &Hash) -> String {
    format!(
        "{VERDICTS_DIR}/{}-{subject}-{}.yaml",
        gate.as_str(),
        hash.short(12)
    )
}

fn read_yaml<T: serde::de::DeserializeOwned>(
    root: &Path,
    path: &str,
) -> Result<Option<T>, GateError> {
    let Ok(text) = std::fs::read_to_string(root.join(path)) else {
        return Ok(None);
    };
    let source = sherpa_text::read(&text, path);
    let unreadable = || {
        GateError::Record(Box::new(
            Diagnostic::error(RECORD_UNREADABLE).at(path, None),
        ))
    };
    if !source.is_clean() {
        return Err(unreadable());
    }
    let json = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
    serde_json::from_value(json)
        .map(Some)
        .map_err(|_| unreadable())
}

fn write_yaml<T: Serialize>(root: &Path, path: &str, value: &T) -> Result<(), GateError> {
    let text = sherpa_text::to_yaml(&serde_json::to_value(value)?)?;
    let full = root.join(path);
    if std::fs::read_to_string(&full).is_ok_and(|old| old == text) {
        return Ok(());
    }
    sherpa_store::write_atomic(&full, text.as_bytes())?;
    Ok(())
}

/// Reads the findings record of `gate` on `subject`, when there is one.
///
/// # Errors
///
/// [`GateError::Record`] when it exists and does not read.
pub fn read_findings(
    root: &Path,
    gate: Gate,
    subject: &str,
) -> Result<Option<FindingsRecord>, GateError> {
    read_yaml(root, &findings_path(gate, subject))
}

/// Writes the findings record, unless its bytes are already those.
///
/// # Errors
///
/// [`GateError`] when it cannot be encoded or written.
pub fn write_findings(root: &Path, record: &FindingsRecord) -> Result<(), GateError> {
    write_yaml(root, &findings_path(record.gate, &record.subject), record)
}

/// Reads the verdict record of `gate` on `subject` at `hash`, when there is one.
///
/// # Errors
///
/// [`GateError::Record`] when it exists and does not read.
pub fn read_verdict(
    root: &Path,
    gate: Gate,
    subject: &str,
    hash: &Hash,
) -> Result<Option<VerdictRecord>, GateError> {
    read_yaml(root, &verdict_path(gate, subject, hash))
}

/// The verdict record files of `gate` on `subject`, by path.
#[must_use]
pub fn verdict_files(root: &Path, gate: Gate, subject: &str) -> Vec<PathBuf> {
    let prefix = format!("{}-{subject}-", gate.as_str());
    let Ok(dir) = std::fs::read_dir(root.join(VERDICTS_DIR)) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = dir
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix(&prefix))
                .and_then(|rest| rest.strip_suffix(".yaml"))
                .is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        })
        .collect();
    out.sort();
    out
}

/// Every verdict record of `gate` on `subject` that reads, in file order.
#[must_use]
pub fn verdicts(root: &Path, gate: Gate, subject: &str) -> Vec<VerdictRecord> {
    verdict_files(root, gate, subject)
        .iter()
        .filter_map(|p| {
            let rel = p.strip_prefix(root).ok()?.to_str()?.to_owned();
            read_yaml::<VerdictRecord>(root, &rel).ok().flatten()
        })
        .collect()
}

/// Writes `record` and removes every older verdict record of its gate and subject, unless it was
/// a clean harmonise pass (read by 06 FS-WRITE-09) or `keep` names its hash: a green light, a
/// frozen version or a program verdict (FS-GATE-22, Q-GATE-7).
///
/// # Errors
///
/// [`GateError`] when it cannot be written, or an older one cannot be removed.
pub fn write_verdict(
    root: &Path,
    record: &VerdictRecord,
    keep: &BTreeSet<Hash>,
) -> Result<(), GateError> {
    let path = verdict_path(record.gate, &record.subject, &record.subject_hash);
    write_yaml(root, &path, record)?;
    for file in verdict_files(root, record.gate, &record.subject) {
        if file == root.join(&path) {
            continue;
        }
        let Some(rel) = file
            .strip_prefix(root)
            .ok()
            .and_then(|p| p.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        let old = read_yaml::<VerdictRecord>(root, &rel).ok().flatten();
        let kept = old
            .as_ref()
            .is_some_and(|o| keep.contains(&o.subject_hash) || o.harmonise == Some(Clean::Clean));
        if !kept {
            std::fs::remove_file(&file).map_err(|e| {
                GateError::Store(sherpa_store::StoreError::Io {
                    action: "remove",
                    path: file.clone(),
                    source: e,
                })
            })?;
        }
    }
    Ok(())
}

/// Whether G1's harmonise pass on brief `brief` at `hash` was clean, from its committed verdict
/// record (FS-GATE-28; read by 06 FS-WRITE-09). A read.
#[must_use]
pub fn harmonise_clean(root: &Path, brief: &str, hash: &Hash) -> bool {
    read_verdict(root, Gate::G1, brief, hash)
        .ok()
        .flatten()
        .is_some_and(|r| r.subject_hash == *hash && r.harmonise == Some(Clean::Clean))
}

/// The check entry with verdict key `key` in any verdict record of `gate` on `subject`
/// (FS-GATE-21).
#[must_use]
pub fn find_check(records: &[VerdictRecord], key: &Hash) -> Option<CheckEntry> {
    records
        .iter()
        .rev()
        .flat_map(|r| r.checks.iter())
        .find(|c| c.key == *key)
        .cloned()
}
