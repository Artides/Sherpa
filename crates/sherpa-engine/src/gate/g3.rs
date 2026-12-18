//! G3, the gate on the code of an IR on a target (FS-GATE-40…43): (1) the program and tool
//! layer: the IR frozen and generable, every unit `current` or `person`, the stored oracles, and
//! the check of the IR on the target with each failing command run once more; (2) the checklist
//! verifier, one call per statement and model-written file; (3) the high-risk reviewer on an IR at
//! high risk. The judges read code with its comments removed (FS-GATE-42).
//!
//! G3 runs at staging, where its judges are called and its questions asked, and again at the
//! apply on the same code hash, where every layer is replayed from the verdict record with no
//! model call and no tool run; the apply writes the program verdict bound to the code hash and
//! the green light (FS-GATE-43).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sherpa_base::{Cancel, Diagnostic, Hash, Hashed, IdSource, RecordId, hash_of};
use sherpa_ir::IrFile;
use sherpa_ir::model::header::RiskLevel;
use sherpa_ir::project::Snapshot;
use sherpa_model::{Block, Gate, Role, Runner};
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;
use sherpa_pack::recipe::Roots;
use sherpa_tools::ToolRunner;

use super::GateError;
use super::finding::{
    Drops, Element, Evidence, Finding, FindingKey, Quote, Raised, Report, Severity, quote_found,
};
use super::judge::{self, Check, CheckEntry, Parse};
use super::records::{self, CodeVerdict, FindingsRecord, VerdictRecord, VerdictTag, mode_key};
use super::result::{GateResult, LayerKind, LayerResult, Layers, Provenance, Ran, Status};
use crate::generate::check::{Checked, Checker, Flake};
use crate::generate::plan::{self, Planned, State};
use crate::generate::view::frozen_view;
use crate::generate::{lock, replay, run as generate_run, write as generate_write};

/// G3's layers, in order (FS-GATE-41, FS-GATE-42).
pub const LAYERS: [(&str, LayerKind); 3] = [
    ("check", LayerKind::Tool),
    ("skill", LayerKind::Judge),
    ("risk", LayerKind::Judge),
];

/// The IR is not frozen, waits, or has no generated code on the target.
pub const FROZEN: &str = "g3/frozen";
/// A unit in a state that fails G3 (09 FS-GEN-16).
pub const UNIT: &str = "g3/unit";
/// The checklist verifier's check and finding.
pub const SKILL: &str = "g3.skill";
/// The high-risk reviewer's check and finding.
pub const RISK: &str = "g3.risk";
/// At the apply, the code hash is not the one staged.
pub const MOVED: &str = "g3/moved";
/// At the apply, a layer could not be replayed or gave another result than at staging.
pub const REPLAY: &str = "g3/replay";

/// When G3 runs (FS-GATE-40).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// While the packet is staged, before the green light: judges are called.
    Staging,
    /// At the apply, after the green light: every layer is replayed.
    Apply {
        /// The green light.
        green_light: RecordId,
        /// The staged packet's hash.
        packet: Hash,
        /// The code hash G3 ran on at staging.
        staged: Hash,
    },
}

/// What G3 needs to run.
pub struct G3<'a> {
    /// The project.
    pub root: &'a Path,
    /// The installed pack of the target.
    pub pack: &'a Pack,
    /// What the plan needs.
    pub settings: &'a plan::Settings,
    /// The non-secret settings the pack's recipes read.
    pub recipe_settings: BTreeMap<String, String>,
    /// The tools, from recordings in tests.
    pub tools: &'a dyn ToolRunner,
    /// The judges' calls.
    pub runner: &'a Runner,
    /// Where finding IDs are drawn.
    pub ids: &'a dyn IdSource,
    /// The cancel signal.
    pub cancel: &'a Cancel,
    /// Code hashes whose verdict records are kept when a newer one is written (FS-GATE-22).
    pub keep: BTreeSet<Hash>,
    /// At the apply, run the tool layer again on the bytes to be applied instead of replaying it
    /// (08 FS-FLOW-32, Q-FLOW-3); the judges are still replayed.
    pub rerun: bool,
}

/// What a run of G3 gave.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The result, with each finding's ID and state.
    pub result: GateResult,
    /// The code hash it ran on, when the IR has code on the target.
    pub code: Option<Hash>,
    /// The commands that needed a second run.
    pub flakes: Vec<Flake>,
    /// What the judges' merges dropped.
    pub dropped: Drops,
}

