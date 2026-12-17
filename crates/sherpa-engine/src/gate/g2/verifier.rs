//! G2's layer 2 (FS-GATE-31): the verifier's fact, rule, coverage and trace checks, one call per
//! element or rule or entry and check, each on its slice (11 FS-MODEL-19, 06 FS-WRITE-34).

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};
use sherpa_base::{Hash, Hashed, hash_of};
use sherpa_ir::names::nameables;
use sherpa_model::{Block, Gate, Role, Runner};

use super::locate::Ctx;
use super::message;
use crate::gate::GateError;
use crate::gate::finding::{Evidence, FindingKey, Report};
use crate::gate::judge::{self, Check, Parse};
use crate::write::slice::{self, Slice};

/// The question raised by a fact check.
pub const UNSUPPORTED: &str = "g2.unsupported";
/// The finding of a rule check.
pub const RULE: &str = "g2.rule";
/// The question raised by a coverage check, or by a pass that names no element.
pub const UNCOVERED: &str = "g2.uncovered";
/// The question raised by a trace check.
pub const UNTRACED: &str = "g2.untraced";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Reported {
    element: String,
    quote: String,
    why: String,
    place: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    findings: Vec<Reported>,
    /// A pass: the elements that satisfy the entry or rule.
    pass: Option<Vec<String>>,
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "findings": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "element": {"type": "string"},
                    "quote": {"type": "string"},
                    "why": {"type": "string"},
                    "place": {"type": "string"}
                },
                "required": ["element", "why"]
            }},
            "pass": {"type": "array", "items": {"type": "string"}}
        }
    })
}

#[derive(serde::Serialize)]
struct SliceKey<'a> {
    check: &'a str,
    bytes: &'a str,
}

impl Hashed for SliceKey<'_> {
    const PURPOSE: &'static str = "g2-slice/1";
}

fn slice_hash(check: &str, bytes: &str) -> Result<Hash, GateError> {
    Ok(hash_of(&SliceKey { check, bytes })?)
}

/// The text of a slice as the judge reads it.
fn slice_text(s: &Slice) -> String {
    serde_json::to_string_pretty(s).unwrap_or_default()
}

fn parse(v: &Value) -> Answer {
    serde_json::from_value(v.clone()).unwrap_or_default()
}

