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
    /// The answer's turn, in the link the question was asked in; none for a question of the flow
    /// answered by `finding.decide` (FS-GATE-14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<u32>,
    /// The option chosen, when one was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chose: Option<String>,
    /// The element hash the answer was given on.
    pub element_hash: Hash,
    /// The answer's reason, in the person's words (FS-GATE-14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Who answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// The answer's record ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RecordId>,
}

/// The reviser's side of a finding it was handed (FS-GATE-11): its last answer and evidence.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviserSide {
    /// `patch`, `reject` or `needs-intent`, or `none` when it did not answer the finding.
    pub answer: String,
    /// The quote of a `reject`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
}

/// One review G2 made of a draft version (FS-GATE-12).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    /// The draft's version.
    pub version: String,
    /// The draft hash reviewed.
    pub hash: Hash,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_zero(n: &u32) -> bool {
    *n == 0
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
    /// The flow it was asked of, for a question answered by `finding.decide` (G2, the evaluator).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<RecordId>,
    /// The clarify link a question about the brief only was routed to (FS-GATE-15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routed: Option<LinkId>,
    /// The question as a person reads it: its words, then its References block (FS-GATE-49).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// Reviser rounds spent on it since a person last answered it (FS-GATE-11).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rounds: u32,
    /// The reviser's last answer to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviser: Option<ReviserSide>,
    /// Whether a bound of the model-only loop turned it into a question (FS-GATE-11, FS-GATE-12).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub escalated: bool,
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
    /// G2's reviews of each draft version since the flow's last green light (FS-GATE-12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reviews: Vec<Review>,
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
            reviews: Vec::new(),
        }
    }

    /// The reviews counted for `version` (FS-GATE-12).
    #[must_use]
    pub fn reviews_of(&self, version: &str) -> u32 {
        let n = self.reviews.iter().filter(|r| r.version == version).count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// The entry of `key`, mutably.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Entry> {
        self.findings
            .iter_mut()
            .find(|e| e.finding.key.as_str() == key)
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
                } else if same && (e.asked.is_some() || e.flow.is_some()) {
                    State::Asked
                } else {
                    e.asked = None;
                    e.flow = None;
                    e.routed = None;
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
                    flow: None,
                    routed: None,
                    question: None,
                    rounds: 0,
                    reviser: None,
                    escalated: false,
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
                // A blocking finding the reviser worked on and that is no longer raised was fixed
                // (FS-GATE-11).
                _ if e.rounds > 0 && e.finding.severity == Severity::Blocking => State::Resolved,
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
                turn: Some(turn),
                chose,
                element_hash: e.element_hash,
                reason: None,
                author: None,
                id: None,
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

impl FindingsRecord {
    /// Records the answer `given` to the finding of `key`, asked of a flow (FS-GATE-14): it holds
    /// on the element hash it was given on, and a person's answer gives the model-only loop fresh
    /// counts (FS-GATE-11, FS-GATE-12).
    pub fn decide(&mut self, key: &str, given: Given) {
        if let Some(e) = self.get_mut(key) {
            if e.answers.last() != Some(&given) {
                e.answers.push(given);
            }
            if let Some(g) = e.answers.last() {
                e.state = answered_state(g);
            }
            e.rounds = 0;
            e.escalated = false;
            e.reviser = None;
        }
        self.reviews.clear();
    }
}

pub(crate) fn answered_state(given: &Given) -> State {
    // `no` to an evaluator or policy question asks for a change too (FS-GATE-38).
    // `describe` on a survivor hands the person's scenario to the reviser (08 FS-FLOW-24).
    if matches!(
        given.chose.as_deref(),
        Some(super::finding::CHANGE | "no" | super::g2::program::DESCRIBE)
    ) {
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
    /// What G2's programs found beside their diagnostics: the mutation counts, the proposals and
    /// the blind scenarios that ran (FS-GATE-30, FS-GATE-33), read by the evaluator and the
    /// policy (FS-GATE-37, FS-GATE-39).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<ProgramEvidence>,
    /// G3's program verdict on a code hash (FS-GATE-43).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<CodeVerdict>,
}

/// What G3's verdict on `<ir>@<target>` is bound to (FS-GATE-43): the code hash, the IR's frozen
/// version and data hash, and, once G3 passed at the apply, the green light and the staged packet.
/// It is the engine's record, not a person's.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeVerdict {
    /// The IR ID.
    pub ir: String,
    /// The target.
    pub target: String,
    /// The code hash (09 FS-GEN-15).
    pub code: Hash,
    /// The IR's frozen version.
    pub version: String,
    /// The frozen file's data hash.
    pub data_hash: Hash,
    /// The green light the apply ran under; none at staging.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub green_light: Option<RecordId>,
    /// The hash of the staged packet the green light named; none at staging.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packet: Option<Hash>,
    /// The tool commands that needed a second run (FS-GATE-23).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flakes: Vec<crate::generate::check::Flake>,
}

/// G2's program evidence on one draft hash.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramEvidence {
    /// Mutants killed.
    #[serde(default)]
    pub killed: u32,
    /// Mutants neither invalid nor equivalent.
    #[serde(default)]
    pub countable: u32,
    /// The surviving mutants, by ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub survivors: Vec<String>,
    /// The surviving mutants on an element this version changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
    /// The proposed scenarios, most useful first, with the survivors each kills (FS-SEM-56).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proposals: Vec<Proposed>,
    /// The survivors no proposal kills (FS-SEM-53).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unkilled: Vec<String>,
    /// Declarations of equivalence a walk refutes, each with the walk (FS-SEM-36, 08 FS-FLOW-25).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refuted: Vec<Refuted>,
    /// The blind scenarios that were valid and ran, by sample (FS-GATE-33).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blind: Vec<serde_json::Value>,
    /// The brief hash the run rested on: a new brief hash runs G2 again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<Hash>,
}