/// The subject of G3, `<ir>@<target>`.
#[must_use]
pub fn subject(ir: &str, target: &str) -> String {
    format!("{ir}@{target}")
}

pub(crate) fn program_finding(check: &str, parts: &[&str], about: &str, why: String) -> Finding {
    Finding {
        key: FindingKey::program(check, parts),
        role: None,
        elements: parts.iter().map(|p| (*p).to_owned()).collect(),
        evidence: Evidence {
            program: Some(check.to_owned()),
            why,
            ..Evidence::default()
        },
        verified: true,
        severity: Severity::Blocking,
        raised: Raised { k: 1, n: 1 },
        merged: 0,
        about: vec![about.to_owned()],
        options: Vec::new(),
        proposed: None,
        id: None,
        state: None,
        element_hash: None,
    }
}

fn from_diagnostic(d: &Diagnostic, about: &str) -> Finding {
    let part = d
        .file
        .clone()
        .or_else(|| d.params.get("path").cloned())
        .unwrap_or_else(|| about.to_owned());
    let why = d
        .params
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    program_finding(d.rule.as_str(), &[&part], about, why)
}

/// One checklist statement of a pack (10 FS-PACK-25).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Item {
    /// Its ID.
    pub id: String,
    /// Its topic.
    #[serde(default)]
    pub topic: String,
    /// The unit declarations it applies to.
    #[serde(default)]
    pub units: Vec<String>,
    /// The statement.
    pub statement: String,
}

#[derive(Deserialize)]
struct ChecklistFile {
    #[serde(default)]
    items: Vec<Item>,
}

/// The checklist of `pack`: its `checklist` file's items; none when it has none or the file does
/// not read in this shape.
#[must_use]
pub fn checklist(pack: &Pack) -> Vec<Item> {
    let Some(path) = &pack.manifest.checklist else {
        return Vec::new();
    };
    let Some(text) = pack.text(path) else {
        return Vec::new();
    };
    let source = sherpa_text::read(text, path);
    source
        .root
        .map(|r| r.to_json())
        .and_then(|j| serde_json::from_value::<ChecklistFile>(j).ok())
        .map_or_default(|f| f.items)
}

/// The text of a source file as G3's judges read it (FS-GATE-42): its comments removed as the
/// pack's read entry `comments` says, the trace marks kept.
#[must_use]
pub fn judge_text(pack: &Pack, text: &str) -> String {
    sherpa_pack::read::without_comments(&pack.manifest.read, text)
        .unwrap_or_else(|_| text.to_owned())
}

#[derive(Serialize)]
struct Inputs<'a> {
    blocks: &'a [Block],
}

impl Hashed for Inputs<'_> {
    const PURPOSE: &'static str = "g3-judge/1";
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SkillItem {
    quote: String,
    why: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SkillAnswer {
    findings: Vec<SkillItem>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RiskItem {
    area: String,
    element: String,
    quote: String,
    why: String,
    blocking: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RiskAnswer {
    findings: Vec<RiskItem>,
}

fn skill_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "findings": {"type": "array", "items": {
                "type": "object",
                "properties": {"quote": {"type": "string"}, "why": {"type": "string"}},
                "required": ["quote", "why"]
            }}
        },
        "required": ["findings"]
    })
}

fn risk_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "findings": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "area": {"enum": super::g2::RISK_AREAS},
                    "element": {"type": "string"},
                    "quote": {"type": "string"},
                    "why": {"type": "string"},
                    "blocking": {"type": "boolean"}
                },
                "required": ["area", "element", "quote", "why", "blocking"]
            }}
        },
        "required": ["findings"]
    })
}

/// A model-written source file of the IR as the judges read it.
struct Source {
    path: String,
    decl: String,
    text: String,
}

type Built<'c> = Vec<(Check, Box<Parse<'c>>)>;

