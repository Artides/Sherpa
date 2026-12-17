//! The model part of a project's configuration: tiers, providers, pinned models and their prices,
//! role and gate overrides, independence reasons, the redaction allowlist and the limits of calls
//! (FS-MODEL-02…09, 35, 39, 41). Read from the configuration's data; every refusal is located.

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{Map, Value};
use sherpa_base::{Diagnostic, RuleId, Severity};

use crate::role::{Effort, Gate, Role, Tier};
use crate::stop::{Stop, StopKind};

/// A provider's connection values may not be project values (FS-MODEL-09).
pub const OUT_OF_SCOPE: RuleId = RuleId::new("settings/out-of-scope");
/// A gate override names a role the gate never calls (FS-MODEL-03).
pub const OVERRIDE_UNUSED: RuleId = RuleId::new("model/override-unused");
/// An allowlist entry that is not an e-mail address (FS-MODEL-35).
pub const ALLOW_INVALID: RuleId = RuleId::new("model/allow-invalid");
/// A key the configuration does not know (FS-MODEL-41: `budgets`).
pub const UNKNOWN_KEY: RuleId = RuleId::new("config/unknown-key");

/// The kinds of provider a configuration may name (FS-MODEL-08).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ProviderKind {
    /// The person's `claude` command, on their subscription.
    ClaudeCode,
    /// The vendor's messages API.
    Anthropic,
    /// A chat-completions server.
    OpenAiCompatible,
}

impl ProviderKind {
    /// The kind's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Anthropic => "anthropic",
            Self::OpenAiCompatible => "openai-compatible",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [Self::ClaudeCode, Self::Anthropic, Self::OpenAiCompatible]
            .into_iter()
            .find(|k| k.as_str() == name)
    }
}

/// How an `openai-compatible` server is asked for structured answers (FS-MODEL-12).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StructuredOutput {
    /// The schema is sent as the response format.
    #[default]
    JsonSchema,
    /// Only JSON is asked; the schema is given in words.
    JsonObject,
    /// The server has no structured output.
    None,
}

/// A declared provider.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProviderDecl {
    /// Its kind.
    pub kind: ProviderKind,
    /// For `openai-compatible` only.
    pub structured_output: StructuredOutput,
}

/// One tier's resolved model.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TierEntry {
    /// A declared provider's name.
    pub provider: String,
    /// A pinned model.
    pub model: String,
    /// The effort.
    pub effort: Effort,
}

/// Prices per million tokens, in US dollars (FS-MODEL-39).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prices {
    /// Input.
    pub input: f64,
    /// Output.
    pub output: f64,
    /// Cache reads.
    pub cache_read: f64,
    /// Cache writes.
    pub cache_write: f64,
    /// Prices of a call whose prompt exceeds a size.
    pub long_prompt: Option<LongPrompt>,
}

/// Prices for long prompts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LongPrompt {
    /// Above this many prompt tokens, cache included.
    pub above_tokens: u64,
    /// Input price.
    pub input: f64,
    /// Output price.
    pub output: f64,
}

/// A role's settings.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RoleSettings {
    /// Replaces the default tier.
    pub tier: Option<Tier>,
    /// The output token limit.
    pub max_tokens: Option<u32>,
    /// The call's time limit.
    pub timeout_ms: Option<u64>,
    /// Samples of a sampled judge (read by the gates).
    pub samples: Option<u32>,
    /// How samples are combined (read by the gates).
    pub aggregate: Option<String>,
    /// The `k` of a `k-of-n` aggregation.
    pub k: Option<u32>,
}

/// The limits of calls this area reads (FS-MODEL-28, 31, 33).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Retries of an unavailable provider.
    pub provider_retries: u32,
    /// Calls in flight at once.
    pub parallel_calls: usize,
    /// Turns whose tool results an agent loop keeps whole.
    pub loop_keep_turns: usize,
    /// Turns of an agent loop with no other bound.
    pub loop_turns: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            provider_retries: 3,
            parallel_calls: 4,
            loop_keep_turns: 3,
            loop_turns: 20,
        }
    }
}