/// A declared mutant a walk tells apart (FS-SEM-36).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refuted {
    /// The mutant.
    pub mutant: String,
    /// The walk that tells it apart.
    pub walk: String,
}

/// One proposed scenario (FS-SEM-52).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposed {
    /// The scenario, as it would be added.
    pub scenario: serde_json::Value,
    /// The survivors it kills.
    pub kills: Vec<String>,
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

pub(crate) fn read_yaml<T: serde::de::DeserializeOwned>(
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

pub(crate) fn write_yaml<T: Serialize>(
    root: &Path,
    path: &str,
    value: &T,
) -> Result<(), GateError> {
    let text = sherpa_text::to_yaml(&serde_json::to_value(value)?)?;
    let full = root.join(path);
    if std::fs::read_to_string(&full).is_ok_and(|old| old == text) {
        return Ok(());
    }
    sherpa_store::write_atomic(&full, text.as_bytes())?;
    Ok(())
}

/// Reads the findings record of `gate` on `subject`, when there is one, as it counts
/// ([`crate::flow::seal::findings_counted`]).
///
/// # Errors
///
/// [`GateError::Record`] when it exists and does not read.
pub fn read_findings(
    root: &Path,
    gate: Gate,
    subject: &str,
) -> Result<Option<FindingsRecord>, GateError> {
    // 13 FS-REL-19: in a project that signs, a decision whose seal does not verify is not read.
    Ok(read_yaml(root, &findings_path(gate, subject))?
        .map(|r| crate::flow::seal::findings_counted(root, r)))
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

#[cfg(test)]
mod tests {
    use super::{Given, State, answered_state};

    fn given(chose: &str) -> Given {
        Given {
            turn: None,
            chose: Some(chose.to_owned()),
            element_hash: sherpa_base::Hash::of_bytes(b""),
            reason: Some("A scenario in the person's words.".to_owned()),
            author: None,
            id: None,
        }
    }

    // spec: FS-FLOW-24, FS-SEM-36
    #[test]
    fn a_described_scenario_goes_to_the_reviser() {
        assert_eq!(answered_state(&given("describe")), State::ToChange);
        assert_eq!(answered_state(&given("equivalent")), State::Kept);
    }
}
