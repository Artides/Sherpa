//! The reviser (FS-WRITE-23…27) and the repair of a writer's attempt (FS-WRITE-16): operations
//! addressed by element path, applied all or none and recorded `by: revise`; three answers per
//! finding; questions on the file, or routed to a clarify link when they are about the brief only;
//! rounds bounded by `limits.findingRounds`.
//!
//! The findings come from G2 (07, a later milestone): here they are a typed input, [`Handed`].

use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Diagnostic, RecordId, RecordKind, RuleId};
use sherpa_brief::model::By as BriefBy;
use sherpa_brief::write::{CONVENTIONS, decisions_path};
use sherpa_ir::ops::{By, Provenance};
use sherpa_model::{Block, Message, Role, Speaker};

use super::ask::{Ask, AskOption};
use super::clarify::{ir_context, open_link, system};
use super::questions::{self, ReviserQuestion};
use super::record::{Recorder, working_data};
use super::{context, current_brief};
use crate::flow::{FlowRecord, Subject};
use crate::interview::view::View;
use crate::interview::{Env, InterviewError, ask_about, prompt};

/// An operation whose file is not the draft (FS-WRITE-24).
pub const OTHER_FILE: RuleId = RuleId::new("revise/file");
/// An operation on a frozen file (FS-WRITE-24).
pub const FROZEN: RuleId = RuleId::new("revise/frozen");
/// An operation whose `at` resolves to nothing (FS-WRITE-24).
pub const NOWHERE: RuleId = RuleId::new("revise/at");
/// A result that is not a valid IR file (FS-WRITE-24).
pub const INVALID: RuleId = RuleId::new("revise/invalid");
/// A `reject` whose quote is found in no draft, log or convention (FS-WRITE-25).
pub const QUOTE: RuleId = RuleId::new("revise/quote");

/// A finding handed to the reviser: G2's, with its evidence, and a person's "change" answer when
/// there is one (FS-WRITE-23). G2 is 07's; this is the writer's side of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed {
    /// The finding's ID.
    pub id: String,
    /// What it says.
    pub title: String,
    /// The elements or entries it is about.
    pub about: Vec<String>,
    /// Its evidence.
    pub evidence: String,
    /// A person's answer asking for a change, when the finding was a question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
}

/// One operation of a reviser answer (FS-WRITE-24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevOp {
    /// The file, by IR ID.
    pub file: String,
    /// `replace`, `add` or `remove`.
    pub op: OpKind,
    /// An element path, or a key with no ID by its name.
    pub at: String,
    /// The value, for `replace` and `add`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}

/// What an operation does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpKind {
    /// Replace the value at `at`.
    Replace,
    /// Add a key or an element at `at`.
    Add,
    /// Remove the value at `at`.
    Remove,
}

/// The reviser's answer to one finding (FS-WRITE-25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FindingAnswer {
    /// The finding.
    pub finding: String,
    /// `patch`, `reject` or `needs-intent`.
    pub answer: Exit,
    /// The quote of a `reject`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    /// The question of a `needs-intent`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<Intent>,
}

/// The three exits of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Exit {
    /// The operations answer it.
    Patch,
    /// It is wrong, and the quote shows why.
    Reject,
    /// A person must decide.
    NeedsIntent,
}

/// A `needs-intent` question: two to four options, one proposed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    /// Its title.
    pub title: String,
    /// The question.
    pub question: String,
    /// The options.
    pub options: Vec<String>,
    /// The one proposed.
    pub proposed: String,
    /// The elements or entries it is about.
    pub about: Vec<String>,
}

/// A reviser's whole answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    /// The operations.
    #[serde(default)]
    pub operations: Vec<RevOp>,
    /// One answer per finding handed.
    #[serde(default)]
    pub answers: Vec<FindingAnswer>,
}

/// The schema of operations (FS-WRITE-24).
#[must_use]
pub fn operations_schema() -> Value {
    json!({
        "type": "array",
        "items": {
            "type": "object",
            "additionalProperties": false,
            "required": ["file", "op", "at"],
            "properties": {
                "file": {"type": "string"},
                "op": {"enum": ["replace", "add", "remove"]},
                "at": {"type": "string", "minLength": 1},
                "value": {}
            }
        }
    })
}

/// The schema of a reviser's answer.
#[must_use]
pub fn answer_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "operations": operations_schema(),
            "answers": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["finding", "answer"],
                    "properties": {
                        "finding": {"type": "string"},
                        "answer": {"enum": ["patch", "reject", "needs-intent"]},
                        "quote": {"type": "string"},
                        "question": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["title", "question", "options", "proposed", "about"],
                            "properties": {
                                "title": {"type": "string"},
                                "question": {"type": "string"},
                                "options": {"type": "array", "minItems": 2, "maxItems": 4, "items": {"type": "string"}},
                                "proposed": {"type": "string"},
                                "about": {"type": "array", "minItems": 1, "items": {"type": "string"}}
                            }
                        }
                    }
                }
            }
        }
    })
}

