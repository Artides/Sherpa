//! Hand code and drift (plan 7.8, 5.1.10; docs/sherpa.md 6.9). One table per target from `drift.check` and `hand.list`:
//! each file a person touched, its state, rung, reason and owner, and the count of kept units against the cap. The acts:
//! Adopt (`hand.adopt`), Declare (`hand.declare`), Decide on an escalation in the three words of 5.1.10 (`hand.decide
//! keep|accept|adapt`), Accept more than the cap (`hand.cap`), Restore (`drift.restore`, through I5's Discard). The engine
//! judges every act; the IDE says its refusals in words and points to where the change is made instead.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::acts::{ActError, Acts};
use crate::flow::Failure;
use crate::model::DriftCheck;

/// The reasons a unit of code people keep may have (`REASONS` of `src/core/hand/record.ts`, without `ir-gap`).
pub const REASONS: [(&str, &str); 4] = [
    ("pack-gap", "The pack cannot write this yet"),
    ("model-capability", "The model cannot write this well enough"),
    ("platform-quirk", "A quirk of this platform"),
    ("neutral", "It changes no behaviour"),
];

/// `ir-gap` is offered so that the person sees where that case goes: the engine refuses it, and the IDE points to a code flow.
pub const IR_GAP: (&str, &str) = ("ir-gap", "The IR does not say what the code must do");

