//! G4, the gate on a composition on every target (FS-GATE-44…46): (1) drift; (2) the integrated
//! check of the composition and of each IR under it; (3) parity of what the targets observed;
//! (4) the pipeline: a counting G3 verdict per IR and target, and the cap on person units;
//! (5) the project: for an app, the form's release build when the pack declares one. G4 makes no
//! model call, has no approval, and returns `complete`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{Cancel, Diagnostic, Hash, Hashed, RecordId, hash_of};
use sherpa_ir::IrFile;
use sherpa_ir::project::Snapshot;
use sherpa_model::Gate;
use sherpa_pack::load::Pack;
use sherpa_pack::read::{OBSERVED, printed};
use sherpa_pack::recipe::{self, Call, Ended, Environment, Inputs, Roots};
use sherpa_tools::ToolRunner;

use super::GateError;
use super::finding::Finding;
use super::g3::{self, program_finding};
use super::records::{self, VerdictRecord, VerdictTag, mode_key};
use super::result::{GateResult, LayerKind, Layers, Provenance, Ran, Status};
use crate::generate::check::{Checked, Checker};
use crate::generate::plan::{self, Planned, State};
use crate::generate::view::frozen_view;
use crate::generate::{drift, lock, replay, run as generate_run, write as generate_write};

/// G4's layers, in order (FS-GATE-44).
pub const LAYERS: [(&str, LayerKind); 5] = [
    ("drift", LayerKind::Program),
    ("integrated", LayerKind::Tool),
    ("parity", LayerKind::Program),
    ("pipeline", LayerKind::Program),
    ("project", LayerKind::Tool),
];

/// The composition is not a frozen composition of the project.
pub const SUBJECT: &str = "g4/subject";
/// A difference of observations between targets (FS-GATE-45).
pub const PARITY: &str = "g4/parity";
/// A variance no difference uses (a warning).
pub const VARIANCE_UNUSED: &str = "g4/variance-unused";
/// An IR on a target with no counting G3 verdict.
pub const PIPELINE: &str = "g4/pipeline";
/// More person units than the cap (FS-GATE-46).
pub const HAND_CAP: &str = "hand/cap";
/// The project's release build failed.
pub const PROJECT: &str = "g4/project";
/// The default cap on person units per IR and target.
pub const PERSON_UNITS: u32 = 2;

/// What G4 needs to run.
pub struct G4<'a> {
    /// The project.
    pub root: &'a Path,
    /// The installed packs, by target.
    pub packs: &'a BTreeMap<String, Pack>,
    /// What the plan needs.
    pub settings: &'a plan::Settings,
    /// The non-secret settings each target's recipes read.
    pub recipe_settings: BTreeMap<String, BTreeMap<String, String>>,
    /// The tools, from recordings in tests.
    pub tools: &'a dyn ToolRunner,
    /// The cancel signal.
    pub cancel: &'a Cancel,
    /// Green lights that no longer count (08 FS-FLOW).
    pub voided: BTreeSet<RecordId>,
    /// `limits.personUnits`.
    pub person_units: u32,
    /// Caps raised for one `<ir>@<target>`.
    pub caps: BTreeMap<String, u32>,
    /// The delivery problems of the composition, per target (13 FS-REL-29…31).
    pub delivery: Vec<Diagnostic>,
    /// While a flow's packet is staged, the code hashes G3 passed on in its copy, by
    /// `<ir>@<target>`: they count for the pipeline until the apply writes the verdicts that name
    /// the green light (08 FS-FLOW-28, FS-FLOW-37).
    pub staged: BTreeMap<String, Hash>,
}

/// One difference of the parity report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
    /// The suite (IR ID).
    pub suite: String,
    /// The scenario, journey or walk.
    pub scenario: String,
    /// The step.
    pub step: u64,
    /// The observed key.
    pub key: String,
    /// What each target observed.
    pub observed: BTreeMap<String, Value>,
    /// The variance that accounts for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variance: Option<String>,
}

/// The parity report, `.sherpa/reports/parity-<composition>.yaml` (FS-GATE-45).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParityReport {
    /// The composition.
    pub composition: String,
    /// The targets compared.
    pub targets: Vec<String>,
    /// The steps compared.
    pub compared: u64,
    /// The differences.
    pub differences: Vec<Difference>,
    /// The variances no difference used.
    pub unused: Vec<String>,
}

