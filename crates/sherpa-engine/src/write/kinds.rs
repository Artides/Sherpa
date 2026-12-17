//! The writer's turn of one kind (FS-WRITE-12…22): one call per kind and attempt, typed answers
//! validated against the full schema of the kind and emitted canonically by the engine, recorded
//! as operations `by: write`; then the project is checked, a broken draft repaired, and the bound
//! ends in a question to a person.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId, Severity};
use sherpa_brief::Brief;
use sherpa_brief::model::By as BriefBy;
use sherpa_ir::Kind;
use sherpa_ir::ops::{By, working_path};
use sherpa_ir::project::Snapshot;
use sherpa_model::{Block, Message, Role, Speaker, SystemPart};

use super::ask::{self, Ask};
use super::clarify::{ir_context, open_link, require_confirmed, system};
use super::record::{Recorder, marks, working_data};
use super::revise::{self, RevOp};
use super::status::KIND_ORDER;
use super::strings::{self, Texts};
use super::{EMPTY, context, sources};
use crate::flow::{self, FlowRecord, Kind as FlowKind, KindTurn, Subject, TurnMark};
use crate::interview::view::View;
use crate::interview::{Env, InterviewError, ask_about, prompt, rounds_answered};

/// A file whose ID is not an IR ID (FS-WRITE-14).
pub const PATH: RuleId = RuleId::new("write/path");
/// A file of another kind than the call's (FS-WRITE-14).
pub const KIND: RuleId = RuleId::new("write/kind");
/// A file that is frozen (FS-WRITE-14).
pub const FROZEN: RuleId = RuleId::new("write/frozen");
/// A new file over one the app has, in a new-feature flow (FS-WRITE-14).
pub const EXISTS: RuleId = RuleId::new("write/exists");
/// An edit of a file the app does not have (FS-WRITE-21).
pub const UNKNOWN_FILE: RuleId = RuleId::new("write/unknown-file");

/// The keys the engine sets on every file; a writer's data holds none of them (FS-WRITE-13).
const ENGINE_KEYS: [&str; 4] = ["sherpa", "kind", "status", "frozen"];

/// The schema of a writer's answer (FS-WRITE-13): `files`, `edits`, `ask`. A file's data is checked
/// against its kind's full schema by program, so its diagnostics go back by JSON Pointer.
#[must_use]
pub fn answer_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "files": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["data"],
                    "properties": {
                        "data": {"type": "object"},
                        "texts": {
                            "type": "object",
                            "additionalProperties": {
                                "type": "object",
                                "additionalProperties": {"type": "string"}
                            }
                        }
                    }
                }
            },
            "edits": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["ir", "level", "operations"],
                    "properties": {
                        "ir": {"type": "string"},
                        "level": {"enum": ["patch", "minor", "major"]},
                        "operations": revise::operations_schema()
                    }
                }
            },
            "ask": {"type": "array", "items": ask::ask_schema()}
        }
    })
}

/// The schema of a repair answer: operations, as the reviser's (FS-WRITE-16, FS-WRITE-24).
fn repair_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["operations"],
        "properties": {"operations": revise::operations_schema()}
    })
}