/// The cap of kept units per IR and target when the project sets none (`limits.personUnits`; not served, F-22).
pub const DEFAULT_CAP: usize = 2;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Escalation {
    /// `contract` (the code fails its checks after its key changed) or `outside` (a seed's region changed).
    pub kind: String,
    pub at: String,
    pub stage: Option<String>,
    pub problems: Vec<String>,
    /// The implementer's minimal-diff proposal, a path the engine names.
    pub proposal: Option<String>,
    pub proposal_passes: Option<bool>,
    pub options: Vec<String>,
    pub default: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HandRecord {
    pub target: String,
    /// Relative to the target's root.
    pub path: String,
    pub unit: String,
    pub ir: String,
    /// `seed` or `unit`.
    pub rung: String,
    pub reason: Option<String>,
    pub owner: String,
    pub status: String,
    pub keeps: u32,
    pub escalation: Option<Escalation>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct HandList {
    pub records: Vec<HandRecord>,
    pub counts: Value,
}

/// One row of a target's table.
#[derive(Debug, Clone, PartialEq)]
pub struct HandRow {
    pub target: String,
    /// Relative to the project's root.
    pub path: String,
    pub unit: Option<String>,
    /// The engine's word: `person`, `needs-revalidation`, `in-change`, `stale`, `edited`, `escalated`, …
    pub state: String,
    pub rung: Option<String>,
    pub reason: Option<String>,
    pub owner: Option<String>,
    pub record: Option<HandRecord>,
    /// Whether `drift.restore` can put the engine's bytes back.
    pub restorable: bool,
    pub message: Option<String>,
}

impl HandRow {
    /// The acts the row offers, in the order shown.
    pub fn acts(&self) -> Vec<HandAct> {
        let mut out = Vec::new();
        if self.record.as_ref().is_some_and(|r| r.status == "escalated") {
            out.push(HandAct::Decide);
        }
        if matches!(self.state.as_str(), "edited" | "in-change") {
            out.push(HandAct::Adopt);
        }
        if self.state == "edited" {
            out.push(HandAct::Declare);
        }
        // Restore goes through I5's Discard, which also puts back the IDE's snapshot where the engine cannot (0008, F-08).
        if self.restorable || self.state == "edited" {
            out.push(HandAct::Restore);
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandAct {
    Adopt,
    Declare,
    Decide,
    Restore,
}

impl HandAct {
    pub fn word(self) -> &'static str {
        match self {
            HandAct::Adopt => "Adopt…",
            HandAct::Declare => "Declare",
            HandAct::Decide => "Decide…",
            HandAct::Restore => "Restore…",
        }
    }
}

/// The count of kept units of one IR on one target, against the cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapCount {
    pub target: String,
    pub ir: String,
    pub units: usize,
    pub cap: usize,
    /// Who accepted this many units over the cap, as this session saw `hand.cap` answer. `hand.list` does not serve the
    /// owner's decisions (F-22): after a restart the count shows over the cap until G4 says otherwise.
    pub accepted: Option<String>,
}

impl CapCount {
    /// Over the cap: G4 waits until an owner accepts it (`hand.cap`) or the code goes back to the IR, a hook or L4.
    pub fn over(&self) -> bool {
        self.units > self.cap && self.accepted.is_none()
    }

    pub fn words(&self) -> String {
        if let Some(by) = &self.accepted {
            format!(
                "{} keeps {} units of code people write on {}, over the cap of {}: accepted by {by}.",
                self.ir, self.units, self.target, self.cap
            )
        } else if self.over() {
            format!(
                "{} keeps {} units of code people write on {}, over the cap of {}: Integration check (G4) waits until an owner accepts it.",
                self.ir, self.units, self.target, self.cap
            )
        } else {
            format!("{} keeps {} of {} units of code people write on {}.", self.ir, self.units, self.cap, self.target)
        }
    }
}

/// A target's table.
#[derive(Debug, Clone, PartialEq)]
pub struct HandTable {
    pub target: String,
    pub rows: Vec<HandRow>,
    pub caps: Vec<CapCount>,
}

/// The tables of every target, from `drift.check` and `hand.list`. `roots` gives each target's generated root, to join the
/// engine's two path forms (`drift.check` is from the project's root, `hand.list` from the target's).
pub fn tables(drift: &DriftCheck, hand: &HandList, roots: &BTreeMap<String, String>, cap: usize) -> Vec<HandTable> {
    let mut targets: Vec<String> = roots.keys().cloned().collect();
    for t in drift.entries.iter().map(|e| &e.target).chain(hand.records.iter().map(|r| &r.target)) {
        if !targets.contains(t) {
            targets.push(t.clone());
        }
    }
    targets.sort();
    targets
        .into_iter()
        .map(|target| {
            let root = roots.get(&target).cloned().unwrap_or_else(|| format!("generated/{target}"));
            let mut rows: Vec<HandRow> = Vec::new();
            for r in hand.records.iter().filter(|r| r.target == target) {
                let path = format!("{root}/{}", r.path);
                rows.push(HandRow {
                    target: target.clone(),
                    path,
                    unit: Some(r.unit.clone()),
                    state: if r.status == "current" { "person".into() } else { r.status.clone() },
                    rung: Some(r.rung.clone()),
                    reason: r.reason.clone(),
                    owner: Some(r.owner.clone()),
                    record: Some(r.clone()),
                    restorable: false,
                    message: None,
                });
            }
            for e in drift.entries.iter().filter(|e| e.target == target) {
                let path = if e.path.starts_with(&format!("{root}/")) { e.path.clone() } else { format!("{root}/{}", e.path) };
                match rows.iter_mut().find(|r| r.path == path) {
                    // The engine's drift word wins over the record's when both speak (needs-revalidation, stale, edited).
                    Some(row) => {
                        if row.state == "person" {
                            row.state = e.state.clone();
                        }
                        row.restorable = e.restorable;
                        row.message = Some(e.message.clone());
                    }
                    None => rows.push(HandRow {
                        target: target.clone(),
                        path,
                        unit: e.unit.clone(),
                        state: e.state.clone(),
                        rung: None,
                        reason: None,
                        owner: None,
                        record: None,
                        restorable: e.restorable,
                        message: Some(e.message.clone()),
                    }),
                }
            }
            rows.sort_by(|a, b| a.path.cmp(&b.path));
            let mut by_ir: BTreeMap<String, usize> = BTreeMap::new();
            for r in hand.records.iter().filter(|r| r.target == target && r.rung == "unit") {
                *by_ir.entry(r.ir.clone()).or_default() += 1;
            }
            let caps = by_ir.into_iter().map(|(ir, units)| CapCount { target: target.clone(), ir, units, cap, accepted: None }).collect();
            HandTable { target, rows, caps }
        })
        .collect()
}

impl HandTable {
    /// Takes the answer of `hand.cap` (`{ir, target, count, by}`): the count it covers lifts the cap for this session.
    pub fn accept(&mut self, answer: &Value) {
        let (ir, count) = (answer["ir"].as_str().unwrap_or_default(), answer["count"].as_u64().unwrap_or(0) as usize);
        let by = answer["by"]
            .as_str()
            .map(String::from)
            .or_else(|| answer["signer"].as_str().map(String::from))
            .unwrap_or_else(|| "an owner".into());
        for c in self.caps.iter_mut().filter(|c| c.ir == ir && c.units <= count) {
            c.accepted = Some(by.clone());
        }
    }
}

/// The three acts of an escalation, in the words of plan 5.1.10.
pub const DECIDE: [(&str, &str, &str); 3] = [
    ("keep", "Keep my code", "Your bytes go back into the tree; refused if they fail the new contract, and after two keeps."),
    ("accept", "Accept regeneration", "The proposal becomes the engine's file; your kept code is retired."),
    ("adapt", "Adapt it myself", "What you put in the tree now is checked and kept under a new signed record."),
];

/// Why an act of an escalation is not offered: not one of the escalation's options, or Keep after two keeps (the engine
/// refuses a third; said before sending, with the engine's way out).
pub fn decide_refusal(record: &HandRecord, choice: &str) -> Option<String> {
    let e = record.escalation.as_ref()?;
    if !e.options.iter().any(|o| o == choice) {
        return Some(if e.kind == "outside" && choice == "keep" {
            "The IR won over the seed: its bytes do not come back.".into()
        } else {
            format!("Not an option of this escalation ({}).", e.options.join(", "))
        });
    }
    if choice == "keep" && record.keeps >= 2 {
        return Some("Kept twice already: extract it into a hook or L4, or adopt it again as a seed.".into());
    }
    None
}

/// The engine's refusals of hand-code acts, said in the IDE's words beside the engine's, with where the change goes.
pub fn explain(failure: &Failure) -> Option<&'static str> {
    let m = failure.message.as_str();
    if m.contains("gap of the IR") {
        return Some("A gap of the IR is not kept as code: start a code flow from this edit, and the IR will say what the code must do.");
    }
    if m.contains("written by a template") || m.contains("program from data") {
        return Some(
            "A template- or data-written file is never kept as hand code: the change goes through the IR or the pack (a code flow).",
        );
    }
    if m.contains("is a test") {
        return Some("A test is the IR's: change the scenarios through the IR.");
    }
    if m.contains("was kept twice") {
        return Some("Kept twice already: extract it into a hook or L4, or adopt it again as a seed.");
    }
    if m.contains("within the cap") {
        return Some("Nothing to accept: the IR is within the cap.");
    }
    if m.contains("needs {destination}") || m.contains("target link") {
        return Some("The checks build the code, and this machine's build destination is not set (target link): the act waits for it.");
    }
    None
}

impl Acts {
    pub async fn hand_list(&self) -> Result<HandList, ActError> {
        self.read_as("hand.list", json!({})).await
    }

    /// Adopts the person's bytes as a seed or a unit (`hand.adopt`, signed). A unit needs a reason; the owner is the signer
    /// unless named.
    pub async fn hand_adopt(
        &self,
        target: &str,
        path: &str,
        rung: &str,
        reason: Option<&str>,
        owner: Option<&str>,
    ) -> Result<Value, ActError> {
        if !matches!(rung, "seed" | "unit") {
            return Err(ActError::Refused(format!("{rung} is not seed or unit")));
        }
        let mut p = json!({"target": target, "path": path, "rung": rung});
        if rung == "unit" {
            match reason.filter(|r| !r.trim().is_empty()) {
                Some(r) => p["reason"] = json!(r),
                None => return Err(ActError::Refused("a unit of code people keep needs a reason".into())),
            }
        }
        if let Some(o) = owner.filter(|o| !o.trim().is_empty()) {
            p["owner"] = json!(o);
        }
        self.call_write("hand.adopt", p).await
    }

    /// The owner's decision on an escalation (`hand.decide`, signed).
    pub async fn hand_decide(&self, record: &HandRecord, choice: &str) -> Result<Value, ActError> {
        if let Some(why) = decide_refusal(record, choice) {
            return Err(ActError::Refused(why));
        }
        if record.escalation.is_none() {
            return Err(ActError::Moved(format!("{} has no escalation open", record.path)));
        }
        self.call_write("hand.decide", json!({"target": record.target, "path": record.path, "choice": choice})).await
    }

    /// An owner accepts more kept units than the cap (`hand.cap`, signed).
    pub async fn hand_cap(&self, target: &str, ir: &str) -> Result<Value, ActError> {
        self.call_write("hand.cap", json!({"target": target, "ir": ir})).await
    }

    /// The proposal of a contract escalation against the code in the tree, as a unified diff, when the engine names one.
    pub async fn proposal_diff(&self, project_path: &str, record: &HandRecord) -> Result<Option<String>, ActError> {
        let Some(proposal) = record.escalation.as_ref().and_then(|e| e.proposal.clone()) else { return Ok(None) };
        let proposal = self.call_read("file.read", json!({"path": proposal})).await?;
        let tree = self.call_read("file.read", json!({"path": project_path})).await?;
        let (before, after) = (tree["text"].as_str().unwrap_or_default(), proposal["text"].as_str().unwrap_or_default());
        Ok(Some(ide_editor::diff::unified(&record.path, before, after)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DriftEntry;

    fn record(path: &str, ir: &str, rung: &str, status: &str) -> HandRecord {
        HandRecord {
            target: "ios".into(),
            path: path.into(),
            unit: format!("{ir}/x"),
            ir: ir.into(),
            rung: rung.into(),
            reason: (rung == "unit").then(|| "pack-gap".into()),
            owner: "simulated-owner".into(),
            status: status.into(),
            keeps: 0,
            escalation: None,
        }
    }

    fn roots() -> BTreeMap<String, String> {
        [("ios".to_string(), "generated/ios".to_string()), ("android".to_string(), "generated/android".to_string())].into()
    }

    #[test]
    fn a_table_joins_drift_and_records_and_counts_against_the_cap() {
        let hand = HandList {
            records: vec![
                record("Sources/A.swift", "notes.feature", "unit", "current"),
                record("Sources/B.swift", "notes.feature", "unit", "current"),
                record("Sources/C.swift", "notes.feature", "unit", "current"),
                record("Sources/D.swift", "notes.feature", "seed", "escalated"),
            ],
            counts: Value::Null,
        };
        let drift = DriftCheck {
            ok: false,
            entries: vec![
                DriftEntry {
                    target: "ios".into(),
                    path: "generated/ios/Sources/B.swift".into(),
                    state: "revalidate".into(),
                    ..Default::default()
                },
                DriftEntry {
                    target: "ios".into(),
                    path: "generated/ios/Sources/E.swift".into(),
                    state: "edited".into(),
                    restorable: true,
                    ..Default::default()
                },
            ],
        };
        let t = tables(&drift, &hand, &roots(), DEFAULT_CAP);
        assert_eq!(t.iter().map(|x| x.target.as_str()).collect::<Vec<_>>(), vec!["android", "ios"]);
        let ios = &t[1];
        assert_eq!(ios.rows.len(), 5);
        let b = ios.rows.iter().find(|r| r.path.ends_with("B.swift")).unwrap();
        assert_eq!((b.state.as_str(), b.rung.as_deref()), ("revalidate", Some("unit")));
        let e = ios.rows.iter().find(|r| r.path.ends_with("E.swift")).unwrap();
        assert_eq!(e.acts(), vec![HandAct::Adopt, HandAct::Declare, HandAct::Restore]);
        let d = ios.rows.iter().find(|r| r.path.ends_with("D.swift")).unwrap();
        assert_eq!(d.acts(), vec![HandAct::Decide]);
        assert_eq!(ios.caps, vec![CapCount { target: "ios".into(), ir: "notes.feature".into(), units: 3, cap: 2, accepted: None }]);
        assert!(ios.caps[0].over() && ios.caps[0].words().contains("G4"));
    }

    #[test]
    fn keep_is_refused_after_two_keeps_and_outside_a_seed_escalation() {
        let mut r = record("Sources/A.swift", "notes.feature", "unit", "escalated");
        r.escalation = Some(Escalation {
            kind: "contract".into(),
            options: vec!["keep".into(), "accept".into(), "adapt".into()],
            ..Default::default()
        });
        assert_eq!(decide_refusal(&r, "keep"), None);
        r.keeps = 2;
        assert!(decide_refusal(&r, "keep").is_some_and(|w| w.contains("twice")));
        assert_eq!(decide_refusal(&r, "accept"), None);
        r.escalation = Some(Escalation { kind: "outside".into(), options: vec!["accept".into(), "adapt".into()], ..Default::default() });
        r.keeps = 0;
        assert!(decide_refusal(&r, "keep").is_some_and(|w| w.contains("IR won")));
    }

    #[test]
    fn refusals_point_to_where_the_change_goes() {
        let f = |m: &str| Failure { method: "hand.adopt".into(), message: m.into(), exit: None, rule: None, step: None };
        assert!(
            explain(&f("refused: a gap of the IR is not kept as code: it goes back to the backport"))
                .is_some_and(|w| w.contains("code flow"))
        );
        assert!(explain(&f("refused: x is written by a template; code people write")).is_some_and(|w| w.contains("IR or the pack")));
    }
}
