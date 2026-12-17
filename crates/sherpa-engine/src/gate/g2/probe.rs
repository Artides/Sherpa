//! G2's layer 3 (FS-GATE-32): the probe reads the draft as an implementer would, once as its
//! canonical YAML and once as its Markdown view, per target, and predicts where each scenario
//! ends. Its readings are not samples: they are compared with each other and with the
//! interpreter, and every point where it would guess is a question.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};
use sherpa_base::{Hash, Hashed, hash_of};
use sherpa_ir::link::Links;
use sherpa_model::{Block, Gate, Role, Runner};
use sherpa_sem::scenarios::Prepared;

use super::locate::Ctx;
use super::message;
use crate::gate::GateError;
use crate::gate::finding::{
    Aggregate, CHANGE, Evidence, Finding, FindingKey, KEEP, Raised, Report, Severity,
};
use crate::gate::judge::{Check, CheckEntry, Parse, Ran};
use crate::gate::result::{self as gate_result, judge_provenance};

/// Two readings predict differently.
pub const AMBIGUOUS: &str = "g2.ambiguous";
/// Both readings agree and differ from the interpreter.
pub const MISREAD: &str = "g2.misread";
/// A point where an implementer would have to guess.
pub const GUESS: &str = "g2.guess";

/// Where a scenario ends: the screen on top and its state.
#[derive(Clone, PartialEq, Eq, Debug, Default, Deserialize, serde::Serialize)]
#[serde(default)]
pub(crate) struct Outcome {
    screen: Option<String>,
    state: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Prediction {
    scenario: String,
    screen: Option<String>,
    state: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Guess {
    element: String,
    why: String,
    blocking: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    predictions: Vec<Prediction>,
    guesses: Vec<Guess>,
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "predictions": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "scenario": {"type": "string"},
                    "screen": {"type": "string"},
                    "state": {"type": "string"}
                },
                "required": ["scenario"]
            }},
            "guesses": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "element": {"type": "string"},
                    "why": {"type": "string"},
                    "blocking": {"type": "boolean"}
                },
                "required": ["element", "why"]
            }}
        },
        "required": ["predictions"]
    })
}

/// The probe's checks, and what the interpreter computed for each scenario.
pub(super) struct Built<'c> {
    pub checks: Vec<(Check, Box<Parse<'c>>)>,
    /// Per check, its target and reading.
    pub readings: Vec<(String, &'static str)>,
    /// Where each scenario ends when the interpreter runs it.
    pub computed: BTreeMap<String, Outcome>,
}

#[derive(serde::Serialize)]
struct Input<'a> {
    reading: &'a str,
    target: &'a str,
    text: &'a str,
}

impl Hashed for Input<'_> {
    const PURPOSE: &'static str = "g2-probe/1";
}

/// The scenarios with their expectations removed: no `expect` step, no expected port call.
pub(crate) fn without_expectations(data: &Value) -> Value {
    let mut out = Vec::new();
    for s in data
        .get("scenarios")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let mut s = s.clone();
        if let Some(o) = s.as_object_mut() {
            if let Some(Value::Array(steps)) = o.get_mut("steps") {
                steps.retain(|step| step.get("expect").is_none());
            }
            if let Some(Value::Array(ports)) = o.get_mut("ports") {
                for p in ports.iter_mut() {
                    if let Some(po) = p.as_object_mut() {
                        po.remove("expect");
                    }
                }
            }
        }
        out.push(s);
    }
    Value::Array(out)
}

/// Where each scenario of the draft ends when the interpreter runs it.
pub(crate) fn computed(ctx: &Ctx<'_>, links: &Links<'_>, root: &Path) -> BTreeMap<String, Outcome> {
    let prepared = Prepared::new(ctx.snapshot, links, ctx.entry, Some(root));
    let prog = prepared.program();
    sherpa_sem::scenarios::run_all(&prog)
        .into_iter()
        .map(|(name, r)| {
            let last = r.records.last();
            (
                name,
                Outcome {
                    screen: last.and_then(|x| x.screen.clone()),
                    state: last.and_then(|x| x.state.clone()),
                },
            )
        })
        .collect()
}