/// The verifier's checks on the draft.
#[expect(
    clippy::too_many_lines,
    reason = "four checks, each with its inputs and its answer's reading"
)]
pub(super) fn checks<'c>(
    ctx: &'c Ctx<'c>,
    root: &Path,
    runner: &Runner,
) -> Result<Vec<(Check, Box<Parse<'c>>)>, GateError> {
    let mut out: Vec<(Check, Box<Parse<'c>>)> = Vec::new();
    let aggregate = judge::aggregate_of(runner, Role::Verifier);
    let samples = judge::samples_of(runner, Role::Verifier, 1);
    let ir = ctx.ir;
    let check =
        |id: &str, prompt: &'static str, part: &str, slice: Hash, blocks: Vec<Block>| Check {
            id: id.to_owned(),
            part: part.to_owned(),
            gate: Gate::G2,
            role: Role::Verifier,
            prompt,
            label: format!("{id}:{ir}:{part}:{}", slice.short(8)),
            slice,
            messages: (0..samples).map(|_| message(blocks.clone())).collect(),
            schema: schema(),
            aggregate,
        };
    let cites_citation = |v: &Value| {
        v.get("origin")
            .and_then(Value::as_array)
            .is_some_and(|o| o.iter().any(|x| x.get("citation").is_some()))
    };
    let has_origin = |v: &Value| {
        v.get("origin")
            .and_then(Value::as_array)
            .is_some_and(|o| !o.is_empty())
    };
    let elements = nameables(&ctx.entry.ir);
    // Fact and trace: per element.
    for n in &elements {
        let Some(value) = ctx.entry.data.pointer(&n.pointer) else {
            continue;
        };
        let Some(s) = slice::slice_at(ctx.snapshot, ctx.brief, ir, &n.pointer).map_err(|e| {
            GateError::Record(Box::new(
                sherpa_base::Diagnostic::error(sherpa_base::RuleId::new("gate/slice"))
                    .with("reason", e.to_string()),
            ))
        })?
        else {
            continue;
        };
        let text = slice_text(&s);
        if cites_citation(value) {
            let citations =
                sherpa_text::to_yaml(&json!(ctx.entry.ir.header().citations)).unwrap_or_default();
            let blocks = vec![
                Block::Text {
                    text: format!("The element {} and its slice:", n.id),
                },
                Block::data(format!("{ir}#{}", n.pointer), text.clone()),
                Block::data(format!("{ir}#/citations"), citations),
            ];
            let h = slice_hash("fact", &text)?;
            let element = n.id.clone();
            let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
                parse(v)
                    .findings
                    .into_iter()
                    .filter_map(|f| {
                        let el = if f.element.is_empty() {
                            element.clone()
                        } else {
                            f.element
                        };
                        Some(Report {
                            key: FindingKey::new(UNSUPPORTED, &[&el]).ok()?,
                            evidence: Evidence {
                                quotes: vec![ctx.quote(ir, &f.quote)],
                                elements: vec![ctx.element(&el)],
                                why: f.why,
                                ..Evidence::default()
                            },
                            elements: vec![el],
                            may_block: false,
                        })
                    })
                    .collect()
            });
            out.push((check("g2.fact", "g2-fact.md", &n.id, h, blocks), parse));
        }
        if has_origin(value) {
            let blocks = vec![
                Block::Text {
                    text: format!("The element {} and what its origin cites:", n.id),
                },
                Block::data(format!("{ir}#{}", n.pointer), text.clone()),
            ];
            let h = slice_hash("trace", &text)?;
            let element = n.id.clone();
            let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
                parse(v)
                    .findings
                    .into_iter()
                    .filter_map(|f| {
                        let el = if f.element.is_empty() {
                            element.clone()
                        } else {
                            f.element
                        };
                        Some(Report {
                            key: FindingKey::new(UNTRACED, &[&el]).ok()?,
                            evidence: Evidence {
                                quotes: vec![ctx.quote(ir, &f.quote)],
                                elements: vec![ctx.element(&el)],
                                why: f.why,
                                ..Evidence::default()
                            },
                            elements: vec![el],
                            may_block: false,
                        })
                    })
                    .collect()
            });
            out.push((check("g2.trace", "g2-trace.md", &n.id, h, blocks), parse));
        }
    }
    // Rule and coverage: per rule or entry, on the whole file with what it requires.
    let file_text = ctx.text();
    let mut file_blocks = vec![
        Block::Text {
            text: format!("The file {ir}:"),
        },
        Block::data(sherpa_ir::ops::working_path(ir), file_text.clone()),
    ];
    for r in &ctx.entry.ir.header().requires {
        if let Some(d) = ctx.data_of(&r.ir) {
            let iface = sherpa_ir::hash::interface_of(d);
            file_blocks.push(Block::data(
                format!("{}#interface", sherpa_ir::ops::working_path(&r.ir)),
                serde_json::to_string_pretty(&iface).unwrap_or_default(),
            ));
        }
    }
    let mut rules: Vec<(String, String)> = crate::gate::rules::read(root)
        .into_iter()
        .map(|r| (r.id, r.statement))
        .collect();
    rules.extend(
        ctx.brief
            .entries()
            .iter()
            .filter(|e| e.id().to_string().starts_with("X-"))
            .map(|e| (e.id().to_string(), e.text().to_owned())),
    );
    for (rule, statement) in rules {
        let mut blocks = file_blocks.clone();
        blocks.push(Block::data(format!("rule {rule}"), statement.clone()));
        let h = slice_hash(&format!("rule {rule} {statement}"), &file_text)?;
        let rule_id = rule.clone();
        let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
            let a = parse(v);
            let mut reports: Vec<Report> = a
                .findings
                .into_iter()
                .filter_map(|f| {
                    Some(Report {
                        key: FindingKey::new(RULE, &[&rule_id, &f.element]).ok()?,
                        evidence: Evidence {
                            quotes: vec![ctx.quote(ir, &f.quote)],
                            elements: vec![ctx.element(&f.element)],
                            why: f.why,
                            ..Evidence::default()
                        },
                        elements: vec![f.element],
                        may_block: true,
                    })
                })
                .collect();
            if reports.is_empty()
                && let Some(named) = a.pass
            {
                reports.extend(pass_without_element(ctx, &rule_id, &named));
            }
            reports
        });
        out.push((check("g2.rule", "g2-rule.md", &rule, h, blocks), parse));
    }
    // Coverage: on feature, domain and port files, per entry not out of scope that no draft cites
    // or this draft cites.
    if ctx.entry.ir.kind() != sherpa_ir::Kind::Composition {
        let ids: BTreeSet<String> = ctx
            .brief
            .entries()
            .iter()
            .map(|e| e.id().to_string())
            .collect();
        let matrix = sherpa_ir::trace::matrix(ctx.snapshot, &ids);
        let here: BTreeSet<String> = matrix
            .elements
            .iter()
            .filter(|c| c.element.ir == ir)
            .flat_map(|c| c.brief.iter().cloned())
            .collect();
        let uncited: BTreeSet<String> = matrix.uncited_entries.iter().cloned().collect();
        let port_like = matches!(
            ctx.entry.ir.kind(),
            sherpa_ir::Kind::Domain | sherpa_ir::Kind::Port
        );
        for e in ctx.brief.entries() {
            let id = e.id().to_string();
            if id.starts_with("X-") || !(here.contains(&id) || uncited.contains(&id)) {
                continue;
            }
            let mut blocks = file_blocks.clone();
            blocks.push(Block::data(format!("brief {id}"), e.text().to_owned()));
            let h = slice_hash(&format!("coverage {id} {}", e.text()), &file_text)?;
            let entry = id.clone();
            let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
                let a = parse(v);
                let mut reports: Vec<Report> = a
                    .findings
                    .into_iter()
                    .filter_map(|f| {
                        let place = f
                            .place
                            .filter(|p| !p.is_empty())
                            .or_else(|| (!f.element.is_empty()).then(|| f.element.clone()));
                        if place.is_none() && port_like {
                            // The feature's coverage asks it (FS-GATE-31).
                            return None;
                        }
                        let at = place.clone().unwrap_or_else(|| ir.to_owned());
                        Some(Report {
                            key: FindingKey::new(UNCOVERED, &[&entry, &at]).ok()?,
                            evidence: Evidence {
                                quotes: ctx
                                    .entry_id(&entry)
                                    .and_then(|id| ctx.brief.entry(id))
                                    .map_or_else(Vec::new, |b| vec![ctx.quote(&entry, b.text())]),
                                elements: place.iter().map(|p| ctx.element(p)).collect(),
                                why: f.why,
                                ..Evidence::default()
                            },
                            // A gap with no place names the entry only: it is about the
                            // brief and goes to a clarify link (FS-GATE-15).
                            elements: place.map_or_else(|| vec![entry.clone()], |p| vec![p]),
                            may_block: false,
                        })
                    })
                    .collect();
                if reports.is_empty()
                    && let Some(named) = a.pass
                {
                    reports.extend(pass_without_element(ctx, &entry, &named));
                }
                reports
            });
            out.push((
                check("g2.coverage", "g2-coverage.md", &id, h, blocks),
                parse,
            ));
        }
    }
    Ok(out)
}

/// A pass that names no element, or one that does not exist: the question
/// `g2.uncovered:<entry>:<file>`, proposed `keep` (FS-GATE-31).
fn pass_without_element(ctx: &Ctx<'_>, entry: &str, named: &[String]) -> Option<Report> {
    if !named.is_empty() && named.iter().all(|n| ctx.locate(n).is_some()) {
        return None;
    }
    let missing: Vec<&String> = named.iter().filter(|n| ctx.locate(n).is_none()).collect();
    Some(Report {
        key: FindingKey::new(UNCOVERED, &[entry, ctx.ir]).ok()?,
        elements: Vec::new(),
        evidence: Evidence {
            program: Some("pass-without-element".into()),
            why: if named.is_empty() {
                "The check passed without naming the parts that satisfy it.".to_owned()
            } else {
                format!(
                    "The check passed naming parts the file does not hold: {}.",
                    missing
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            },
            ..Evidence::default()
        },
        may_block: false,
    })
}
