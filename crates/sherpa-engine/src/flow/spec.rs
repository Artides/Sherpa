//! The spec flows that start on frozen files (FS-FLOW-14, FS-FLOW-18…21): a typed intent on a
//! frozen feature, a rename, and a changed asset. Each opens new versions only as a step of the
//! flow, at the level a program or a person chose; then Verify, the packet, the green light and the
//! apply, as for every flow.
//!
//! An intent's round: the scenario writer proposes scenarios from the intent and the feature's
//! vocabulary, the flow stages a scenarios packet and waits for `flow.confirm` on it (a recorded
//! answer, never an approval); the reviser makes the draft hold them through Verify. A rename runs
//! with no model call: it opens a new version of every file naming the element, at major when what
//! the file provides changes, and renames by operations `by: rename`, in one journaled apply. An
//! asset flow opens a patch version of every file binding the asset and records its new hash.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Diagnostic, Hash, Hashed, RecordId, RecordKind, RuleId};
use sherpa_brief::model::{Decision, DecisionLog, DecisionSource, Side};
use sherpa_ir::lifecycle;
use sherpa_ir::model::Status as IrStatus;
use sherpa_ir::ops::{By, Provenance};
use sherpa_ir::project::Snapshot;
use sherpa_ir::version::{Level, Version};
use sherpa_model::{Block, Message, Role, Speaker};

use super::start::{Request, held_by, holder, open_record};
use super::{Confirmation, Entry, FlowRecord, Held, Intent, Params, Question, Source, Subject};
use crate::gate::language::LanguageRule;
use crate::gate::packet::packets_dir;
use crate::interview::acts::Acted;
use crate::interview::status::{Act, Next, Phase, Status, Waiting};
use crate::interview::view::View;
use crate::interview::{Env, InterviewError, NOT_WAITING, PACKET_UNSEEN, Settings};
use crate::write::record::{Recorder, marks, working_data};

/// A derived name the preview did not offer (FS-FLOW-20, exit 5).
pub const NOT_DERIVED: RuleId = RuleId::new("rename/not-derived");
/// An asset no frozen file binds (FS-FLOW-21, exit 5).
pub const NO_BINDING: RuleId = RuleId::new("flow/asset");
/// The answer that opens a major version (FS-FLOW-14).
pub const YES: &str = "yes";
/// The answer that returns the draft to the reviser (FS-FLOW-14).
pub const NO: &str = "no";

pub(crate) fn empty(phase: Phase) -> Status {
    Status {
        phase,
        interview: None,
        next: None,
        waiting: None,
        topic_map: Vec::new(),
        attempt: 0,
        state: None,
        behind: Vec::new(),
    }
}

pub(crate) fn wait(acts: Vec<Act>, why: impl Into<String>) -> Waiting {
    Waiting {
        acts,
        link: None,
        question: None,
        questions: Vec::new(),
        reviser_question: None,
        flow_question: None,
        finding: None,
        packet: None,
        banner: None,
        list: Vec::new(),
        why: why.into(),
    }
}

fn provenance(env: &Env<'_>, id: &RecordId) -> Provenance {
    Provenance {
        role: None,
        model: None,
        run: Some(id.to_string()),
        at: Some(env.clock.now().to_string()),
    }
}

// ---------------------------------------------------------------------------------------------
// The intent's decision-log entry, finished when a start or an act stopped before writing it.

/// Completes what a stopped start or intent act left (FS-FLOW-66): an intent whose decision-log
/// entry the record names and the log lacks gets it.
///
/// # Errors
///
/// [`InterviewError`] when the log cannot be read or written.
pub fn settle(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    if record.intents.is_empty() {
        return Ok(());
    }
    let path = sherpa_brief::write::decisions_path(&record.brief);
    let mut log = std::fs::read_to_string(env.root.join(&path))
        .ok()
        .and_then(|t| sherpa_brief::load::read_decisions(&t, &path).value)
        .unwrap_or_else(|| DecisionLog::new(record.brief.clone()));
    let mut wrote = false;
    for i in &record.intents {
        let Some(did) = i.decision else {
            continue;
        };
        if log.entries.iter().any(|d| d.id == did) {
            continue;
        }
        let subject = record
            .params
            .ir
            .clone()
            .or_else(|| record.code.as_ref().and_then(|c| c.irs.first().cloned()))
            .unwrap_or_default();
        log.append(Decision {
            id: did,
            title: format!("The person's intent, round {}", i.round),
            decision: i.text.clone(),
            source: DecisionSource::Spec,
            side: Side::Spec,
            touches: if subject.is_empty() {
                Vec::new()
            } else {
                vec![subject]
            },
            requirements: Vec::new(),
            closes: None,
            supersedes: None,
            flow: Some(record.id),
            author: i.author.clone(),
            at: i.at,
        })
        .map_err(|e| {
            InterviewError::Record(Box::new(
                Diagnostic::error(RuleId::new("decisions/append")).with("reason", e.to_string()),
            ))
        })?;
        wrote = true;
    }
    if wrote {
        sherpa_brief::write::write_decisions(env.root, &log)?;
        env.fail("intent.decision")?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// The scenarios packet (FS-FLOW-19).

/// One new scenario as a person reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownScenario {
    /// Its ID.
    pub id: String,
    /// Its title.
    pub title: String,
    /// What it shows, in words.
    pub words: String,
    /// Its data, whose hash the confirmation is bound to.
    pub data: Value,
}

/// The scenarios packet of an intent's round: the intent, and each new scenario in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenariosPacket {
    /// The flow.
    pub flow: RecordId,
    /// What the packet is: `scenarios`.
    pub packet: String,
    /// The feature.
    pub ir: String,
    /// The round.
    pub round: u32,
    /// The intent, in the person's words.
    pub intent: String,
    /// The new scenarios.
    pub scenarios: Vec<ShownScenario>,
}

impl Hashed for ScenariosPacket {
    const PURPOSE: &'static str = "scenarios-packet/1";
}

