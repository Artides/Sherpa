//! G2's layer 5 (FS-GATE-34): the intent judge compares the brief entries a file cites with the
//! file's behaviour, as its Markdown view and its scenarios as the interpreter told them.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Hashed, hash_of};
use sherpa_brief::write::decisions_path;
use sherpa_ir::link::Links;
use sherpa_model::{Block, Gate, Role, Runner};

use super::locate::Ctx;
use super::message;
use crate::gate::GateError;
use crate::gate::finding::{Evidence, FindingKey, Report};
use crate::gate::judge::{self, Check, Parse};

/// The check and its finding.
pub const INTENT: &str = "g2.intent";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Item {
    entry: String,
    verdict: String,
    element: String,
    #[serde(rename = "quoteBrief")]
    quote_brief: String,
    #[serde(rename = "quoteFile")]
    quote_file: String,
    why: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    entries: Vec<Item>,
}

#[derive(Serialize)]
struct Inputs<'a> {
    blocks: &'a [Block],
}

impl Hashed for Inputs<'_> {
    const PURPOSE: &'static str = "g2-intent/1";
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "entries": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "entry": {"type": "string"},
                    "verdict": {"enum": ["consistent", "contradicts", "absent"]},
                    "element": {"type": "string"},
                    "quoteBrief": {"type": "string"},
                    "quoteFile": {"type": "string"},
                    "why": {"type": "string"}
                },
                "required": ["entry", "verdict"]
            }}
        },
        "required": ["entries"]
    })
}

/// The scenarios of the draft as the interpreter tells them: each one's steps, screens and states.
fn told(ctx: &Ctx<'_>, links: &Links<'_>, root: &Path) -> String {
    super::probe::computed(ctx, links, root)
        .into_iter()
        .map(|(name, o)| format!("{name}: {}", serde_json::to_string(&o).unwrap_or_default()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The intent judge's check on a feature or composition draft.
pub(super) fn checks<'c>(
    ctx: &'c Ctx<'c>,
    links: &Links<'_>,
    root: &Path,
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
            text: format!("The brief entries the file {} cites:", ctx.ir),
        },
        Block::data(format!("brief {}", ctx.brief.id), entries),
    ];
    let decisions = decisions_path(&ctx.brief.id);
    if let Some(text) = crate::write::context::decisions_text(root, &ctx.brief.id) {
        blocks.push(Block::data(decisions, text));
    }
    blocks.push(Block::data(
        format!("{}#markdown", ctx.ir),
        sherpa_sem::markdown::markdown(&ctx.entry.ir),
    ));
    blocks.push(Block::data(
        format!("{}#scenarios-told", ctx.ir),
        told(ctx, links, root),
    ));
    let slice = hash_of(&Inputs { blocks: &blocks })?;
    let samples = judge::samples_of(runner, Role::IntentJudge, 1);
    let check = Check {
        id: INTENT.into(),
        part: ctx.ir.to_owned(),
        gate: Gate::G2,
        role: Role::IntentJudge,
        prompt: "g2-intent.md",
        label: format!("{INTENT}:{}:{}", ctx.ir, slice.short(8)),
        slice,
        messages: (0..samples).map(|_| message(blocks.clone())).collect(),
        schema: schema(),
        aggregate: judge::aggregate_of(runner, Role::IntentJudge),
    };
    let markdown = sherpa_sem::markdown::markdown(&ctx.entry.ir);
    let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
        let a: Answer = serde_json::from_value(v.clone()).unwrap_or_default();
        a.entries
            .into_iter()
            .filter(|i| i.verdict == "contradicts" || i.verdict == "absent")
            .filter_map(|i| {
                let contradicts = i.verdict == "contradicts";
                let element = if i.element.is_empty() || !contradicts {
                    ctx.ir.to_owned()
                } else {
                    i.element.clone()
                };
                let mut file_quote = ctx.quote(ctx.ir, &i.quote_file);
                if !file_quote.found {
                    file_quote.found = super::super::finding::quote_found(&i.quote_file, &markdown);
                }
                let quotes = if contradicts {
                    vec![ctx.quote(&i.entry, &i.quote_brief), file_quote]
                } else {
                    vec![ctx.quote(&i.entry, &i.quote_brief)]
                };
                let mut elements = vec![ctx.element(&i.entry)];
                if contradicts {
                    elements.push(ctx.element(&element));
                }
                Some(Report {
                    key: FindingKey::new(INTENT, &[&i.entry, &element]).ok()?,
                    elements: if contradicts {
                        vec![element]
                    } else {
                        Vec::new()
                    },
                    evidence: Evidence {
                        quotes,
                        elements,
                        why: i.why,
                        ..Evidence::default()
                    },
                    may_block: contradicts,
                })
            })
            .collect()
    });
    Ok(vec![(check, parse)])
}
