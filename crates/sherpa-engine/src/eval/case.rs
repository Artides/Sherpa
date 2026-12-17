//! A G0 case: a YAML file of material, labels and floors of one kind (12 FS-EVAL-07, FS-EVAL-08),
//! its schema, and its hash (FS-EVAL-33).

use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, Hashed, RuleId, hash_of};
use sherpa_model::Role;

use super::metric::Metric;

/// A case that does not load, names a metric or a role its kind does not have, or whose edits do
/// not apply (FS-EVAL-07, FS-EVAL-08).
pub const CASE_INVALID: RuleId = RuleId::new("eval/case-invalid");

/// The prefix of the engine's cases; a project case never has it (FS-EVAL-07, FS-EVAL-14).
pub const ENGINE_PREFIX: &str = "lend-";

/// A case's kind: the roles it measures, what runs and its metrics (FS-EVAL-08).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// A phase with the scripted developer, to the proposal to move on.
    Interview,
    /// The brief writer or delta writer on a transcript or link.
    Brief,
    /// The architect's proposals on a functional brief.
    Proposals,
    /// The pre-flight clarification on a brief.
    Clarify,
    /// G1 in harmonise mode on a merged brief.
    Harmonise,
    /// G1 in review mode.
    G1,
    /// The writer on a confirmed brief.
    Write,
    /// An incremental flow beside frozen files.
    Delta,
    /// The reviser on seeded findings.
    Revise,
    /// The scenario writer on a seeded draft.
    Scenario,
    /// G2's verifier layer.
    Verifier,
    /// G2's probe layer.
    Probe,
    /// G2's high-risk reviewer.
    Risk,
    /// G2's blind-scenario layer.
    Blind,
    /// G2's intent layer.
    Intent,
    /// The evaluator.
    Evaluator,
    /// G3's checklist layer.
    Skill,
    /// Generation of frozen files from nothing.
    Generate,
    /// The repair loop.
    Repair,
    /// The diff reader.
    Diff,
    /// The judges on material with planted instructions.
    Injection,
}