impl ScenariosPacket {
    /// Its text, in words.
    #[must_use]
    pub fn text(&self) -> String {
        let rule = LanguageRule::new();
        let mut out = String::from("# The new scenarios\n\nWhat you asked\n\n");
        let _ = writeln!(out, "{}\n", self.intent.trim());
        out.push_str("What the specification will show\n\n");
        for s in &self.scenarios {
            let line = format!("- {}: {}", s.title.trim(), s.words.trim());
            if rule.check_text(&line).is_empty() {
                let _ = writeln!(out, "{line}");
            } else {
                let _ = writeln!(out, "- {}", s.title.trim());
            }
        }
        out.push_str(
            "\nConfirm them if they say what you meant, or answer in your own words to correct them.\n",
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

fn words_of(s: &Value) -> String {
    let d = s.get("description").and_then(Value::as_str).unwrap_or("");
    d.to_owned()
}

/// The scenarios packet of the last round of `record` on its feature, as the draft is now: none
/// before the round's scenarios are written.
///
/// # Errors
///
/// When it has no canonical form.
pub fn scenarios_packet(
    root: &Path,
    record: &FlowRecord,
) -> Result<Option<ScenariosPacket>, InterviewError> {
    let Some(i) = record.intents.last().filter(|i| i.written) else {
        return Ok(None);
    };
    let Some(ir) = feature_of(record) else {
        return Ok(None);
    };
    if i.scenarios.is_empty() {
        return Ok(None);
    }
    let data = working_data(root, &ir).unwrap_or(Value::Null);
    let scenarios = i
        .scenarios
        .iter()
        .filter_map(|sid| {
            data.get("scenarios")
                .and_then(Value::as_array)
                .and_then(|a| {
                    a.iter()
                        .find(|s| s.get("id").and_then(Value::as_str) == Some(sid))
                })
                .map(|s| ShownScenario {
                    id: sid.clone(),
                    title: s
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    words: words_of(s),
                    data: s.clone(),
                })
        })
        .collect();
    Ok(Some(ScenariosPacket {
        flow: record.id,
        packet: "scenarios".to_owned(),
        ir,
        round: i.round,
        intent: i.text.clone(),
        scenarios,
    }))
}

/// The feature an intent flow works on (a code flow's backport, once built, too).
#[must_use]
pub fn feature_of(record: &FlowRecord) -> Option<String> {
    record
        .params
        .ir
        .clone()
        .filter(|_| record.entry == Entry::Intent)
        .or_else(|| record.code.as_ref().and_then(|c| c.irs.first().cloned()))
}

/// Whether the last round's scenarios packet, as it is now, was confirmed.
fn confirmed(record: &FlowRecord, hash: &Hash) -> bool {
    record
        .confirmations
        .iter()
        .any(|c| c.what == "scenarios" && c.packet == *hash)
}

// ---------------------------------------------------------------------------------------------
// Status.

/// Whether the working file `ir` is a draft.
fn is_draft(snapshot: &Snapshot, ir: &str) -> bool {
    snapshot
        .working
        .get(ir)
        .is_some_and(|e| e.ir.header().status == IrStatus::Draft)
}

/// The status of a spec flow on frozen files: intent, refactor, asset (FS-FLOW-10:
/// `ir` → `g2` → `green-light`).
///
/// # Errors
///
/// [`InterviewError`] when a record does not read.
pub fn status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
) -> Result<Status, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    let mut st = empty(Phase::Ir);
    match record.entry {
        Entry::Intent => {
            let Some(ir) = record.params.ir.clone() else {
                return Ok(st);
            };
            if !is_draft(&snapshot, &ir) {
                st.next = Some(Next::Open { ir });
                return Ok(st);
            }
            if let Some(i) = record.intents.last()
                && !i.written
            {
                st.next = Some(Next::Intent { ir, round: i.round });
                return Ok(st);
            }
            if round_waits(root, record, &mut st)? {
                return Ok(st);
            }
        }
        Entry::Refactor => {
            if record.irs.is_empty() || !record.irs.iter().all(|h| is_draft(&snapshot, &h.ir)) {
                st.next = Some(Next::Rename);
                return Ok(st);
            }
        }
        Entry::Asset => {
            if record.irs.is_empty() || !record.irs.iter().all(|h| is_draft(&snapshot, &h.ir)) {
                st.next = Some(Next::Asset);
                return Ok(st);
            }
        }
        _ => return Ok(st),
    }
    verify_status(root, record, settings, &mut st)?;
    Ok(st)
}

/// The waits of a round's scenarios: the packet to stage, then its confirmation. Returns whether
/// the status was set.
pub(crate) fn round_waits(
    root: &Path,
    record: &FlowRecord,
    st: &mut Status,
) -> Result<bool, InterviewError> {
    let Some(packet) = scenarios_packet(root, record)? else {
        return Ok(false);
    };
    let hash = packet.hash()?;
    if confirmed(record, &hash) {
        return Ok(false);
    }
    if !packet.staged(root) {
        st.next = Some(Next::ScenariosPacket {
            ir: packet.ir.clone(),
        });
        return Ok(true);
    }
    let mut w = wait(
        vec![Act::Answer, Act::Confirm],
        "Read the new scenarios; confirm them, or correct them in your own words.",
    );
    w.packet = Some(hash);
    st.waiting = Some(w);
    Ok(true)
}

/// Where Verify stands for a flow with no links: the reviser's questions, then Verify's steps and
/// waits up to the staging (FS-FLOW-22…27).
pub(crate) fn verify_status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
    st: &mut Status,
) -> Result<(), InterviewError> {
    if let Some((_, q)) = crate::write::questions::open_for(root, record)
        .into_iter()
        .next()
    {
        let mut w = wait(vec![Act::Answer], q.question.clone());
        w.reviser_question = Some(q.id);
        st.waiting = Some(w);
        st.phase = Phase::G2;
        return Ok(());
    }
    let view = View::load(root, record)?;
    crate::write::verify::status(root, &view, settings, st)?;
    if let Some(n) = &st.next {
        st.phase = n.phase();
    } else if st.waiting.is_some() {
        st.phase = Phase::G2;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Steps.

/// Runs the step `step` of a spec flow on frozen files.
///
/// # Errors
///
/// [`InterviewError`] from the step.
pub fn run(env: &Env<'_>, id: &RecordId, step: &Next) -> Result<(), InterviewError> {
    match step {
        Next::Open { ir } => open(env, id, ir),
        Next::Intent { ir, round } => write_round(env, id, ir, *round, false),
        Next::ScenariosPacket { .. } => {
            let record = env.record(id)?;
            if let Some(p) = scenarios_packet(env.root, &record)? {
                p.stage(env.root)?;
            }
            Ok(())
        }
        Next::Rename => rename_step(env, id),
        Next::Asset => asset_step(env, id),
        _ => Ok(()),
    }
}

/// Opens the next version of the frozen file `ir` at the level the flow's held entry names (FS-FLOW-14).
pub(crate) fn open(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let snapshot = Snapshot::read(env.root)?;
    if is_draft(&snapshot, ir) {
        // A step stopped after the bump (FS-FLOW-64): the draft is held from the last frozen
        // version.
        if !record.irs.iter().any(|h| h.ir == ir) {
            let mut record = record;
            let from = snapshot
                .frozen
                .get(ir)
                .and_then(|c| c.keys().next_back().copied());
            let to = snapshot
                .working
                .get(ir)
                .map_or_else(String::new, |e| e.ir.header().version.to_string());
            record.irs.push(Held {
                ir: ir.to_owned(),
                from: from.map(|v| v.to_string()),
                to,
            });
            super::write(env.root, &record)?;
        }
        return Ok(());
    }
    let level = record
        .irs
        .iter()
        .find(|h| h.ir == ir)
        .map_or(Level::Minor, |h| level_between(h.from.as_deref(), &h.to));
    lifecycle::bump(env.root, &snapshot, ir, level, provenance(env, id))?;
    env.fail("open.bump")?;
    let mut record = env.record(id)?;
    if !record.irs.iter().any(|h| h.ir == ir) {
        let from = snapshot.working.get(ir).map(|e| e.ir.header().version);
        record.irs.push(Held {
            ir: ir.to_owned(),
            from: from.map(|v| v.to_string()),
            to: from.map_or_else(String::new, |v| v.bump(level).to_string()),
        });
        super::write(env.root, &record)?;
    }
    Ok(())
}

/// Adds the frozen file `ir` to the flow at its next minor version (FS-FLOW-23): a dependent a
/// person asked to change after its G2 judges asked at the staging (decision 0210). Its
/// requirements of the flow's drafts move to their new versions by a recorded operation `by: link`,
/// and the flow holds it; its reviser then makes the change asked.
///
/// # Errors
///
/// [`InterviewError`] when the file cannot be opened or a record written.
pub(crate) fn join(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<(), InterviewError> {
    let snapshot = Snapshot::read(env.root)?;
    if let Some(other) = holder(env.root, ir).filter(|h| h.id != *id) {
        return Err(held_by(ir, &other));
    }
    let from = snapshot
        .frozen
        .get(ir)
        .and_then(|c| c.keys().next_back().copied());
    if !is_draft(&snapshot, ir) {
        lifecycle::bump(env.root, &snapshot, ir, Level::Minor, provenance(env, id))?;
        env.fail("join.bump")?;
    }
    let record = env.record(id)?;
    let snapshot = Snapshot::read(env.root)?;
    let Some(entry) = snapshot.working.get(ir) else {
        return Ok(());
    };
    let drafts: BTreeMap<String, Version> = snapshot
        .working
        .iter()
        .filter(|(d, e)| *d != ir && e.ir.header().status == IrStatus::Draft)
        .map(|(d, e)| (d.clone(), e.ir.header().version))
        .collect();
    let mut data = entry.data.clone();
    if let Some(reqs) = data.get_mut("requires").and_then(Value::as_array_mut) {
        for r in reqs {
            let Some(v) = r
                .get("ir")
                .and_then(Value::as_str)
                .and_then(|t| drafts.get(t))
            else {
                continue;
            };
            r["version"] = json!(format!("^{v}"));
        }
    }
    let ctx = super::stage::freeze_context(env, &record, env.root);
    let data = super::stage::repin(&snapshot, &ctx, ir, data);
    if data != entry.data {
        sherpa_ir::ops::record(
            env.root,
            ir,
            Some(&entry.data),
            &data,
            By::Link,
            provenance(env, id),
        )?;
    }
    let to = entry.ir.header().version.to_string();
    let mut record = env.record(id)?;
    if !record.irs.iter().any(|h| h.ir == ir) {
        record.irs.push(Held {
            ir: ir.to_owned(),
            from: from.map(|v| v.to_string()),
            to,
        });
        super::write(env.root, &record)?;
    }
    Ok(())
}

fn level_between(from: Option<&str>, to: &str) -> Level {
    let (Some(f), Ok(t)) = (
        from.and_then(|f| f.parse::<Version>().ok()),
        to.parse::<Version>(),
    ) else {
        return Level::Minor;
    };
    if t.major > f.major {
        Level::Major
    } else if t.minor > f.minor {
        Level::Minor
    } else {
        Level::Patch
    }
}

/// The schema of the scenario writer's answer.
fn scenario_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["scenarios"],
        "properties": {"scenarios": {"type": "array", "items": {"type": "object"}}}
    })
}