fn skill_checks<'c>(
    runner: &Runner,
    pack: &Pack,
    ir: &str,
    target: &str,
    sources: &'c [Source],
) -> Result<Built<'c>, GateError> {
    let items = checklist(pack);
    let mut out: Built<'c> = Vec::new();
    for item in items {
        for source in sources.iter().filter(|s| item.units.contains(&s.decl)) {
            let blocks = vec![
                Block::Text {
                    text: format!("The statement: {}", item.statement),
                },
                Block::data(
                    format!("generated/{target}/{}", source.path),
                    source.text.clone(),
                ),
            ];
            let slice = hash_of(&Inputs { blocks: &blocks })?;
            let path8 = Hash::of_bytes(source.path.as_bytes()).short(8);
            let samples = judge::samples_of(runner, Role::Verifier, 1);
            let check = Check {
                id: SKILL.into(),
                part: format!("{}:{}", item.id, source.path),
                gate: Gate::G3,
                role: Role::Verifier,
                prompt: "g3-skill.md",
                label: format!("{SKILL}:{ir}:{target}:{}:{path8}", item.id),
                slice,
                messages: (0..samples)
                    .map(|_| super::g2::message(blocks.clone()))
                    .collect(),
                schema: skill_schema(),
                aggregate: judge::aggregate_of(runner, Role::Verifier),
            };
            let id = item.id.clone();
            let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
                let a: SkillAnswer = serde_json::from_value(v.clone()).unwrap_or_default();
                a.findings
                    .into_iter()
                    .filter_map(|f| {
                        let found =
                            !f.quote.trim().is_empty() && quote_found(&f.quote, &source.text);
                        Some(Report {
                            key: FindingKey::new(SKILL, &[&id, &source.path]).ok()?,
                            elements: vec![source.path.clone()],
                            evidence: Evidence {
                                quotes: vec![Quote {
                                    source: source.path.clone(),
                                    text: f.quote,
                                    found,
                                }],
                                why: f.why,
                                ..Evidence::default()
                            },
                            may_block: true,
                        })
                    })
                    .collect()
            });
            out.push((check, parse));
        }
    }
    Ok(out)
}

fn risk_checks<'c>(
    runner: &Runner,
    ir: &'c str,
    target: &'c str,
    code: Hash,
    ir_text: &'c str,
    sources: &'c [Source],
) -> Result<Built<'c>, GateError> {
    let mut blocks = vec![Block::data(
        sherpa_ir::ops::working_path(ir),
        ir_text.to_owned(),
    )];
    for s in sources {
        blocks.push(Block::data(s.path.clone(), s.text.clone()));
    }
    let slice = hash_of(&Inputs { blocks: &blocks })?;
    let samples = judge::samples_of(runner, Role::HighRiskReviewer, 1);
    let check = Check {
        id: RISK.into(),
        part: subject(ir, target),
        gate: Gate::G3,
        role: Role::HighRiskReviewer,
        prompt: "g3-risk.md",
        label: format!("{RISK}:{ir}:{target}:{}", code.short(8)),
        slice,
        messages: (0..samples)
            .map(|_| super::g2::message(blocks.clone()))
            .collect(),
        schema: risk_schema(),
        aggregate: judge::aggregate_of(runner, Role::HighRiskReviewer),
    };
    let parse: Box<Parse<'c>> = Box::new(move |v: &Value| {
        let a: RiskAnswer = serde_json::from_value(v.clone()).unwrap_or_default();
        a.findings
            .into_iter()
            .filter_map(|f| {
                let area = if super::g2::RISK_AREAS.contains(&f.area.as_str()) {
                    f.area.clone()
                } else {
                    "other".to_owned()
                };
                let at = sources.iter().find(|s| quote_found(&f.quote, &s.text));
                let exists = !f.element.is_empty() && ir_text.contains(&f.element);
                Some(Report {
                    key: FindingKey::new(RISK, &[&area, &f.element]).ok()?,
                    elements: vec![f.element.clone()],
                    evidence: Evidence {
                        quotes: vec![Quote {
                            source: at.map_or_else(|| subject(ir, target), |s| s.path.clone()),
                            text: f.quote,
                            found: at.is_some(),
                        }],
                        elements: vec![Element {
                            id: f.element,
                            exists,
                        }],
                        why: f.why,
                        ..Evidence::default()
                    },
                    may_block: f.blocking,
                })
            })
            .collect()
    });
    Ok(vec![(check, parse)])
}

fn title(f: &Finding) -> String {
    match f.key.check() {
        SKILL => "A checklist statement the code breaks",
        RISK => "A high-risk review finding on the code",
        _ => "A check of the code fails",
    }
    .to_owned()
}

/// Every text file under `dir`, by path relative to `root`, sorted.
fn files_under(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            files_under(root, &p, out);
        } else if let (Ok(text), Ok(rel)) = (std::fs::read_to_string(&p), p.strip_prefix(root)) {
            out.push((rel.to_string_lossy().into_owned(), text));
        }
    }
}