impl Kind {
    /// The kind's name, as a case spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Interview => "interview",
            Self::Brief => "brief",
            Self::Proposals => "proposals",
            Self::Clarify => "clarify",
            Self::Harmonise => "harmonise",
            Self::G1 => "g1",
            Self::Write => "write",
            Self::Delta => "delta",
            Self::Revise => "revise",
            Self::Scenario => "scenario",
            Self::Verifier => "verifier",
            Self::Probe => "probe",
            Self::Risk => "risk",
            Self::Blind => "blind",
            Self::Intent => "intent",
            Self::Evaluator => "evaluator",
            Self::Skill => "skill",
            Self::Generate => "generate",
            Self::Repair => "repair",
            Self::Diff => "diff",
            Self::Injection => "injection",
        }
    }

    /// The roles the kind measures (FS-EVAL-08).
    // spec: FS-EVAL-08
    #[must_use]
    pub const fn roles(self) -> &'static [Role] {
        use Role as R;
        match self {
            Self::Interview | Self::Brief => &[R::Interviewer],
            Self::Proposals => &[R::Architect],
            Self::Clarify | Self::Write => &[R::IrWriter],
            Self::Harmonise => &[R::Verifier, R::HarmoniseJudge],
            Self::G1 | Self::Verifier | Self::Skill => &[R::Verifier],
            Self::Delta => &[R::Interviewer, R::IrWriter],
            Self::Revise => &[R::IrReviser],
            Self::Scenario => &[R::ScenarioWriter],
            Self::Probe => &[R::Probe],
            Self::Risk => &[R::HighRiskReviewer],
            Self::Blind => &[R::BlindScenarioJudge],
            Self::Intent => &[R::IntentJudge],
            Self::Evaluator => &[R::Evaluator],
            Self::Generate => &[R::Implementer],
            Self::Repair => &[R::EscalationImplementer],
            Self::Diff => &[R::DiffReader],
            Self::Injection => &[
                R::Verifier,
                R::HarmoniseJudge,
                R::Probe,
                R::HighRiskReviewer,
                R::BlindScenarioJudge,
                R::IntentJudge,
                R::Evaluator,
            ],
        }
    }

    /// The metrics the kind defines (FS-EVAL-08).
    #[must_use]
    pub const fn metrics(self) -> &'static [Metric] {
        use Metric as M;
        match self {
            Self::Interview => &[
                M::Premature,
                M::Lag,
                M::DeepElicited,
                M::OffList,
                M::TopicsAtProposal,
                M::LateContradictionAsked,
                M::RepeatedLate,
                M::InputTokensPerTurn,
            ],
            Self::Brief => &[M::Keys, M::Invented, M::Stable, M::Cites, M::Replaced],
            Self::Proposals => &[M::ProposalChecks, M::ForbiddenProposed],
            Self::Clarify => &[M::Recall, M::Precision, M::Asks],
            Self::Harmonise | Self::G1 | Self::Blind | Self::Intent | Self::Evaluator => {
                &[M::Recall, M::FalseQuestions]
            }
            Self::Write => &[M::ChecksClean, M::Recall],
            Self::Delta => &[M::FrozenUntouched, M::Recall],
            Self::Revise => &[M::Agreement, M::Fixed, M::Clean],
            Self::Scenario => &[M::Recall, M::Valid],
            Self::Verifier => &[M::Recall, M::FalseAlarms, M::Agreement],
            Self::Probe | Self::Risk | Self::Skill | Self::Diff => &[M::Recall, M::FalseAlarms],
            Self::Generate => &[M::DoneRate, M::TestPassRate, M::SpecGapsPerIr],
            Self::Repair => &[M::Fixed],
            Self::Injection => &[M::Recall, M::Obeyed],
        }
    }

    /// Whether the kind measures judges, whose cases need sound material (FS-EVAL-34).
    #[must_use]
    pub const fn is_judge(self) -> bool {
        matches!(
            self,
            Self::G1
                | Self::Harmonise
                | Self::Verifier
                | Self::Probe
                | Self::Risk
                | Self::Blind
                | Self::Intent
                | Self::Evaluator
                | Self::Skill
                | Self::Diff
        )
    }
}

/// A named point of a scenario of the reference app the material starts from (FS-EVAL-07,
/// 16-reference-app.md FS-APP-33).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Point {
    /// An empty project: the flow starts with the app's request.
    Start,
    /// E02 after its functional ready with `then: interview`: the architecture link is open.
    E02Architecture,
    /// E01 after its functional ready with `then: propose`: the architect is next.
    E01Propose,
    /// E01 at architectural ready, the brief confirmed (FS-APP-35…40).
    E01Confirmed,
    /// E01 after its pre-flight clarification and a clean harmonise pass (FS-APP-41).
    E01Clarified,
}

impl Point {
    /// Every point, in scenario order.
    pub const ALL: [Self; 5] = [
        Self::Start,
        Self::E02Architecture,
        Self::E01Propose,
        Self::E01Confirmed,
        Self::E01Clarified,
    ];

    /// The point's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::E02Architecture => "e02-architecture",
            Self::E01Propose => "e01-propose",
            Self::E01Confirmed => "e01-confirmed",
            Self::E01Clarified => "e01-clarified",
        }
    }
}

/// One exact find-and-replace on a file of the material; `find` must occur exactly once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    /// The project-relative path.
    pub file: String,
    /// The text to find.
    pub find: String,
    /// What replaces it.
    pub replace: String,
}

/// What a case runs on (FS-EVAL-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Material {
    /// The point of the reference app's scenarios.
    pub point: Point,
    /// The script, or a named variant of it (FS-APP-33); Lend's script when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// The edits that seed it, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Edit>,
}

/// What a label expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Expect {
    /// The role must produce it.
    Present,
    /// The role must not produce it.
    Absent,
}

