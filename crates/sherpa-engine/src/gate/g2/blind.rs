//! G2's layer 4 (FS-GATE-33): the blind-scenario judge writes scenarios from the brief and the
//! feature's vocabulary, never its behaviour; the engine checks and runs each one on the draft.
//! A scenario that fails at an element, with an origin citing a brief entry, is a question.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};
use sherpa_base::{Hashed, hash_of};
use sherpa_brief::write::{CONVENTIONS, decisions_path};
use sherpa_ir::link::Links;
use sherpa_ir::project::Entry;
use sherpa_model::{Block, Gate, Role, Runner};
use sherpa_sem::scenarios::Prepared;

use super::locate::Ctx;
use super::message;
use crate::gate::GateError;
use crate::gate::finding::{CHANGE, Drops, Evidence, FindingKey, KEEP, Report};
use crate::gate::judge::{self, Check, CheckEntry, Parse, Ran};
use crate::gate::result as gate_result;

/// The check and its finding.
pub const BLIND: &str = "g2.blind";
/// What the merge counts for a blind scenario that is not valid (FS-GATE-33).
pub const INVALID: &str = "invalid-scenario";

#[derive(Serialize)]
struct Inputs<'a> {
    blocks: &'a [Block],
}

impl Hashed for Inputs<'_> {
    const PURPOSE: &'static str = "g2-blind/1";
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "scenarios": {"type": "array", "items": {"type": "object"}}
        },
        "required": ["scenarios"]
    })
}

/// The brief entries the scenario's origin cites, in order.
fn cited(scenario: &Value) -> Vec<String> {
    scenario
        .get("origin")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|o| o.get("brief").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

/// What running one blind scenario on the draft gave.
enum Run {
    /// Not a valid scenario of the draft.
    Invalid,
    /// It passed.
    Passed,
    /// It failed at a screen, with the interpreter's step, rule and state.
    Failed { element: String, evidence: String },
}

/// Checks `scenario` against the draft's scenario rules and runs it (FS-GATE-33).
fn run_one(ctx: &Ctx<'_>, root: &Path, scenario: &Value) -> Run {
    let mut data = ctx.entry.data.clone();
    let Some(o) = data.as_object_mut() else {
        return Run::Invalid;
    };
    o.insert("scenarios".into(), Value::Array(vec![scenario.clone()]));
    let Ok(text) = sherpa_text::to_yaml(&data) else {
        return Run::Invalid;
    };
    let loaded = sherpa_ir::load::load(&text, &ctx.entry.path);
    let Some(file) = loaded.file else {
        return Run::Invalid;
    };
    if loaded
        .diagnostics
        .iter()
        .any(|d| d.severity == sherpa_base::Severity::Error)
    {
        return Run::Invalid;
    }
    let mut snapshot = ctx.snapshot.clone();
    let entry = Entry {
        path: ctx.entry.path.clone(),
        text,
        tree: loaded.tree,
        ir: file,
        data,
    };
    snapshot.working.insert(ctx.ir.to_owned(), entry);
    let mut sink = Vec::new();
    let links: Links<'_> = sherpa_ir::link::link(&snapshot, &mut sink);
    let Some(entry) = snapshot.working.get(ctx.ir) else {
        return Run::Invalid;
    };
    let prepared = Prepared::new(&snapshot, &links, entry, Some(root));
    let prog = prepared.program();
    let Some((_, result)) = sherpa_sem::scenarios::run_all(&prog).into_iter().next() else {
        return Run::Invalid;
    };
    let Some(failure) = result.failure else {
        return Run::Passed;
    };
    let behaviour = failure.kind.starts_with("sem/expect-")
        || matches!(
            failure.kind.as_str(),
            "sem/answer-unused" | "sem/answer-condition"
        );
    if !behaviour {
        return Run::Invalid;
    }
    let last = result.records.last();
    let screen = last.and_then(|r| r.screen.clone());
    let element = screen.unwrap_or_else(|| ctx.ir.to_owned());
    Run::Failed {
        element,
        evidence: format!(
            "step {}: {}; computed screen {}, state {}",
            failure.step,
            failure.kind,
            last.and_then(|r| r.screen.as_deref()).unwrap_or("none"),
            last.and_then(|r| r.state.as_deref()).unwrap_or("none"),
        ),
    }
}

/// The blind-scenario judge's check on a feature draft.
pub(super) fn checks<'c>(
    ctx: &'c Ctx<'c>,
    _links: &Links<'_>,
    root: &'c Path,
    runner: &Runner,
) -> Result<Vec<(Check, Box<Parse<'c>>)>, GateError> {
    let ids: BTreeSet<String> = ctx
        .brief
        .entries()
        .iter()
        .map(|e| e.id().to_string())
        .collect();
    let matrix = sherpa_ir::trace::matrix(ctx.snapshot, &ids);
    let cited: BTreeSet<String> = matrix
        .elements
        .iter()
        .filter(|c| c.element.ir == ctx.ir)
        .flat_map(|c| c.brief.iter().cloned())
        .collect();
    let mut entries = String::new();
    for e in ctx.brief.entries() {
        if cited.contains(&e.id().to_string()) {
            let _ = writeln!(entries, "{}: {}", e.id(), e.text());
        }
    }
    let mut blocks = vec![
        Block::Text {
            text: format!("The brief entries the feature {} serves:", ctx.ir),
        },
        Block::data(format!("brief {}", ctx.brief.id), entries),
    ];
    if let Some(text) = crate::write::context::decisions_text(root, &ctx.brief.id) {
        blocks.push(Block::data(decisions_path(&ctx.brief.id), text));
    }
    if let Ok(text) = std::fs::read_to_string(root.join(CONVENTIONS)) {
        blocks.push(Block::data(CONVENTIONS, text));
    }
    let vocabulary = crate::write::scenarios::vocabulary(&ctx.entry.data);
    blocks.push(Block::Text {
        text: "The feature's vocabulary:".into(),
    });
    blocks.push(Block::data(
        format!("{}#vocabulary", ctx.ir),
        sherpa_text::to_yaml(&vocabulary).unwrap_or_default(),
    ));
    let samples = judge::samples_of(runner, Role::BlindScenarioJudge, 1).max(
        runner
            .config()
            .roles
            .get(&Role::BlindScenarioJudge)
            .and_then(|s| s.samples)
            .unwrap_or(3),
    );
    let slice = hash_of(&Inputs { blocks: &blocks })?;
    let check = Check {
        id: BLIND.into(),
        part: ctx.ir.to_owned(),
        gate: Gate::G2,
        role: Role::BlindScenarioJudge,
        prompt: "g2-blind.md",
        label: format!("{BLIND}:{}:{}", ctx.ir, slice.short(8)),
        slice,
        messages: (0..samples).map(|_| message(blocks.clone())).collect(),
        schema: schema(),
        aggregate: judge::aggregate_of(runner, Role::BlindScenarioJudge),
    };
    let parse: Box<Parse<'c>> = Box::new(move |v: &Value| reports(ctx, root, v));
    Ok(vec![(check, parse)])
}

