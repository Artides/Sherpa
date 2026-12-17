//! The scenario writer (FS-WRITE-28…30): a context of the file's vocabulary built by program from
//! an allowlist, never its behaviour; scenarios added as one operation `by: scenario` and run, a
//! failing one kept and reported; proposed scenarios added only by a person's act.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId};
use sherpa_ir::Kind;
use sherpa_ir::ops::{By, working_path};
use sherpa_ir::project::Snapshot;
use sherpa_model::{Block, Message, Role, Speaker};

use super::clarify::{ir_context, require_confirmed, system};
use super::record::{Recorder, log_of, marks, working_data};
use super::{context, revise};
use crate::flow::{self, TurnMark};
use crate::interview::{Env, InterviewError, ask_about, prompt, rounds_answered};

/// A scenario writer's context that holds behaviour or a person's code (FS-WRITE-28, exit 5).
pub const CONTEXT_REFUSED: RuleId = RuleId::new("scenario/context-refused");
/// A scenario whose ID the file already has (FS-WRITE-29).
pub const DUPLICATE_ID: RuleId = RuleId::new("scenario/duplicate-id");
/// A scenario that fails when run: reported for Verify and the reviser, not refused (FS-WRITE-29).
pub const FAILS: RuleId = RuleId::new("ir/scenario/fails");

/// The keys that hold behaviour: never in a scenario writer's context (FS-WRITE-28).
pub const BEHAVIOUR: [&str; 16] = [
    "transitions",
    "guard",
    "when",
    "visibleWhen",
    "enabledWhen",
    "condition",
    "assign",
    "effects",
    "steps",
    "invariants",
    "expression",
    "entry",
    "exit",
    "run",
    "where",
    "scenarios",
];

/// The keys of expressions or wiring a vocabulary drops besides behaviour: values computed by
/// expressions (`initial` of a field excepted), and the parts of a use case's flow.
const DROPPED: [&str; 8] = [
    "in",
    "value",
    "else",
    "onSuccess",
    "onFailure",
    "handling",
    "requires",
    "hooks",
];

/// `value` with every key of behaviour removed, at any depth.
fn strip(value: &Value) -> Value {
    match value {
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(k, _)| !BEHAVIOUR.contains(&k.as_str()) && !DROPPED.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), strip(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
        other => other.clone(),
    }
}

/// The vocabulary of a file (FS-WRITE-28): its IDs, titles and descriptions, types, parameters,
/// states, events, fields, view nodes with their text keys and the events actions send, each
/// screen's initial state, the catalogue's keys; no transition, guard, condition, assignment,
/// effect, step, invariant or expression.
#[must_use]
pub fn vocabulary(data: &Value) -> Value {
    let mut v = strip(data);
    if let Some(o) = v.as_object_mut() {
        for k in [
            "sherpa",
            "status",
            "frozen",
            "origin",
            "ladder",
            "risk",
            "discretion",
            "nonFunctional",
            "profiles",
            "citations",
            "assumptions",
        ] {
            o.remove(k);
        }
    }
    sends_only(&mut v);
    v
}

/// Keeps only the event of each `send`: the arguments an action sends are expressions.
fn sends_only(out: &mut Value) {
    match out {
        Value::Object(o) => {
            if let Some(Value::Object(send)) = o.get_mut("send") {
                send.retain(|k, _| k == "event");
            }
            o.values_mut().for_each(sends_only);
        }
        Value::Array(a) => a.iter_mut().for_each(sends_only),
        _ => {}
    }
}

/// Whether `text` holds a key of behaviour: `key:` or `"key":` after the start of a line, a space,
/// a brace or a comma.
fn holds_behaviour(text: &str) -> Option<&'static str> {
    BEHAVIOUR.iter().copied().find(|k| {
        let plain = format!("{k}:");
        let quoted = format!("\"{k}\":");
        text.match_indices(&plain).any(|(i, _)| {
            text[..i]
                .chars()
                .next_back()
                .is_none_or(|c| c.is_whitespace() || matches!(c, '{' | ',' | '-'))
        }) || text.contains(&quoted)
    })
}

