//! Signed flow acts (13-targets-release.md FS-REL-15…21; readings of 2026-12-18 (M10)).
//!
//! In a project that signs, every act a person gives on a flow is sealed as it is given: the act
//! method's call, once the engine recorded the act, signs each entry of the flow record the act
//! added or changed (an answer, an intent, a confirmation, a decision on the flow) and the green
//! light's approval record. A seal is an [`Act`] whose `about` names the entry and whose `hash` is
//! the hash of the canonical JSON of what the person gave (FS-REL-16's fields), kept in the flow
//! record's `acts`. Every reader of the record (the driver, the acts, the status a client reads)
//! takes the record through [`counted`]: an entry with no seal that verifies counts as never
//! given, and what it allowed waits again (FS-REL-19). A project that does not sign writes no seal
//! and reads every entry.

use serde::Serialize;
use sherpa_base::{Diagnostic, Hash, Hashed, Timestamp, hash_of};
use sherpa_sign::{Act, ActKind};

use super::FlowRecord;
use crate::interview::InterviewError;

/// What signs and verifies a project's acts: the project's mode, the person's key and the trusted
/// approvers chain (13 FS-REL-17, FS-REL-19…21).
pub trait Acts {
    /// Whether the project signs (`signing: ssh`).
    fn signed(&self) -> bool;
    /// The act of `kind` about `about` on `hash`, signed, given by `author`.
    ///
    /// # Errors
    ///
    /// The refusal of the act: `signing/no-key`, `approvers/chain`, `approvers/untrusted`,
    /// `signing/invalid` (exit 5); `secret/value` (exit 2).
    fn give(
        &self,
        kind: ActKind,
        about: &str,
        hash: Hash,
        author: &str,
    ) -> Result<Act, InterviewError>;
    /// Whether a recorded act counts: its signature verifies under its namespace by a key of the
    /// trusted chain.
    fn counts(&self, act: &Act) -> bool;
    /// Whether the person can sign now (the key and the trusted chain), checked before an act
    /// writes anything.
    ///
    /// # Errors
    ///
    /// As [`Acts::give`].
    fn ready(&self) -> Result<(), InterviewError>;
    /// Whether `entry` was given by the act running now, before its seal: it counts within the
    /// act's own call.
    fn given_now(&self, _entry: &Entry) -> bool {
        false
    }
}

/// One person's entry of a flow record: what a seal names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    /// What it is about: `<flow>#<kind>:<key>`.
    pub about: String,
    /// The hash of what the person gave.
    pub hash: Hash,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Given<'a> {
    kind: &'a str,
    about: &'a str,
    text: &'a str,
    author: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<serde_json::Value>,
}

impl Hashed for Given<'_> {
    const PURPOSE: &'static str = "flow-act/1";
}

fn entry(
    record: &FlowRecord,
    kind: &str,
    key: &str,
    text: &str,
    author: &str,
    at: Option<Timestamp>,
    detail: Option<serde_json::Value>,
) -> Option<Entry> {
    let about = format!("{}#{kind}:{key}", record.id);
    let hash = hash_of(&Given {
        kind,
        about: &about,
        text,
        author,
        at,
        detail,
    })
    .ok()?;
    Some(Entry { about, hash })
}

/// Every entry of `record` a person gave, with the hash of what was given: the answers to the
/// flow's questions, the intents (text and neutrality; what the machine adds later is not the
/// person's), the confirmations and the decisions on the flow as a whole.
#[must_use]
pub fn entries(record: &FlowRecord) -> Vec<Entry> {
    let mut out = Vec::new();
    for q in &record.questions {
        if let Some(a) = &q.answer {
            let detail = a.rung.as_ref().and_then(|r| serde_json::to_value(r).ok());
            out.extend(entry(
                record,
                "answer",
                &q.id.to_string(),
                &a.text,
                &a.author,
                Some(a.at),
                detail,
            ));
        }
    }
    for i in &record.intents {
        out.extend(entry(
            record,
            "intent",
            &i.round.to_string(),
            &i.text,
            &i.author,
            Some(i.at),
            Some(serde_json::json!({"neutral": i.neutral})),
        ));
    }
    for c in &record.confirmations {
        out.extend(entry(
            record,
            "confirmation",
            &c.packet.to_string(),
            &c.what,
            &c.author,
            Some(c.at),
            Some(serde_json::json!({"ir": c.ir})),
        ));
    }
    for (n, d) in record.decided.iter().enumerate() {
        out.extend(entry(
            record,
            "decided",
            &(n + 1).to_string(),
            &d.choice,
            &d.author,
            Some(d.at),
            None,
        ));
    }
    out
}