/// The probe's two readings per target.
pub(super) fn checks<'c>(
    ctx: &'c Ctx<'c>,
    links: &Links<'_>,
    root: &Path,
    _runner: &Runner,
) -> Result<Built<'c>, GateError> {
    let mut data = ctx.entry.data.clone();
    if let Some(o) = data.as_object_mut() {
        o.remove("scenarios");
    }
    let yaml = sherpa_text::to_yaml(&data).unwrap_or_default();
    let mut file = ctx.entry.ir.clone();
    if let sherpa_ir::IrFile::Feature(f) = &mut file {
        f.body.scenarios.clear();
    }
    let markdown = sherpa_sem::markdown::markdown(&file);
    let scenarios =
        serde_json::to_string_pretty(&without_expectations(&ctx.entry.data)).unwrap_or_default();
    let mut required = Vec::new();
    for r in &ctx.entry.ir.header().requires {
        if let Some(d) = ctx.data_of(&r.ir) {
            required.push(Block::data(
                sherpa_ir::ops::working_path(&r.ir),
                sherpa_text::to_yaml(d).unwrap_or_default(),
            ));
        }
    }
    let mut checks: Vec<(Check, Box<Parse<'c>>)> = Vec::new();
    let mut readings = Vec::new();
    for target in ctx.targets {
        for (reading, text) in [("yaml", &yaml), ("markdown", &markdown)] {
            let mut blocks = vec![
                Block::Text {
                    text: format!("The file {}, as {reading}, for {target}:", ctx.ir),
                },
                Block::data(format!("{}#{reading}", ctx.ir), text.clone()),
            ];
            blocks.extend(required.iter().cloned());
            blocks.push(Block::data(
                format!("{}#scenarios", ctx.ir),
                scenarios.clone(),
            ));
            let slice: Hash = hash_of(&Input {
                reading,
                target,
                text: &format!("{text}\n{scenarios}"),
            })?;
            let ir = ctx.ir;
            let parse: Box<Parse<'c>> = Box::new(move |v: &Value| guesses(ctx, ir, v));
            checks.push((
                Check {
                    id: "g2.probe".into(),
                    part: format!("{target}.{reading}"),
                    gate: Gate::G2,
                    role: Role::Probe,
                    prompt: "g2-probe.md",
                    label: format!("g2.probe:{}:{target}:{reading}", ctx.ir),
                    slice,
                    messages: vec![message(blocks)],
                    schema: schema(),
                    aggregate: Aggregate::Any,
                },
                parse,
            ));
            readings.push((target.clone(), reading));
        }
    }
    Ok(Built {
        checks,
        readings,
        computed: computed(ctx, links, root),
    })
}

/// The guesses of one reading, as reports: each a question naming its element.
fn guesses(ctx: &Ctx<'_>, ir: &str, v: &Value) -> Vec<Report> {
    let a: Answer = serde_json::from_value(v.clone()).unwrap_or_default();
    let mut out: Vec<Report> = a
        .guesses
        .into_iter()
        .filter_map(|g| {
            Some(Report {
                key: FindingKey::new(GUESS, &[&g.element]).ok()?,
                evidence: Evidence {
                    elements: vec![ctx.element(&g.element)],
                    why: g.why,
                    program: g.blocking.then(|| "marked-blocking".to_owned()),
                    ..Evidence::default()
                },
                elements: vec![g.element],
                may_block: false,
            })
        })
        .collect();
    // The predictions ride along as one report with no key of its own, read back below.
    if let Ok(key) = FindingKey::new("g2.prediction", &[ir]) {
        out.push(Report {
            key,
            elements: Vec::new(),
            evidence: Evidence {
                program: Some(
                    serde_json::to_string(
                        &a.predictions
                            .iter()
                            .map(|p| {
                                (
                                    p.scenario.clone(),
                                    Outcome {
                                        screen: p.screen.clone(),
                                        state: p.state.clone(),
                                    },
                                )
                            })
                            .collect::<BTreeMap<String, Outcome>>(),
                    )
                    .unwrap_or_default(),
                ),
                ..Evidence::default()
            },
            may_block: false,
        });
    }
    out
}

/// Where a reading predicts each scenario ends, by scenario.
type Predicted = BTreeMap<String, Outcome>;

fn predictions(entry: &CheckEntry) -> Predicted {
    entry
        .samples
        .iter()
        .flat_map(|s| s.reports.iter())
        .filter(|r| r.key.check() == "g2.prediction")
        .filter_map(|r| r.evidence.program.as_deref())
        .find_map(|p| serde_json::from_str::<BTreeMap<String, Outcome>>(p).ok())
        .unwrap_or_default()
}

