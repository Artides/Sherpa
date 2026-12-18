//! The evaluator (FS-GATE-37, FS-GATE-38): once every G2 of a flow's drafts is clear, an
//! independent judge reads the brief, the drafts and the programs' evidence in a clean context and
//! answers per brief entry and changed element whether it is confident. What it could not confirm
//! is a question of the flow, `yes` or `no`; a `no` is a change a person asked for on the draft.
//!
//! Its verdict record is `.sherpa/verdicts/G2-EV-<flow>-<hash12>.yaml` and its questions are kept
//! in `.sherpa/findings/G2-EV-<flow>.yaml`: the evaluator runs in G2's phase, on the flow.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Hash, Hashed, IdSource, RecordId, RecordKind, hash_of};
use sherpa_brief::Brief;
use sherpa_ir::project::Snapshot;
use sherpa_model::{Block, Gate, Role, Runner, Stop, StopKind, same_model};

use super::GateError;
use super::finding::{
    Aggregate, Evidence, Finding, FindingKey, Quote, Report, Severity, State, quote_found,
};
use super::judge::{self, Check};
use super::language::LanguageRule;
use super::records::{self, Entry, FindingsRecord, Given, VerdictRecord, VerdictTag, mode_key};
use super::result::{GateResult, LayerKind, Layers, Provenance};

/// The check, and the key of its questions.
pub const EVALUATOR: &str = "gate.evaluator";
/// The option that says the item is intended.
pub const YES: &str = "yes";
/// The option that asks for a change.
pub const NO: &str = "no";

/// The subject of the evaluator's records for flow `flow`.
#[must_use]
pub fn subject(flow: &RecordId) -> String {
    format!("EV-{flow}")
}

/// Checks that the evaluator resolves to a model other than the writer's and the reviser's,
/// unless the configuration gives a reason (FS-MODEL-05). Returns the reason when one relaxes it.
///
/// # Errors
///
/// `model/evaluator-same-model` (exit 5).
pub fn independence(runner: &Runner) -> Result<Option<String>, Stop> {
    let config = runner.config();
    if let Some(reason) = &config.evaluator_reason {
        return Ok(Some(reason.clone()));
    }
    let evaluator = config.resolve(Role::Evaluator, Some(Gate::G2))?;
    for w in [Role::IrWriter, Role::IrReviser] {
        let writer = config.resolve(w, None)?;
        if same_model(&writer.model, &evaluator.model) {
            return Err(Stop::new(StopKind::EvaluatorSameModel)
                .with("model", evaluator.model)
                .with("writer", w.as_str()));
        }
    }
    Ok(None)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Item {
    about: String,
    ir: String,
    verdict: String,
    quote: String,
    why: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    items: Vec<Item>,
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "items": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "about": {"type": "string"},
                    "ir": {"type": "string"},
                    "verdict": {"enum": ["confident", "not-confident"]},
                    "quote": {"type": "string"},
                    "why": {"type": "string"}
                },
                "required": ["about", "ir", "verdict"]
            }},
            "verdict": {"enum": ["confident", "not-confident"]}
        },
        "required": ["items", "verdict"]
    })
}

#[derive(Serialize)]
struct Inputs<'a> {
    blocks: &'a [Block],
}

impl Hashed for Inputs<'_> {
    const PURPOSE: &'static str = "evaluator-inputs/1";
}

#[derive(Serialize)]
struct ItemKey<'a> {
    ir: &'a str,
    data: &'a Hash,
    about: &'a str,
}

impl Hashed for ItemKey<'_> {
    const PURPOSE: &'static str = "evaluator-item/1";
}

/// What the evaluator needs to run.
pub struct Evaluator<'a> {
    /// The project.
    pub root: &'a Path,
    /// The model calls.
    pub runner: &'a Runner,
    /// Where IDs are drawn.
    pub ids: &'a dyn IdSource,
}