/// The JSON Pointer an element path resolves to in `data`: each segment a key of an object, or
/// the ID of an item of an array (a tagged item, such as a view node, by its inner ID).
#[must_use]
pub fn resolve(data: &Value, at: &str) -> Option<String> {
    let mut cur = data;
    let mut ptr = String::new();
    for seg in at.split('/').filter(|s| !s.is_empty()) {
        match cur {
            Value::Object(o) => {
                cur = o.get(seg)?;
                ptr.push('/');
                ptr.push_str(&escape(seg));
            }
            Value::Array(items) => {
                let (i, inner) = items.iter().enumerate().find_map(|(i, item)| {
                    if item.get("id").and_then(Value::as_str) == Some(seg) {
                        return Some((i, None));
                    }
                    let o = item.as_object()?;
                    let (tag, v) = o.iter().next().filter(|_| o.len() == 1)?;
                    (v.get("id").and_then(Value::as_str) == Some(seg))
                        .then(|| (i, Some(tag.clone())))
                })?;
                let _ = write!(ptr, "/{i}");
                cur = &items[i];
                if let Some(tag) = inner {
                    ptr.push('/');
                    ptr.push_str(&escape(&tag));
                    cur = cur.get(&tag)?;
                }
            }
            _ => return None,
        }
    }
    Some(ptr)
}

fn escape(seg: &str) -> String {
    seg.replace('~', "~0").replace('/', "~1")
}

/// Applies one operation to `data`, or says why not.
fn apply_one(data: &mut Value, op: &RevOp) -> Result<(), String> {
    match op.op {
        OpKind::Replace => {
            let ptr = resolve(data, &op.at).ok_or("nowhere")?;
            let slot = data.pointer_mut(&ptr).ok_or("nowhere")?;
            *slot = op.value.clone().ok_or("no value")?;
        }
        OpKind::Remove => {
            let ptr = resolve(data, &op.at).ok_or("nowhere")?;
            let (parent, last) = ptr.rsplit_once('/').ok_or("nowhere")?;
            match data.pointer_mut(parent).ok_or("nowhere")? {
                Value::Object(o) => {
                    o.remove(&last.replace("~1", "/").replace("~0", "~"));
                }
                Value::Array(a) => {
                    let i: usize = last.parse().map_err(|_| "nowhere")?;
                    a.remove(i);
                }
                _ => return Err("nowhere".into()),
            }
        }
        OpKind::Add => {
            let value = op.value.clone().ok_or("no value")?;
            if let Some(ptr) = resolve(data, &op.at)
                && let Some(Value::Array(a)) = data.pointer_mut(&ptr)
            {
                a.push(value);
                return Ok(());
            }
            let (parent, last) = op.at.rsplit_once('/').unwrap_or(("", op.at.as_str()));
            let ptr = resolve(data, parent).ok_or("nowhere")?;
            match data.pointer_mut(&ptr).ok_or("nowhere")? {
                Value::Object(o) if !o.contains_key(last) => {
                    o.insert(last.to_owned(), value);
                }
                Value::Array(a) => a.push(value),
                _ => return Err("nowhere".into()),
            }
        }
    }
    Ok(())
}

/// Applies `ops` to the draft `ir`, all or none (FS-WRITE-24): any operation on another file or a
/// frozen one, or whose `at` resolves to nothing, or a result that is not a valid IR file, refuses
/// every one, and the draft is unchanged. Returns the draft's data after them.
///
/// # Errors
///
/// The refusals, one per operation refused.
pub fn apply_all(root: &Path, ir: &str, ops: &[RevOp]) -> Result<Value, Vec<Diagnostic>> {
    let Some(mut data) = working_data(root, ir) else {
        return Err(vec![
            Diagnostic::error(OTHER_FILE).with("file", ir.to_owned()),
        ]);
    };
    let mut found = Vec::new();
    if data.get("status").and_then(Value::as_str) == Some("frozen") {
        found.push(Diagnostic::error(FROZEN).with("file", ir.to_owned()));
    }
    for (i, op) in ops.iter().enumerate() {
        if op.file != ir {
            found.push(
                Diagnostic::error(OTHER_FILE)
                    .pointer(format!("/operations/{i}"))
                    .with("file", op.file.clone()),
            );
            continue;
        }
        if let Err(reason) = apply_one(&mut data, op) {
            found.push(
                Diagnostic::error(NOWHERE)
                    .pointer(format!("/operations/{i}"))
                    .with("at", op.at.clone())
                    .with("reason", reason),
            );
        }
    }
    if found.is_empty() {
        let text = sherpa_text::to_yaml(&data).unwrap_or_default();
        let loaded = sherpa_ir::load::load(&text, &sherpa_ir::ops::working_path(ir));
        found.extend(
            loaded
                .diagnostics
                .into_iter()
                .filter(|d| d.severity == sherpa_base::Severity::Error)
                .map(|d| {
                    let mut out = Diagnostic::error(INVALID).with("rule", d.rule.to_string());
                    if let Some(p) = d.pointer {
                        out = out.pointer(p);
                    }
                    out
                }),
        );
    }
    if found.is_empty() {
        Ok(data)
    } else {
        Err(found)
    }
}

