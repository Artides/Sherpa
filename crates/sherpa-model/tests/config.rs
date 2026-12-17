//! Roles, tiers, providers and the configuration (FS-MODEL-01…09, 35, 39, 41, 42).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{BASE, config, load};
use sherpa_model::answer::Usage;
use sherpa_model::config::{LongPrompt, Prices};
use sherpa_model::{Effort, Gate, Role, Tier, cost};

fn with(extra: &str) -> String {
    format!("{BASE}{extra}")
}

fn has(rules: &[(String, String)], rule: &str, pointer: &str) -> bool {
    rules.iter().any(|(r, p)| r == rule && p == pointer)
}

// spec: FS-MODEL-01
#[test]
fn fs_model_01_every_role_has_a_default_tier() {
    let c = config(BASE);
    for role in Role::ALL {
        let r = c.resolve(role, None).unwrap();
        assert_eq!(r.tier, role.default_tier(), "{role}");
    }
    assert_eq!(Role::Evaluator.default_tier(), Tier::Balanced);
    assert_eq!(Role::Verifier.default_tier(), Tier::Low);
    assert_eq!(Role::Architect.default_tier(), Tier::Top);
}

// spec: FS-MODEL-01
#[test]
fn fs_model_01_unknown_role_in_config_is_refused() {
    let (c, rules) = load(&with("roles: {summariser: {tier: low}}\n"));
    assert!(c.is_none());
    assert!(
        has(&rules, "model/unknown-role", "/roles/summariser"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-02
#[test]
fn fs_model_02_resolution_reads_the_map() {
    let c = config(BASE);
    let r = c.resolve(Role::Verifier, None).unwrap();
    assert_eq!(
        (r.provider.as_str(), r.model.as_str(), r.effort),
        ("sub", "m-small", Effort::Low)
    );
}

// spec: FS-MODEL-02
#[test]
fn fs_model_02_missing_tier_is_refused() {
    let text = BASE.replace(
        "  balanced: {provider: sub, model: m-mid, effort: medium}\n",
        "",
    );
    let (c, rules) = load(&text);
    assert!(c.is_none());
    assert!(has(&rules, "model/tier-invalid", "/tiers"), "{rules:?}");
}

// spec: FS-MODEL-02
#[test]
fn fs_model_02_bad_effort_is_refused() {
    let text = BASE.replace("effort: low", "effort: extreme");
    let (_, rules) = load(&text);
    assert!(has(&rules, "model/tier-invalid", "/tiers/low"), "{rules:?}");
}

// spec: FS-MODEL-03
#[test]
fn fs_model_03_gate_override_wins() {
    let c = config(&with(
        "roles: {verifier: {tier: low}}\ngates: {G2: {verifier: top}}\n",
    ));
    assert_eq!(
        c.resolve(Role::Verifier, Some(Gate::G1)).unwrap().tier,
        Tier::Low
    );
    assert_eq!(
        c.resolve(Role::Verifier, Some(Gate::G2)).unwrap().tier,
        Tier::Top
    );
}

// spec: FS-MODEL-03
#[test]
fn fs_model_03_unused_gate_override_is_a_warning() {
    let (c, rules) = load(&with("gates: {G1: {implementer: top}}\n"));
    assert!(c.is_some());
    assert!(
        has(&rules, "model/override-unused", "/gates/G1/implementer"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-04
#[test]
fn fs_model_04_unpinned_model_is_refused_at_load() {
    let text = BASE.replace(
        "top: {provider: sub, model: m-big",
        "top: {provider: sub, model: m-x",
    );
    let (c, rules) = load(&text);
    assert!(c.is_none());
    assert!(
        has(&rules, "model/unpinned", "/tiers/top/model"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-05
#[test]
fn fs_model_05_same_model_evaluator_is_refused() {
    let (c, rules) = load(&with("roles: {evaluator: {tier: top}}\n"));
    assert!(c.is_none());
    assert!(
        rules.iter().any(|(r, _)| r == "model/evaluator-same-model"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-05
#[test]
fn fs_model_05_dated_id_is_the_same_model() {
    let text = BASE
        .replace(
            "m-mid: {inputPerMTok: 2",
            "m-big-20261001: {inputPerMTok: 2",
        )
        .replace("model: m-mid", "model: m-big-20261001");
    let (_, rules) = load(&text);
    assert!(
        rules.iter().any(|(r, _)| r == "model/evaluator-same-model"),
        "{rules:?}"
    );
    assert!(sherpa_model::same_model("m-big", "m-big-20261001"));
    assert!(!sherpa_model::same_model("m-big", "m-big-2"));
}

// spec: FS-MODEL-05
#[test]
fn fs_model_05_reason_is_carried() {
    let c = config(&with(
        "roles: {evaluator: {tier: top}}\nindependence: {evaluator: {reason: one local model only}}\n",
    ));
    assert_eq!(c.evaluator_reason.as_deref(), Some("one local model only"));
}

// spec: FS-MODEL-06
#[test]
fn fs_model_06_harmonise_on_writer_tier_is_refused() {
    let (c, rules) = load(&with("roles: {harmoniseJudge: {tier: top}}\n"));
    assert!(c.is_none());
    assert!(
        rules.iter().any(|(r, _)| r == "model/judge-same-model"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-06
#[test]
fn fs_model_06_different_tier_same_model_is_refused() {
    let text = BASE.replace("model: m-mid", "model: m-big");
    let text = format!("{text}independence: {{evaluator: {{reason: shared}}}}\n");
    let (_, rules) = load(&text);
    assert!(
        rules.iter().any(|(r, _)| r == "model/judge-same-model"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-07
#[test]
fn fs_model_07_limit_follows_effort() {
    let c = config(&BASE.replace("effort: high", "effort: xhigh"));
    assert_eq!(c.resolve(Role::IrWriter, None).unwrap().max_tokens, 64000);
    let c = config(&with("roles: {irWriter: {maxTokens: 1234}}\n"));
    assert_eq!(c.resolve(Role::IrWriter, None).unwrap().max_tokens, 1234);
    assert_eq!(Effort::Medium.default_max_tokens(), 8000);
}

// spec: FS-MODEL-08
#[test]
fn fs_model_08_unknown_kind_is_refused() {
    let (c, rules) = load(&with("").replace(
        "sub: {kind: claude-code}",
        "sub: {kind: claude-code}\n  x: {kind: grpc}",
    ));
    assert!(c.is_none());
    assert!(
        has(&rules, "model/unknown-provider", "/providers/x/kind"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-08
#[test]
fn fs_model_08_undeclared_provider_is_refused() {
    let (_, rules) = load(&BASE.replace("low: {provider: sub", "low: {provider: nowhere"));
    assert!(
        has(&rules, "model/unknown-provider", "/tiers/low/provider"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-09
#[test]
fn fs_model_09_base_url_in_project_is_out_of_scope() {
    let text = BASE.replace(
        "sub: {kind: claude-code}",
        "sub: {kind: claude-code}\n  local: {kind: openai-compatible, baseUrl: \"http://10.0.0.2\"}",
    );
    let (c, rules) = load(&text);
    assert!(c.is_none());
    assert!(
        has(&rules, "settings/out-of-scope", "/providers/local/baseUrl"),
        "{rules:?}"
    );
}

// spec: FS-MODEL-35
#[test]
fn fs_model_35_allow_entry_must_be_an_address() {
    let (_, rules) = load(&with(
        "redaction: {allow: [support@lend.example, lend.example]}\n",
    ));
    assert!(
        has(&rules, "model/allow-invalid", "/redaction/allow/1"),
        "{rules:?}"
    );
    let c = config(&with("redaction: {allow: [Support@Lend.example]}\n"));
    assert_eq!(c.redaction_allow, vec!["support@lend.example".to_string()]);
}

// spec: FS-MODEL-39
#[test]
fn fs_model_39_cost_follows_prices() {
    let p = Prices {
        input: 4.0,
        output: 20.0,
        cache_read: 0.4,
        cache_write: 5.0,
        long_prompt: None,
    };
    let u = Usage {
        input: 1000,
        output: 500,
        ..Usage::default()
    };
    assert!((cost(&u, &p) - 0.014).abs() < 1e-12);
    let c = config(BASE);
    let big = c.prices("m-big").unwrap();
    assert!((big.cache_read - 0.4).abs() < 1e-12 && (big.cache_write - 5.0).abs() < 1e-12);
}

// spec: FS-MODEL-39
#[test]
fn fs_model_39_long_prompt_prices_apply() {
    let p = Prices {
        input: 4.0,
        output: 20.0,
        cache_read: 0.4,
        cache_write: 5.0,
        long_prompt: Some(LongPrompt {
            above_tokens: 200_000,
            input: 8.0,
            output: 30.0,
        }),
    };
    let u = Usage {
        input: 250_000,
        output: 0,
        ..Usage::default()
    };
    assert!((cost(&u, &p) - 2.0).abs() < 1e-9);
}

// spec: FS-MODEL-41
#[test]
fn fs_model_41_budgets_key_is_unknown() {
    let (c, rules) = load(&with("budgets: {run: 5}\n"));
    assert!(c.is_none());
    assert!(has(&rules, "config/unknown-key", "/budgets"), "{rules:?}");
}

// spec: FS-MODEL-42
#[test]
fn fs_model_42_estimate_counts_scalars() {
    // Eight characters, two outside the Basic Multilingual Plane (ten UTF-16 code units).
    let text = "ab😀cd😀ef";
    assert_eq!(text.chars().count(), 8);
    assert_eq!(sherpa_base::estimate_tokens(text), 2);
}