/// The reports of one sample: one per failing scenario with a cited entry; invalid ones are
/// counted in the evidence of a report with no key of its own.
fn reports(ctx: &Ctx<'_>, root: &Path, v: &Value) -> Vec<Report> {
    let mut out = Vec::new();
    let mut ran = Vec::new();
    let mut invalid = 0u32;
    for s in v
        .get("scenarios")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match run_one(ctx, root, s) {
            Run::Invalid => invalid += 1,
            Run::Passed => ran.push(s.clone()),
            Run::Failed { element, evidence } => {
                ran.push(s.clone());
                let Some(entry) = cited(s).into_iter().next() else {
                    invalid += 1;
                    continue;
                };
                let Ok(key) = FindingKey::new(BLIND, &[&element, &entry]) else {
                    continue;
                };
                out.push(Report {
                    key,
                    elements: vec![element.clone()],
                    evidence: Evidence {
                        program: Some(evidence),
                        elements: vec![ctx.element(&element)],
                        why: s
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        ..Evidence::default()
                    },
                    may_block: false,
                });
            }
        }
    }
    if let Ok(key) = FindingKey::new("g2.blind-ran", &[ctx.ir]) {
        out.push(Report {
            key,
            elements: Vec::new(),
            evidence: Evidence {
                program: Some(json!({"ran": ran, "invalid": invalid}).to_string()),
                ..Evidence::default()
            },
            may_block: false,
        });
    }
    out
}

/// The layer's findings: each failing scenario a question, proposed `change` when it failed in at
/// least two samples (FS-GATE-33); and the blind scenarios that were valid and ran.
pub(super) fn layer(
    ran: &[Ran],
    entries: &mut Vec<CheckEntry>,
    dropped: &mut Drops,
) -> (gate_result::Ran, Vec<Value>) {
    let provenance = gate_result::judge_provenance(ran);
    let mut findings = Vec::new();
    let mut scenarios = Vec::new();
    let mut invalid = 0u32;
    for r in ran {
        for s in &r.entry.samples {
            for rep in s.reports.iter().filter(|x| x.key.check() == "g2.blind-ran") {
                let Some(v) = rep
                    .evidence
                    .program
                    .as_deref()
                    .and_then(|p| serde_json::from_str::<Value>(p).ok())
                else {
                    continue;
                };
                scenarios.extend(v["ran"].as_array().cloned().unwrap_or_default());
                invalid += v["invalid"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(0);
            }
        }
        for (reason, n) in &r.entry.dropped {
            *dropped.entry(reason.clone()).or_default() += n;
        }
        for f in r.entry.findings.iter().filter(|f| f.key.check() == BLIND) {
            let mut f = f.clone();
            f.options = vec![KEEP.into(), CHANGE.into()];
            f.proposed = Some(if f.raised.k >= 2 { CHANGE } else { KEEP }.into());
            findings.push(f);
        }
        let mut entry = r.entry.clone();
        entry.findings.retain(|f| f.key.check() == BLIND);
        entries.push(entry);
    }
    if invalid > 0 {
        *dropped.entry(INVALID.to_owned()).or_default() += invalid;
    }
    (
        gate_result::Ran {
            findings,
            provenance,
        },
        scenarios,
    )
}