/// What a run gave.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The verdict record's subject hash: the hash of the inputs.
    pub hash: Hash,
    /// The questions open after it, by key.
    pub open: Vec<String>,
}

/// The inputs of the evaluator, as blocks, and their hash (FS-GATE-37): the brief, each draft as
/// YAML and Markdown with the files it requires, and the programs' evidence of each draft's G2.
///
/// # Errors
///
/// [`GateError`] when the project or a record does not read.
pub fn inputs(root: &Path, brief: &Brief, irs: &[String]) -> Result<(Vec<Block>, Hash), GateError> {
    inputs_in(root, &Snapshot::read(root)?, brief, irs)
}

/// [`inputs`] on a snapshot the caller read.
///
/// # Errors
///
/// [`GateError`] when a record does not read or a text does not render.
fn inputs_in(
    root: &Path,
    snapshot: &Snapshot,
    brief: &Brief,
    irs: &[String],
) -> Result<(Vec<Block>, Hash), GateError> {
    let mut blocks = vec![
        Block::Text {
            text: "The brief:".into(),
        },
        Block::data(
            sherpa_brief::write::brief_path(&brief.id),
            sherpa_brief::write::to_text(brief)?,
        ),
    ];
    let mut shown: BTreeSet<String> = BTreeSet::new();
    let mut required: BTreeSet<String> = BTreeSet::new();
    for ir in irs {
        let Some(e) = snapshot.working.get(ir) else {
            continue;
        };
        shown.insert(ir.clone());
        blocks.push(Block::data(
            sherpa_ir::ops::working_path(ir),
            e.text.clone(),
        ));
        blocks.push(Block::data(
            format!("{ir}#markdown"),
            sherpa_sem::markdown::markdown(&e.ir),
        ));
        required.extend(e.ir.header().requires.iter().map(|r| r.ir.clone()));
        let hash = sherpa_ir::hash::data_hash(&e.data)?;
        if let Some(v) = records::read_verdict(root, Gate::G2, ir, &hash)? {
            let program = v
                .results
                .get(&mode_key(None))
                .and_then(|r| r.layer("program"))
                .map_or_else(Vec::new, |l| {
                    l.findings
                        .iter()
                        .filter_map(|f| f.evidence.program.clone())
                        .collect::<Vec<_>>()
                });
            let evidence = json!({
                "diagnostics": program,
                "mutation": v.program.as_ref().map(|p| json!({
                    "killed": p.killed,
                    "countable": p.countable,
                    "survivors": p.survivors,
                    "changed": p.changed,
                })),
                "blind": v.program.as_ref().map(|p| p.blind.clone()),
            });
            blocks.push(Block::data(
                format!("{ir}#evidence"),
                serde_json::to_string_pretty(&evidence)?,
            ));
        }
    }
    for ir in required.difference(&shown) {
        if let Some(e) = snapshot
            .working
            .get(ir)
            .or_else(|| snapshot.frozen.get(ir).and_then(|v| v.values().next_back()))
        {
            blocks.push(Block::data(
                sherpa_ir::ops::working_path(ir),
                e.text.clone(),
            ));
        }
    }
    let hash = hash_of(&Inputs { blocks: &blocks })?;
    Ok((blocks, hash))
}

/// The data hash of each draft, for the items' element hashes.
fn data_hashes(root: &Path, irs: &[String]) -> Result<BTreeMap<String, Hash>, GateError> {
    let snapshot = Snapshot::read(root)?;
    let mut out = BTreeMap::new();
    for ir in irs {
        if let Some(e) = snapshot.working.get(ir) {
            out.insert(ir.clone(), sherpa_ir::hash::data_hash(&e.data)?);
        }
    }
    Ok(out)
}