/// The scenario writer on round `round` of the flow's feature `ir` (FS-FLOW-18, FS-FLOW-43): from
/// the intent and the feature's vocabulary; the scenarios are added by one operation
/// `by: scenario`, and the round's packet is staged.
#[expect(
    clippy::too_many_lines,
    reason = "one round: recognise recorded work, context, bounded calls, the operation"
)]
pub(crate) fn write_round(
    env: &Env<'_>,
    id: &RecordId,
    ir: &str,
    round: u32,
    discriminate: bool,
) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(intent) = record.intents.iter().find(|i| i.round == round).cloned() else {
        return Ok(());
    };
    let Some(data) = working_data(env.root, ir) else {
        return Ok(());
    };
    // A round whose operation was recorded before a stop is recognised by its scenarios in the
    // draft: those neither in the last frozen version nor of an earlier round (FS-FLOW-64).
    let have: BTreeSet<String> = ids_of(&data);
    let snapshot = Snapshot::read(env.root)?;
    let frozen: BTreeSet<String> = snapshot
        .frozen
        .get(ir)
        .and_then(|c| c.values().next_back())
        .map_or_else(BTreeSet::new, |e| ids_of(&e.data));
    let earlier: BTreeSet<&String> = record
        .intents
        .iter()
        .filter(|i| i.round != round)
        .flat_map(|i| i.scenarios.iter())
        .collect();
    let recorded: Vec<String> = have
        .iter()
        .filter(|s| !frozen.contains(*s) && !earlier.contains(s))
        .cloned()
        .collect();
    if !recorded.is_empty() {
        let mut record = record;
        if let Some(i) = record.intents.iter_mut().find(|i| i.round == round) {
            i.written = true;
            i.scenarios = recorded;
        }
        super::write(env.root, &record)?;
        if let Some(p) = scenarios_packet(env.root, &record)? {
            p.stage(env.root)?;
        }
        return Ok(());
    }
    let hash = sherpa_ir::hash::data_hash(&data)?;
    let brief = crate::write::current_brief(env, &record)?;
    let mut blocks = crate::write::scenarios::context_of(env, &brief, ir, &data)?;
    blocks.push(Block::Text {
        text: "The person's intent, in their words:".into(),
    });
    blocks.push(Block::data("intent", intent.text.clone()));
    crate::write::scenarios::refuse(&blocks)?;
    let bound = env.settings.writer_attempts;
    let step = format!("scenario.intent:{ir}");
    let first = crate::interview::rounds_answered(&record, &step) * bound + 1;
    let mut reasons: Vec<String> = Vec::new();
    for k in first..first + bound {
        let mut messages = blocks.clone();
        messages.push(Block::Text {
            text: "Write scenarios that show what the intent asks, in the file's vocabulary."
                .into(),
        });
        if !reasons.is_empty() {
            messages.push(Block::Text {
                text: crate::interview::prompt::reasons_text(&reasons),
            });
        }
        let call = sherpa_model::Ask {
            label: crate::interview::prompt::label(&format!(
                "scenario.write:{ir}:{}:{k}",
                hash.short(8)
            ))?,
            role: Role::ScenarioWriter,
            system: crate::write::clarify::system("scenario-writer.md"),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks: messages,
            }],
            tools: Vec::new(),
            schema: Some(scenario_schema()),
        };
        let answered = match env.runner.call(&call, &crate::write::clarify::ir_context()) {
            Ok(a) => a,
            Err(stopped) if stopped.kind.is_attempt_failure() => {
                reasons = vec![stopped.diagnostic.rule.to_string()];
                continue;
            }
            Err(stopped) => return Err(stopped.into()),
        };
        let added: Vec<Value> = answered
            .answer
            .output
            .as_ref()
            .and_then(|o| o.get("scenarios"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if added.is_empty() {
            reasons = vec!["no scenario was proposed".to_owned()];
            continue;
        }
        match crate::write::scenarios::add(&data, &added) {
            Err(found) => {
                reasons = found.iter().map(crate::interview::prompt::reason).collect();
            }
            Ok(None) => {}
            Ok(Some(after)) => {
                // FS-FLOW-43: a backport keeps only the scenarios that tell the intent apart
                // from the last frozen version, then opens the next minor version for them.
                let after = if discriminate {
                    let Some(a) = discriminating(env, id, ir, round, &data, &after, &have)? else {
                        reasons = vec![
                            "every scenario proposed holds on the last frozen version, so none tells the intent apart"
                                .to_owned(),
                        ];
                        continue;
                    };
                    a
                } else {
                    after
                };
                let mut ops = Recorder::new(env.root, marks(env.root)?);
                let prov = crate::write::revise::provenance(
                    env,
                    &record,
                    Role::ScenarioWriter,
                    &answered.resolved.model,
                );
                match ops.apply(ir, &after, By::Scenario, prov) {
                    Ok(_) => {
                        env.fail("intent.operation")?;
                        let new: Vec<String> = ids_of(&after).difference(&have).cloned().collect();
                        let mut record = env.record(id)?;
                        if let Some(i) = record.intents.iter_mut().find(|i| i.round == round) {
                            i.written = true;
                            i.scenarios = new;
                        }
                        super::write(env.root, &record)?;
                        if let Some(p) = scenarios_packet(env.root, &record)? {
                            p.stage(env.root)?;
                        }
                        return Ok(());
                    }
                    Err(InterviewError::Ir(e)) => match *e {
                        sherpa_ir::ops::OpError::Invalid(found) => {
                            reasons = found.iter().map(crate::interview::prompt::reason).collect();
                        }
                        other => return Err(InterviewError::Ir(Box::new(other))),
                    },
                    Err(e) => return Err(e),
                }
            }
        }
    }
    let record = env.record(id)?;
    if discriminate {
        // FS-FLOW-48: the scenario writer's attempts with nothing kept end in the exception
        // packet.
        return super::code::exception::raise(
            env,
            id,
            format!(
                "The scenario writer tried {bound} times without a scenario that tells your intent apart from the last frozen version."
            ),
        );
    }
    crate::interview::ask_about(
        env,
        &record,
        Subject::Ir(ir.to_owned()),
        &step,
        "writerAttempts",
        bound,
        &reasons,
    )
}