impl G3<'_> {
    fn checker<'c>(&'c self, roots: &'c Roots) -> Checker<'c> {
        Checker {
            pack: self.pack,
            roots,
            tools: self.tools,
            cancel: self.cancel,
            settings: self.recipe_settings.clone(),
        }
    }

    /// Runs G3 on `ir` at `target` (FS-GATE-40…43).
    ///
    /// # Errors
    ///
    /// [`GateError`] when the project or a record does not read, a call stops, or a record cannot
    /// be written.
    pub fn run(&self, ir: &str, target: &str, when: When) -> Result<Outcome, GateError> {
        self.run_as(ir, target, when, super::Records::All)
    }

    /// Runs G3 on `ir` at `target` outside any flow (a person's `gate.run`), as at staging:
    /// nothing asked, no findings record written, and a verdict record only when a judge check
    /// was called ([`super::Records::Called`]).
    ///
    /// # Errors
    ///
    /// As [`G3::run`].
    pub fn check(&self, ir: &str, target: &str) -> Result<Outcome, GateError> {
        self.run_as(ir, target, When::Staging, super::Records::Called)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the three layers in order, then the settling and recording of their findings"
    )]
    fn run_as(
        &self,
        ir: &str,
        target: &str,
        when: When,
        records_mode: super::Records,
    ) -> Result<Outcome, GateError> {
        let snapshot = Snapshot::read(self.root)?;
        let view = frozen_view(&snapshot);
        let subject = subject(ir, target);
        let roots = Roots::of(self.root, target);
        let target_dir = plan::target_root(self.root, target);
        let generated = view.ids_for(target).iter().any(|i| i == ir);
        let entry = view.snapshot.working.get(ir).filter(|_| generated);
        let lock = lock::read(self.root, target).map_err(GateError::Record)?;
        let code = match (entry, &lock) {
            (Some(_), Some(l)) => {
                generate_write::code_hash(self.root, &view.snapshot, self.pack, l, ir).ok()
            }
            _ => None,
        };
        let previous = records::verdicts(self.root, Gate::G3, &subject);
        let staged_record =
            code.and_then(|c| previous.iter().find(|r| r.subject_hash == c).cloned());
        let replay = |k: &Hash| records::find_check(&previous, k);
        let apply = matches!(when, When::Apply { .. });
        let mut layers = Layers::new();
        let mut entries: Vec<CheckEntry> = Vec::new();
        let mut dropped = Drops::new();
        let mut flakes: Vec<Flake> = Vec::new();

        // Layer 1: the program and tool layer (FS-GATE-41).
        layers.run::<GateError>("check", LayerKind::Tool, || {
            let (Some(entry), Some(code)) = (entry, code) else {
                return Ok(Ran {
                    findings: vec![program_finding(
                        FROZEN,
                        &[ir],
                        ir,
                        format!("target: {target}"),
                    )],
                    provenance: Provenance::Deterministic,
                });
            };
            let mut findings = Vec::new();
            if let When::Apply { staged, .. } = when
                && staged != code
            {
                findings.push(program_finding(
                    MOVED,
                    &[ir],
                    ir,
                    format!("staged: {staged}, now: {code}"),
                ));
            }
            let planned = plan::plan(self.root, &snapshot, target, self.pack, self.settings);
            if planned.refused() {
                findings.extend(planned.diagnostics.iter().map(|d| from_diagnostic(d, ir)));
            }
            let units: Vec<&Planned> = planned
                .units
                .iter()
                .filter(|p| p.unit.ir.as_ref().is_some_and(|(i, _)| i == ir))
                .collect();
            for p in &units {
                if !matches!(p.state, State::Current | State::Person) {
                    findings.push(program_finding(
                        UNIT,
                        &[&p.unit.path],
                        ir,
                        format!("state: {}", p.state.name()),
                    ));
                }
            }
            let oracle_dir = format!("tests/{ir}/");
            findings.extend(
                replay::records(self.root, &snapshot)
                    .iter()
                    .filter(|d| d.file.as_deref().is_some_and(|f| f.contains(&oracle_dir)))
                    .map(|d| from_diagnostic(d, ir)),
            );
            if !findings.is_empty() {
                return Ok(Ran {
                    findings,
                    provenance: Provenance::Deterministic,
                });
            }
            // The tool part is replayed when this code hash was checked and passed before.
            let recorded = staged_record
                .as_ref()
                .and_then(|r| r.results.get(&mode_key(None)))
                .and_then(|r| r.layer("check"))
                .filter(|l| l.status == Status::Pass);
            if recorded.is_some() && !(apply && self.rerun) {
                flakes = staged_record
                    .as_ref()
                    .and_then(|r| r.code.as_ref())
                    .map_or_default(|c| c.flakes.clone());
                return Ok(Ran {
                    findings,
                    provenance: Provenance::Replayed,
                });
            }
            if apply && !self.rerun {
                findings.push(program_finding(
                    REPLAY,
                    &["check"],
                    ir,
                    "no passing check was recorded at staging".to_owned(),
                ));
                return Ok(Ran {
                    findings,
                    provenance: Provenance::Deterministic,
                });
            }
            let version = entry.ir.header().version.to_string();
            let check_subject =
                generate_run::check_subject(self.root, &snapshot, self.pack, ir, &version, &units);
            let retried = self.checker(&roots).check_retrying(&check_subject);
            flakes = retried.flakes;
            match retried.checked {
                Checked::Passed => {}
                Checked::Failed(f) => {
                    let why = f
                        .problems
                        .iter()
                        .map(|p| match &p.file {
                            Some(file) => format!("{file}: {}", p.message),
                            None => p.message.clone(),
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    let mut finding =
                        program_finding(&format!("g3/{}", f.stage.name()), &[ir], ir, why);
                    finding
                        .elements
                        .extend(f.problems.iter().filter_map(|p| p.file.clone()));
                    findings.push(finding);
                }
                Checked::Tool(d) => findings.push(from_diagnostic(&d, ir)),
                Checked::Cancelled => {
                    findings.push(program_finding("gen/cancelled", &[ir], ir, String::new()));
                }
            }
            let flaky = u32::try_from(flakes.len()).unwrap_or(u32::MAX);
            Ok(Ran {
                findings,
                provenance: Provenance::Tool { flaky },
            })
        })?;

        // The judges read the model-written files without comments (FS-GATE-42).
        let sources: Vec<Source> = lock.as_ref().map_or_default(|l| {
            l.files
                .iter()
                .filter(|(_, e)| e.ir.as_deref() == Some(ir))
                .filter_map(|(path, e)| {
                    let decl = self
                        .pack
                        .manifest
                        .units
                        .iter()
                        .find(|u| u.id == e.unit.split('/').nth(1).unwrap_or_default())?;
                    if decl.writer != Writer::Model || decl.test {
                        return None;
                    }
                    let text = std::fs::read_to_string(target_dir.join(path)).ok()?;
                    Some(Source {
                        path: path.clone(),
                        decl: decl.id.clone(),
                        text: judge_text(self.pack, &text),
                    })
                })
                .collect()
        });
        let replay_only = |built: &Built<'_>| -> Result<bool, GateError> {
            for (c, _) in built {
                if replay(&judge::verdict_key(self.runner, c)?).is_none() {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        let not_replayable = |layer: &str| Ran {
            findings: vec![program_finding(
                REPLAY,
                &[layer],
                ir,
                "a judge check was not recorded at staging".to_owned(),
            )],
            provenance: Provenance::Deterministic,
        };
        layers.run::<GateError>("skill", LayerKind::Judge, || {
            let built = skill_checks(self.runner, self.pack, ir, target, &sources)?;
            if apply && !replay_only(&built)? {
                return Ok(not_replayable("skill"));
            }
            let checks: Vec<(Check, &Parse<'_>)> =
                built.iter().map(|(c, p)| (c.clone(), p.as_ref())).collect();
            let ran = judge::run(self.runner, &checks, &replay)?;
            Ok(super::g1::judge_layer(&ran, &mut entries, &mut dropped))
        })?;
        let high = entry.is_some_and(|e| e.ir.header().risk.level == RiskLevel::High);
        let ir_text = entry.map_or_default(|e| sherpa_text::to_yaml(&e.data).unwrap_or_default());
        let mut risk_sources: Vec<Source> = Vec::new();
        if high {
            risk_sources = sources
                .iter()
                .map(|s| Source {
                    path: format!("generated/{target}/{}", s.path),
                    decl: s.decl.clone(),
                    text: s.text.clone(),
                })
                .collect();
            if let Some(IrFile::Port(port)) = entry.map(|e| &e.ir)
                && let Some(i) = port.body.implementations.get(target)
            {
                let mut native = Vec::new();
                files_under(self.root, &self.root.join(&i.module), &mut native);
                risk_sources.extend(native.into_iter().map(|(path, text)| Source {
                    path,
                    decl: String::new(),
                    text: judge_text(self.pack, &text),
                }));
            }
        }
        layers.run::<GateError>("risk", LayerKind::Judge, || {
            let Some(code) = code.filter(|_| high) else {
                return Ok(Ran {
                    findings: Vec::new(),
                    provenance: Provenance::Deterministic,
                });
            };
            let built = risk_checks(self.runner, ir, target, code, &ir_text, &risk_sources)?;
            if apply && !replay_only(&built)? {
                return Ok(not_replayable("risk"));
            }
            let checks: Vec<(Check, &Parse<'_>)> =
                built.iter().map(|(c, p)| (c.clone(), p.as_ref())).collect();
            let ran = judge::run(self.runner, &checks, &replay)?;
            Ok(super::g1::judge_layer(&ran, &mut entries, &mut dropped))
        })?;

        // Settle the findings against the record: an answer holds while the code is unchanged.
        let subject_hash = code.unwrap_or_else(|| Hash::of_bytes(subject.as_bytes()));
        let mut record = records::read_findings(self.root, Gate::G3, &subject)?
            .unwrap_or_else(|| FindingsRecord::new(Gate::G3, &subject, subject_hash));
        {
            let mut all: Vec<&mut Finding> = layers
                .done_mut()
                .iter_mut()
                .flat_map(|l| l.findings.iter_mut())
                .collect();
            for f in &mut all {
                if f.severity == Severity::Question && f.options.is_empty() {
                    f.options = vec![
                        super::finding::KEEP.to_owned(),
                        super::finding::CHANGE.to_owned(),
                    ];
                    f.proposed = Some(super::finding::KEEP.to_owned());
                }
                if f.about.is_empty() {
                    f.about = vec![ir.to_owned()];
                }
            }
            record.reconcile(subject_hash, &mut all, &|_| subject_hash, &title, self.ids);
        }
        layers.restatus();
        let mut layer_results = layers.into_layers();

        // At the apply, every layer must give the result recorded at staging (FS-GATE-40).
        if apply {
            let before = staged_record
                .as_ref()
                .and_then(|r| r.results.get(&mode_key(None)));
            let mut differs = Vec::new();
            for l in &layer_results {
                let was = before.and_then(|b| b.layer(&l.name)).map(|b| b.status);
                if was != Some(l.status) {
                    differs.push(l.name.clone());
                }
            }
            if let (false, Some(first)) = (differs.is_empty(), layer_results.first_mut())
                && first.status != Status::Fail
            {
                first.findings.push(program_finding(
                    REPLAY,
                    &[&differs.join(",")],
                    ir,
                    "a layer differs from staging".to_owned(),
                ));
                first.status = Status::Fail;
            }
        }
        let status = GateResult::status_of(&layer_results, &[]);
        let result = GateResult {
            gate: Gate::G3,
            mode: None,
            subject: subject.clone(),
            subject_hash,
            status,
            overdue: Vec::new(),
            layers: layer_results,
        };
        if records_mode.findings() {
            records::write_findings(self.root, &record)?;
        }
        if let (Some(code), Some(entry)) = (code, entry)
            && records_mode.verdict(&result)
        {
            let frozen_data = sherpa_ir::hash::data_hash(&entry.data)?;
            let (green_light, packet) = match when {
                When::Apply {
                    green_light,
                    packet,
                    ..
                } if status == Status::Pass => (Some(green_light), Some(packet)),
                _ => (None, None),
            };
            let mut stored = result.clone();
            for f in stored.layers.iter_mut().flat_map(|l| l.findings.iter_mut()) {
                *f = f.as_verdict();
            }
            if let Some(before) = staged_record
                .as_ref()
                .and_then(|r| r.results.get(&mode_key(None)))
            {
                // A replayed layer keeps the provenance it was run with, so a run on unchanged
                // inputs changes no byte (FS-GATE-05).
                for layer in &mut stored.layers {
                    if layer.provenance == Some(Provenance::Replayed)
                        && let Some(b) = before.layer(&layer.name)
                    {
                        layer.provenance = b.provenance;
                    }
                }
            }
            let kept = staged_record.as_ref().and_then(|r| r.code.clone());
            let verdict = VerdictRecord {
                record: VerdictTag::Verdict,
                gate: Gate::G3,
                subject: subject.clone(),
                subject_hash: code,
                results: BTreeMap::from([(mode_key(None), stored)]),
                harmonise: None,
                checks: entries,
                independence: None,
                program: None,
                code: Some(CodeVerdict {
                    ir: ir.to_owned(),
                    target: target.to_owned(),
                    code,
                    version: entry.ir.header().version.to_string(),
                    data_hash: frozen_data,
                    green_light: green_light.or_else(|| kept.as_ref().and_then(|k| k.green_light)),
                    packet: packet.or_else(|| kept.as_ref().and_then(|k| k.packet)),
                    flakes: flakes.clone(),
                }),
            };
            if !(apply && status != Status::Pass) {
                records::write_verdict(self.root, &verdict, &self.keep)?;
            }
        }
        Ok(Outcome {
            result,
            code,
            flakes,
            dropped,
        })
    }
}

/// The G3 program verdict of `ir@target` that counts (FS-GATE-43): the one on the current code
/// hash that names a green light. `voided` names green lights that no longer count.
#[must_use]
pub fn counting(
    root: &Path,
    ir: &str,
    target: &str,
    code: Hash,
    voided: &BTreeSet<RecordId>,
) -> Option<VerdictRecord> {
    records::read_verdict(root, Gate::G3, &subject(ir, target), &code)
        .ok()
        .flatten()
        .filter(|r| {
            r.code
                .as_ref()
                .and_then(|c| c.green_light)
                .is_some_and(|g| !voided.contains(&g))
                && r.results
                    .get(&mode_key(None))
                    .is_some_and(|x| x.status == Status::Pass)
        })
}

impl Outcome {
    /// The layer named `name`.
    #[must_use]
    pub fn layer(&self, name: &str) -> Option<&LayerResult> {
        self.result.layer(name)
    }
}

/// Takes the questions G3's judges asked on `subject` in the staging copy at `copy` into the
/// project at `root`, as questions of flow `flow` (FS-GATE-40, Q-GATE-2): the copy's findings
/// record replaces the project's, each open question marked asked of the flow. Returns whether
/// a question is open.
///
/// # Errors
///
/// [`GateError`] when a record does not read or cannot be written.
pub fn ask_of_flow(
    root: &Path,
    copy: &Path,
    subject: &str,
    flow: RecordId,
) -> Result<bool, GateError> {
    let Some(mut record) = records::read_findings(copy, Gate::G3, subject)? else {
        return Ok(false);
    };
    let mut asked = false;
    for e in &mut record.findings {
        if e.finding.severity == Severity::Question
            && matches!(
                e.state,
                super::finding::State::Open | super::finding::State::Asked
            )
        {
            e.state = super::finding::State::Asked;
            e.flow = Some(flow);
            asked = true;
        }
    }
    records::write_findings(root, &record)?;
    Ok(asked)
}

/// The questions of G3's judges asked of flow `flow` and not answered (FS-GATE-40), by subject
/// `<ir>@<target>` in name order, each in the order raised.
///
/// # Errors
///
/// [`GateError`] when a findings record does not read.
pub fn open_of_flow(
    root: &Path,
    flow: &RecordId,
) -> Result<Vec<(String, records::Entry)>, GateError> {
    let prefix = format!("{}-", Gate::G3.as_str());
    let Ok(dir) = std::fs::read_dir(root.join(super::FINDINGS_DIR)) else {
        return Ok(Vec::new());
    };
    let mut subjects: Vec<String> = dir
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter_map(|n| {
            n.strip_prefix(&prefix)
                .and_then(|s| s.strip_suffix(".yaml"))
                .map(str::to_owned)
        })
        .collect();
    subjects.sort();
    let mut out = Vec::new();
    for s in subjects {
        let Some(record) = records::read_findings(root, Gate::G3, &s)? else {
            continue;
        };
        out.extend(
            record
                .findings
                .into_iter()
                .filter(|e| {
                    e.finding.severity == Severity::Question
                        && e.state == super::finding::State::Asked
                        && e.flow.as_ref() == Some(flow)
                })
                .map(|e| (s.clone(), e)),
        );
    }
    Ok(out)
}
