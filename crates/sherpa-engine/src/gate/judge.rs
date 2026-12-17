//! Judge checks (FS-GATE-18…22): each is calls of one declared role on one slice, sampled,
//! aggregated by key, written to the verdict record and replayed from it with no call.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{Hash, Hashed, hash_of};
use sherpa_model::prompts::ENGINE;
use sherpa_model::{Ask, Context, DATA_RULE, Gate, Label, Message, Role, Runner, SystemPart};

use super::GateError;
use super::finding::{Aggregate, Drops, Finding, Report, aggregate};
use super::result::Provenance;

/// One judge check about one subject part, ready to run.
#[derive(Clone, Debug)]
pub struct Check {
    /// The check's ID: the label's area and kind, `g1.contradictions`.
    pub id: String,
    /// The part of the subject it is about: an entry, an element, or the whole subject.
    pub part: String,
    /// The gate it runs in.
    pub gate: Gate,
    /// The judge role.
    pub role: Role,
    /// The prompt file of the check (FS-MODEL-16).
    pub prompt: &'static str,
    /// The label without the sample suffix.
    pub label: String,
    /// The hash of the slice or input the calls are made on.
    pub slice: Hash,
    /// The messages of each sample, in sample order; their number is the samples.
    pub messages: Vec<Vec<Message>>,
    /// The answer's schema.
    pub schema: Value,
    /// How samples are combined.
    pub aggregate: Aggregate,
}

impl Check {
    /// The number of samples.
    #[must_use]
    pub fn samples(&self) -> u32 {
        u32::try_from(self.messages.len()).unwrap_or(u32::MAX)
    }

    /// The label of sample `k` (from 1): the base label, with `#s<k>` when the check has more
    /// than one sample (FS-GATE-19).
    #[must_use]
    pub fn sample_label(&self, k: u32) -> String {
        if self.messages.len() > 1 {
            format!("{}#s{k}", self.label)
        } else {
            self.label.clone()
        }
    }
}

/// The samples of `role` for a check (FS-GATE-19): `roles.<role>.samples`, otherwise 1, and at
/// least `minimum`.
#[must_use]
pub fn samples_of(runner: &Runner, role: Role, minimum: u32) -> u32 {
    runner
        .config()
        .roles
        .get(&role)
        .and_then(|s| s.samples)
        .unwrap_or(1)
        .max(minimum)
        .max(1)
}

/// The aggregation of `role` (FS-GATE-19).
#[must_use]
pub fn aggregate_of(runner: &Runner, role: Role) -> Aggregate {
    let settings = runner.config().roles.get(&role);
    Aggregate::from_settings(
        settings.and_then(|s| s.aggregate.as_deref()),
        settings.and_then(|s| s.k),
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fingerprint<'a> {
    role: Role,
    provider: &'a str,
    model: &'a str,
    effort: &'a str,
    max_tokens: u32,
    prompt: Option<Hash>,
    data_rule: Hash,
}

impl Hashed for Fingerprint<'_> {
    const PURPOSE: &'static str = "role-group/1";
}

/// The judge's role group fingerprint for `check`: the role, the provider, model, effort and
/// output limit it resolves to in the gate, and the versions of its instructions. It stands in
/// for the G0 group fingerprint of 12-eval until M10 builds it.
///
/// # Errors
///
/// The model layer's stop when the role does not resolve.
pub fn fingerprint(runner: &Runner, check: &Check) -> Result<Hash, GateError> {
    let resolved = runner.config().resolve(check.role, Some(check.gate))?;
    let effort = serde_json::to_value(resolved.effort)?;
    Ok(hash_of(&Fingerprint {
        role: check.role,
        provider: &resolved.provider,
        model: &resolved.model,
        effort: effort.as_str().unwrap_or_default(),
        max_tokens: resolved.max_tokens,
        prompt: ENGINE.file(check.prompt).map(|(_, v)| v),
        data_rule: Hash::of_bytes(DATA_RULE.as_bytes()),
    })?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VerdictKey<'a> {
    check: &'a str,
    part: &'a str,
    slice: Hash,
    fingerprint: Hash,
    samples: u32,
    aggregate: String,
}

impl Hashed for VerdictKey<'_> {
    const PURPOSE: &'static str = "verdict-key/1";
}

/// The verdict key of `check` (FS-GATE-20).
///
/// # Errors
///
/// The model layer's stop when the role does not resolve.
pub fn verdict_key(runner: &Runner, check: &Check) -> Result<Hash, GateError> {
    Ok(hash_of(&VerdictKey {
        check: &check.id,
        part: &check.part,
        slice: check.slice,
        fingerprint: fingerprint(runner, check)?,
        samples: check.samples(),
        aggregate: check.aggregate.to_string(),
    })?)
}

/// One sample of a check, as the verdict record holds it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Its label.
    pub label: String,
    /// Its call key.
    pub call_key: Hash,
    /// What it reported, with the evidence verified.
    #[serde(default)]
    pub reports: Vec<Report>,
}