/// Refuses a scenario writer's context (FS-WRITE-28): a data element holding a key of behaviour,
/// or what a writer never reads (FS-WRITE-02), is `scenario/context-refused`, exit 5.
///
/// # Errors
///
/// [`InterviewError::Refused`] with the refusal.
pub fn refuse(blocks: &[Block]) -> Result<(), InterviewError> {
    context::refuse(blocks).map_err(|e| match e {
        InterviewError::Refused(d) => InterviewError::refused(
            Diagnostic::error(CONTEXT_REFUSED).with("reason", d.rule.to_string()),
        ),
        other => other,
    })?;
    for block in blocks {
        if let Block::Data { source, text, .. } = block
            && let Some(key) = holds_behaviour(text)
        {
            return Err(InterviewError::refused(
                Diagnostic::error(CONTEXT_REFUSED)
                    .with("source", source.clone())
                    .with("key", key),
            ));
        }
    }
    Ok(())
}

/// The scenario writer's context of the draft `ir` (FS-WRITE-28): the confirmed brief, the
/// decision log's author entries, the conventions, the file's existing scenarios, the file's
/// vocabulary, its catalogue's source-language texts and the vocabulary of what it requires.
///
/// # Errors
///
/// A record that does not read; the refusal of [`refuse`].
pub fn context_of(
    env: &Env<'_>,
    brief: &sherpa_brief::Brief,
    ir: &str,
    data: &Value,
) -> Result<Vec<Block>, InterviewError> {
    let touching: BTreeSet<String> = std::iter::once(ir.to_owned()).collect();
    let mut blocks = context::author_blocks(env.root, brief, &touching, &BTreeSet::new())?;
    let existing = data.get("scenarios").cloned().unwrap_or_else(|| json!([]));
    blocks.push(Block::Text {
        text: format!("The existing scenarios of {ir} (their IDs are taken):"),
    });
    blocks.push(Block::Text {
        text: existing
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.get("id").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(", "),
    });
    blocks.push(Block::Text {
        text: format!("The vocabulary of {ir}:"),
    });
    blocks.push(Block::data(
        format!("{}#vocabulary", working_path(ir)),
        serde_json::to_string_pretty(&vocabulary(data)).unwrap_or_default(),
    ));
    if let Some((path, language, _)) = super::strings::catalogue_of(data)
        && let Ok(text) = std::fs::read_to_string(env.root.join(&path))
    {
        let rows = sherpa_ir::catalogue::rows(&text);
        let column = rows
            .first()
            .and_then(|h| h.iter().position(|c| *c == language))
            .unwrap_or(1);
        let lines: Vec<String> = rows
            .iter()
            .skip(1)
            .filter_map(|r| Some(format!("{}: {}", r.first()?, r.get(column)?)))
            .collect();
        blocks.push(Block::Text {
            text: format!("The catalogue's {language} texts:"),
        });
        blocks.push(Block::data(path, lines.join("\n")));
    }
    for req in data
        .get("requires")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(provider) = req.get("ir").and_then(Value::as_str) else {
            continue;
        };
        if let Some(p) = working_data(env.root, provider) {
            blocks.push(Block::data(
                format!("{}#vocabulary", working_path(provider)),
                serde_json::to_string_pretty(&vocabulary(&p)).unwrap_or_default(),
            ));
        }
    }
    refuse(&blocks)?;
    Ok(blocks)
}

/// The schema of a scenario writer's answer.
fn answer_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["scenarios"],
        "properties": {"scenarios": {"type": "array", "items": {"type": "object"}}}
    })
}

/// The data hash of the draft when the step started: the `from` of the step's operation when it
/// was already recorded, otherwise the draft's.
fn start_hash(
    root: &std::path::Path,
    ir: &str,
    mark: usize,
    data: &Value,
) -> Result<Hash, InterviewError> {
    let log = log_of(root, ir);
    if let Some(Ok(op)) = log.lines.get(mark)
        && let Some(from) = op.from
    {
        return Ok(from);
    }
    Ok(sherpa_ir::hash::data_hash(data)?)
}

