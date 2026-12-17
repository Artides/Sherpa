//! The fingerprint (12 FS-EVAL-02, FS-EVAL-05), the baseline record (FS-EVAL-30), `eval.check`
//! (FS-EVAL-06) and the G0 bind it gives the runner (FS-EVAL-01, 11 FS-MODEL-20).
//!
//! A role's group holds, as named inputs: the model, provider kind, effort and output limit the role
//! resolves to with no gate and in every gate; its `samples`, `aggregate` and `k`; the version of each
//! prompt file it uses and of the data rule every prompt carries; and the hash of every case that
//! measures it. Prices, provider names, connection values, time limits, retries and parallelism
//! are in no group. The answer schemas, the assembly snapshots (FS-EVAL-04) and the shared inputs
//! of FS-EVAL-03 (guides, vocabulary, team rules, profiles) join the groups with the milestones
//! that build them.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{CanonicalError, Diagnostic, Hash, Hashed, RuleId, hash_of};
use sherpa_model::prompts::Registry;
use sherpa_model::{G0Bind, Gate, ModelConfig, Resolved, Role};

use super::metric::Metric;
use super::score::{CaseResult, Outcome};
use super::suite::Suite;

/// The baseline's project-relative path (FS-EVAL-30).
pub const BASELINE: &str = ".sherpa/evals/baseline.yaml";
/// A result that cannot be accepted (FS-EVAL-29, exit 5).
pub const NOT_ACCEPTABLE: RuleId = RuleId::new("eval/not-acceptable");
/// A role no case measures (FS-EVAL-13).
pub const UNMEASURED_ROLE: RuleId = RuleId::new("eval/unmeasured-role");
/// A committed record whose bytes are not its canonical form (01 FS-REC-07).
pub const NOT_CANONICAL: RuleId = RuleId::new("record/not-canonical");

/// The gates a role may resolve in, besides none.
const GATES: [Gate; 5] = [Gate::G1, Gate::G2, Gate::G3, Gate::G4, Gate::G5];

/// One role's group: its named inputs and their hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// The group hash (`g0-group/1`).
    pub hash: Hash,
    /// The resolved model with no gate.
    pub model: String,
    /// The inputs, by kind and path (`model`, `prompt:<file>`, `case:<id>`, …).
    pub inputs: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct GroupInputs<'a> {
    role: &'a str,
    inputs: &'a BTreeMap<String, String>,
}

impl Hashed for GroupInputs<'_> {
    const PURPOSE: &'static str = "g0-group/1";
}

/// Every role's group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    /// By role.
    pub roles: BTreeMap<Role, Group>,
}

impl Fingerprint {
    /// Every role's group hash, by role name.
    #[must_use]
    pub fn hashes(&self) -> BTreeMap<String, Hash> {
        self.roles
            .iter()
            .map(|(r, g)| (r.as_str().to_owned(), g.hash))
            .collect()
    }

    /// Every role's resolved model, by role name.
    #[must_use]
    pub fn models(&self) -> BTreeMap<String, String> {
        self.roles
            .iter()
            .map(|(r, g)| (r.as_str().to_owned(), g.model.clone()))
            .collect()
    }
}

fn resolution(r: &Resolved) -> String {
    format!(
        "{} {} {} {}",
        r.model,
        r.kind.as_str(),
        r.effort.as_str(),
        r.max_tokens
    )
}

/// The inputs of `role`'s group.
fn inputs(
    role: Role,
    config: &ModelConfig,
    registry: &Registry,
    suite: &Suite,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let resolve = |gate: Option<Gate>| {
        config.resolve(role, gate).map_or_else(
            |stop| format!("unresolved {}", stop.diagnostic.rule),
            |r| resolution(&r),
        )
    };
    out.insert("model".to_owned(), resolve(None));
    for gate in GATES {
        out.insert(format!("model:{}", gate.as_str()), resolve(Some(gate)));
    }
    if let Some(s) = config.roles.get(&role) {
        if let Some(n) = s.samples {
            out.insert("samples".to_owned(), n.to_string());
        }
        if let Some(a) = &s.aggregate {
            out.insert("aggregate".to_owned(), a.clone());
        }
        if let Some(k) = s.k {
            out.insert("k".to_owned(), k.to_string());
        }
    }
    for (file, version) in registry.of(role) {
        out.insert(format!("prompt:{}", file.name), version.to_string());
    }
    out.insert(
        "engine:data-rule".to_owned(),
        Hash::of_bytes(sherpa_model::DATA_RULE.as_bytes()).to_string(),
    );
    for case in suite.measuring(role) {
        out.insert(format!("case:{}", case.id()), case.hash.to_string());
    }
    out
}

