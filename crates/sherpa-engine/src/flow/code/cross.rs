//! The cross-platform proposal (FS-FLOW-46): on the neutral route, before its packet, one call of
//! the `diffReader` role with the cross-platform prompt (label `flow.crossPlatform:<flow>`) says
//! whether the person's edit adds something a user notices. Nothing noticed asks nothing; a
//! proposal the specification's vocabulary can say is a `crossPlatform` question (`accept`, which
//! makes the flow a backport of the proposal, or `refuse`, which keeps the edit on its platform);
//! a vocabulary gap is one too (`keep`, writing the missing extension to
//! `.sherpa/followups/CH-<uuid>.yaml`, or `set aside`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Hash, RecordId};
use sherpa_model::{Block, Message, Role, Speaker};

use super::{Asking, chosen, files_hash};
use crate::flow::{FlowRecord, Source, Subject};
use crate::gate::language::LanguageRule;
use crate::interview::{Env, InterviewError};

/// The answer that takes the proposal on every platform.
pub const ACCEPT: &str = "accept";
/// The answer that keeps the edit on its platform.
pub const REFUSE: &str = "refuse";
/// The answer that keeps the edit and writes the missing extension.
pub const KEEP: &str = "keep";
/// The answer that sets the edit aside.
pub const SET_ASIDE: &str = "set aside";

/// What the cross-platform reading found (FS-FLOW-46).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossRead {
    /// The hash of the person's files it read.
    pub on: Hash,
    /// Whether a user notices the change.
    pub notices: bool,
    /// The behaviour, in platform-neutral words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub behaviour: String,
    /// How the specification would say it, when its vocabulary can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
    /// The extension the vocabulary lacks, when it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<String>,
}

fn schema() -> Value {
    json!({
        "type": "object",
        "required": ["notices"],
        "properties": {
            "notices": {"type": "boolean"},
            "behaviour": {"type": "string"},
            "proposal": {"type": "string"},
            "lowering": {"type": "object"},
            "gap": {"type": "string"}
        }
    })
}

/// Whether the cross-platform proposal was answered `accept` (FS-FLOW-46).
#[must_use]
pub fn accepted(record: &FlowRecord) -> bool {
    super::answered(record, Source::CrossPlatform, "proposal")
        .last()
        .is_some_and(|q| chosen(q).as_deref() == Some(ACCEPT))
}

/// The answer of the last cross-platform question, if any: its step and the option chosen.
#[must_use]
pub fn answer(record: &FlowRecord) -> Option<(String, String)> {
    record
        .questions
        .iter()
        .rev()
        .find(|q| q.by == Source::CrossPlatform)
        .and_then(|q| chosen(q).map(|c| (q.step.clone(), c)))
}