/// The person's decisions on findings given for flow `record` (07 FS-GATE-14), in the findings
/// records of the project at `root`: one entry per decision act.
#[must_use]
pub fn decisions(root: &std::path::Path, record: &FlowRecord) -> Vec<Entry> {
    let Ok(dir) = std::fs::read_dir(root.join(crate::gate::FINDINGS_DIR)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = dir
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|n| {
            std::path::Path::new(n)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("yaml"))
        })
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let path = format!("{}/{name}", crate::gate::FINDINGS_DIR);
        let Ok(Some(findings)) =
            crate::gate::records::read_yaml::<crate::gate::records::FindingsRecord>(root, &path)
        else {
            continue;
        };
        for f in findings
            .findings
            .iter()
            .filter(|f| f.flow == Some(record.id))
        {
            out.extend(
                f.answers
                    .iter()
                    .filter_map(|g| decision_entry(record, f, g)),
            );
        }
    }
    out
}

#[derive(Serialize)]
struct TurnGiven<'a> {
    about: &'a str,
    turn: &'a sherpa_brief::model::Turn,
}

impl Hashed for TurnGiven<'_> {
    const PURPOSE: &'static str = "link-turn/1";
}

/// The person's turns of the links flow `record` opened (05 FS-BRIEF-02; reading of 2026-12-18
/// (M10)): a request, answer, review, ready, propose, accept, change or amendment, one entry per
/// turn, `<flow>#turn:<link>/<n>`, on the hash of the whole turn as written.
#[must_use]
pub fn turns(root: &std::path::Path, record: &FlowRecord) -> Vec<Entry> {
    let Ok(files) = sherpa_brief::load::link_files(root, &record.brief) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (id, kind) in files {
        let path = sherpa_brief::write::link_path(&id, kind);
        let Some(link) = std::fs::read_to_string(root.join(&path))
            .ok()
            .and_then(|t| sherpa_brief::load::read_link(&t, &path).value)
        else {
            continue;
        };
        if link.flow != record.id {
            continue;
        }
        for turn in link.turns.iter().filter(|t| t.is_person()) {
            let about = format!("{}#turn:{}/{}", record.id, link.id, turn.n);
            if let Ok(hash) = hash_of(&TurnGiven {
                about: &about,
                turn,
            }) {
                out.push(Entry { about, hash });
            }
        }
    }
    out
}

/// The entry of the person's decision `given` on finding `finding`, asked of flow `record`
/// (`finding.decide`); none for an answer given in a link turn, or one that names no act.
fn decision_entry(
    record: &FlowRecord,
    finding: &crate::gate::records::Entry,
    given: &crate::gate::records::Given,
) -> Option<Entry> {
    if given.turn.is_some() {
        return None;
    }
    let (Some(act), Some(author), Some(chose)) = (given.id, &given.author, &given.chose) else {
        return None;
    };
    entry(
        record,
        "decision",
        &act.to_string(),
        chose,
        author,
        None,
        Some(serde_json::json!({
            "finding": finding.finding.key.to_string(),
            "elementHash": given.element_hash,
            "reason": given.reason,
        })),
    )
}

/// Findings record `record` as the gates read it (07 FS-GATE-14, 13 FS-REL-19; reading of
/// 2026-12-18 (M10)): in a project that signs, a person's decision on a finding asked of a flow
/// counts only when the flow record holds its seal, of the same hash, and the seal verifies
/// against the project's approvers chain; any other is taken out, and the finding stands as it
/// stood before it (asked, else open). Whether the chain is trusted is checked at every act
/// ([`Acts::ready`]). An answer given in a link turn is the link's: it counts with its turn.
/// Unchanged when the project does not sign.
#[must_use]
pub fn findings_counted(
    root: &std::path::Path,
    mut record: crate::gate::records::FindingsRecord,
) -> crate::gate::records::FindingsRecord {
    if crate::release::config::ProjectConfig::read(root).signing != sherpa_sign::Mode::Ssh {
        return record;
    }
    let chain = sherpa_sign::approvers::Chain::read(root).ok().flatten();
    let mut flows: std::collections::BTreeMap<sherpa_base::RecordId, Option<FlowRecord>> =
        std::collections::BTreeMap::new();
    for f in &mut record.findings {
        let Some(id) = f.flow else { continue };
        let flow = flows
            .entry(id)
            .or_insert_with(|| super::read(root, &id).ok())
            .as_ref();
        let finding = f.clone();
        let before = f.answers.len();
        f.answers.retain(|g| {
            if g.turn.is_some() {
                return true;
            }
            let (Some(flow), Some(chain)) = (flow, chain.as_ref()) else {
                return false;
            };
            decision_entry(flow, &finding, g).is_some_and(|e| {
                flow.acts
                    .iter()
                    .rev()
                    .find(|a| a.about == e.about)
                    .is_some_and(|a| a.hash == e.hash && chain.verify(a).is_ok())
            })
        });
        if f.answers.len() != before {
            f.state = match f.answers.last() {
                Some(g) => crate::gate::records::answered_state(g),
                None if f.asked.is_some() => crate::gate::finding::State::Asked,
                None => crate::gate::finding::State::Open,
            };
        }
    }
    record
}