/// The provenance of a step's operation.
pub(crate) fn provenance(
    env: &Env<'_>,
    record: &FlowRecord,
    role: Role,
    model: &str,
) -> Provenance {
    Provenance {
        role: Some(role.to_string()),
        model: Some(model.to_owned()),
        run: Some(record.id.to_string()),
        at: Some(env.clock.now().to_string()),
    }
}

/// What a reviser round did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Revised {
    /// Whether its operations were applied.
    pub applied: bool,
    /// The refusals reported: operations refused, rejects without their quote.
    pub refused: Vec<Diagnostic>,
    /// The findings still open after it.
    pub open: Vec<String>,
    /// The questions recorded on the file.
    pub questions: Vec<RecordId>,
    /// Whether a question about the brief was routed to a clarify link.
    pub routed: bool,
}

/// The texts a `reject` quote may be found in: the revised draft, the decision log, the
/// conventions.
fn quotable(root: &Path, brief: &str, draft: &Value) -> String {
    let mut out = sherpa_text::to_yaml(draft).unwrap_or_default();
    for p in [decisions_path(brief), CONVENTIONS.to_owned()] {
        if let Ok(t) = std::fs::read_to_string(root.join(p)) {
            out.push('\n');
            out.push_str(&t);
        }
    }
    out
}