/// The scenario writer's step on the draft `ir` of flow `id` (FS-WRITE-28, FS-WRITE-29).
///
/// # Errors
///
/// `write/brief-unconfirmed`, `scenario/context-refused`, a stopped call, a write error. Reaching
/// the bound is not an error: the flow waits on a question to a person.
#[expect(
    clippy::too_many_lines,
    reason = "the step: its mark, the calls and their checks, the recording, the report"
)]
pub fn run(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let brief = require_confirmed(env, &record)?;
    let hash = brief.hash()?;
    let Some(data) = working_data(env.root, ir) else {
        return finish(env, id, ir);
    };
    let kind = match data.get("kind").and_then(Value::as_str) {
        Some("composition") => Kind::Composition,
        _ => Kind::Feature,
    };
    let logs = match &record.writing.turn {
        Some(m) if m.ir.as_deref() == Some(ir) && m.brief == hash => m.logs.clone(),
        _ => {
            let logs = marks(env.root)?;
            record.writing.turn = Some(TurnMark {
                kind,
                brief: hash,
                ir: Some(ir.to_owned()),
                logs: logs.clone(),
            });
            flow::write(env.root, &record)?;
            env.fail("scenario.mark")?;
            logs
        }
    };
    let mark = logs.get(ir).copied().unwrap_or(0);
    if log_of(env.root, ir).lines.len() > mark {
        return finish(env, id, ir);
    }
    let start = start_hash(env.root, ir, mark, &data)?;
    let blocks = context_of(env, &brief, ir, &data)?;
    let step_name = format!("scenario.write:{ir}");
    let bound = env.settings.writer_attempts;
    let first = rounds_answered(&record, &step_name) * bound + 1;
    let mut reasons: Vec<String> = Vec::new();
    let mut recorder = Recorder::new(env.root, logs);
    for k in first..first + bound {
        let mut messages = blocks.clone();
        messages.push(Block::Text {
            text:
                "Write scenarios that pin the behaviour the brief states, in the file's vocabulary."
                    .into(),
        });
        if !reasons.is_empty() {
            messages.push(Block::Text {
                text: prompt::reasons_text(&reasons),
            });
        }
        let call = sherpa_model::Ask {
            label: prompt::label(&format!("scenario.write:{ir}:{}:{k}", start.short(8)))?,
            role: Role::ScenarioWriter,
            system: system("scenario-writer.md"),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks: messages,
            }],
            tools: Vec::new(),
            schema: Some(answer_schema()),
        };
        let answered = match env.runner.call(&call, &ir_context()) {
            Ok(a) => a,
            Err(stop) if stop.kind.is_attempt_failure() => {
                reasons = vec![stop.diagnostic.rule.to_string()];
                continue;
            }
            Err(stop) => return Err(stop.into()),
        };
        let added: Vec<Value> = answered
            .answer
            .output
            .as_ref()
            .and_then(|o| o.get("scenarios"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        match add(&data, &added) {
            Err(found) => reasons = found.iter().map(prompt::reason).collect(),
            Ok(None) => return finish(env, id, ir),
            Ok(Some(after)) => {
                // Scenarios name what the file uses: its pins follow them (02 FS-IR-66).
                let mut one = [(ir.to_owned(), after)];
                super::kinds::pin(env, &brief, &Snapshot::read(env.root)?, &mut one);
                let [(_, after)] = one;
                let provenance = revise::provenance(
                    env,
                    &record,
                    Role::ScenarioWriter,
                    &answered.resolved.model,
                );
                match recorder.apply(ir, &after, By::Scenario, provenance) {
                    Ok(_) => {
                        env.fail("scenario.operation")?;
                        report(env, ir)?;
                        return finish(env, id, ir);
                    }
                    Err(InterviewError::Ir(e)) => match *e {
                        sherpa_ir::ops::OpError::Invalid(found) => {
                            reasons = found.iter().map(prompt::reason).collect();
                        }
                        other => return Err(InterviewError::Ir(Box::new(other))),
                    },
                    Err(e) => return Err(e),
                }
            }
        }
    }
    let record = env.record(id)?;
    ask_about(
        env,
        &record,
        crate::flow::Subject::Ir(ir.to_owned()),
        &step_name,
        "writerAttempts",
        bound,
        &reasons,
    )
}

/// The draft's data with `added` appended to its scenarios; `None` when nothing is added.
///
/// # Errors
///
/// `scenario/duplicate-id` for every scenario whose ID the file already has, or that the answer
/// repeats: the whole answer is refused.
pub fn add(data: &Value, added: &[Value]) -> Result<Option<Value>, Vec<Diagnostic>> {
    if added.is_empty() {
        return Ok(None);
    }
    let mut ids: BTreeSet<String> = data
        .get("scenarios")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    let mut found = Vec::new();
    for (i, s) in added.iter().enumerate() {
        let sid = s
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if !ids.insert(sid.clone()) {
            found.push(
                Diagnostic::error(DUPLICATE_ID)
                    .pointer(format!("/scenarios/{i}"))
                    .with("id", sid),
            );
        }
    }
    if !found.is_empty() {
        return Err(found);
    }
    let mut after = data.clone();
    if let Some(o) = after.as_object_mut() {
        let list = o
            .entry("scenarios")
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(a) = list.as_array_mut() {
            a.extend(added.iter().cloned());
        }
    }
    Ok(Some(after))
}