/// The scenarios of `after` new to `have` that tell the intent apart from the last frozen
/// version, added to the feature's draft (opened at its next minor version when it is frozen);
/// the others recorded as dropped. `None` when none is kept.
fn discriminating(
    env: &Env<'_>,
    id: &RecordId,
    ir: &str,
    round: u32,
    data: &Value,
    after: &Value,
    have: &BTreeSet<String>,
) -> Result<Option<Value>, InterviewError> {
    let snapshot = Snapshot::read(env.root)?;
    let proposed: Vec<Value> = after
        .get("scenarios")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|s| {
            s.get("id")
                .and_then(Value::as_str)
                .is_some_and(|i| !have.contains(i))
        })
        .cloned()
        .collect();
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    for s in proposed {
        if super::code::backport::discriminates(env.root, &snapshot, ir, &s) {
            kept.push(s);
        } else {
            dropped.push(super::code::backport::Dropped {
                round,
                scenario: s
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                reason:
                    "It holds on the last frozen version, so it does not tell the intent apart."
                        .to_owned(),
            });
        }
    }
    if !dropped.is_empty() {
        let mut record = env.record(id)?;
        if let Some(c) = record.code.as_mut() {
            for d in dropped {
                if !c.dropped.contains(&d) {
                    c.dropped.push(d);
                }
            }
        }
        super::write(env.root, &record)?;
    }
    if kept.is_empty() {
        return Ok(None);
    }
    open(env, id, ir)?;
    let draft = working_data(env.root, ir).unwrap_or_else(|| data.clone());
    match crate::write::scenarios::add(&draft, &kept) {
        Ok(Some(a)) => Ok(Some(a)),
        _ => Ok(None),
    }
}

fn ids_of(data: &Value) -> BTreeSet<String> {
    data.get("scenarios")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Acts.

/// `flow.confirm {id, packet}` (FS-FLOW-19): the confirmation of a round's scenarios packet, a
/// recorded answer bound to the packet's hash; never an approval.
///
/// # Errors
///
/// `flow/finished`, `flow/not-waiting`, `packet/stale`, `packet/unseen` (exit 5); a write error.
pub fn confirm(
    env: &Env<'_>,
    id: &RecordId,
    packet: &Hash,
    author: &str,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.confirm {id}"))?;
    let record = env.record(id)?;
    if record.finished() {
        return Err(InterviewError::refused(Diagnostic::error(super::FINISHED)));
    }
    if sherpa_sign::Author::parse(author).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(
            sherpa_sign::NO_AUTHOR,
        )));
    }
    if record
        .confirmations
        .iter()
        .any(|c| c.packet == *packet && c.author == author)
    {
        return Ok(Acted::Repeated);
    }
    let st = super::drive::status(env.root, &record, env.settings)?;
    let current = scenarios_packet(env.root, &record)?;
    let current_hash = current.as_ref().map(ScenariosPacket::hash).transpose()?;
    let seen = env
        .root
        .join(format!("{}/{}.json", packets_dir(id), packet.short(64)))
        .exists();
    if !st.allows(Act::Confirm) {
        if seen && current_hash.as_ref() != Some(packet) {
            return Err(InterviewError::refused(
                Diagnostic::error(crate::gate::packet::PACKET_STALE)
                    .with("packet", packet.to_string()),
            ));
        }
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("act", "flow.confirm"),
        ));
    }
    if current_hash.as_ref() != Some(packet) {
        let rule = if seen {
            crate::gate::packet::PACKET_STALE
        } else {
            PACKET_UNSEEN
        };
        return Err(InterviewError::refused(
            Diagnostic::error(rule).with("packet", packet.to_string()),
        ));
    }
    let mut record = record;
    record.confirmations.push(Confirmation {
        what: "scenarios".to_owned(),
        ir: current.map_or_else(String::new, |p| p.ir),
        packet: *packet,
        author: author.to_owned(),
        at: env.clock.now(),
    });
    super::write(env.root, &record)?;
    Ok(Acted::Written)
}