/// The question's words (FS-GATE-38).
fn question_text(f: &Finding, brief: &Brief, title: &str, ir_title: &str) -> String {
    let what = f
        .elements
        .first()
        .and_then(|e| e.parse::<sherpa_brief::EntryId>().ok())
        .and_then(|id| brief.entry(id))
        .map_or_else(
            || format!("the part called \"{title}\" is right"),
            |e| format!("this part of the brief holds: \"{}\"", e.text()),
        );
    let mut text = format!(
        "The evaluator could not confirm that {what}, in the specification of \"{ir_title}\". Is it intended?\n\nReferences\n"
    );
    let _ = writeln!(text, "- finding: {}", f.key);
    let _ = writeln!(text, "- about: {}", f.about.join(", "));
    let _ = writeln!(text, "- item: {}", f.elements.join(", "));
    if !f.evidence.why.is_empty() {
        let _ = writeln!(text, "- reason: {}", f.evidence.why);
    }
    for q in &f.evidence.quotes {
        let _ = writeln!(
            text,
            "- quote of {} ({}): {}",
            q.source,
            if q.found { "found" } else { "not found" },
            q.text
        );
    }
    text.push_str("- options: yes, no; proposed: yes\n");
    text
}

impl Evaluator<'_> {
    /// Runs the evaluator on the drafts `irs` of flow `flow` (FS-GATE-37): refused when it shares
    /// the writer's model, replayed from its verdict record on unchanged inputs; each item it could
    /// not confirm is a question of the flow (FS-GATE-38).
    ///
    /// # Errors
    ///
    /// `model/evaluator-same-model` (exit 5), a stopped call, a question that fails the language
    /// rule, a record that does not read or cannot be written.
    #[expect(
        clippy::too_many_lines,
        reason = "the check, its parse, then the settling and asking of its items"
    )]
    pub fn run(
        &self,
        flow: &RecordId,
        brief: &Brief,
        irs: &[String],
    ) -> Result<Outcome, GateError> {
        let reason = independence(self.runner)?;
        let (blocks, hash) = inputs(self.root, brief, irs)?;
        let hashes = data_hashes(self.root, irs)?;
        let snapshot = Snapshot::read(self.root)?;
        let subject = subject(flow);
        let previous = records::verdicts(self.root, Gate::G2, &subject);
        let replay = |k: &Hash| records::find_check(&previous, k);
        let check = Check {
            id: "gate.evaluate".into(),
            part: flow.to_string(),
            gate: Gate::G2,
            role: Role::Evaluator,
            prompt: "evaluator.md",
            label: format!("gate.evaluate:{flow}:{}", hash.short(8)),
            slice: hash,
            messages: vec![super::g2::message(blocks)],
            schema: schema(),
            aggregate: Aggregate::Any,
        };
        let text_of = |ir: &str| {
            snapshot
                .working
                .get(ir)
                .map_or_else(String::new, |e| e.text.clone())
        };
        let parse = |v: &Value| -> Vec<Report> {
            let a: Answer = serde_json::from_value(v.clone()).unwrap_or_default();
            a.items
                .into_iter()
                .filter_map(|i| {
                    let found =
                        !i.quote.trim().is_empty() && quote_found(&i.quote, &text_of(&i.ir));
                    if i.verdict == "confident" && found {
                        return None;
                    }
                    Some(Report {
                        key: FindingKey::new(EVALUATOR, &[&flow.to_string(), &i.ir, &i.about])
                            .ok()?,
                        elements: vec![i.about.clone()],
                        evidence: Evidence {
                            quotes: vec![Quote {
                                source: i.ir.clone(),
                                text: i.quote,
                                found,
                            }],
                            program: Some(if i.verdict == "confident" {
                                "confident-without-evidence".to_owned()
                            } else {
                                "not-confident".to_owned()
                            }),
                            why: i.why,
                            ..Evidence::default()
                        },
                        may_block: false,
                    })
                })
                .collect()
        };
        let mut entries = Vec::new();
        let mut layers = Layers::new();
        layers.run::<GateError>("evaluator", LayerKind::Judge, || {
            let ran = judge::run(self.runner, &[(check.clone(), &parse)], &replay)?;
            let mut dropped = super::finding::Drops::new();
            Ok(super::g1::judge_layer(&ran, &mut entries, &mut dropped))
        })?;
        let mut record = records::read_findings(self.root, Gate::G2, &subject)?
            .unwrap_or_else(|| FindingsRecord::new(Gate::G2, &subject, hash));
        let item_hash = |f: &Finding| -> Hash {
            let ir = f
                .key
                .as_str()
                .split(':')
                .nth(2)
                .unwrap_or_default()
                .to_owned();
            let data = hashes.get(&ir).copied().unwrap_or(hash);
            hash_of(&ItemKey {
                ir: &ir,
                data: &data,
                about: f.elements.first().map_or("", String::as_str),
            })
            .unwrap_or(data)
        };
        for f in layers
            .done_mut()
            .iter_mut()
            .flat_map(|l| l.findings.iter_mut())
        {
            let ir = f
                .key
                .as_str()
                .split(':')
                .nth(2)
                .unwrap_or_default()
                .to_owned();
            f.about = vec![ir];
            f.severity = Severity::Question;
            f.options = vec![YES.into(), NO.into()];
            f.proposed = Some(YES.into());
        }
        {
            let mut all: Vec<&mut Finding> = layers
                .done_mut()
                .iter_mut()
                .flat_map(|l| l.findings.iter_mut())
                .collect();
            record.reconcile(
                hash,
                &mut all,
                &item_hash,
                &|_| "What the evaluator could not confirm".to_owned(),
                self.ids,
            );
        }
        // Ask every open item, after every text passed the language rule.
        let mut ids: Vec<String> = Vec::new();
        for e in snapshot.working.values() {
            ids.extend(sherpa_ir::names::nameables(&e.ir).into_iter().map(|n| n.id));
        }
        let rule = LanguageRule::for_brief(brief).with_identifiers(ids);
        let mut asked = Vec::new();
        let mut problems = Vec::new();
        for f in layers.done().iter().flat_map(|l| l.findings.iter()) {
            let Some(e) = record.get(f.key.as_str()) else {
                continue;
            };
            if !matches!(e.state, State::Open) {
                continue;
            }
            let ir = f.about.first().cloned().unwrap_or_default();
            let ir_title = snapshot
                .working
                .get(&ir)
                .map_or_else(String::new, |x| x.ir.header().title.clone());
            let about = f.elements.first().cloned().unwrap_or_default();
            let title = snapshot
                .working
                .get(&ir)
                .and_then(|x| super::g2::element_title(&x.data, &about))
                .unwrap_or_else(|| "this part".to_owned());
            let text = question_text(f, brief, &title, &ir_title);
            problems.extend(rule.check_text(&text));
            asked.push((f.key.to_string(), text));
        }
        if !problems.is_empty() {
            return Err(GateError::Language(problems));
        }
        for (key, text) in asked {
            if let Some(e) = record.get_mut(&key) {
                e.state = State::Asked;
                e.flow = Some(*flow);
                e.question = Some(text);
            }
        }
        let open: Vec<String> = record
            .findings
            .iter()
            .filter(|e| e.state == State::Asked)
            .map(|e| e.finding.key.to_string())
            .collect();
        layers.restatus();
        let layer_results = layers.into_layers();
        let status = GateResult::status_of(&layer_results, &[]);
        let mut stored = GateResult {
            gate: Gate::G2,
            mode: None,
            subject: subject.clone(),
            subject_hash: hash,
            status,
            overdue: Vec::new(),
            layers: layer_results,
        };
        for f in stored.layers.iter_mut().flat_map(|l| l.findings.iter_mut()) {
            *f = f.as_verdict();
        }
        let old = records::read_verdict(self.root, Gate::G2, &subject, &hash)?;
        if let Some(before) = old.as_ref().and_then(|o| o.results.get(&mode_key(None))) {
            for layer in &mut stored.layers {
                if layer.provenance == Some(Provenance::Replayed)
                    && let Some(b) = before.layer(&layer.name)
                {
                    layer.provenance = b.provenance;
                }
            }
        }
        let mut results = BTreeMap::new();
        results.insert(mode_key(None), stored);
        records::write_findings(self.root, &record)?;
        records::write_verdict(
            self.root,
            &VerdictRecord {
                record: VerdictTag::Verdict,
                gate: Gate::G2,
                subject,
                subject_hash: hash,
                results,
                harmonise: None,
                checks: entries,
                independence: reason,
                program: None,
                code: None,
            },
            &BTreeSet::new(),
        )?;
        Ok(Outcome { hash, open })
    }
}