/// The path of the parity report of `composition`.
#[must_use]
pub fn parity_path(composition: &str) -> String {
    format!(".sherpa/reports/parity-{composition}.yaml")
}

/// What a run of G4 gave.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The result.
    pub result: GateResult,
    /// Whether G4 is complete: every layer passes.
    pub complete: bool,
    /// The parity report.
    pub parity: ParityReport,
}

/// The closure of `composition` in the frozen view, by ID.
#[must_use]
pub fn closure(snapshot: &Snapshot, composition: &str) -> BTreeSet<String> {
    let view = frozen_view(snapshot);
    let mut out = BTreeSet::new();
    let mut todo = vec![composition.to_owned()];
    while let Some(id) = todo.pop() {
        let Some(e) = view.snapshot.working.get(&id) else {
            continue;
        };
        if out.insert(id.clone()) {
            todo.extend(e.ir.header().requires.iter().map(|r| r.ir.clone()));
        }
    }
    out
}

/// The targets a composition names.
#[must_use]
pub fn targets_of(snapshot: &Snapshot, composition: &str) -> Vec<String> {
    let view = frozen_view(snapshot);
    match view.snapshot.working.get(composition).map(|e| &e.ir) {
        Some(IrFile::Composition(c)) => c.body.app.targets.clone(),
        _ => Vec::new(),
    }
}