fn describe(o: &Outcome) -> String {
    format!(
        "screen {}, state {}",
        o.screen.as_deref().unwrap_or("none"),
        o.state.as_deref().unwrap_or("none")
    )
}

/// The layer's findings from its readings.
pub(super) fn layer(
    ran: &[Ran],
    built: &Built<'_>,
    entries: &mut Vec<CheckEntry>,
) -> gate_result::Ran {
    let provenance = judge_provenance(ran);
    let mut findings: Vec<Finding> = Vec::new();
    let finding = |key: FindingKey, scenario: &str, program: String| Finding {
        key,
        role: Some(Role::Probe),
        elements: vec![scenario.to_owned()],
        evidence: Evidence {
            program: Some(program),
            ..Evidence::default()
        },
        verified: true,
        severity: Severity::Blocking,
        raised: Raised { k: 1, n: 1 },
        merged: 0,
        about: Vec::new(),
        options: vec![KEEP.into(), CHANGE.into()],
        proposed: Some(CHANGE.into()),
        id: None,
        state: None,
        element_hash: None,
    };
    // Readings by target.
    let mut by_target: BTreeMap<&str, Vec<(&str, Predicted)>> = BTreeMap::new();
    for (r, (target, reading)) in ran.iter().zip(&built.readings) {
        by_target
            .entry(target.as_str())
            .or_default()
            .push((reading, predictions(&r.entry)));
    }
    for (target, readings) in &by_target {
        let [(_, a), (_, b)] = readings.as_slice() else {
            continue;
        };
        for (scenario, computed) in &built.computed {
            let (pa, pb) = (a.get(scenario), b.get(scenario));
            let (Some(pa), Some(pb)) = (pa, pb) else {
                continue;
            };
            if pa != pb {
                if let Ok(key) = FindingKey::new(AMBIGUOUS, &[target, scenario]) {
                    findings.push(finding(
                        key,
                        scenario,
                        format!(
                            "the YAML reading predicts {}; the Markdown reading predicts {}",
                            describe(pa),
                            describe(pb)
                        ),
                    ));
                }
            } else if pa != computed
                && let Ok(key) = FindingKey::new(MISREAD, &[target, scenario])
            {
                findings.push(finding(
                    key,
                    scenario,
                    format!(
                        "both readings predict {}; the interpreter computes {}",
                        describe(pa),
                        describe(computed)
                    ),
                ));
            }
        }
    }
    // Guesses: every one a question, with the counts over every reading.
    let n = u32::try_from(ran.len()).unwrap_or(u32::MAX);
    let mut guesses: Vec<Finding> = Vec::new();
    for r in ran {
        for f in r.entry.findings.iter().filter(|f| f.key.check() == GUESS) {
            if let Some(g) = guesses.iter_mut().find(|g| g.key == f.key) {
                g.raised.k += 1;
                g.merged += 1;
            } else {
                let mut g = f.clone();
                g.severity = Severity::Question;
                g.raised = Raised { k: 1, n };
                g.options = vec![KEEP.into(), CHANGE.into()];
                g.proposed = Some(KEEP.into());
                g.evidence.program = None;
                guesses.push(g);
            }
        }
        let mut entry = r.entry.clone();
        entry.findings.retain(|f| f.key.check() != "g2.prediction");
        entries.push(entry);
    }
    findings.extend(guesses);
    gate_result::Ran {
        findings,
        provenance,
    }
}

/// The calibration counts of a guess (FS-GATE-32): readings made, readings that raised it, and
/// readings that marked it blocking.
#[must_use]
pub fn counts(entries: &[CheckEntry], key: &str) -> (u32, u32, u32) {
    let probe: Vec<&CheckEntry> = entries.iter().filter(|e| e.check == "g2.probe").collect();
    let n = |x: usize| u32::try_from(x).unwrap_or(u32::MAX);
    let raised = probe
        .iter()
        .filter(|e| {
            e.samples
                .iter()
                .any(|s| s.reports.iter().any(|r| r.key.as_str() == key))
        })
        .count();
    let blocking = probe
        .iter()
        .filter(|e| {
            e.samples.iter().any(|s| {
                s.reports
                    .iter()
                    .any(|r| r.key.as_str() == key && r.evidence.program.is_some())
            })
        })
        .count();
    (n(probe.len()), n(raised), n(blocking))
}