/// One reviser round on draft `ir` with `findings` (FS-WRITE-23…26): label
/// `ir.revise:<ir>:<hash8>:<round>`, `hash8` of the draft's data hash.
///
/// # Errors
///
/// A refused context, a stopped call, a record that does not read, a write error.
#[expect(
    clippy::too_many_lines,
    reason = "one round: context, call, operations, the three exits"
)]
pub fn round(
    env: &Env<'_>,
    id: &RecordId,
    ir: &str,
    findings: &[Handed],
    round: u32,
) -> Result<Revised, InterviewError> {
    let record = env.record(id)?;
    let Some(draft) = working_data(env.root, ir) else {
        return Ok(Revised::default());
    };
    let hash = sherpa_ir::hash::data_hash(&draft)?;
    let mut blocks = vec![
        Block::Text {
            text: format!("The draft {ir}:"),
        },
        Block::data(
            sherpa_ir::ops::working_path(ir),
            sherpa_text::to_yaml(&draft).map_err(sherpa_ir::ops::OpError::from)?,
        ),
    ];
    blocks.extend(interfaces(env.root, &draft));
    let touching = std::iter::once(ir.to_owned()).collect();
    blocks.extend(
        context::author_blocks(
            env.root,
            &current_brief(env, &record)?,
            &touching,
            &std::collections::BTreeSet::new(),
        )?
        .into_iter()
        .skip(2),
    );
    blocks.push(Block::Text {
        text: "The findings handed to you, each with its evidence:".into(),
    });
    for f in findings {
        let mut text = format!("{}\n{}\nabout: {}", f.title, f.evidence, f.about.join(", "));
        if let Some(a) = &f.answer {
            let _ = write!(text, "\nA person answered: {a}");
        }
        blocks.push(Block::data(format!("finding {}", f.id), text));
    }
    context::refuse(&blocks)?;
    let call = sherpa_model::Ask {
        label: prompt::label(&format!("ir.revise:{ir}:{}:{round}", hash.short(8)))?,
        role: Role::IrReviser,
        system: system("ir-reviser.md"),
        messages: vec![Message {
            speaker: Speaker::User,
            blocks,
        }],
        tools: Vec::new(),
        schema: Some(answer_schema()),
    };
    let answered = env.runner.call(&call, &ir_context())?;
    let answer: Answer = answered
        .answer
        .output
        .clone()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let mut out = Revised::default();
    let mut after = draft.clone();
    if !answer.operations.is_empty() {
        match apply_all(env.root, ir, &answer.operations) {
            Ok(data) => {
                let marks = super::record::marks(env.root)?;
                let mut recorder = Recorder::new(env.root, marks);
                if recorder.apply(
                    ir,
                    &data,
                    By::Revise,
                    provenance(env, &record, Role::IrReviser, &answered.resolved.model),
                )? {
                    env.fail("revise.operation")?;
                }
                out.applied = true;
                after = data;
            }
            Err(found) => out.refused.extend(found),
        }
    }
    let quotes = quotable(env.root, &record.brief, &after);
    for f in findings {
        let Some(a) = answer.answers.iter().find(|a| a.finding == f.id) else {
            out.open.push(f.id.clone());
            continue;
        };
        match a.answer {
            Exit::Patch if out.applied => {}
            Exit::Patch => out.open.push(f.id.clone()),
            Exit::Reject => {
                if !a
                    .quote
                    .as_ref()
                    .is_some_and(|q| !q.is_empty() && quotes.contains(q.as_str()))
                {
                    out.refused.push(
                        Diagnostic::error(QUOTE)
                            .with("finding", f.id.clone())
                            .with("quote", a.quote.clone().unwrap_or_default()),
                    );
                    out.open.push(f.id.clone());
                }
            }
            Exit::NeedsIntent => {
                out.open.push(f.id.clone());
                if let Some(q) = &a.question {
                    if route(env, &record, q, BriefBy::Reviser)? {
                        out.routed = true;
                    } else {
                        let qid = RecordId::draw(RecordKind::Question, env.ids);
                        questions::append(
                            env.root,
                            ir,
                            ReviserQuestion {
                                id: qid,
                                title: q.title.clone(),
                                question: q.question.clone(),
                                options: q.options.clone(),
                                proposed: q.proposed.clone(),
                                about: q.about.clone(),
                                finding: Some(f.id.clone()),
                                flow: record.id,
                                opened: env.clock.now(),
                            },
                        )?;
                        out.questions.push(qid);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Routes a question whose `about` names only brief entries to a clarify link, `by` the asker
/// (FS-WRITE-10). Returns whether it was routed.
///
/// # Errors
///
/// A record that does not read, a write error.
pub fn route(
    env: &Env<'_>,
    record: &FlowRecord,
    q: &Intent,
    by: BriefBy,
) -> Result<bool, InterviewError> {
    let brief = current_brief(env, record)?;
    let entries: Vec<String> = brief.entries().iter().map(|e| e.id().to_string()).collect();
    if q.about.is_empty() || !q.about.iter().all(|a| entries.contains(a)) {
        return Ok(false);
    }
    super::check_may_clarify(record, false)?;
    let view = View::load(env.root, record)?;
    let ask = Ask {
        about: q.about.clone(),
        affects: Vec::new(),
        question: q.question.clone(),
        options: q
            .options
            .iter()
            .map(|o| AskOption {
                text: o.clone(),
                consequence: if *o == q.proposed {
                    "proposed".into()
                } else {
                    "not proposed".into()
                },
            })
            .collect(),
        why: q.title.clone(),
    };
    open_link(env, record, &view, &brief, &[ask], by)?;
    Ok(true)
}

/// The interfaces of the files `draft` requires, as data (FS-WRITE-23).
fn interfaces(root: &Path, draft: &Value) -> Vec<Block> {
    draft
        .get("requires")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r.get("ir").and_then(Value::as_str))
        .filter_map(|ir| {
            let data = working_data(root, ir)?;
            let interface = sherpa_ir::hash::interface_of(&data);
            Some(Block::data(
                format!("{}#interface", sherpa_ir::ops::working_path(ir)),
                serde_json::to_string_pretty(&interface).ok()?,
            ))
        })
        .collect()
}

/// The reviser's rounds on draft `ir` until `verify` hands no finding, bounded by
/// `limits.findingRounds` (FS-WRITE-27): at the bound the flow waits for a person with a question
/// naming the draft, the bound and what still blocks. `verify` stands for Verify (07).
///
/// # Errors
///
/// As [`round`].
pub fn rounds(
    env: &Env<'_>,
    id: &RecordId,
    ir: &str,
    verify: &dyn Fn(&Path) -> Vec<Handed>,
) -> Result<bool, InterviewError> {
    let bound = env.settings.finding_rounds;
    let mut last = Vec::new();
    for k in 1..=bound {
        let findings = verify(env.root);
        if findings.is_empty() {
            return Ok(true);
        }
        let revised = round(env, id, ir, &findings, k)?;
        if !revised.questions.is_empty() || revised.routed {
            return Ok(false);
        }
        last = findings
            .iter()
            .map(|f| format!("{}: {}", f.id, f.title))
            .collect();
    }
    let findings = verify(env.root);
    if findings.is_empty() {
        return Ok(true);
    }
    if last.is_empty() {
        last = findings
            .iter()
            .map(|f| format!("{}: {}", f.id, f.title))
            .collect();
    }
    let record = env.record(id)?;
    ask_about(
        env,
        &record,
        Subject::Ir(ir.to_owned()),
        &format!("ir.revise:{ir}"),
        "findingRounds",
        bound,
        &last,
    )?;
    Ok(false)
}
