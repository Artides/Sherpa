//! G2's layer 6 (FS-GATE-35): the high-risk reviewer, only on a draft at high risk or at a lower
//! risk than its last frozen version.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Hashed, hash_of};
use sherpa_ir::model::header::RiskLevel;
use sherpa_model::{Block, Gate, Role, Runner};

use super::locate::Ctx;
use super::message;
use crate::gate::GateError;
use crate::gate::finding::{Evidence, FindingKey, Report};
use crate::gate::judge::{self, Check, Parse};

/// The check and its finding.
pub const RISK: &str = "g2.risk";
/// The areas a risk finding names.
pub const AREAS: [&str; 6] = [
    "concurrency",
    "lifecycle",
    "security",
    "data",
    "contract",
    "other",
];

#[derive(Deserialize, Default)]
#[serde(default)]
struct Item {
    area: String,
    element: String,
    quote: String,
    why: String,
    blocking: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    findings: Vec<Item>,
}

#[derive(Serialize)]
struct Inputs<'a> {
    blocks: &'a [Block],
}

impl Hashed for Inputs<'_> {
    const PURPOSE: &'static str = "g2-risk/1";
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "findings": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "area": {"enum": AREAS},
                    "element": {"type": "string"},
                    "quote": {"type": "string"},
                    "why": {"type": "string"},
                    "blocking": {"type": "boolean"}
                },
                "required": ["area", "element", "why", "blocking"]
            }}
        },
        "required": ["findings"]
    })
}

/// Whether the reviewer runs: the draft is at high risk, or at a lower risk than its last frozen
/// version (FS-GATE-35).
pub(super) fn applies(ctx: &Ctx<'_>) -> bool {
    let level = ctx.entry.ir.header().risk.level;
    let frozen = ctx
        .snapshot
        .frozen
        .get(ctx.ir)
        .and_then(|v| v.values().next_back())
        .map(|e| e.ir.header().risk.level);
    level == RiskLevel::High || frozen.is_some_and(|f| level < f)
}

/// The reviewer's check.
pub(super) fn checks<'c>(
    ctx: &'c Ctx<'c>,
    runner: &Runner,
) -> Result<Vec<(Check, Box<Parse<'c>>)>, GateError> {
    let header = ctx.entry.ir.header();
    let mut blocks = vec![
        Block::Text {
            text: format!(
                "The file {} is at {} risk for these reasons: {}.",
                ctx.ir,
                serde_json::to_value(header.risk.level)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                header.risk.reasons.join(", ")
            ),
        },
        Block::data(sherpa_ir::ops::working_path(ctx.ir), ctx.text()),
    ];
    let mut irs: BTreeSet<String> = BTreeSet::new();
    irs.insert(ctx.ir.to_owned());
    for r in &header.requires {
        if let Some(d) = ctx.data_of(&r.ir) {
            blocks.push(Block::data(
                sherpa_ir::ops::working_path(&r.ir),
                sherpa_text::to_yaml(d).unwrap_or_default(),
            ));
            irs.insert(r.ir.clone());
        }
    }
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
        .filter(|c| irs.contains(&c.element.ir))
        .flat_map(|c| c.brief.iter().cloned())
        .collect();
    let mut entries = String::new();
    for e in ctx.brief.entries() {
        if cited.contains(&e.id().to_string()) {
            let _ = writeln!(entries, "{}: {}", e.id(), e.text());
        }
    }
    blocks.push(Block::data(format!("brief {}", ctx.brief.id), entries));
    let slice = hash_of(&Inputs { blocks: &blocks })?;
    let samples = judge::samples_of(runner, Role::HighRiskReviewer, 1);
    let check = Check {
        id: RISK.into(),
        part: ctx.ir.to_owned(),
        gate: Gate::G2,
        role: Role::HighRiskReviewer,
        prompt: "g2-risk.md",
        label: format!("{RISK}:{}:{}", ctx.ir, slice.short(8)),
        slice,
        messages: (0..samples).map(|_| message(blocks.clone())).collect(),
        schema: schema(),
        aggregate: judge::aggregate_of(runner, Role::HighRiskReviewer),
    };
    let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
        let a: Answer = serde_json::from_value(v.clone()).unwrap_or_default();
        a.findings
            .into_iter()
            .filter_map(|i| {
                let area = if AREAS.contains(&i.area.as_str()) {
                    i.area.clone()
                } else {
                    "other".to_owned()
                };
                let file = ctx.file_of(&i.element);
                let in_subject = file.as_deref() == Some(ctx.ir);
                let source = file.unwrap_or_else(|| ctx.ir.to_owned());
                Some(Report {
                    key: FindingKey::new(RISK, &[&area, &i.element]).ok()?,
                    evidence: Evidence {
                        quotes: vec![ctx.quote(&source, &i.quote)],
                        elements: vec![ctx.element(&i.element)],
                        why: i.why,
                        ..Evidence::default()
                    },
                    elements: vec![i.element],
                    may_block: i.blocking && in_subject,
                })
            })
            .collect()
    });
    Ok(vec![(check, parse)])
}