/// The entries of `record` that a seal of its `acts` names with the same hash and that verifies,
/// or that the act running now gave.
fn sealed(acts: &dyn Acts, record: &FlowRecord, all: Vec<Entry>) -> Vec<Entry> {
    all.into_iter()
        .filter(|e| {
            acts.given_now(e)
                || record
                    .acts
                    .iter()
                    .rev()
                    .find(|a| a.about == e.about)
                    .is_some_and(|a| a.hash == e.hash && acts.counts(a))
        })
        .collect()
}

/// The entry an approval record of `record` stands for: its green light on its packet.
fn approval_entry(flow: &sherpa_base::RecordId, approval: &super::green::Approval) -> Entry {
    Entry {
        about: format!("{flow}#approval:{}", approval.id),
        hash: approval.packet,
    }
}

/// What `record` holds before an act, to tell what the act gave: its entries and its approval
/// records.
#[must_use]
pub fn before(root: &std::path::Path, record: &FlowRecord) -> Vec<Entry> {
    let mut out = entries(record);
    out.extend(decisions(root, record));
    out.extend(turns(root, record));
    for a in &record.attempts {
        if let Some(approval) = a.approval.and_then(|gl| super::green::read(root, &gl)) {
            out.push(approval_entry(&record.id, &approval));
        }
    }
    out
}

/// Seals the entries of flow `id` at `root` that are not in `before` (what the record held before
/// the act): each is given as a signed act by `author` and kept in the record's `acts`; the green
/// light's approval records of the flow are signed in place. Nothing is written when the project
/// does not sign or the act added nothing.
///
/// # Errors
///
/// The refusal of the signature (FS-REL-17, FS-REL-20, FS-REL-21); a write error.
pub fn seal(
    root: &std::path::Path,
    acts: &dyn Acts,
    id: &sherpa_base::RecordId,
    before: &[Entry],
    author: &str,
) -> Result<(), InterviewError> {
    if !acts.signed() {
        return Ok(());
    }
    let Ok(mut record) = super::read(root, id) else {
        return Ok(());
    };
    let mut all = entries(&record);
    all.extend(decisions(root, &record));
    all.extend(turns(root, &record));
    let new: Vec<Entry> = all.into_iter().filter(|e| !before.contains(e)).collect();
    for e in &new {
        let act = acts.give(ActKind::Answer, &e.about, e.hash, author)?;
        record.acts.push(act);
    }
    if !new.is_empty() {
        super::write(root, &record)?;
    }
    for a in &record.attempts {
        let Some(gl) = a.approval else { continue };
        let Some(mut approval) = super::green::read(root, &gl) else {
            continue;
        };
        if approval.act.signature.is_some() {
            continue;
        }
        approval.act = acts.give(
            ActKind::GreenLight,
            &approval.act.about,
            approval.act.hash,
            &approval.act.author,
        )?;
        super::green::rewrite(root, &approval)?;
    }
    Ok(())
}

/// Flow `record` as it counts (FS-REL-19): in a project that signs, every entry with no seal that
/// verifies is taken out (an answer unanswered, an intent, confirmation or decision not given),
/// and an attempt whose approval record does not verify, or names another packet than the one it
/// was given on, has no green light. A person's link turn with no seal that verifies is listed in
/// `uncounted`: a link is append-only, so the turn cannot be given again, and the interview's view
/// refuses it ([`refuse_uncounted`]). Unchanged when the project does not sign.
#[must_use]
pub fn counted(root: &std::path::Path, acts: Option<&dyn Acts>, record: FlowRecord) -> FlowRecord {
    let Some(acts) = acts.filter(|a| a.signed()) else {
        return record;
    };
    let keep = sealed(acts, &record, entries(&record));
    let given = turns(root, &record);
    let kept_turns = sealed(acts, &record, given.clone());
    let mut out = record;
    out.uncounted = given
        .into_iter()
        .filter(|t| !kept_turns.contains(t))
        .map(|t| t.about)
        .collect();
    let id = out.id;
    let kept = |kind: &str, key: &str| {
        let about = format!("{id}#{kind}:{key}");
        keep.iter().any(|e| e.about == about)
    };
    for q in &mut out.questions {
        if q.answer.is_some() && !kept("answer", &q.id.to_string()) {
            q.answer = None;
        }
    }
    out.intents.retain(|i| kept("intent", &i.round.to_string()));
    out.confirmations
        .retain(|c| kept("confirmation", &c.packet.to_string()));
    let mut n = 0;
    out.decided.retain(|_| {
        n += 1;
        kept("decided", &n.to_string())
    });
    for a in &mut out.attempts {
        let Some(approval) = a.approval.and_then(|gl| super::green::read(root, &gl)) else {
            continue;
        };
        if !approval_counts(acts, &id, &approval) || a.packet.as_ref() != Some(&approval.packet) {
            // The green light waits again; the approval record is written anew when it is given.
            a.green_light = None;
        }
    }
    out
}