/// Runs the scenarios of the feature `ir` (04 FS-SEM-18) and reports each failing one
/// (`ir/scenario/fails`) in the run log, for Verify and the reviser (FS-WRITE-29).
///
/// # Errors
///
/// [`InterviewError::Io`] when the project cannot be read; a run log that cannot be appended.
pub fn report(env: &Env<'_>, ir: &str) -> Result<Vec<Diagnostic>, InterviewError> {
    let out = failing(env.root, ir)?;
    for d in &out {
        let mut fields = Map::new();
        fields.insert("ir".into(), json!(ir));
        fields.insert("rule".into(), json!(d.rule.as_str()));
        fields.insert("pointer".into(), json!(d.pointer));
        env.runner.log().append("scenario-fails", fields)?;
    }
    Ok(out)
}

/// The scenarios of the feature `ir` that fail when run: `ir/scenario/fails` at each.
///
/// # Errors
///
/// [`InterviewError::Io`] when the project cannot be read.
pub fn failing(root: &std::path::Path, ir: &str) -> Result<Vec<Diagnostic>, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    let Some(entry) = snapshot.working.get(ir) else {
        return Ok(Vec::new());
    };
    let mut sink = Vec::new();
    let links = sherpa_ir::link::link(&snapshot, &mut sink);
    let prepared = sherpa_sem::scenarios::Prepared::new(&snapshot, &links, entry, Some(root));
    let program = prepared.program();
    let names: Vec<String> = entry
        .data
        .get("scenarios")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    Ok(sherpa_sem::scenarios::run_all(&program)
        .into_iter()
        .filter(|(_, r)| !r.passed())
        .map(|(name, _)| {
            let i = names.iter().position(|n| *n == name).unwrap_or(0);
            Diagnostic::error(FAILS)
                .at(entry.path.clone(), None)
                .pointer(format!("/scenarios/{i}"))
                .with("scenario", name)
        })
        .collect())
}

/// Records that the scenario writer's step on `ir` ended.
fn finish(env: &Env<'_>, id: &RecordId, ir: &str) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    record.writing.scenarios.insert(ir.to_owned());
    record.writing.turn = None;
    flow::write(env.root, &record)?;
    Ok(())
}

/// Adds the proposed scenarios a person accepted, in one act (FS-WRITE-30): one operation
/// `by: scenario`, each proposal with the ID and title the act gives or its generated ones; no
/// model call.
///
/// # Errors
///
/// `scenario/duplicate-id` as a refusal (exit 5); a write error.
pub fn accept(
    env: &Env<'_>,
    id: &RecordId,
    ir: &str,
    accepted: &[(Value, Option<(String, String)>)],
) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(data) = working_data(env.root, ir) else {
        return Ok(());
    };
    let named: Vec<Value> = accepted
        .iter()
        .map(|(s, name)| {
            let mut s = s.clone();
            if let (Some((sid, title)), Some(o)) = (name, s.as_object_mut()) {
                o.insert("id".into(), json!(sid));
                o.insert("title".into(), json!(title));
            }
            s
        })
        .collect();
    let after = match add(&data, &named) {
        Ok(Some(a)) => a,
        Ok(None) => return Ok(()),
        Err(found) => {
            return Err(InterviewError::refused(
                found
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| Diagnostic::error(DUPLICATE_ID)),
            ));
        }
    };
    let brief = super::current_brief(env, &record)?;
    let mut one = [(ir.to_owned(), after)];
    super::kinds::pin(env, &brief, &Snapshot::read(env.root)?, &mut one);
    let [(_, after)] = one;
    let mut recorder = Recorder::new(env.root, marks(env.root)?);
    let provenance = sherpa_ir::ops::Provenance {
        role: None,
        model: None,
        run: Some(record.id.to_string()),
        at: Some(env.clock.now().to_string()),
    };
    recorder.apply(ir, &after, By::Scenario, provenance)?;
    Ok(())
}
