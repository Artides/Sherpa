//! The phase packet (05 FS-BRIEF-24, 07 FS-GATE-48): an object built by program, identified by
//! its value hash, and its text rendered from the object alone. The topic map and the meter are
//! shown beside it, outside the hash, so time never makes a packet stale.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;
use sherpa_base::{Diagnostic, Hash, Hashed, RecordId, RuleId, hash_of};
use sherpa_brief::diff::{EntryDiff, State as DiffState};
use sherpa_brief::interview::{Meter, TopicMap, TopicState};
use sherpa_brief::{Brief, EntryId, Link, LinkId, Phase};

use super::finding::{Finding, Severity};
use super::language::LanguageRule;
use super::result::{GateResult, Status};
use super::{CHANGES_DIR, GateError};

/// A packet whose link has moved on since it was staged (FS-PRIN-09).
pub const PACKET_STALE: RuleId = RuleId::new("packet/stale");
/// Ready on a packet whose G1 result is not clear (FS-BRIEF-27).
pub const READY_NOT_PASSING: RuleId = RuleId::new("ready/not-passing");

/// The hashed object of a phase packet (FS-BRIEF-24).
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhasePacket {
    /// The phase.
    pub phase: Phase,
    /// The flow it belongs to.
    pub flow: RecordId,
    /// The link under review.
    pub link: LinkId,
    /// The link's last turn when the packet was staged.
    pub through: u32,
    /// The hash of the link's turns through `through`.
    pub link_hash: Hash,
    /// The brief's data.
    pub brief: Brief,
    /// The brief's hash.
    pub brief_hash: Hash,
    /// G1's result on the brief, with its questions.
    pub g1: GateResult,
    /// The brief's open questions.
    pub open_questions: Vec<EntryId>,
    /// From the flow's second packet on, the brief diff since the last packet shown (FS-BRIEF-41).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<Vec<EntryDiff>>,
}

impl Hashed for PhasePacket {
    const PURPOSE: &'static str = "packet/1";
}

/// What is shown beside a packet and is not in its hash.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
    /// The topic map of the phase.
    pub topic_map: TopicMap,
    /// The phase's meter.
    pub meter: Meter,
}

impl PhasePacket {
    /// The packet of `link` for `phase`, as it stands.
    ///
    /// # Errors
    ///
    /// [`GateError::Canonical`] when the brief or the link has no canonical form.
    pub fn build(
        phase: Phase,
        flow: RecordId,
        link: &Link,
        brief: &Brief,
        g1: GateResult,
        diff: Option<Vec<EntryDiff>>,
    ) -> Result<Self, GateError> {
        let through = link.last();
        Ok(Self {
            phase,
            flow,
            link: link.id.clone(),
            through,
            link_hash: link.hash_through(through)?,
            brief: brief.clone(),
            brief_hash: brief.hash()?,
            g1,
            open_questions: brief.open_questions.iter().map(|q| q.id).collect(),
            diff,
        })
    }

    /// The packet's hash (FS-GATE-48).
    ///
    /// # Errors
    ///
    /// [`GateError::Canonical`] when the object has no canonical form.
    pub fn hash(&self) -> Result<Hash, GateError> {
        Ok(hash_of(self)?)
    }

    /// Whether a turn was appended to the link after staging (FS-BRIEF-24).
    #[must_use]
    pub fn is_stale(&self, link: &Link) -> bool {
        link.id != self.link || link.last() != self.through
    }