/// The fingerprint of `config` with the prompt files of `registry` and the cases of `suite`
/// (FS-EVAL-02), computed by program with no call and no tool.
///
/// # Errors
///
/// [`CanonicalError`] when a group has no canonical form.
// spec: FS-EVAL-02, FS-EVAL-05
pub fn fingerprint(
    config: &ModelConfig,
    registry: &Registry,
    suite: &Suite,
) -> Result<Fingerprint, CanonicalError> {
    let mut roles = BTreeMap::new();
    for role in Role::ALL {
        let inputs = inputs(role, config, registry, suite);
        let hash = hash_of(&GroupInputs {
            role: role.as_str(),
            inputs: &inputs,
        })?;
        let model = config
            .resolve(role, None)
            .map_or_else(|_| String::new(), |r| r.model);
        roles.insert(
            role,
            Group {
                hash,
                model,
                inputs,
            },
        );
    }
    Ok(Fingerprint { roles })
}

/// The act that accepted a result (FS-EVAL-28).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcceptAct {
    /// The act's record ID.
    pub id: String,
    /// The person's identity.
    pub identity: String,
    /// When.
    pub at: String,
    /// The signature, when the project signs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// One case as accepted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcceptedCase {
    /// The case's hash.
    pub hash: Hash,
    /// The means it was accepted with.
    pub means: BTreeMap<Metric, f64>,
    /// Its pass^k.
    pub pass_k: bool,
}

/// The held-out counts a baseline records (FS-EVAL-26, FS-EVAL-27, FS-EVAL-29).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HeldOutRecord {
    /// The set's hash.
    pub set: Hash,
    /// Its cases.
    pub cases: u32,
    /// Those whose pass^k held.
    pub passing: u32,
    /// Accepted baselines that used the set.
    pub uses: u32,
    /// Whether a shortfall or absence was acknowledged in the act.
    #[serde(default)]
    pub acknowledged: bool,
}

/// The accepted baseline (FS-EVAL-30): written only by the accept act.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Baseline {
    /// The act.
    pub act: AcceptAct,
    /// The hash of the result packet the person was shown.
    pub packet: Hash,
    /// Every role's group, by role name.
    pub roles: BTreeMap<String, Group>,
    /// Every case, by ID.
    pub cases: BTreeMap<String, AcceptedCase>,
    /// The held-out set's counts, when it ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_out: Option<HeldOutRecord>,
    /// The engine version.
    pub engine: String,
}

/// The baseline's canonical text.
///
/// # Errors
///
/// A message when it has no YAML form.
pub fn baseline_text(baseline: &Baseline) -> Result<String, String> {
    let value = serde_json::to_value(baseline).map_err(|e| e.to_string())?;
    sherpa_text::to_yaml(&value).map_err(|e| e.to_string())
}

/// Reads the baseline of the project at `root`. A baseline that cannot be read or is not
/// canonical counts as none (FS-EVAL-30): `Ok(None)` when there is none, `Err` with the reason it
/// counts as none.
///
/// # Errors
///
/// `record/not-canonical` or the reason the record does not read, at the file.
// spec: FS-EVAL-30
pub fn read_baseline(root: &Path) -> Result<Option<Baseline>, Box<Diagnostic>> {
    let Ok(text) = std::fs::read_to_string(root.join(BASELINE)) else {
        return Ok(None);
    };
    let unreadable = |reason: String| {
        Box::new(
            Diagnostic::error(RuleId::new("record/unreadable"))
                .at(BASELINE, None)
                .with("reason", reason),
        )
    };
    let source = sherpa_text::read(&text, BASELINE);
    if !source.is_clean() {
        return Err(unreadable("yaml".to_owned()));
    }
    let value = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
    let baseline: Baseline =
        serde_json::from_value(value).map_err(|e| unreadable(e.to_string()))?;
    if baseline_text(&baseline).ok().as_deref() != Some(text.as_str()) {
        return Err(Box::new(
            Diagnostic::error(NOT_CANONICAL).at(BASELINE, None),
        ));
    }
    // A group whose hash is not the hash of its inputs was edited by hand.
    for (role, group) in &baseline.roles {
        let ours = hash_of(&GroupInputs {
            role,
            inputs: &group.inputs,
        })
        .ok();
        if ours != Some(group.hash) {
            return Err(Box::new(
                Diagnostic::error(NOT_CANONICAL)
                    .at(BASELINE, None)
                    .pointer(format!("/roles/{role}")),
            ));
        }
    }
    Ok(Some(baseline))
}

/// Whether a role may make real calls, and why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum RoleState {
    /// The baseline holds the role's current group hash.
    Measured,
    /// Blocked for real calls.
    Blocked {
        /// `no baseline`, or the inputs whose hashes changed, by kind and path.
        reasons: Vec<String>,
    },
}