/// The model part of a project's configuration.
#[derive(Clone, Debug)]
pub struct ModelConfig {
    /// `top`, `balanced` and `low`.
    pub tiers: BTreeMap<Tier, TierEntry>,
    /// By name.
    pub providers: BTreeMap<String, ProviderDecl>,
    /// Pinned models and their prices.
    pub models: BTreeMap<String, Prices>,
    /// Per role.
    pub roles: BTreeMap<Role, RoleSettings>,
    /// Per gate, a judge role's tier.
    pub gates: BTreeMap<Gate, BTreeMap<Role, Tier>>,
    /// The reason that allows the evaluator to share the writer's model.
    pub evaluator_reason: Option<String>,
    /// The reason that allows the harmonise checks to share the writer's tier or model.
    pub harmonise_reason: Option<String>,
    /// Public e-mail addresses, lowercased.
    pub redaction_allow: Vec<String>,
    /// Limits.
    pub limits: Limits,
}

/// The concrete model a call uses.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Resolved {
    /// The role.
    pub role: Role,
    /// The tier it resolved through.
    pub tier: Tier,
    /// The provider's name.
    pub provider: String,
    /// The provider's kind.
    pub kind: ProviderKind,
    /// The model.
    pub model: String,
    /// The effort.
    pub effort: Effort,
    /// The output token limit.
    pub max_tokens: u32,
    /// The time limit, if the role sets one.
    pub timeout: Option<Duration>,
}

/// Two model IDs are the same model when equal after removing a date suffix `-YYYYMMDD`.
// spec: FS-MODEL-05
#[must_use]
pub fn same_model(a: &str, b: &str) -> bool {
    base_model(a) == base_model(b)
}

/// The ID without a trailing `-YYYYMMDD`.
#[must_use]
pub fn base_model(id: &str) -> &str {
    match id.rsplit_once('-') {
        Some((head, tail)) if tail.len() == 8 && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => id,
    }
}

struct Reader<'a> {
    file: &'a str,
    diagnostics: Vec<Diagnostic>,
}

impl Reader<'_> {
    fn error(&mut self, rule: RuleId, pointer: &str) -> &mut Diagnostic {
        self.diagnostics
            .push(Diagnostic::error(rule).at(self.file, None).pointer(pointer));
        let last = self.diagnostics.len() - 1;
        &mut self.diagnostics[last]
    }

    fn push(&mut self, d: Diagnostic) {
        self.diagnostics.push(d.at(self.file, None));
    }

    fn map<'v>(
        &mut self,
        value: &'v Value,
        pointer: &str,
        rule: RuleId,
    ) -> Option<&'v Map<String, Value>> {
        if let Some(m) = value.as_object() {
            Some(m)
        } else {
            self.error(rule, pointer);
            None
        }
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| *n >= 0.0)
}