/// The step `cross-platform`.
///
/// # Errors
///
/// [`InterviewError`] from the call or the record.
#[expect(
    clippy::too_many_lines,
    reason = "the call, the reading, and its one question"
)]
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(c) = record.code.clone() else {
        return Ok(());
    };
    let mut blocks = vec![
        Block::Text {
            text: "The person's change, as a unified diff of the generated files:".into(),
        },
        Block::data("diff", super::diff_text(env.root, &record)),
    ];
    if let Some(i) = record.intents.last() {
        blocks.push(Block::Text {
            text: "The person's intent, in their words:".into(),
        });
        blocks.push(Block::data("intent", i.text.clone()));
    }
    blocks.extend(super::read::vocabulary(env, &c.irs));
    let call = sherpa_model::Ask {
        label: crate::interview::prompt::label(&format!("flow.crossPlatform:{id}"))?,
        role: Role::DiffReader,
        system: crate::interview::prompt::system("cross-platform.md"),
        messages: vec![Message {
            speaker: Speaker::User,
            blocks,
        }],
        tools: Vec::new(),
        schema: Some(schema()),
    };
    let output = match env.runner.call(&call, &crate::write::clarify::ir_context()) {
        Ok(a) => a.answer.output.unwrap_or(Value::Null),
        Err(stopped) if stopped.kind.is_attempt_failure() => Value::Null,
        Err(stopped) => return Err(stopped.into()),
    };
    env.fail("cross.call")?;
    super::backport::record_rungs(
        env,
        id,
        &[(
            "neutral",
            true,
            "Your intent says the change alters no behaviour the specification describes.",
        )],
    )?;
    let text = |k: &str| {
        output
            .get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let read = CrossRead {
        on: files_hash(&c)?,
        notices: output
            .get("notices")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        behaviour: text("behaviour").unwrap_or_default(),
        proposal: text("proposal"),
        gap: text("gap"),
    };
    let subject = super::feature(&record).unwrap_or_else(|| record.id.to_string());
    let rule = LanguageRule::new();
    let words = |t: &str, fallback: &str| -> String {
        if rule.check_text(t).is_empty() && env.platform.find(t).is_none() {
            t.to_owned()
        } else {
            fallback.to_owned()
        }
    };
    let behaviour = words(
        &read.behaviour,
        "Your change adds something a person notices.",
    );
    if read.notices && read.proposal.is_some() {
        super::ask(
            env,
            id,
            Asking {
                by: Source::CrossPlatform,
                subject: Subject::Ir(subject.clone()),
                step: "proposal",
                question: format!(
                    "{} Should every platform do it, by a change of the specification?",
                    behaviour.trim_end_matches('.').to_owned() + "."
                ),
                options: vec![
                    (
                        ACCEPT,
                        "The specification takes the change and every platform's code follows.",
                    ),
                    (REFUSE, "Your change stays on this platform only."),
                ],
                proposed: Some(ACCEPT),
                about: vec![subject.clone(), c.target.clone()],
            },
        )?;
    } else if read.notices && read.gap.is_some() {
        super::ask(
            env,
            id,
            Asking {
                by: Source::CrossPlatform,
                subject: Subject::Ir(subject.clone()),
                step: "gap",
                question: format!(
                    "{} The specification cannot say this yet. Keep your change on this platform and note what the specification lacks, or set it aside?",
                    behaviour.trim_end_matches('.').to_owned() + "."
                ),
                options: vec![
                    (
                        KEEP,
                        "Your change stays on this platform and the missing extension is noted for later.",
                    ),
                    (SET_ASIDE, "Your change is not kept."),
                ],
                proposed: Some(KEEP),
                about: vec![subject.clone(), c.target.clone()],
            },
        )?;
    }
    let mut record = env.record(id)?;
    if let Some(c) = record.code.as_mut() {
        c.cross = Some(read);
    }
    crate::flow::write(env.root, &record)?;
    Ok(())
}

/// The follow-up of a vocabulary gap kept (FS-FLOW-46): `.sherpa/followups/CH-<uuid>.yaml`, never
/// applied.
#[must_use]
pub fn followup_path(id: &RecordId) -> String {
    format!(".sherpa/followups/{id}.yaml")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Followup<'a> {
    flow: RecordId,
    target: &'a str,
    behaviour: &'a str,
    extension: &'a str,
}

/// Writes the follow-up of the flow's vocabulary gap.
///
/// # Errors
///
/// A write error.
pub fn write_followup(env: &Env<'_>, record: &FlowRecord) -> Result<(), InterviewError> {
    let Some(c) = &record.code else {
        return Ok(());
    };
    let Some(x) = &c.cross else {
        return Ok(());
    };
    let text = sherpa_brief::write::to_text(&Followup {
        flow: record.id,
        target: &c.target,
        behaviour: &x.behaviour,
        extension: x.gap.as_deref().unwrap_or_default(),
    })?;
    sherpa_store::write_atomic(&env.root.join(followup_path(&record.id)), text.as_bytes())?;
    Ok(())
}