/// Whether approval record `approval` of flow `flow` counts (FS-REL-19): its act names its packet
/// and verifies, or was given by the act running now.
#[must_use]
pub fn approval_counts(
    acts: &dyn Acts,
    flow: &sherpa_base::RecordId,
    approval: &super::green::Approval,
) -> bool {
    if !acts.signed() {
        return true;
    }
    approval.act.hash == approval.packet
        && (acts.given_now(&approval_entry(flow, approval)) || acts.counts(&approval.act))
}

/// `signing/invalid` (exit 5) naming the first link turn of `record` that does not count, when
/// one does not (reading of 2026-12-18 (M10)).
///
/// # Errors
///
/// As said.
pub fn refuse_uncounted(record: &FlowRecord) -> Result<(), InterviewError> {
    match record.uncounted.first() {
        Some(about) => Err(invalid(about)),
        None => Ok(()),
    }
}

/// The refusal of an act whose signature does not count (`signing/invalid`, exit 5).
#[must_use]
pub fn invalid(about: &str) -> InterviewError {
    InterviewError::refused(Diagnostic::error(sherpa_sign::INVALID).with("about", about))
}

#[derive(Serialize)]
struct LogDecision<'a> {
    about: &'a str,
    decision: &'a sherpa_brief::model::Decision,
}

impl Hashed for LogDecision<'_> {
    const PURPOSE: &'static str = "brief-decision/1";
}

/// The entry of decision `d` of `brief`'s log taken outside a flow (`brief.answer`, 14
/// FS-PROTO-38): `<brief>#decision:<D-id>` on the hash of the whole decision as written; none
/// for a decision of a flow, which rests on the flow's sealed turns.
#[must_use]
pub fn log_entry(brief: &str, d: &sherpa_brief::model::Decision) -> Option<Entry> {
    if d.flow.is_some() {
        return None;
    }
    let about = format!("{brief}#decision:{}", d.id);
    let hash = hash_of(&LogDecision {
        about: &about,
        decision: d,
    })
    .ok()?;
    Some(Entry { about, hash })
}

/// The decisions of `log` taken outside a flow that do not count in the project at `root`
/// (13 FS-REL-19; reading of 2026-12-18 (M10)): in a project that signs, each with no seal in
/// the log's `acts` of the same hash that verifies against the project's approvers chain. None
/// when the project does not sign.
#[must_use]
pub fn uncounted_decisions(
    root: &std::path::Path,
    log: &sherpa_brief::model::DecisionLog,
) -> Vec<sherpa_base::RecordId> {
    if crate::release::config::ProjectConfig::read(root).signing != sherpa_sign::Mode::Ssh {
        return Vec::new();
    }
    let chain = sherpa_sign::approvers::Chain::read(root).ok().flatten();
    log.entries
        .iter()
        .filter(|d| {
            log_entry(&log.brief, d).is_some_and(|e| {
                !chain.as_ref().is_some_and(|chain| {
                    log.acts
                        .iter()
                        .rev()
                        .find(|a| a.about == e.about)
                        .is_some_and(|a| a.hash == e.hash && chain.verify(a).is_ok())
                })
            })
        })
        .map(|d| d.id)
        .collect()
}

/// Decision log `log` as its readers take it: without the decisions that do not count
/// ([`uncounted_decisions`]), so a question one closed is open again. The log is append-only:
/// its writers keep every decision and refuse to build on one that does not count.
#[must_use]
pub fn log_counted(
    root: &std::path::Path,
    mut log: sherpa_brief::model::DecisionLog,
) -> sherpa_brief::model::DecisionLog {
    let out = uncounted_decisions(root, &log);
    log.entries.retain(|d| !out.contains(&d.id));
    log
}