/// One check of a verdict record (FS-GATE-20).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckEntry {
    /// The check's ID.
    pub check: String,
    /// The subject part.
    pub part: String,
    /// The verdict key.
    pub key: Hash,
    /// The judge role.
    pub role: Role,
    /// How samples were combined.
    pub aggregate: Aggregate,
    /// The samples.
    pub samples: Vec<Sample>,
    /// The aggregated findings.
    #[serde(default)]
    pub findings: Vec<Finding>,
    /// What the merge dropped, by reason.
    #[serde(default, skip_serializing_if = "Drops::is_empty")]
    pub dropped: Drops,
    /// Where the check's result came from when its calls were made.
    pub provenance: Provenance,
}

/// A check's entry, and whether this run took it from a verdict record.
#[derive(Clone, PartialEq, Debug)]
pub struct Ran {
    /// The entry, as the verdict record holds it.
    pub entry: CheckEntry,
    /// Whether it was replayed (FS-GATE-21).
    pub replayed: bool,
}

impl CheckEntry {
    /// The samples that raised at least one finding, and the samples.
    #[must_use]
    pub fn raised(&self) -> (u32, u32) {
        let n = u32::try_from(self.samples.len()).unwrap_or(u32::MAX);
        let k = self
            .samples
            .iter()
            .filter(|s| !s.reports.is_empty())
            .count();
        (u32::try_from(k).unwrap_or(u32::MAX), n)
    }
}

/// What a check makes of one sample's structured answer: its reports, with evidence verified by
/// program (FS-GATE-08). It reads the answer as data and follows nothing it says (FS-GATE-51).
pub type Parse<'a> = dyn Fn(&Value) -> Vec<Report> + 'a;

/// Runs `checks` together (FS-MODEL-33): each check whose verdict key `replay` finds is taken
/// from it with no call (FS-GATE-21); the calls of the others are made at once, in check order and
/// then sample order. `parse` reads each answer of check `i`. A replayed entry is returned as
/// the record holds it, so writing it again changes no byte.
///
/// # Errors
///
/// The model layer's stop of any call.
pub fn run(
    runner: &Runner,
    checks: &[(Check, &Parse<'_>)],
    replay: &dyn Fn(&Hash) -> Option<CheckEntry>,
) -> Result<Vec<Ran>, GateError> {
    let mut keys = Vec::with_capacity(checks.len());
    let mut asks: Vec<(Ask, Context)> = Vec::new();
    let mut pending: Vec<usize> = Vec::new();
    let mut out: Vec<Option<Ran>> = Vec::with_capacity(checks.len());
    for (i, (check, _)) in checks.iter().enumerate() {
        let key = verdict_key(runner, check)?;
        keys.push(key);
        if let Some(entry) = replay(&key) {
            out.push(Some(Ran {
                entry,
                replayed: true,
            }));
            continue;
        }
        out.push(None);
        pending.push(i);
        let instructions = ENGINE.file(check.prompt).map_or("", |(f, _)| f.text);
        for (k, messages) in check.messages.iter().enumerate() {
            let k = u32::try_from(k + 1).unwrap_or(u32::MAX);
            let label = Label::parse(&check.sample_label(k)).map_err(|e| {
                GateError::Record(Box::new(
                    sherpa_base::Diagnostic::error(sherpa_base::RuleId::new("gate/label"))
                        .with("label", e.0),
                ))
            })?;
            asks.push((
                Ask {
                    label,
                    role: check.role,
                    system: vec![SystemPart::new(instructions), SystemPart::new(DATA_RULE)],
                    messages: messages.clone(),
                    tools: Vec::new(),
                    schema: Some(check.schema.clone()),
                },
                Context {
                    gate: Some(check.gate),
                    phase: None,
                    cold: false,
                },
            ));
        }
    }
    let answers = if asks.is_empty() {
        Vec::new()
    } else {
        runner.call_many(&asks)?
    };
    let mut answers = answers.into_iter();
    for i in pending {
        let (check, parse) = &checks[i];
        let mut samples = Vec::new();
        let mut reports = Vec::new();
        for k in 1..=check.samples() {
            let Some(answered) = answers.next() else {
                break;
            };
            let found = answered.answer.output.as_ref().map_or_else(Vec::new, parse);
            reports.push(found.clone());
            samples.push(Sample {
                label: check.sample_label(k),
                call_key: answered.key,
                reports: found,
            });
        }
        let (findings, dropped) = aggregate(&reports, check.aggregate, Some(check.role));
        let samples_raised = reports.iter().filter(|r| !r.is_empty()).count();
        out[i] = Some(Ran {
            replayed: false,
            entry: CheckEntry {
                check: check.id.clone(),
                part: check.part.clone(),
                key: keys[i],
                role: check.role,
                aggregate: check.aggregate,
                provenance: Provenance::Sampled {
                    k: u32::try_from(samples_raised).unwrap_or(u32::MAX),
                    n: check.samples(),
                },
                samples,
                findings,
                dropped,
            },
        });
    }
    Ok(out.into_iter().flatten().collect())
}