    /// The packet's text, from the object alone: the body in words, then the References block
    /// with every identifier.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        let phase = match self.phase {
            Phase::Functional => "functional",
            Phase::Architecture => "architectural",
        };
        let _ = writeln!(out, "# The {phase} phase of \"{}\"\n", self.brief.title);
        out.push_str(&self.status_words());
        out.push('\n');
        let sections: [(&str, Vec<&str>); 6] = [
            (
                "What the app does",
                self.brief
                    .results
                    .iter()
                    .map(|e| e.statement.as_str())
                    .collect(),
            ),
            (
                "Limits",
                self.brief
                    .guardrails
                    .iter()
                    .map(|e| e.statement.as_str())
                    .collect(),
            ),
            (
                "What it does not do",
                self.brief
                    .out_of_scope
                    .iter()
                    .map(|e| e.statement.as_str())
                    .collect(),
            ),
            (
                "Qualities",
                self.brief
                    .non_functional
                    .iter()
                    .map(|e| e.statement.as_str())
                    .collect(),
            ),
            (
                "How it is built",
                self.brief
                    .architecture
                    .iter()
                    .map(|e| e.statement.as_str())
                    .collect(),
            ),
            (
                "Open questions",
                self.brief
                    .open_questions
                    .iter()
                    .map(|e| e.question.as_str())
                    .collect(),
            ),
        ];
        for (title, items) in sections {
            if items.is_empty() {
                continue;
            }
            let _ = writeln!(out, "\n## {title}\n");
            for item in items {
                let _ = writeln!(out, "- {}", one_line(item));
            }
        }
        if let Some(diff) = &self.diff {
            diff_text(&mut out, diff);
        }
        let questions: Vec<&Finding> = self.g1.findings().collect();
        if !questions.is_empty() {
            let _ = writeln!(out, "\n## What the review of the brief found\n");
            for f in &questions {
                let what = match f.severity {
                    Severity::Blocking => "must be settled",
                    Severity::Question => "asks you",
                };
                let _ = writeln!(out, "- {} ({what})", one_line(&f_title(f)));
            }
        }
        out.push_str("\nReferences\n\n");
        let _ = writeln!(out, "- flow: {}", self.flow);
        let _ = writeln!(out, "- link: {} through turn {}", self.link, self.through);
        let _ = writeln!(out, "- brief: {} {}", self.brief.id, self.brief_hash);
        for f in questions {
            let id = f.id.map_or_else(String::new, |i| i.to_string());
            let _ = writeln!(out, "- finding {} {id} about {}", f.key, f.about.join(", "));
        }
        if !self.open_questions.is_empty() {
            let ids: Vec<String> = self
                .open_questions
                .iter()
                .map(ToString::to_string)
                .collect();
            let _ = writeln!(out, "- open questions: {}", ids.join(", "));
        }
        out
    }

    fn status_words(&self) -> String {
        match self.g1.status {
            Status::Pass if self.g1.is_clear() => {
                "The review of the brief found nothing to settle.\n".into()
            }
            Status::Fail => "The review of the brief found something that must be settled before this phase is ready.\n".into(),
            Status::Waits | Status::Pass => {
                "The review of the brief asks you questions; answer them before this phase is ready.\n".into()
            }
            Status::NotRun => "The brief has not been reviewed yet.\n".into(),
        }
    }

    /// Checks the text with the language rule (FS-GATE-49).
    ///
    /// # Errors
    ///
    /// [`GateError::Language`] naming every offending fragment.
    pub fn check_language(&self, text: &str) -> Result<(), GateError> {
        let problems = LanguageRule::for_brief(&self.brief).check_text(text);
        if problems.is_empty() {
            Ok(())
        } else {
            Err(GateError::Language(problems))
        }
    }

    /// Stages the packet: checks its text and writes `<hash>.json` and `<hash>.md` under the
    /// flow's `packets/` folder (FS-GATE-48). Writing an already staged packet changes nothing.
    ///
    /// # Errors
    ///
    /// [`GateError::Language`] when the text fails the language rule (nothing is written), or a
    /// write error.
    pub fn stage(&self, root: &Path) -> Result<Staged, GateError> {
        let text = self.text();
        self.check_language(&text)?;
        let hash = self.hash()?;
        let dir = packets_dir(&self.flow);
        let name = hash.short(64);
        let json = serde_json::to_string_pretty(self)? + "\n";
        for (ext, bytes) in [("json", json.as_bytes()), ("md", text.as_bytes())] {
            let path = root.join(format!("{dir}/{name}.{ext}"));
            if std::fs::read(&path).is_ok_and(|b| b == bytes) {
                continue;
            }
            sherpa_store::write_atomic(&path, bytes)?;
        }
        Ok(Staged { hash, text })
    }

    /// Whether ready may be given on this packet (FS-BRIEF-25, FS-BRIEF-27): the link has not
    /// moved on, and G1's result has no blocking finding and no question without an answer. A
    /// brief's open question does not block ready.
    ///
    /// # Errors
    ///
    /// `packet/stale`, or `ready/not-passing` naming the findings that hold it.
    pub fn check_ready(&self, link: &Link) -> Result<(), Box<Diagnostic>> {
        if self.is_stale(link) {
            return Err(Box::new(
                Diagnostic::error(PACKET_STALE)
                    .with("link", link.id.to_string())
                    .with("through", self.through.to_string()),
            ));
        }
        let holding: Vec<String> = self
            .g1
            .layers
            .iter()
            .flat_map(|l| l.findings.iter())
            .filter(|f| f.severity == Severity::Blocking || f.is_open_question())
            .map(|f| f.key.to_string())
            .collect();
        if holding.is_empty() {
            Ok(())
        } else {
            Err(Box::new(
                Diagnostic::error(READY_NOT_PASSING).with("findings", holding.join(", ")),
            ))
        }
    }
}

/// A staged packet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Staged {
    /// Its hash.
    pub hash: Hash,
    /// Its text.
    pub text: String,
}

/// The project-relative folder of a flow's packets.
#[must_use]
pub fn packets_dir(flow: &RecordId) -> String {
    format!("{CHANGES_DIR}/{flow}/packets")
}

/// The text shown beside a packet: the topic map and the meter, outside its hash.
#[must_use]
pub fn shown_text(shown: &Shown) -> String {
    let mut out = String::from("Topics\n");
    for (topic, state) in &shown.topic_map {
        let state = match state {
            TopicState::Settled => "settled",
            TopicState::Open => "open",
            TopicState::Untouched => "not yet discussed",
        };
        let name = serde_json::to_value(topic)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
            .replace('-', " ");
        let _ = writeln!(out, "- {name}: {state}");
    }
    let m = &shown.meter;
    let _ = writeln!(
        out,
        "\n{} questions, {} answers, {} minutes",
        m.questions, m.answers, m.minutes
    );
    out
}

fn diff_text(out: &mut String, diff: &[EntryDiff]) {
    let changed: Vec<&EntryDiff> = diff
        .iter()
        .filter(|d| d.state != DiffState::Unchanged)
        .collect();
    let _ = writeln!(out, "\n## What changed since you last looked\n");
    if changed.is_empty() {
        out.push_str("- Nothing.\n");
    }
    for d in changed {
        let line = match (d.state, &d.old, &d.new) {
            (DiffState::Added, _, Some(new)) => format!("Added: {}", one_line(new)),
            (DiffState::Changed, Some(old), Some(new)) => {
                format!("Changed: {} (was: {})", one_line(new), one_line(old))
            }
            (DiffState::Withdrawn, Some(old), _) => {
                format!("Withdrawn: {}", one_line(old))
            }
            _ => "Changed.".into(),
        };
        let _ = writeln!(out, "- {line}");
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn f_title(f: &Finding) -> String {
    match f.key.check() {
        "g1.contradiction" => "Two parts of the brief cannot both hold.".into(),
        "g1.untraced" => "A part of the brief says more than the conversation.".into(),
        "question/overdue" => "An open question is due now.".into(),
        _ => "A check of the brief did not pass.".into(),
    }
}