/// Whether the evaluator ran on the current inputs of flow `flow`'s drafts `irs`. A read.
///
/// # Errors
///
/// [`GateError`] when the project or a record does not read.
pub fn ran(
    root: &Path,
    snapshot: &Snapshot,
    flow: &RecordId,
    brief: &Brief,
    irs: &[String],
) -> Result<bool, GateError> {
    let (_, hash) = inputs_in(root, snapshot, brief, irs)?;
    Ok(records::read_verdict(root, Gate::G2, &subject(flow), &hash)?.is_some())
}

/// The evaluator's questions of flow `flow` still waiting for a person. A read.
///
/// # Errors
///
/// [`GateError::Record`] when the findings record does not read.
pub fn open(root: &Path, flow: &RecordId) -> Result<Vec<Entry>, GateError> {
    Ok(
        records::read_findings(root, Gate::G2, &subject(flow))?.map_or_else(Vec::new, |r| {
            r.findings
                .into_iter()
                .filter(|e| e.state == State::Asked)
                .collect()
        }),
    )
}

/// Turns each evaluator item answered `no` into a change a person asked for on its draft's G2
/// findings record, once every evaluator question is answered (FS-GATE-38). Returns the drafts
/// that gained one.
///
/// # Errors
///
/// [`GateError`] when a record does not read or cannot be written.
pub fn hand_over(
    root: &Path,
    flow: &RecordId,
    ids: &dyn IdSource,
) -> Result<Vec<String>, GateError> {
    let subject = subject(flow);
    let Some(mut ev) = records::read_findings(root, Gate::G2, &subject)? else {
        return Ok(Vec::new());
    };
    if ev.findings.iter().any(|e| e.state == State::Asked) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for e in &mut ev.findings {
        if e.state != State::ToChange {
            continue;
        }
        let Some(given) = e.answers.last().cloned() else {
            continue;
        };
        let ir = e.finding.about.first().cloned().unwrap_or_default();
        let mut g2 = records::read_findings(root, Gate::G2, &ir)?
            .unwrap_or_else(|| FindingsRecord::new(Gate::G2, &ir, e.element_hash));
        let key = e.finding.key.to_string();
        let element_hash = g2.subject_hash;
        match g2.get_mut(&key) {
            Some(x) => {
                x.state = State::ToChange;
                x.answers.push(Given {
                    element_hash,
                    ..given.clone()
                });
            }
            None => g2.findings.push(Entry {
                id: RecordId::draw(RecordKind::Finding, ids),
                title: "A change asked after the evaluator".into(),
                finding: e.finding.clone(),
                state: State::ToChange,
                element_hash,
                asked: None,
                answers: vec![Given {
                    element_hash,
                    ..given.clone()
                }],
                flow: Some(*flow),
                routed: None,
                question: e.question.clone(),
                rounds: 0,
                reviser: None,
                escalated: false,
            }),
        }
        records::write_findings(root, &g2)?;
        // The item is handed over: it is the draft's now.
        e.state = State::Resolved;
        out.push(ir);
    }
    records::write_findings(root, &ev)?;
    Ok(out)
}