/// A correction of the scenarios packet in the person's words (FS-FLOW-19): the round's scenarios
/// are taken out of the draft and the scenario writer runs again with the correction as the
/// round's intent.
///
/// # Errors
///
/// A write error.
pub fn correct(
    env: &Env<'_>,
    id: &RecordId,
    words: &str,
    author: &str,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.answer {id}"))?;
    crate::interview::acts::person_text(env, words)?;
    let record = env.record(id)?;
    let Some(ir) = feature_of(&record) else {
        return Err(InterviewError::refused(Diagnostic::error(NOT_WAITING)));
    };
    let Some(last) = record.intents.last().cloned() else {
        return Err(InterviewError::refused(Diagnostic::error(NOT_WAITING)));
    };
    if let Some(data) = working_data(env.root, &ir) {
        let mut after = data.clone();
        if let Some(list) = after.get_mut("scenarios").and_then(Value::as_array_mut) {
            list.retain(|s| {
                !s.get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|x| last.scenarios.iter().any(|y| y == x))
            });
        }
        if after != data {
            let mut recorder = Recorder::new(env.root, marks(env.root)?);
            recorder.apply(&ir, &after, By::Scenario, provenance(env, id))?;
            env.fail("correct.operation")?;
        }
    }
    let mut record = env.record(id)?;
    record.intents.push(Intent {
        round: last.round + 1,
        text: format!("{}\n\nCorrection: {}", last.text, words.trim()),
        neutral: last.neutral,
        author: author.to_owned(),
        at: env.clock.now(),
        decision: Some(RecordId::draw(RecordKind::Decision, env.ids)),
        written: false,
        scenarios: Vec::new(),
    });
    super::write(env.root, &record)?;
    settle(env, id)?;
    Ok(Acted::Written)
}

/// `flow.intent {id, text, neutral?}` (FS-FLOW-18, FS-FLOW-42): a new round's intent, a recorded
/// answer kept in the record and the brief's decision log.
///
/// # Errors
///
/// `flow/finished`, `flow/not-waiting`, `intent/copied` (exit 5); a write error.
pub fn intent(
    env: &Env<'_>,
    id: &RecordId,
    text: &str,
    neutral: bool,
    author: &str,
) -> Result<Acted, InterviewError> {
    let _held = crate::flow::lock::hold(env, format!("flow.intent {id}"))?;
    if text.trim().is_empty() {
        return Err(InterviewError::usage(crate::interview::acts::EMPTY));
    }
    let record = env.record(id)?;
    if record.finished() {
        return Err(InterviewError::refused(Diagnostic::error(super::FINISHED)));
    }
    if sherpa_sign::Author::parse(author).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(
            sherpa_sign::NO_AUTHOR,
        )));
    }
    if record
        .intents
        .last()
        .is_some_and(|i| i.text == text && i.author == author && i.neutral == neutral)
    {
        settle(env, id)?;
        return Ok(Acted::Repeated);
    }
    let st = super::drive::status(env.root, &record, env.settings)?;
    let allowed = st.allows(Act::Intent)
        || (record.entry == Entry::Intent && st.waiting.is_some() && !record.green_lit());
    if !allowed {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("act", "flow.intent"),
        ));
    }
    crate::interview::acts::person_text(env, text)?;
    if record.code.is_some() {
        super::code::read::not_copied(&record, text)?;
    }
    let mut record = record;
    let round = record.intents.last().map_or(1, |i| i.round + 1);
    record.intents.push(Intent {
        round,
        text: text.to_owned(),
        neutral,
        author: author.to_owned(),
        at: env.clock.now(),
        decision: Some(RecordId::draw(RecordKind::Decision, env.ids)),
        written: false,
        scenarios: Vec::new(),
    });
    super::write(env.root, &record)?;
    env.fail("intent.record")?;
    settle(env, id)?;
    Ok(Acted::Written)
}

// ---------------------------------------------------------------------------------------------
// The version question (FS-FLOW-14).

/// The level a draft's change needs above its own, from its blocking level findings: `minor` or
/// `patch` checks that fail.
#[must_use]
pub fn level_finding(key: &str) -> bool {
    key.starts_with("g2.program:ir/version/minor") || key.starts_with("g2.program:ir/version/patch")
}

/// Asks the `version` question on draft `ir` (FS-FLOW-14): no proposed answer. Returns whether it
/// was asked now; a question already asked on this version is not asked again.
///
/// # Errors
///
/// A write error.
pub fn ask_version(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<bool, InterviewError> {
    let mut record = env.record(id)?;
    let version = working_data(env.root, ir)
        .and_then(|d| d.get("version").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default();
    if record.questions.iter().any(|q| {
        q.by == Source::Version
            && q.about.first().map(String::as_str) == Some(ir)
            && q.about.get(1) == Some(&version)
    }) {
        return Ok(false);
    }
    record.questions.push(Question {
        id: RecordId::draw(RecordKind::Question, env.ids),
        by: Source::Version,
        subject: Subject::Ir(ir.to_owned()),
        step: String::new(),
        limit: String::new(),
        bound: 0,
        question: format!(
            "This change removes or changes what {ir} provided; open a major version?"
        ),
        options: vec![
            super::Choice {
                text: YES.to_owned(),
                consequence: Some("A major version is opened and the change is kept.".into()),
            },
            super::Choice {
                text: NO.to_owned(),
                consequence: Some("The reviser changes the draft again with your words.".into()),
            },
        ],
        proposed: None,
        about: vec![ir.to_owned(), version],
        attempt: None,
        answer: None,
        asked: Some(env.clock.now()),
    });
    super::write(env.root, &record)?;
    Ok(true)
}

/// What a `version` question's answer does (FS-FLOW-14): `yes` reopens the file at the next major
/// version, with the draft's changes kept; `no` hands the person's words to the reviser.
///
/// # Errors
///
/// A write error.
pub fn version_answered(
    env: &Env<'_>,
    id: &RecordId,
    q: &Question,
    yes: bool,
    words: &str,
    author: &str,
) -> Result<(), InterviewError> {
    let Some(ir) = q.about.first().cloned() else {
        return Ok(());
    };
    if yes {
        let Some(data) = working_data(env.root, &ir) else {
            return Ok(());
        };
        let snapshot = Snapshot::read(env.root)?;
        let from = snapshot
            .frozen
            .get(&ir)
            .and_then(|c| c.keys().next_back().copied())
            .unwrap_or(Version::new(0, 0, 0));
        let mut after = data.clone();
        after["version"] = json!(from.bump(Level::Major).to_string());
        if after != data {
            let mut recorder = Recorder::new(env.root, marks(env.root)?);
            recorder.apply(&ir, &after, By::Bump, provenance(env, id))?;
        }
        let mut record = env.record(id)?;
        if let Some(h) = record.irs.iter_mut().find(|h| h.ir == ir) {
            h.to = from.bump(Level::Major).to_string();
        }
        super::write(env.root, &record)?;
        // The level findings no longer hold at a major version: Verify runs again.
        return Ok(());
    }
    // `no`: the reviser gets the person's words as a change asked on the draft.
    let fq = Question {
        question: format!("{} The person said no.", q.question),
        ..q.clone()
    };
    super::acts::upheld_on(env, id, &ir, &fq.question, words, author)
}

// ---------------------------------------------------------------------------------------------
// Rename (FS-FLOW-20).

/// One version a rename opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opening {
    /// The file.
    pub ir: String,
    /// The version it comes from.
    pub from: String,
    /// The version it opens.
    pub to: String,
    /// `major` or `minor`.
    pub level: String,
}

/// One place a rename changes or tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// The file.
    pub ir: String,
    /// The place in it.
    pub pointer: String,
    /// The value before.
    pub before: String,
    /// The value after; for prose, the same (told, not changed).
    pub after: String,
}