/// `eval.check` (FS-EVAL-06): per role, measured or blocked with the inputs that changed. A read.
// spec: FS-EVAL-06
#[must_use]
pub fn check(fingerprint: &Fingerprint, baseline: Option<&Baseline>) -> BTreeMap<Role, RoleState> {
    fingerprint
        .roles
        .iter()
        .map(|(role, group)| {
            let state = match baseline.and_then(|b| b.roles.get(role.as_str())) {
                None => RoleState::Blocked {
                    reasons: vec![if baseline.is_none() {
                        "no baseline".to_owned()
                    } else {
                        "not in the baseline".to_owned()
                    }],
                },
                Some(accepted) if accepted.hash == group.hash => RoleState::Measured,
                Some(accepted) => {
                    let mut reasons: Vec<String> = group
                        .inputs
                        .iter()
                        .filter(|(k, v)| accepted.inputs.get(*k) != Some(*v))
                        .map(|(k, _)| k.clone())
                        .collect();
                    reasons.extend(
                        accepted
                            .inputs
                            .keys()
                            .filter(|k| !group.inputs.contains_key(*k))
                            .cloned(),
                    );
                    RoleState::Blocked { reasons }
                }
            };
            (*role, state)
        })
        .collect()
}

/// The exit of `eval.check`: 0 when no role is blocked, 1 otherwise.
#[must_use]
pub fn check_exit(states: &BTreeMap<Role, RoleState>) -> u8 {
    u8::from(states.values().any(|s| *s != RoleState::Measured))
}

/// The G0 bind of a project (FS-EVAL-01): a role is blocked for real calls unless the baseline
/// holds its current group hash. Built from [`check`]; with no baseline every role is blocked.
#[derive(Debug, Clone)]
pub struct Measured {
    blocked: BTreeMap<Role, Vec<String>>,
}

impl Measured {
    /// The bind of `states`.
    #[must_use]
    pub fn new(states: &BTreeMap<Role, RoleState>) -> Self {
        Self {
            blocked: states
                .iter()
                .filter(|(_, s)| **s != RoleState::Measured)
                .map(|(r, _)| (*r, vec![format!("role:{}", r.as_str())]))
                .collect(),
        }
    }
}

impl G0Bind for Measured {
    // spec: FS-EVAL-01
    fn blocked(&self, resolved: &Resolved) -> Option<Vec<String>> {
        if Role::ALL.contains(&resolved.role) {
            self.blocked.get(&resolved.role).cloned()
        } else {
            Some(vec![format!("role:{}", resolved.role)])
        }
    }
}

/// A metric whose mean fell beyond its tolerance against the baseline (FS-EVAL-20).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Regression {
    /// The case.
    pub case: String,
    /// The metric.
    pub metric: Metric,
    /// The baseline's mean.
    pub baseline: f64,
    /// This run's mean.
    pub now: f64,
}

/// The regressions of `results` against `baseline` (FS-EVAL-20). Cost is never compared.
#[must_use]
pub fn regressions(results: &[CaseResult], baseline: &Baseline) -> Vec<Regression> {
    let mut out = Vec::new();
    for r in results {
        let Some(accepted) = baseline.cases.get(&r.id) else {
            continue;
        };
        for (metric, mean) in &r.means {
            let (Some(before), Some(tolerance)) = (accepted.means.get(metric), metric.tolerance())
            else {
                continue;
            };
            let fell = if metric.higher_is_better() {
                before - mean.value > tolerance + 1e-9
            } else {
                mean.value - before > tolerance + 1e-9
            };
            if fell {
                out.push(Regression {
                    case: r.id.clone(),
                    metric: *metric,
                    baseline: *before,
                    now: mean.value,
                });
            }
        }
    }
    out
}

/// Whether a result can be accepted (FS-EVAL-23, FS-EVAL-29): a candidate of the whole suite with
/// no case `not-run`, every case passed, no regression, every role measured by a case of the run,
/// and the result's fingerprint the current one.
///
/// # Errors
///
/// `eval/not-acceptable` naming the first unmet condition.
// spec: FS-EVAL-23, FS-EVAL-29
pub fn acceptable(
    report: &super::report::Report,
    current: &Fingerprint,
    suite: &Suite,
) -> Result<(), Box<Diagnostic>> {
    let refuse = |condition: &str| Diagnostic::error(NOT_ACCEPTABLE).with("condition", condition);
    let found = if report.partial {
        Some(refuse("partial"))
    } else if let Some(c) = report.cases.iter().find(|c| c.outcome != Outcome::Pass) {
        Some(refuse("case").with("case", c.id.clone()))
    } else if let Some(r) = report.regressions.first() {
        Some(
            refuse("regression")
                .with("case", r.case.clone())
                .with("metric", r.metric.name()),
        )
    } else if let Some(role) = suite.unmeasured().first() {
        Some(Diagnostic::error(UNMEASURED_ROLE).with("role", role.as_str()))
    } else if report.fingerprint == current.hashes() {
        None
    } else {
        Some(refuse("fingerprint"))
    };
    found.map_or(Ok(()), |d| Err(Box::new(d)))
}