/// The code hash of every IR of `composition`'s closure on each of its targets with installed
/// packs, by `<ir>@<target>` (09 FS-GEN-15). An IR with no code on a target is left out.
///
/// # Errors
///
/// [`GateError`] when the project or a lock does not read.
pub fn codes(
    root: &Path,
    packs: &BTreeMap<String, Pack>,
    composition: &str,
) -> Result<BTreeMap<String, Hash>, GateError> {
    let snapshot = Snapshot::read(root)?;
    let view = frozen_view(&snapshot);
    let mut out = BTreeMap::new();
    for target in targets_of(&snapshot, composition) {
        let (Some(pack), Some(lock)) = (
            packs.get(&target),
            lock::read(root, &target).map_err(GateError::Record)?,
        ) else {
            continue;
        };
        for ir in closure(&snapshot, composition) {
            if let Ok(h) = generate_write::code_hash(root, &view.snapshot, pack, &lock, &ir) {
                out.insert(g3::subject(&ir, &target), h);
            }
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct Codes<'a> {
    codes: &'a BTreeMap<String, Hash>,
}

impl Hashed for Codes<'_> {
    const PURPOSE: &'static str = "g4-codes/1";
}

/// The hash G4's result is bound to: the code hashes of the whole closure on every target.
///
/// # Errors
///
/// [`GateError`] as [`codes`].
pub fn subject_hash(
    root: &Path,
    packs: &BTreeMap<String, Pack>,
    composition: &str,
) -> Result<Hash, GateError> {
    let codes = codes(root, packs, composition)?;
    Ok(hash_of(&Codes { codes: &codes })?)
}

/// Whether G4 is complete on `composition` for the code as it is now: its recorded result on the
/// current code hashes passed (FS-GATE-47 reads it). A read; it runs nothing.
///
/// # Errors
///
/// [`GateError`] as [`codes`].
pub fn complete(
    root: &Path,
    packs: &BTreeMap<String, Pack>,
    composition: &str,
) -> Result<bool, GateError> {
    let hash = subject_hash(root, packs, composition)?;
    Ok(records::read_verdict(root, Gate::G4, composition, &hash)?
        .and_then(|r| {
            r.results
                .get(&mode_key(None))
                .map(|x| x.status == Status::Pass)
        })
        .unwrap_or(false))
}

fn difference_key(d: &Difference) -> Finding {
    program_finding(
        PARITY,
        &[&d.suite, &d.scenario, &d.step.to_string(), &d.key],
        &d.suite,
        d.observed
            .iter()
            .map(|(t, v)| format!("{t}: {v}"))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// Compares the observations each target printed (FS-GATE-45), step by step and key by key.
#[must_use]
pub fn parity(
    snapshot: &Snapshot,
    composition: &str,
    outputs: &BTreeMap<String, String>,
) -> ParityReport {
    type Steps = BTreeMap<(String, String, u64), BTreeMap<String, Value>>;
    let mut by_target: BTreeMap<String, Steps> = BTreeMap::new();
    for (target, output) in outputs {
        let steps = by_target.entry(target.clone()).or_default();
        for p in printed(OBSERVED, output) {
            let v = &p.value;
            let (Some(suite), Some(scenario), Some(step)) = (
                v.get("suite").and_then(Value::as_str),
                v.get("scenario").and_then(Value::as_str),
                v.get("step").and_then(Value::as_u64),
            ) else {
                continue;
            };
            let observed = v
                .get("observed")
                .and_then(Value::as_object)
                .map_or_default(|m| m.iter().map(|(k, x)| (k.clone(), x.clone())).collect());
            steps.insert((suite.to_owned(), scenario.to_owned(), step), observed);
        }
    }
    let view = frozen_view(snapshot);
    let variances: Vec<(String, String, Vec<String>)> = closure(snapshot, composition)
        .iter()
        .filter_map(|id| view.snapshot.working.get(id).map(|e| (id, e)))
        .flat_map(|(id, e)| {
            e.ir.header()
                .variances
                .iter()
                .map(|v| {
                    (
                        id.clone(),
                        v.element.clone(),
                        v.targets.keys().cloned().collect(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let targets: Vec<String> = outputs.keys().cloned().collect();
    let mut report = ParityReport {
        composition: composition.to_owned(),
        targets: targets.clone(),
        ..ParityReport::default()
    };
    let mut used: BTreeSet<String> = BTreeSet::new();
    let all_steps: BTreeSet<(String, String, u64)> =
        by_target.values().flat_map(|s| s.keys().cloned()).collect();
    for step in all_steps {
        let seen: BTreeMap<&String, &BTreeMap<String, Value>> = by_target
            .iter()
            .filter_map(|(t, s)| s.get(&step).map(|o| (t, o)))
            .collect();
        if seen.len() < 2 {
            continue;
        }
        report.compared += 1;
        let keys: BTreeSet<&String> = seen.values().flat_map(|o| o.keys()).collect();
        for key in keys {
            let values: BTreeMap<String, Value> = seen
                .iter()
                .map(|(t, o)| ((*t).clone(), o.get(key).cloned().unwrap_or(Value::Null)))
                .collect();
            let first = values.values().next();
            if values.values().all(|v| Some(v) == first) {
                continue;
            }
            let (suite, scenario, n) = &step;
            let variance = variances
                .iter()
                .find(|(ir, element, ts)| {
                    ir == suite
                        && (element == scenario || element.ends_with(&format!("/{scenario}")))
                        && values.keys().all(|t| ts.contains(t))
                })
                .map(|(_, e, _)| e.clone());
            if let Some(v) = &variance {
                used.insert(v.clone());
            }
            report.differences.push(Difference {
                suite: suite.clone(),
                scenario: scenario.clone(),
                step: *n,
                key: key.clone(),
                observed: values,
                variance,
            });
        }
    }
    report.unused = variances
        .iter()
        .map(|(_, e, _)| e.clone())
        .filter(|e| !used.contains(e))
        .collect();
    report
}

impl G4<'_> {
    fn checker<'c>(&'c self, pack: &'c Pack, roots: &'c Roots, target: &str) -> Checker<'c> {
        Checker {
            pack,
            roots,
            tools: self.tools,
            cancel: self.cancel,
            settings: self
                .recipe_settings
                .get(target)
                .cloned()
                .unwrap_or_default(),
        }
    }

    /// Runs G4 on `composition` (FS-GATE-44): its layers in order under the stop rule; its result
    /// is written to the verdict record of the current code hashes, and its parity report.
    ///
    /// # Errors
    ///
    /// [`GateError`] when the project or a record does not read or cannot be written.
    pub fn run(&self, composition: &str) -> Result<Outcome, GateError> {
        self.run_as(composition, super::Records::All)
    }

    /// Runs G4 on `composition` outside any flow (a person's `gate.run`): the same layers; G4 has
    /// no judge, so nothing is recorded ([`super::Records::Called`]).
    ///
    /// # Errors
    ///
    /// As [`G4::run`].
    pub fn check(&self, composition: &str) -> Result<Outcome, GateError> {
        self.run_as(composition, super::Records::Called)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the five layers in order, each a short loop over the targets"
    )]
    fn run_as(
        &self,
        composition: &str,
        records_mode: super::Records,
    ) -> Result<Outcome, GateError> {
        let snapshot = Snapshot::read(self.root)?;
        let targets = targets_of(&snapshot, composition);
        let ids = closure(&snapshot, composition);
        let mut layers = Layers::new();
        let mut outputs: BTreeMap<String, String> = BTreeMap::new();
        let mut report = ParityReport::default();
        let plans: BTreeMap<String, plan::Plan> = targets
            .iter()
            .filter_map(|t| {
                self.packs.get(t).map(|p| {
                    (
                        t.clone(),
                        plan::plan(self.root, &snapshot, t, p, self.settings),
                    )
                })
            })
            .collect();

        layers.run::<GateError>("drift", LayerKind::Program, || {
            let mut findings = Vec::new();
            if targets.is_empty() {
                findings.push(program_finding(
                    SUBJECT,
                    &[composition],
                    composition,
                    String::new(),
                ));
            }
            for t in &targets {
                let Some(p) = plans.get(t) else {
                    findings.push(program_finding(
                        "pack/missing",
                        &[t],
                        composition,
                        String::new(),
                    ));
                    continue;
                };
                for d in drift::drift(p).diagnostics {
                    let path = d.params.get("path").cloned().unwrap_or_default();
                    findings.push(program_finding(
                        "gen/drift",
                        &[&format!("generated/{t}/{path}")],
                        composition,
                        format!(
                            "state: {}",
                            d.params.get("state").cloned().unwrap_or_default()
                        ),
                    ));
                }
            }
            for d in replay::records(self.root, &snapshot) {
                if d.file
                    .as_deref()
                    .is_some_and(|f| ids.iter().any(|i| f.contains(&format!("tests/{i}/"))))
                {
                    findings.push(program_finding(
                        d.rule.as_str(),
                        &[d.file.as_deref().unwrap_or_default()],
                        composition,
                        String::new(),
                    ));
                }
            }
            for d in &self.delivery {
                let target = d.params.get("target").cloned().unwrap_or_default();
                findings.push(program_finding(
                    d.rule.as_str(),
                    &[&target],
                    composition,
                    String::new(),
                ));
            }
            Ok(Ran {
                findings,
                provenance: Provenance::Deterministic,
            })
        })?;

        layers.run::<GateError>("integrated", LayerKind::Tool, || {
            let mut findings = Vec::new();
            let mut flaky = 0u32;
            for t in &targets {
                let (Some(pack), Some(p)) = (self.packs.get(t), plans.get(t)) else {
                    continue;
                };
                let roots = Roots::of(self.root, t);
                let checker = self.checker(pack, &roots, t);
                let mut output = String::new();
                for ir in frozen_view(&snapshot)
                    .order()
                    .into_iter()
                    .filter(|i| ids.contains(i))
                {
                    let units: Vec<&Planned> = p
                        .units
                        .iter()
                        .filter(|u| u.unit.ir.as_ref().is_some_and(|(i, _)| *i == ir))
                        .collect();
                    if units.is_empty() {
                        continue;
                    }
                    let version = units
                        .first()
                        .and_then(|u| u.unit.ir.as_ref().map(|(_, v)| v.clone()))
                        .unwrap_or_default();
                    let subject = generate_run::check_subject(
                        self.root, &snapshot, pack, &ir, &version, &units,
                    );
                    let r = checker.check_retrying(&subject);
                    flaky += u32::try_from(r.flakes.len()).unwrap_or(u32::MAX);
                    if let Some(o) = r.test_output {
                        output.push_str(&o);
                        output.push('\n');
                    }
                    match r.checked {
                        Checked::Passed => {}
                        Checked::Failed(f) => {
                            let why = f
                                .problems
                                .iter()
                                .map(|p| p.message.clone())
                                .collect::<Vec<_>>()
                                .join("; ");
                            findings.push(program_finding(
                                &format!("g4/{}", f.stage.name()),
                                &[&g3::subject(&ir, t)],
                                &ir,
                                why,
                            ));
                        }
                        Checked::Tool(d) => findings.push(program_finding(
                            d.rule.as_str(),
                            &[&g3::subject(&ir, t)],
                            &ir,
                            String::new(),
                        )),
                        Checked::Cancelled => findings.push(program_finding(
                            "gen/cancelled",
                            &[t],
                            composition,
                            String::new(),
                        )),
                    }
                }
                outputs.insert(t.clone(), output);
            }
            Ok(Ran {
                findings,
                provenance: Provenance::Tool { flaky },
            })
        })?;

        layers.run::<GateError>("parity", LayerKind::Program, || {
            report = parity(&snapshot, composition, &outputs);
            let mut findings: Vec<Finding> = report
                .differences
                .iter()
                .filter(|d| d.variance.is_none())
                .map(difference_key)
                .collect();
            // A check outside a flow returns the report and writes it nowhere.
            if records_mode.findings() {
                let text = sherpa_text::to_yaml(&serde_json::to_value(&report)?)?;
                sherpa_store::write_atomic(
                    &self.root.join(parity_path(composition)),
                    text.as_bytes(),
                )?;
            }
            // An unused variance is a warning: it is in the report and fails nothing.
            findings.sort_by(|a, b| a.key.as_str().cmp(b.key.as_str()));
            Ok(Ran {
                findings,
                provenance: Provenance::Deterministic,
            })
        })?;

        layers.run::<GateError>("pipeline", LayerKind::Program, || {
            let mut findings = Vec::new();
            let codes = codes(self.root, self.packs, composition)?;
            for t in &targets {
                for ir in &ids {
                    let key = g3::subject(ir, t);
                    let Some(code) = codes.get(&key) else {
                        continue;
                    };
                    if g3::counting(self.root, ir, t, *code, &self.voided).is_none()
                        && self.staged.get(&key) != Some(code)
                    {
                        findings.push(program_finding(PIPELINE, &[&key], ir, String::new()));
                    }
                    let persons = plans.get(t).map_or(0, |p| {
                        p.units
                            .iter()
                            .filter(|u| {
                                u.state == State::Person
                                    && u.unit.ir.as_ref().is_some_and(|(i, _)| i == ir)
                            })
                            .count()
                    });
                    let cap = self.caps.get(&key).copied().unwrap_or(self.person_units);
                    if u32::try_from(persons).unwrap_or(u32::MAX) > cap {
                        findings.push(program_finding(
                            HAND_CAP,
                            &[&key],
                            ir,
                            format!("person units: {persons}, cap: {cap}"),
                        ));
                    }
                }
            }
            Ok(Ran {
                findings,
                provenance: Provenance::Deterministic,
            })
        })?;

        layers.run::<GateError>("project", LayerKind::Tool, || {
            let mut findings = Vec::new();
            for t in &targets {
                let Some(pack) = self.packs.get(t) else {
                    continue;
                };
                let Some(id) = recipe::for_role(pack, "app.build", Some("app")) else {
                    continue;
                };
                let roots = Roots::of(self.root, t);
                let call = Call {
                    pack,
                    roots: &roots,
                    environment: Environment::Release,
                    project: serde_json::json!({}),
                    settings: self.recipe_settings.get(t).cloned().unwrap_or_default(),
                    secrets: BTreeMap::new(),
                    inputs: Inputs::default(),
                };
                let o = recipe::run(&call, id, self.tools, self.cancel);
                if o.ended != Ended::Done {
                    findings.push(program_finding(PROJECT, &[t], composition, String::new()));
                }
            }
            Ok(Ran {
                findings,
                provenance: Provenance::Tool { flaky: 0 },
            })
        })?;

        let layer_results = layers.into_layers();
        let status = GateResult::status_of(&layer_results, &[]);
        let hash = subject_hash(self.root, self.packs, composition)?;
        let result = GateResult {
            gate: Gate::G4,
            mode: None,
            subject: composition.to_owned(),
            subject_hash: hash,
            status,
            overdue: Vec::new(),
            layers: layer_results,
        };
        let record = VerdictRecord {
            record: VerdictTag::Verdict,
            gate: Gate::G4,
            subject: composition.to_owned(),
            subject_hash: hash,
            results: BTreeMap::from([(mode_key(None), result.clone())]),
            harmonise: None,
            checks: Vec::new(),
            independence: None,
            program: None,
            code: None,
        };
        if records_mode.verdict(&result) {
            records::write_verdict(self.root, &record, &BTreeSet::new())?;
        }
        Ok(Outcome {
            complete: status == Status::Pass,
            result,
            parity: report,
        })
    }
}