/// Whether `id` is an IR ID.
fn is_ir_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('.').all(|part| {
            let mut chars = part.chars();
            chars.next().is_some_and(|c| c.is_ascii_lowercase())
                && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

/// The context the IR checks run in (02 FS-IR-83): the brief's entry IDs, the project's targets.
pub(crate) fn check_context(env: &Env<'_>, brief: &Brief) -> sherpa_ir::check::Context {
    sherpa_ir::check::Context {
        root: Some(env.root.to_owned()),
        brief: Some(brief.entries().iter().map(|e| e.id().to_string()).collect()),
        decisions: None,
        rules: None,
        targets: env.context.targets.clone(),
        context_tokens: None,
    }
}

/// The working files of `kind`, by IR ID.
fn files_of(snapshot: &Snapshot, kind: Kind) -> Vec<String> {
    snapshot
        .working
        .iter()
        .filter(|(_, e)| e.ir.kind() == kind)
        .map(|(id, _)| id.clone())
        .collect()
}

/// The error diagnostics of the checks located in the files of `kind`, scenario runs aside (they
/// are the scenario writer's and Verify's, FS-WRITE-29).
fn kind_errors(
    snapshot: &Snapshot,
    ctx: &sherpa_ir::check::Context,
    kind: Kind,
) -> Vec<Diagnostic> {
    let paths: BTreeSet<String> = snapshot
        .working
        .values()
        .filter(|e| e.ir.kind() == kind)
        .map(|e| e.path.clone())
        .collect();
    sherpa_ir::check::check(snapshot, ctx)
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .filter(|d| d.file.as_ref().is_some_and(|f| paths.contains(f)))
        .filter(|d| !d.rule.as_str().starts_with("ir/scenario/"))
        .collect()
}

/// What applying one answer gave.
#[derive(Debug, Default)]
struct Applied {
    /// Refusals of FS-WRITE-13/14: files not written.
    refused: Vec<Diagnostic>,
    /// The asks, when the kind answered with questions (FS-WRITE-15).
    asks: Vec<Ask>,
}

/// The data the engine emits for one file of a writer's answer: the engine's keys set, the
/// version kept or `0.1.0`, no pins (the engine writes them), no scenarios (the scenario writer's),
/// the draft's scenarios kept.
fn prepare(kind: Kind, mut data: Value, existing: Option<&Value>) -> Value {
    let Some(o) = data.as_object_mut() else {
        return data;
    };
    for k in ENGINE_KEYS {
        o.remove(k);
    }
    o.remove("scenarios");
    if let Some(reqs) = o.get_mut("requires").and_then(Value::as_array_mut) {
        for r in reqs.iter_mut().filter_map(Value::as_object_mut) {
            r.remove("pinned");
        }
    }
    if let Some(assets) = o.get_mut("assets").and_then(Value::as_array_mut) {
        for a in assets.iter_mut().filter_map(Value::as_object_mut) {
            a.remove("hash");
        }
    }
    let version = existing
        .and_then(|e| e.get("version").cloned())
        .unwrap_or_else(|| json!("0.1.0"));
    let mut out = Map::new();
    out.insert("sherpa".into(), json!("1.0"));
    out.insert("kind".into(), json!(kind.name()));
    out.insert("id".into(), o.remove("id").unwrap_or(Value::Null));
    out.insert("version".into(), version);
    out.insert("status".into(), json!("draft"));
    out.extend(std::mem::take(o));
    if matches!(kind, Kind::Feature | Kind::Composition) {
        let kept = existing
            .and_then(|e| e.get("scenarios"))
            .cloned()
            .unwrap_or_else(|| json!([]));
        out.insert("scenarios".into(), kept);
    }
    Value::Object(out)
}

/// The schema failures of `data` as diagnostics `schema/<keyword>` at their pointers.
fn schema_failures(kind: Kind, data: &Value, id: &str) -> Vec<Diagnostic> {
    sherpa_ir::load::validate(kind, data)
        .into_iter()
        .map(|(pointer, keyword, params)| {
            let mut d = Diagnostic::error(RuleId::owned(format!("schema/{keyword}")))
                .at(working_path(id), None)
                .pointer(pointer);
            for (k, v) in params {
                d = d.with(k, v);
            }
            d
        })
        .collect()
}

/// The kind whose schema `data` (with the engine's keys) passes, when not `kind`'s.
fn other_kind(kind: Kind, data: &Value) -> Option<Kind> {
    if let Some(k) = data
        .get("kind")
        .and_then(|k| serde_json::from_value::<Kind>(k.clone()).ok())
        && k != kind
    {
        return Some(k);
    }
    if sherpa_ir::load::validate(kind, &prepare(kind, data.clone(), None)).is_empty() {
        return None;
    }
    KIND_ORDER
        .into_iter()
        .filter(|k| *k != kind)
        .find(|k| sherpa_ir::load::validate(*k, &prepare(*k, data.clone(), None)).is_empty())
}

/// The run of the writer's turn of `kind` on flow `id` (FS-WRITE-12).
///
/// # Errors
///
/// `write/brief-unconfirmed`, a refused context, a stopped call, `write/empty`, a write error.
/// Reaching the bound is not an error: the flow then waits on a question to a person.
pub fn run(env: &Env<'_>, id: &RecordId, kind: Kind) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let brief = require_confirmed(env, &record)?;
    let hash = brief.hash()?;
    if record.writing.done(kind).is_some_and(|k| k.brief == hash) {
        return Ok(());
    }
    let mark = match &record.writing.turn {
        Some(m) if m.kind == kind && m.brief == hash && m.ir.is_none() => m.logs.clone(),
        _ => {
            let logs = marks(env.root)?;
            record.writing.turn = Some(TurnMark {
                kind,
                brief: hash,
                ir: None,
                logs: logs.clone(),
            });
            flow::write(env.root, &record)?;
            env.fail("write.mark")?;
            logs
        }
    };
    let mut recorder = Recorder::new(env.root, mark);
    let ctx = check_context(env, &brief);
    let step = format!("ir.write:{}:{}:{}", brief.id, hash.short(8), kind.name());
    let bound = env.settings.writer_attempts;
    let start = rounds_answered(&record, &step) * bound + 1;
    let mut reasons: Vec<Diagnostic> = Vec::new();
    let mut repairable = false;
    for k in start..start + bound {
        if repairable && k > start {
            repair(env, &record, &mut recorder, &brief, kind, k, &reasons)?;
        } else {
            let applied = write_attempt(env, &record, &mut recorder, &brief, kind, k, &reasons)?;
            if !applied.asks.is_empty() {
                let view = View::load(env.root, &record)?;
                open_link(
                    env,
                    &record,
                    &view,
                    &brief,
                    &applied.asks,
                    BriefBy::IrWriter,
                )?;
                return Ok(());
            }
            if !applied.refused.is_empty() {
                let snapshot = Snapshot::read(env.root)?;
                reasons = applied.refused;
                reasons.extend(kind_errors(&snapshot, &ctx, kind));
                repairable = false;
                continue;
            }
        }
        let snapshot = Snapshot::read(env.root)?;
        let mut errors = kind_errors(&snapshot, &ctx, kind);
        for f in files_of(&snapshot, kind) {
            if let Some(e) = snapshot.working.get(&f) {
                errors.extend(sources::check(env.root, &e.data));
            }
        }
        if errors.is_empty() {
            return end(env, id, kind, hash, &snapshot);
        }
        repairable = snapshot
            .invalid
            .iter()
            .all(|i| !files_of(&snapshot, kind).contains(i));
        reasons = errors;
    }
    let reasons: Vec<String> = reasons.iter().map(prompt::reason).collect();
    let record = env.record(id)?;
    ask_about(
        env,
        &record,
        Subject::Ir(kind.name().to_owned()),
        &step,
        "writerAttempts",
        bound,
        &reasons,
    )
}

/// Ends the kind's turn: its files are recorded in the flow, and the turn's mark cleared.
fn end(
    env: &Env<'_>,
    id: &RecordId,
    kind: Kind,
    hash: Hash,
    snapshot: &Snapshot,
) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let files = files_of(snapshot, kind);
    if kind == Kind::Composition && record.kind == FlowKind::Create && snapshot.working.is_empty() {
        return Err(InterviewError::Record(Box::new(
            Diagnostic::error(EMPTY).with("flow", id.to_string()),
        )));
    }
    record.writing.kinds.retain(|k| k.kind != kind);
    record.writing.kinds.push(KindTurn {
        kind,
        brief: hash,
        files,
    });
    record.writing.turn = None;
    flow::write(env.root, &record)?;
    Ok(())
}

/// One writer call of the kind's turn, its answer applied (FS-WRITE-13…15, FS-WRITE-19…21).
#[expect(
    clippy::too_many_lines,
    reason = "the call, then each file's checks and its emission in order"
)]
fn write_attempt(
    env: &Env<'_>,
    record: &FlowRecord,
    recorder: &mut Recorder<'_>,
    brief: &Brief,
    kind: Kind,
    attempt: u32,
    reasons: &[Diagnostic],
) -> Result<Applied, InterviewError> {
    let hash = brief.hash()?;
    let snapshot = Snapshot::read(env.root)?;
    let earlier: Vec<String> = KIND_ORDER
        .iter()
        .take_while(|k| **k != kind)
        .flat_map(|k| files_of(&snapshot, *k))
        .collect();
    // The files of this kind the turn started with: a file written by a stopped run of the same
    // turn is not shown, so the call run again is the same call (FS-WRITE-32, FS-WRITE-35).
    let started: Option<&BTreeMap<String, usize>> = record.writing.turn.as_ref().map(|m| &m.logs);
    let own: Vec<String> = files_of(&snapshot, kind)
        .into_iter()
        .filter(|id| started.is_none_or(|logs| logs.get(id).is_some_and(|n| *n > 0)))
        .collect();
    let touching: BTreeSet<String> = own.iter().cloned().collect();
    let unseen: BTreeSet<String> = files_of(&snapshot, kind)
        .iter()
        .filter(|f| !own.contains(f))
        .filter_map(|f| snapshot.working.get(f))
        .flat_map(|e| {
            e.data
                .get("assets")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|a| a.get("path").and_then(Value::as_str))
                .filter(|p| strings::is_catalogue(p))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let mut blocks = context::author_blocks(env.root, brief, &touching, &unseen)?;
    let mut seen = earlier.clone();
    seen.extend(own.iter().cloned());
    if !seen.is_empty() {
        blocks.push(Block::Text {
            text: "The IR files written so far:".into(),
        });
        blocks.extend(context::file_blocks(env.root, &seen));
    }
    blocks.push(Block::Text {
        text: format!(
            "Write the {} files the brief needs, or ask. Return each file's data without sherpa, kind, status and frozen.",
            kind.name()
        ),
    });
    if !reasons.is_empty() {
        blocks.push(Block::Text {
            text: prompt::reasons_text(&reasons.iter().map(prompt::reason).collect::<Vec<_>>()),
        });
    }
    context::refuse(&blocks)?;
    let mut system = system("ir-writer.md");
    system.push(SystemPart::new(format!(
        "The JSON Schema of a {} file:\n{}",
        kind.name(),
        serde_json::to_string(&sherpa_ir::schema::schema(kind)).unwrap_or_default()
    )));
    let call = sherpa_model::Ask {
        label: prompt::label(&format!(
            "ir.write:{}:{}:{}:{attempt}",
            brief.id,
            hash.short(8),
            kind.name()
        ))?,
        role: Role::IrWriter,
        system,
        messages: vec![Message {
            speaker: Speaker::User,
            blocks,
        }],
        tools: Vec::new(),
        schema: Some(answer_schema()),
    };
    let answered = match env.runner.call(&call, &ir_context()) {
        Ok(a) => a,
        Err(stop) if stop.kind.is_attempt_failure() => {
            return Ok(Applied {
                refused: vec![*stop.diagnostic],
                asks: Vec::new(),
            });
        }
        Err(stop) => return Err(stop.into()),
    };
    let output = answered.answer.output.clone().unwrap_or(Value::Null);
    let provenance = revise::provenance(env, record, Role::IrWriter, &answered.resolved.model);
    let mut out = Applied::default();
    let asks: Vec<Ask> = output
        .get("ask")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    if !asks.is_empty() {
        let view = View::load(env.root, record)?;
        let links: Vec<&sherpa_brief::Link> = view
            .flow_links()
            .filter(|l| l.kind == sherpa_brief::model::LinkKind::Clarify)
            .collect();
        match ask::filter(asks, brief, &ask::answered_asks(&links)) {
            Ok(f) if !f.kept.is_empty() => {
                out.asks = f.kept;
                return Ok(out);
            }
            Ok(_) => {}
            Err(found) => {
                out.refused = found;
                return Ok(out);
            }
        }
    }
    let mut candidates: Vec<(String, Value)> = Vec::new();
    let files = output
        .get("files")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (i, f) in files.iter().enumerate() {
        let data = f.get("data").cloned().unwrap_or(Value::Null);
        let fid = data
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let at = format!("/files/{i}");
        if !is_ir_id(&fid) {
            out.refused
                .push(Diagnostic::error(PATH).pointer(at).with("id", fid));
            continue;
        }
        if let Some(other) = other_kind(kind, &data) {
            out.refused.push(
                Diagnostic::error(KIND)
                    .pointer(at)
                    .with("id", fid)
                    .with("kind", other.name()),
            );
            continue;
        }
        let existing = snapshot.working.get(&fid);
        if existing.is_some_and(|e| e.ir.header().status == sherpa_ir::model::Status::Frozen) {
            out.refused
                .push(Diagnostic::error(FROZEN).pointer(at).with("id", fid));
            continue;
        }
        if record.kind != FlowKind::Create && snapshot.frozen.contains_key(&fid) {
            out.refused
                .push(Diagnostic::error(EXISTS).pointer(at).with("id", fid));
            continue;
        }
        let mut full = prepare(kind, data, existing.map(|e| &e.data));
        let texts: Texts = f
            .get("texts")
            .cloned()
            .and_then(|t| serde_json::from_value(t).ok())
            .unwrap_or_default();
        // The engine writes the assets' hashes after the schema check: the check sees a stand-in.
        let mut shown = full.clone();
        if let Some(assets) = shown.get_mut("assets").and_then(Value::as_array_mut) {
            for a in assets.iter_mut().filter_map(Value::as_object_mut) {
                a.entry("hash")
                    .or_insert_with(|| json!(Hash::of_bytes(b"").to_string()));
            }
        }
        let failures = schema_failures(kind, &shown, &fid);
        if !failures.is_empty() {
            out.refused.extend(failures);
            continue;
        }
        strings::add_rows(env.root, &full, &texts)?;
        sources::snapshot(env.root, &mut full)?;
        strings::hash_assets(env.root, &mut full);
        candidates.push((fid, full));
    }
    pin(env, brief, &snapshot, &mut candidates);
    for (fid, data) in &candidates {
        // A file a stopped run already recorded passes no failpoint: the resumed run goes on
        // from the first file it records.
        if recorder.apply(fid, data, By::Write, provenance.clone())? {
            env.fail("write.file")?;
        }
    }
    let edits = output
        .get("edits")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for (i, e) in edits.iter().enumerate() {
        out.refused
            .extend(edit(env, recorder, &snapshot, e, i, &provenance)?);
    }
    Ok(out)
}

/// Sets each candidate's pins to the engine's (02 FS-IR-66), computed on the project with the
/// candidates in place.
pub(crate) fn pin(
    env: &Env<'_>,
    brief: &Brief,
    snapshot: &Snapshot,
    candidates: &mut [(String, Value)],
) {
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for e in snapshot.working.values() {
        texts.insert(e.path.clone(), e.text.clone());
    }
    for versions in snapshot.frozen.values() {
        for e in versions.values() {
            texts.insert(e.path.clone(), e.text.clone());
        }
    }
    for (fid, data) in candidates.iter() {
        if let Ok(text) = sherpa_text::to_yaml(data) {
            texts.insert(working_path(fid), text);
        }
    }
    let with = Snapshot::from_texts(texts);
    let pins = sherpa_ir::check::expected_pins(&with, &check_context(env, brief));
    for (fid, data) in candidates.iter_mut() {
        let Some(by_alias) = pins.get(fid) else {
            continue;
        };
        if let Some(reqs) = data.get_mut("requires").and_then(Value::as_array_mut) {
            for r in reqs.iter_mut() {
                let alias = r.get("as").and_then(Value::as_str).map(str::to_owned);
                if let (Some(alias), Some(o)) = (alias, r.as_object_mut())
                    && let Some(pin) = by_alias.get(&alias)
                    && let Ok(v) = serde_json::to_value(pin)
                {
                    o.insert("pinned".into(), v);
                }
            }
        }
    }
}

/// An edit of a file the app has (FS-WRITE-21): a frozen file's next version opens at the edit's
/// level (FS-WRITE-22), then the operations apply, recorded `by: write`.
fn edit(
    env: &Env<'_>,
    recorder: &mut Recorder<'_>,
    snapshot: &Snapshot,
    e: &Value,
    i: usize,
    provenance: &sherpa_ir::ops::Provenance,
) -> Result<Vec<Diagnostic>, InterviewError> {
    let ir = e
        .get("ir")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let Some(entry) = snapshot.working.get(&ir) else {
        return Ok(vec![
            Diagnostic::error(UNKNOWN_FILE)
                .pointer(format!("/edits/{i}"))
                .with("ir", ir),
        ]);
    };
    let ops: Vec<RevOp> = e
        .get("operations")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    if entry.ir.header().status == sherpa_ir::model::Status::Frozen {
        let level = match e.get("level").and_then(Value::as_str) {
            Some("major") => sherpa_ir::version::Level::Major,
            Some("minor") => sherpa_ir::version::Level::Minor,
            _ => sherpa_ir::version::Level::Patch,
        };
        let mut p = provenance.clone();
        p.role = None;
        p.model = None;
        sherpa_ir::lifecycle::bump(env.root, snapshot, &ir, level, p).map_err(|err| {
            InterviewError::Record(Box::new(
                Diagnostic::error(RuleId::new("ir/bump")).with("reason", err.to_string()),
            ))
        })?;
    }
    match revise::apply_all(env.root, &ir, &ops) {
        Ok(data) => {
            recorder.apply(&ir, &data, By::Write, provenance.clone())?;
            Ok(Vec::new())
        }
        Err(found) => Ok(found),
    }
}

/// A repair of the kind's broken drafts (FS-WRITE-16): per file with errors, one call
/// `ir.write.repair:<ir>:<hash8>:<attempt>` whose operations are applied as the reviser's,
/// recorded `by: revise`.
fn repair(
    env: &Env<'_>,
    record: &FlowRecord,
    recorder: &mut Recorder<'_>,
    brief: &Brief,
    kind: Kind,
    attempt: u32,
    reasons: &[Diagnostic],
) -> Result<(), InterviewError> {
    let snapshot = Snapshot::read(env.root)?;
    let broken: BTreeSet<String> = files_of(&snapshot, kind)
        .into_iter()
        .filter(|f| {
            let path = working_path(f);
            reasons
                .iter()
                .any(|d| d.file.as_deref() == Some(path.as_str()))
        })
        .collect();
    for ir in broken {
        let Some(draft) = working_data(env.root, &ir) else {
            continue;
        };
        let h = sherpa_ir::hash::data_hash(&draft)?;
        let path = working_path(&ir);
        let mut blocks = vec![
            Block::Text {
                text: format!("The draft {ir}:"),
            },
            Block::data(
                path.clone(),
                sherpa_text::to_yaml(&draft).map_err(sherpa_ir::ops::OpError::from)?,
            ),
        ];
        blocks.extend(
            context::author_blocks(
                env.root,
                brief,
                &std::iter::once(ir.clone()).collect(),
                &BTreeSet::new(),
            )?
            .into_iter()
            .skip(2),
        );
        let own: Vec<String> = reasons
            .iter()
            .filter(|d| d.file.as_deref() == Some(path.as_str()))
            .map(prompt::reason)
            .collect();
        blocks.push(Block::Text {
            text: format!(
                "Repair it with operations. The checks found:\n{}",
                own.join("\n")
            ),
        });
        context::refuse(&blocks)?;
        let call = sherpa_model::Ask {
            label: prompt::label(&format!("ir.write.repair:{ir}:{}:{attempt}", h.short(8)))?,
            role: Role::IrWriter,
            system: system("ir-writer-repair.md"),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks,
            }],
            tools: Vec::new(),
            schema: Some(repair_schema()),
        };
        let answered = match env.runner.call(&call, &ir_context()) {
            Ok(a) => a,
            Err(stop) if stop.kind.is_attempt_failure() => continue,
            Err(stop) => return Err(stop.into()),
        };
        let ops: Vec<RevOp> = answered
            .answer
            .output
            .as_ref()
            .and_then(|o| o.get("operations").cloned())
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        if let Ok(data) = revise::apply_all(env.root, &ir, &ops) {
            let provenance =
                revise::provenance(env, record, Role::IrWriter, &answered.resolved.model);
            if recorder.apply(&ir, &data, By::Revise, provenance)? {
                env.fail("write.repair")?;
            }
        }
    }
    Ok(())
}