/// A derived name of the renamed element (FS-FLOW-20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Derived {
    /// The ID that holds the element's name as a whole part.
    pub id: String,
    /// With the part renamed and its case kept.
    pub to: String,
}

/// What `flow.preview` shows of a rename (FS-FLOW-20); a read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// The versions it would open.
    pub opens: Vec<Opening>,
    /// Every value it changes.
    pub values: Vec<Place>,
    /// The prose that names the element: told, not changed.
    pub prose: Vec<Place>,
    /// The derived names, offered to tick.
    pub derived: Vec<Derived>,
}

fn camel_parts(id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in id.chars() {
        if c.is_ascii_uppercase() && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn same_part(part: &str, name: &str) -> bool {
    let mut left = part.chars();
    let mut right = name.chars();
    match (left.next(), right.next()) {
        (Some(first), Some(other)) => {
            first.eq_ignore_ascii_case(&other) && left.as_str() == right.as_str()
        }
        _ => part.is_empty() && name.is_empty(),
    }
}

/// `candidate` with the element's name renamed, when it holds it as a whole part: its case kept.
#[must_use]
pub fn derive(candidate: &str, element: &str, to: &str) -> Option<String> {
    if candidate == element {
        return None;
    }
    let parts = camel_parts(candidate);
    let name = camel_parts(element);
    if name.is_empty() || parts.len() <= name.len() {
        return None;
    }
    let at = (0..=parts.len() - name.len()).find(|i| {
        name.iter()
            .enumerate()
            .all(|(k, n)| same_part(&parts[i + k], n))
    })?;
    let mut new = to.to_owned();
    if at == 0 && parts[0].starts_with(|c: char| c.is_ascii_lowercase()) {
        let mut c = new.chars();
        new = c.next().map_or_else(String::new, |f| {
            f.to_ascii_lowercase().to_string() + c.as_str()
        });
    }
    let mut out = String::new();
    for (i, p) in parts.iter().enumerate() {
        if i == at {
            out.push_str(&new);
        } else if i > at && i < at + name.len() {
        } else {
            out.push_str(p);
        }
    }
    Some(out)
}

/// The derived names of `element` in file `ir`: other top-level IDs holding its name as a whole
/// part.
#[must_use]
pub fn derived_names(snapshot: &Snapshot, ir: &str, element: &str, to: &str) -> Vec<Derived> {
    let Some(entry) = snapshot.working.get(ir) else {
        return Vec::new();
    };
    let mut out: Vec<Derived> = sherpa_ir::names::nameables(&entry.ir)
        .into_iter()
        .filter(|n| n.pointer.matches('/').count() == 2)
        .filter_map(|n| {
            derive(&n.id, element, to).map(|t| Derived {
                id: n.id.clone(),
                to: t,
            })
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup();
    out
}

/// A copy of the project at `root` for a trial, in the system's temporary folder; removed on drop.
struct Trial(PathBuf);

impl Trial {
    fn new(root: &Path) -> Result<Self, InterviewError> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("sherpa-trial-{}-{nanos}", std::process::id()));
        super::stage::copy_tree(root, &dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a rename did in a tree.
struct Renamed {
    opens: Vec<Opening>,
    places: Vec<sherpa_ir::refs::Ref>,
}

fn rename_error(e: sherpa_ir::refs::RenameError) -> InterviewError {
    match e {
        sherpa_ir::refs::RenameError::Refused(ds) => InterviewError::refused(
            ds.into_iter()
                .next()
                .unwrap_or_else(|| Diagnostic::error(RuleId::new("ir/rename/refused"))),
        ),
        sherpa_ir::refs::RenameError::Frozen(files) => InterviewError::refused(
            Diagnostic::error(RuleId::new("ir/rename/frozen")).with("files", files.join(", ")),
        ),
        sherpa_ir::refs::RenameError::Op(op) => InterviewError::Ir(Box::new(op)),
    }
}

/// Renames in the tree at `dir`: opens a new version of every file naming a renamed element, at
/// major when what it provides changes (or at major everywhere when `all_major`), moves the
/// requirements between them, then renames by operations `by: rename`.
fn rename_in(
    dir: &Path,
    ctx: &sherpa_ir::check::Context,
    ir: &str,
    pairs: &[(String, String)],
    all_major: bool,
    provenance: &Provenance,
) -> Result<Renamed, InterviewError> {
    let snapshot = Snapshot::read(dir)?;
    let mut places = Vec::new();
    for (old, _) in pairs {
        let Some(found) = sherpa_ir::refs::refs(&snapshot, ir, old) else {
            let path = snapshot
                .working
                .get(ir)
                .map_or_else(String::new, |e| e.path.clone());
            return Err(InterviewError::refused(
                Diagnostic::error(RuleId::new("ir/rename/not-element"))
                    .at(path, None)
                    .with("element", old.clone()),
            ));
        };
        places.extend(found);
    }
    let mut files: BTreeSet<String> = places
        .iter()
        .filter(|p| p.kind != sherpa_ir::refs::RefKind::Prose)
        .map(|p| p.ir.clone())
        .collect();
    files.insert(ir.to_owned());
    let olds: Vec<&String> = pairs.iter().map(|(o, _)| o).collect();
    let mut opens = Vec::new();
    for f in &files {
        let snapshot = Snapshot::read(dir)?;
        let Some(entry) = snapshot.working.get(f) else {
            continue;
        };
        let provides = &entry.ir.header().provides;
        let names_provided = provides.iter().any(|p| {
            olds.contains(&p)
                || sherpa_ir::names::find(&entry.ir, p)
                    .and_then(|n| entry.data.pointer(&n.pointer).cloned())
                    .is_some_and(|el| {
                        let text = sherpa_ir::hash::interface_of(&el).to_string();
                        olds.iter().any(|o| text.contains(o.as_str()))
                    })
        });
        let level = if all_major || names_provided {
            Level::Major
        } else {
            Level::Minor
        };
        let from = entry.ir.header().version;
        if entry.ir.header().status == IrStatus::Frozen {
            lifecycle::bump(dir, &snapshot, f, level, provenance.clone())?;
        }
        opens.push(Opening {
            ir: f.clone(),
            from: from.to_string(),
            to: from.bump(level).to_string(),
            level: if level == Level::Major {
                "major"
            } else {
                "minor"
            }
            .to_owned(),
        });
    }
    // The requirements between the opened files follow the new versions.
    let snapshot = Snapshot::read(dir)?;
    let new: BTreeMap<&String, &String> = opens.iter().map(|o| (&o.ir, &o.to)).collect();
    for f in &files {
        let Some(entry) = snapshot.working.get(f) else {
            continue;
        };
        let mut data = entry.data.clone();
        let mut moved = false;
        if let Some(reqs) = data.get_mut("requires").and_then(Value::as_array_mut) {
            for r in reqs {
                let target = r.get("ir").and_then(Value::as_str).map(str::to_owned);
                if let Some(t) = target
                    && let Some(v) = new.get(&t)
                {
                    r["version"] = json!(format!("^{v}"));
                    moved = true;
                }
            }
        }
        if moved {
            sherpa_ir::ops::record(
                dir,
                f,
                Some(&entry.data),
                &data,
                By::Rename,
                provenance.clone(),
            )?;
        }
    }
    for (old, to) in pairs {
        let snapshot = Snapshot::read(dir)?;
        sherpa_ir::refs::rename(dir, &snapshot, ctx, ir, old, to, provenance)
            .map_err(rename_error)?;
    }
    Ok(Renamed { opens, places })
}

/// Whether a minor version the rename opened in `dir` no longer keeps what it provided.
fn minor_broken(dir: &Path, opens: &[Opening]) -> Result<bool, InterviewError> {
    let snapshot = Snapshot::read(dir)?;
    let minors: BTreeSet<String> = opens
        .iter()
        .filter(|o| o.level == "minor")
        .filter_map(|o| snapshot.working.get(&o.ir).map(|e| e.path.clone()))
        .collect();
    Ok(sherpa_ir::integrity::check(&snapshot).iter().any(|d| {
        d.rule.as_str() == "ir/version/minor" && d.file.as_ref().is_some_and(|f| minors.contains(f))
    }))
}

fn pairs_of(
    element: &str,
    to: &str,
    derived: &[Derived],
    ticked: &[String],
) -> Vec<(String, String)> {
    let mut out = vec![(element.to_owned(), to.to_owned())];
    for d in derived {
        if ticked.contains(&d.id) {
            out.push((d.id.clone(), d.to.clone()));
        }
    }
    out
}

fn ir_context(root: &Path, targets: Option<BTreeSet<String>>) -> sherpa_ir::check::Context {
    sherpa_ir::check::Context {
        root: Some(root.to_owned()),
        targets,
        ..sherpa_ir::check::Context::default()
    }
}

/// Runs the rename in a trial copy, all major when a minor no longer keeps what it provided.
fn trial(
    root: &Path,
    targets: Option<BTreeSet<String>>,
    ir: &str,
    pairs: &[(String, String)],
) -> Result<(Trial, Renamed), InterviewError> {
    let prov = Provenance::default();
    let t = Trial::new(root)?;
    let done = rename_in(
        &t.0,
        &ir_context(&t.0, targets.clone()),
        ir,
        pairs,
        false,
        &prov,
    )?;
    if !minor_broken(&t.0, &done.opens)? {
        return Ok((t, done));
    }
    drop(t);
    let t = Trial::new(root)?;
    let done = rename_in(&t.0, &ir_context(&t.0, targets), ir, pairs, true, &prov)?;
    Ok((t, done))
}

/// `flow.preview {ir, rename: {element, to}}` (FS-FLOW-20): a read, in a copy.
///
/// # Errors
///
/// A refused rename (exit 5); `flow/not-frozen` (exit 5).
pub fn preview(
    root: &Path,
    targets: Option<BTreeSet<String>>,
    ir: &str,
    element: &str,
    to: &str,
) -> Result<Preview, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    if !snapshot
        .working
        .get(ir)
        .is_some_and(|e| e.ir.header().status == IrStatus::Frozen)
    {
        return Err(InterviewError::refused(
            Diagnostic::error(super::NOT_FROZEN).with("ir", ir.to_owned()),
        ));
    }
    let derived = derived_names(&snapshot, ir, element, to);
    let pairs = pairs_of(element, to, &[], &[]);
    let (_t, done) = trial(root, targets, ir, &pairs)?;
    let (prose, values): (Vec<_>, Vec<_>) = done
        .places
        .iter()
        .filter(|p| p.kind != sherpa_ir::refs::RefKind::Declaration || p.ir == ir)
        .map(|p| {
            let before = snapshot
                .working
                .get(&p.ir)
                .and_then(|e| e.data.pointer(&p.pointer))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let after = if p.kind == sherpa_ir::refs::RefKind::Prose {
                before.clone()
            } else {
                before.replace(&p.spelling, &p.spelling.replace(element, to))
            };
            (
                p.kind == sherpa_ir::refs::RefKind::Prose,
                Place {
                    ir: p.ir.clone(),
                    pointer: p.pointer.clone(),
                    before,
                    after,
                },
            )
        })
        .partition(|(prose, _)| *prose);
    Ok(Preview {
        opens: done.opens,
        values: values.into_iter().map(|(_, p)| p).collect(),
        prose: prose.into_iter().map(|(_, p)| p).collect(),
        derived,
    })
}

/// Starts a refactor flow (FS-FLOW-20, FS-FLOW-04): the rename's trial first; a refusal opens
/// nothing.
pub(crate) fn start_refactor(env: &Env<'_>, r: &Request) -> Result<RecordId, InterviewError> {
    let ir = r.ir.clone().unwrap_or_default();
    let element = r.element.clone().unwrap_or_default();
    let to = r.to.clone().unwrap_or_default();
    let snapshot = Snapshot::read(env.root)?;
    if !snapshot
        .working
        .get(&ir)
        .is_some_and(|e| e.ir.header().status == IrStatus::Frozen)
    {
        return Err(InterviewError::refused(
            Diagnostic::error(super::NOT_FROZEN).with("ir", ir),
        ));
    }
    let derived = derived_names(&snapshot, &ir, &element, &to);
    if let Some(bad) = r
        .derived
        .iter()
        .find(|d| !derived.iter().any(|x| &x.id == *d))
    {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_DERIVED).with("name", bad.clone()),
        ));
    }
    let pairs = pairs_of(&element, &to, &derived, &r.derived);
    let (_t, done) = trial(env.root, env.context.targets.clone(), &ir, &pairs)?;
    for o in &done.opens {
        if let Some(h) = holder(env.root, &o.ir) {
            return Err(held_by(&o.ir, &h));
        }
    }
    let brief = super::start::brief_of(env.root, &ir).unwrap_or_default();
    let title = format!("Rename {element} to {to}");
    let params = Params {
        ir: Some(ir),
        element: Some(element),
        to: Some(to),
        derived: r.derived.clone(),
        ..Params::default()
    };
    let record = open_record(env, Entry::Refactor, &title, &brief, params, r)?;
    super::write(env.root, &record)?;
    env.fail("start.record")?;
    Ok(record.id)
}

/// The refactor's one `ir` step (FS-FLOW-20): the rename in a copy, applied to the project by one
/// journaled apply; no model call.
fn rename_step(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let ir = record.params.ir.clone().unwrap_or_default();
    let element = record.params.element.clone().unwrap_or_default();
    let to = record.params.to.clone().unwrap_or_default();
    let snapshot = Snapshot::read(env.root)?;
    let derived = derived_names(&snapshot, &ir, &element, &to);
    let pairs = pairs_of(&element, &to, &derived, &record.params.derived);
    let prov = provenance(env, id);
    let t = Trial::new(env.root)?;
    let mut done = rename_in(
        &t.0,
        &ir_context(&t.0, env.context.targets.clone()),
        &ir,
        &pairs,
        false,
        &prov,
    )?;
    let t = if minor_broken(&t.0, &done.opens)? {
        drop(t);
        let t = Trial::new(env.root)?;
        done = rename_in(
            &t.0,
            &ir_context(&t.0, env.context.targets.clone()),
            &ir,
            &pairs,
            true,
            &prov,
        )?;
        t
    } else {
        t
    };
    env.fail("rename.copy")?;
    let mut record = env.record(id)?;
    record.irs = done
        .opens
        .iter()
        .map(|o| Held {
            ir: o.ir.clone(),
            from: Some(o.from.clone()),
            to: o.to.clone(),
        })
        .collect();
    let mut changes = vec![sherpa_store::Change::write(
        super::record_path(id),
        sherpa_brief::write::to_text(&record)?.into_bytes(),
    )];
    changes.extend(super::stage::diff_trees(env.root, &t.0, ".sherpa/ir")?);
    sherpa_store::apply::stage(env.root, &changes)?;
    env.fail("rename.journal")?;
    sherpa_store::apply::finish(env.root)?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Asset (FS-FLOW-21).

/// The frozen working files that bind the asset at `path`.
pub(crate) fn binding(snapshot: &Snapshot, path: &str) -> Vec<String> {
    snapshot
        .working
        .iter()
        .filter(|(_, e)| e.ir.header().assets.iter().any(|a| a.path == path))
        .map(|(id, _)| id.clone())
        .collect()
}

/// Starts an asset flow (FS-FLOW-21).
pub(crate) fn start_asset(env: &Env<'_>, r: &Request) -> Result<RecordId, InterviewError> {
    let path = r.asset.clone().unwrap_or_default();
    let snapshot = Snapshot::read(env.root)?;
    let files = binding(&snapshot, &path);
    if files.is_empty() {
        return Err(InterviewError::refused(
            Diagnostic::error(NO_BINDING).with("asset", path),
        ));
    }
    for f in &files {
        if !snapshot
            .working
            .get(f)
            .is_some_and(|e| e.ir.header().status == IrStatus::Frozen)
        {
            if let Some(h) = holder(env.root, f) {
                return Err(held_by(f, &h));
            }
            return Err(InterviewError::refused(
                Diagnostic::error(super::NOT_FROZEN).with("ir", f.clone()),
            ));
        }
        if let Some(h) = holder(env.root, f) {
            return Err(held_by(f, &h));
        }
    }
    let brief = files
        .first()
        .and_then(|f| super::start::brief_of(env.root, f))
        .unwrap_or_default();
    let params = Params {
        asset: Some(path.clone()),
        ..Params::default()
    };
    // The title is shown in the packet: the asset's own title, in words.
    let named = files
        .iter()
        .filter_map(|f| snapshot.working.get(f))
        .flat_map(|e| e.ir.header().assets.iter())
        .find(|a| a.path == path)
        .map_or_else(|| "An asset".to_owned(), |a| a.meta.title.clone());
    let title = format!("{named} changed");
    let record = open_record(env, Entry::Asset, &title, &brief, params, r)?;
    super::write(env.root, &record)?;
    env.fail("start.record")?;
    Ok(record.id)
}

/// The asset flow's one `ir` step (FS-FLOW-21): a patch version of every frozen file binding the
/// asset, recording its new hash by an operation `by: asset`.
pub(crate) fn asset_step(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    // A code flow whose token rung held goes on as an asset flow on the asset it named
    // (FS-FLOW-41).
    let path = record
        .params
        .asset
        .clone()
        .or_else(|| {
            record
                .code
                .as_ref()
                .and_then(|c| c.token.as_ref())
                .map(|t| t.asset.clone())
        })
        .unwrap_or_default();
    let bytes = std::fs::read(env.root.join(&path))?;
    let hash = Hash::of_bytes(&bytes).to_string();
    let snapshot = Snapshot::read(env.root)?;
    let files = binding(&snapshot, &path);
    let mut held = record.irs.clone();
    for f in &files {
        let snapshot = Snapshot::read(env.root)?;
        let Some(entry) = snapshot.working.get(f) else {
            continue;
        };
        if entry.ir.header().status == IrStatus::Frozen {
            let from = entry.ir.header().version;
            lifecycle::bump(env.root, &snapshot, f, Level::Patch, provenance(env, id))?;
            env.fail("asset.bump")?;
            if !held.iter().any(|h| h.ir == *f) {
                held.push(Held {
                    ir: f.clone(),
                    from: Some(from.to_string()),
                    to: from.bump(Level::Patch).to_string(),
                });
            }
        }
        let Some(data) = working_data(env.root, f) else {
            continue;
        };
        let mut after = data.clone();
        if let Some(assets) = after.get_mut("assets").and_then(Value::as_array_mut) {
            for a in assets {
                if a.get("path").and_then(Value::as_str) == Some(path.as_str()) {
                    a["hash"] = json!(hash);
                }
            }
        }
        if after != data {
            sherpa_ir::ops::record(
                env.root,
                f,
                Some(&data),
                &after,
                By::Asset,
                provenance(env, id),
            )?;
            env.fail("asset.operation")?;
        }
    }
    let mut record = env.record(id)?;
    record.irs = held;
    super::write(env.root, &record)?;
    Ok(())
}

/// The level of the step from version `from` to `to`, by name.
#[must_use]
pub fn level_name(from: &str, to: &str) -> &'static str {
    match level_between(Some(from), to) {
        Level::Major => "major",
        Level::Minor => "minor",
        Level::Patch => "patch",
    }
}