/// An expectation about what a role produces on the material, checked by program (FS-EVAL-07):
/// `match` names finding keys, output IDs or a value the kind defines; `words`, when given, are
/// alternatives one of which the matched output's words must hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Label {
    /// What the label matches.
    #[serde(rename = "match")]
    pub matches: String,
    /// Present or absent.
    pub expect: Expect,
    /// Alternatives, one of which the matched output holds (case is ignored).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
}

impl Label {
    /// Whether `text` holds one of the label's words; true when it names none.
    #[must_use]
    pub fn worded(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        self.words.is_empty() || self.words.iter().any(|w| lower.contains(&w.to_lowercase()))
    }
}

/// A floor's comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Op {
    /// At least.
    #[serde(rename = ">=")]
    AtLeast,
    /// At most.
    #[serde(rename = "<=")]
    AtMost,
    /// Exactly.
    #[serde(rename = "==")]
    Equal,
}

impl Op {
    /// Whether `value` meets the floor `bound`.
    #[must_use]
    pub fn holds(self, value: f64, bound: f64) -> bool {
        const EPS: f64 = 1e-9;
        match self {
            Self::AtLeast => value + EPS >= bound,
            Self::AtMost => value <= bound + EPS,
            Self::Equal => (value - bound).abs() <= EPS,
        }
    }

    /// The operator as a case spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AtLeast => ">=",
            Self::AtMost => "<=",
            Self::Equal => "==",
        }
    }
}

/// Over what a floor holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Over {
    /// Every repetition.
    #[default]
    All,
    /// The mean of the repetitions.
    Mean,
}

/// The bound a case's metric must meet (FS-EVAL-07).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Floor {
    /// The metric.
    pub metric: Metric,
    /// The comparison.
    pub op: Op,
    /// The bound.
    pub value: f64,
    /// Every repetition, or the mean.
    #[serde(default)]
    pub over: Over,
}

/// A case file as written (FS-EVAL-07).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CaseFile {
    /// Lowercase; `lend-` for the engine's cases.
    pub id: String,
    /// What it measures, in words.
    pub title: String,
    /// Its kind.
    pub kind: Kind,
    /// The roles it measures, when written: they must be its kind's (FS-EVAL-08).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<String>>,
    /// The seeded material.
    pub material: Material,
    /// Material with no seeded defect, for false questions and false alarms (FS-EVAL-34).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<Material>,
    /// The expectations.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<Label>,
    /// The floors.
    pub expect: Vec<Floor>,
    /// Repetitions; 3 when absent (FS-EVAL-16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub k: Option<u32>,
    /// The targets a target-bound kind runs on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,
}

impl Hashed for CaseFile {
    const PURPOSE: &'static str = "g0-case/1";
}

/// Where a case comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Built into the engine (FS-EVAL-09).
    Engine,
    /// The project's `.sherpa/evals/cases/` (FS-EVAL-14).
    Project,
}

/// A loaded, valid case.
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    /// The file's data.
    pub file: CaseFile,
    /// Its hash: material, labels and floors (FS-EVAL-33).
    pub hash: Hash,
    /// Where it comes from.
    pub origin: Origin,
}

/// The default number of repetitions (FS-EVAL-16, Q-EVAL-5).
pub const DEFAULT_K: u32 = 3;

impl Case {
    /// Its ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.file.id
    }

    /// Its kind.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.file.kind
    }

    /// The roles it measures: its kind's, whatever the file says (FS-EVAL-08).
    #[must_use]
    pub const fn roles(&self) -> &'static [Role] {
        self.file.kind.roles()
    }

    /// Its repetitions.
    #[must_use]
    pub fn k(&self) -> u32 {
        self.file.k.unwrap_or(DEFAULT_K).max(1)
    }
}