impl ModelConfig {
    /// Reads the model part of the configuration `config` (the data of `file`). Returns the
    /// configuration when no error was found, and every diagnostic (errors and warnings).
    // spec: FS-MODEL-02
    #[must_use]
    pub fn load(config: &Value, file: &str) -> (Option<Self>, Vec<Diagnostic>) {
        let mut r = Reader {
            file,
            diagnostics: Vec::new(),
        };
        let empty = Map::new();
        let root = config.as_object().unwrap_or(&empty);
        // spec: FS-MODEL-41
        if root.contains_key("budgets") {
            r.error(UNKNOWN_KEY, "/budgets")
                .params
                .insert("key".into(), "budgets".into());
        }
        let providers = read_providers(&mut r, root.get("providers"));
        let models = read_models(&mut r, root.get("models"));
        let tiers = read_tiers(&mut r, root.get("tiers"), &providers, &models);
        let roles = read_roles(&mut r, root.get("roles"));
        let gates = read_gates(&mut r, root.get("gates"));
        let reason = |key: &str| {
            root.get("independence")
                .and_then(|i| i.get(key))
                .and_then(|e| e.get("reason"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
        };
        let evaluator_reason = reason("evaluator");
        let harmonise_reason = reason("harmonise");
        let redaction_allow = read_allow(&mut r, root.get("redaction"));
        let limits = read_limits(root.get("limits"));
        let config = Self {
            tiers,
            providers,
            models,
            roles,
            gates,
            evaluator_reason,
            harmonise_reason,
            redaction_allow,
            limits,
        };
        if r.diagnostics.iter().all(|d| d.severity != Severity::Error) {
            config.check_independence(&mut r);
        }
        let ok = r.diagnostics.iter().all(|d| d.severity != Severity::Error);
        (ok.then_some(config), r.diagnostics)
    }

    fn tier_of(&self, role: Role, gate: Option<Gate>) -> Tier {
        gate.and_then(|g| self.gates.get(&g)?.get(&role).copied())
            .or_else(|| self.roles.get(&role).and_then(|s| s.tier))
            .unwrap_or_else(|| role.default_tier())
    }

    /// The resolved model of a call for `role`, inside `gate` when given (FS-MODEL-02, 03, 07).
    ///
    /// # Errors
    ///
    /// `model/tier-invalid` when the tier has no entry (a configuration that loaded always has).
    // spec: FS-MODEL-03
    pub fn resolve(&self, role: Role, gate: Option<Gate>) -> Result<Resolved, Stop> {
        let tier = self.tier_of(role, gate);
        let entry = self
            .tiers
            .get(&tier)
            .ok_or_else(|| Stop::new(StopKind::TierInvalid).with("tier", tier.as_str()))?;
        let kind = self
            .providers
            .get(&entry.provider)
            .map(|p| p.kind)
            .ok_or_else(|| {
                Stop::new(StopKind::UnknownProvider).with("provider", &entry.provider)
            })?;
        let settings = self.roles.get(&role);
        Ok(Resolved {
            role,
            tier,
            provider: entry.provider.clone(),
            kind,
            model: entry.model.clone(),
            effort: entry.effort,
            max_tokens: settings
                .and_then(|s| s.max_tokens)
                .unwrap_or_else(|| entry.effort.default_max_tokens()),
            timeout: settings
                .and_then(|s| s.timeout_ms)
                .map(Duration::from_millis),
        })
    }

    /// The prices of a pinned model.
    #[must_use]
    pub fn prices(&self, model: &str) -> Option<&Prices> {
        self.models.get(model)
    }

    fn check_independence(&self, r: &mut Reader<'_>) {
        // The gates in which each judge runs; outside a gate the plain resolution is used.
        let gates = [None, Some(Gate::G1), Some(Gate::G2), Some(Gate::G3)];
        let writers: Vec<Resolved> = [Role::IrWriter, Role::IrReviser]
            .into_iter()
            .filter_map(|w| self.resolve(w, None).ok())
            .collect();
        // spec: FS-MODEL-05
        if self.evaluator_reason.is_none() {
            let clash = gates
                .iter()
                .filter_map(|g| self.resolve(Role::Evaluator, *g).ok())
                .find_map(|e| {
                    writers
                        .iter()
                        .find(|w| same_model(&w.model, &e.model))
                        .map(|w| (e, w))
                });
            if let Some((e, w)) = clash {
                let d = r.error(
                    StopKind::EvaluatorSameModel.rule(),
                    "/independence/evaluator",
                );
                d.params.insert("model".into(), e.model.clone());
                d.params.insert("writer".into(), w.role.as_str().into());
            }
        }
        // spec: FS-MODEL-06
        if self.harmonise_reason.is_none() {
            let writer = writers.iter().find(|w| w.role == Role::IrWriter);
            for judge in [Role::Verifier, Role::HarmoniseJudge] {
                let (Ok(j), Some(w)) = (self.resolve(judge, Some(Gate::G1)), writer) else {
                    continue;
                };
                if j.tier == w.tier || same_model(&j.model, &w.model) {
                    let d = r.error(StopKind::JudgeSameModel.rule(), "/independence/harmonise");
                    d.params.insert("role".into(), judge.as_str().into());
                    d.params.insert("model".into(), j.model.clone());
                    break;
                }
            }
        }
    }
}

const CONNECTION_KEYS: [&str; 7] = [
    "baseUrl",
    "command",
    "apiKey",
    "apiKeyEnv",
    "credential",
    "parallelCalls",
    "path",
];

fn read_providers(r: &mut Reader<'_>, value: Option<&Value>) -> BTreeMap<String, ProviderDecl> {
    let mut out = BTreeMap::new();
    let Some(value) = value else { return out };
    let Some(map) = r.map(value, "/providers", StopKind::UnknownProvider.rule()) else {
        return out;
    };
    for (name, decl) in map {
        let ptr = format!("/providers/{name}");
        let empty = Map::new();
        let decl = decl.as_object().unwrap_or(&empty);
        // spec: FS-MODEL-09
        for key in CONNECTION_KEYS {
            if decl.contains_key(key) {
                r.error(OUT_OF_SCOPE, &format!("{ptr}/{key}"))
                    .params
                    .insert("key".into(), key.into());
            }
        }
        let kind_name = decl.get("kind").and_then(Value::as_str).unwrap_or(name);
        // spec: FS-MODEL-08
        let Some(kind) = ProviderKind::parse(kind_name) else {
            r.error(StopKind::UnknownProvider.rule(), &format!("{ptr}/kind"))
                .params
                .insert("kind".into(), kind_name.into());
            continue;
        };
        let structured_output = match decl.get("structuredOutput").and_then(Value::as_str) {
            None | Some("json_schema") => StructuredOutput::JsonSchema,
            Some("json_object") => StructuredOutput::JsonObject,
            Some("none") => StructuredOutput::None,
            Some(other) => {
                r.error(
                    StopKind::UnknownProvider.rule(),
                    &format!("{ptr}/structuredOutput"),
                )
                .params
                .insert("value".into(), other.into());
                StructuredOutput::JsonSchema
            }
        };
        out.insert(
            name.clone(),
            ProviderDecl {
                kind,
                structured_output,
            },
        );
    }
    out
}

fn read_models(r: &mut Reader<'_>, value: Option<&Value>) -> BTreeMap<String, Prices> {
    let mut out = BTreeMap::new();
    let Some(map) = value.and_then(|v| r.map(v, "/models", StopKind::Unpinned.rule())) else {
        return out;
    };
    for (id, m) in map {
        let ptr = format!("/models/{id}");
        let (Some(input), Some(output)) = (
            m.get("inputPerMTok").and_then(number),
            m.get("outputPerMTok").and_then(number),
        ) else {
            r.error(StopKind::Unpinned.rule(), &ptr)
                .params
                .insert("model".into(), id.clone());
            continue;
        };
        let long_prompt = m.get("longPrompt").and_then(|l| {
            Some(LongPrompt {
                above_tokens: l.get("aboveTokens")?.as_u64()?,
                input: l.get("inputPerMTok").and_then(number)?,
                output: l.get("outputPerMTok").and_then(number)?,
            })
        });
        out.insert(
            id.clone(),
            Prices {
                input,
                output,
                cache_read: m
                    .get("cacheReadPerMTok")
                    .and_then(number)
                    .unwrap_or(input / 10.0),
                cache_write: m
                    .get("cacheWritePerMTok")
                    .and_then(number)
                    .unwrap_or(input * 1.25),
                long_prompt,
            },
        );
    }
    out
}

fn read_tiers(
    r: &mut Reader<'_>,
    value: Option<&Value>,
    providers: &BTreeMap<String, ProviderDecl>,
    models: &BTreeMap<String, Prices>,
) -> BTreeMap<Tier, TierEntry> {
    let rule = StopKind::TierInvalid.rule();
    let mut out = BTreeMap::new();
    let Some(map) = value.and_then(|v| r.map(v, "/tiers", rule.clone())) else {
        if value.is_none() {
            r.error(rule, "/tiers");
        }
        return out;
    };
    for (name, entry) in map {
        let ptr = format!("/tiers/{name}");
        let Some(tier) = Tier::parse(name) else {
            r.error(rule.clone(), &ptr)
                .params
                .insert("key".into(), name.clone());
            continue;
        };
        let provider = entry.get("provider").and_then(Value::as_str);
        let model = entry.get("model").and_then(Value::as_str);
        let effort = entry
            .get("effort")
            .and_then(Value::as_str)
            .and_then(Effort::parse);
        let (Some(provider), Some(model), Some(effort)) = (provider, model, effort) else {
            r.error(rule.clone(), &ptr);
            continue;
        };
        if !providers.contains_key(provider) {
            r.error(StopKind::UnknownProvider.rule(), &format!("{ptr}/provider"))
                .params
                .insert("provider".into(), provider.into());
        }
        // spec: FS-MODEL-04
        if !models.contains_key(model) {
            r.error(StopKind::Unpinned.rule(), &format!("{ptr}/model"))
                .params
                .insert("model".into(), model.into());
        }
        out.insert(
            tier,
            TierEntry {
                provider: provider.into(),
                model: model.into(),
                effort,
            },
        );
    }
    for tier in [Tier::Top, Tier::Balanced, Tier::Low] {
        if !map.contains_key(tier.as_str()) {
            r.error(rule.clone(), "/tiers")
                .params
                .insert("missing".into(), tier.as_str().into());
        }
    }
    out
}

fn read_roles(r: &mut Reader<'_>, value: Option<&Value>) -> BTreeMap<Role, RoleSettings> {
    let mut out = BTreeMap::new();
    let Some(map) = value.and_then(|v| r.map(v, "/roles", StopKind::UnknownRole.rule())) else {
        return out;
    };
    for (name, s) in map {
        let ptr = format!("/roles/{name}");
        // spec: FS-MODEL-01
        let Some(role) = Role::parse(name) else {
            r.error(StopKind::UnknownRole.rule(), &ptr)
                .params
                .insert("role".into(), name.clone());
            continue;
        };
        let tier = match s.get("tier").and_then(Value::as_str) {
            None => None,
            Some(t) => {
                let parsed = Tier::parse(t);
                if parsed.is_none() {
                    r.error(StopKind::TierInvalid.rule(), &format!("{ptr}/tier"));
                }
                parsed
            }
        };
        out.insert(
            role,
            RoleSettings {
                tier,
                max_tokens: s
                    .get("maxTokens")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
                timeout_ms: s.get("timeoutMs").and_then(Value::as_u64),
                samples: s
                    .get("samples")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
                aggregate: s.get("aggregate").and_then(Value::as_str).map(String::from),
                k: s.get("k")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
            },
        );
    }
    out
}

fn read_gates(r: &mut Reader<'_>, value: Option<&Value>) -> BTreeMap<Gate, BTreeMap<Role, Tier>> {
    let mut out = BTreeMap::new();
    let Some(map) = value.and_then(|v| r.map(v, "/gates", StopKind::TierInvalid.rule())) else {
        return out;
    };
    for (name, roles) in map {
        let ptr = format!("/gates/{name}");
        let Some(gate) = Gate::parse(name) else {
            r.error(StopKind::TierInvalid.rule(), &ptr);
            continue;
        };
        let mut per_role = BTreeMap::new();
        for (role_name, tier) in roles.as_object().into_iter().flatten() {
            let rptr = format!("{ptr}/{role_name}");
            let Some(role) = Role::parse(role_name) else {
                r.error(StopKind::UnknownRole.rule(), &rptr);
                continue;
            };
            let Some(tier) = tier.as_str().and_then(Tier::parse) else {
                r.error(StopKind::TierInvalid.rule(), &rptr);
                continue;
            };
            if !gate.roles().contains(&role) {
                r.push(
                    Diagnostic::warning(OVERRIDE_UNUSED)
                        .pointer(rptr)
                        .with("gate", gate.as_str())
                        .with("role", role.as_str()),
                );
            }
            per_role.insert(role, tier);
        }
        out.insert(gate, per_role);
    }
    out
}

fn read_allow(r: &mut Reader<'_>, value: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(list) = value.and_then(|v| v.get("allow")).and_then(Value::as_array) else {
        return out;
    };
    for (i, item) in list.iter().enumerate() {
        match item.as_str().filter(|s| crate::redact::is_email(s)) {
            Some(address) => out.push(address.to_lowercase()),
            // spec: FS-MODEL-35
            None => {
                r.error(ALLOW_INVALID, &format!("/redaction/allow/{i}"));
            }
        }
    }
    out
}

fn read_limits(value: Option<&Value>) -> Limits {
    let d = Limits::default();
    let get = |k: &str| value.and_then(|v| v.get(k)).and_then(Value::as_u64);
    Limits {
        provider_retries: get("providerRetries")
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(d.provider_retries),
        parallel_calls: get("parallelCalls")
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n > 0)
            .unwrap_or(d.parallel_calls),
        loop_keep_turns: get("loopKeepTurns")
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(d.loop_keep_turns),
        loop_turns: get("loopTurns")
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(d.loop_turns),
    }
}

/// The stop a configuration diagnostic becomes when a write that calls a model meets it.
#[must_use]
pub fn stop_of(diagnostic: &Diagnostic) -> Option<Stop> {
    let kind = [
        StopKind::UnknownRole,
        StopKind::TierInvalid,
        StopKind::Unpinned,
        StopKind::UnknownProvider,
        StopKind::EvaluatorSameModel,
        StopKind::JudgeSameModel,
    ]
    .into_iter()
    .find(|k| k.rule() == diagnostic.rule)?;
    Some(Stop {
        kind,
        diagnostic: Box::new(diagnostic.clone()),
    })
}