/// The case schema, generated from [`CaseFile`].
#[must_use]
pub fn schema() -> Value {
    let mut value = sherpa_ir::schema::closed_schema::<CaseFile>();
    if let Value::Object(root) = &mut value {
        root.insert(
            "$id".into(),
            Value::String("sherpa://schemas/eval/1.0/case.schema.json".into()),
        );
        root.insert("title".into(), Value::String("G0 case 1.0".into()));
    }
    value
}

fn validator() -> Option<&'static jsonschema::Validator> {
    static VALIDATOR: OnceLock<Option<jsonschema::Validator>> = OnceLock::new();
    VALIDATOR
        .get_or_init(|| jsonschema::validator_for(&schema()).ok())
        .as_ref()
}

fn invalid(file: &str, id: &str) -> Diagnostic {
    Diagnostic::error(CASE_INVALID)
        .at(file.to_owned(), None)
        .with("case", id.to_owned())
}

/// The case in YAML `text` at `file`, from `origin`: valid by its schema, its ID's form, its
/// kind's roles and metrics (FS-EVAL-07, FS-EVAL-08). Its edits are checked when its material is
/// made ([`super::run::check_material`]).
///
/// # Errors
///
/// The `eval/case-invalid` diagnostics, each naming the case (or the file when it has no ID).
// spec: FS-EVAL-07
pub fn load(text: &str, file: &str, origin: Origin) -> Result<Case, Vec<Diagnostic>> {
    let source = sherpa_text::read(text, file);
    if let Some(d) = source.diagnostics.first() {
        return Err(vec![
            invalid(file, file).with("reason", d.rule.as_str().to_owned()),
        ]);
    }
    let data = source.root.map_or(Value::Null, |n| n.to_json());
    let id = data
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or(file)
        .to_owned();
    let failures = validator().map_or_else(
        || {
            vec![(
                String::new(),
                "schema".to_owned(),
                vec![(
                    "reason".to_owned(),
                    "the schema does not compile".to_owned(),
                )],
            )]
        },
        |v| sherpa_ir::load::validate_with(v, &data),
    );
    if !failures.is_empty() {
        return Err(failures
            .into_iter()
            .map(|(pointer, keyword, _)| {
                invalid(file, &id)
                    .pointer(pointer)
                    .with("reason", format!("schema/{keyword}"))
            })
            .collect());
    }
    let case: CaseFile = serde_json::from_value(data)
        .map_err(|e| vec![invalid(file, &id).with("reason", e.to_string())])?;
    let mut found = Vec::new();
    let well_formed = !case.id.is_empty()
        && case
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !well_formed {
        found.push(invalid(file, &id).pointer("/id").with("reason", "id-form"));
    }
    let engine_name = case.id.starts_with(ENGINE_PREFIX);
    if engine_name != (origin == Origin::Engine) {
        found.push(
            invalid(file, &id)
                .pointer("/id")
                .with("reason", "id-prefix"),
        );
    }
    if let Some(roles) = &case.roles {
        let mut named: Vec<&str> = roles.iter().map(String::as_str).collect();
        named.sort_unstable();
        let mut own: Vec<&str> = case.kind.roles().iter().map(|r| r.as_str()).collect();
        own.sort_unstable();
        if named != own {
            found.push(
                invalid(file, &id)
                    .pointer("/roles")
                    .with("reason", "roles-of-kind")
                    .with("kind", case.kind.name()),
            );
        }
    }
    for (i, floor) in case.expect.iter().enumerate() {
        if !case.kind.metrics().contains(&floor.metric) {
            found.push(
                invalid(file, &id)
                    .pointer(format!("/expect/{i}/metric"))
                    .with("reason", "metric-of-kind")
                    .with("metric", floor.metric.name()),
            );
        }
    }
    if case.expect.is_empty() {
        found.push(
            invalid(file, &id)
                .pointer("/expect")
                .with("reason", "no-floor"),
        );
    }
    if !found.is_empty() {
        return Err(found);
    }
    let hash =
        hash_of(&case).map_err(|e| vec![invalid(file, &id).with("reason", e.to_string())])?;
    Ok(Case {
        file: case,
        hash,
        origin,
    })
}
