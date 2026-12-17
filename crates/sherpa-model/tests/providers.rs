//! The three configured providers against a fake `claude` and mock HTTP servers (FS-MODEL-10…12).
//! Nothing here reaches a real model.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use common::{BASE, ask, claude_answer, config, entries, fake_claude, mock, runner, sub_providers};
use serde_json::{Value, json};
use sherpa_model::provider::ProviderSettings;
use sherpa_model::{Context, Prompt, Providers, Role, StopKind, SystemPart, Unbound, call_key};
use tempfile::tempdir;

const CHILD: &str = "SHERPA_MODEL_TEST_CHILD";

/// Runs one call through the fake `claude` in `dir`; the child process of the test below.
#[test]
fn child_call_through_fake_claude() {
    let Some(dir) = std::env::var_os(CHILD) else {
        return;
    };
    let dir = Path::new(&dir);
    let script = dir.join("bin/claude");
    let c = config(BASE);
    let providers = sub_providers(&script, &c);
    let r = runner(c, providers, dir).with_g0(Box::new(Unbound));
    let mut a = ask("g2.fact:e1", Role::Verifier, "check this");
    a.schema = Some(json!({"type": "object", "properties": {"ok": {"type": "boolean"}}}));
    r.call(&a, &Context::default()).unwrap();
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

fn after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

// spec: FS-MODEL-10
#[test]
fn fs_model_10_fake_claude_sees_no_key_and_no_tools() {
    let dir = tempdir().unwrap();
    fake_claude(dir.path(), &claude_answer("m-small", &json!({"ok": true})));
    // The engine runs with a key, an auth token and the marks of an enclosing session.
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "child_call_through_fake_claude",
            "--test-threads",
            "1",
        ])
        .env(CHILD, dir.path())
        .env("ANTHROPIC_API_KEY", "sk-ant-test-key-never-sent")
        .env("ANTHROPIC_AUTH_TOKEN", "token-never-sent")
        .env("CLAUDECODE", "1")
        .env("CLAUDE_CODE_ENTRYPOINT", "cli")
        .status()
        .unwrap();
    assert!(status.success());
    let env = std::fs::read_to_string(dir.path().join("bin/env")).unwrap();
    for name in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "CLAUDECODE=",
        "CLAUDE_CODE_",
    ] {
        assert!(!env.contains(name), "{name} reached the command");
    }
    let args = lines(&dir.path().join("bin/args"));
    assert_eq!(after(&args, "--tools"), Some(""));
    assert_eq!(after(&args, "--mcp-config"), Some(r#"{"mcpServers":{}}"#));
    assert!(args.iter().any(|a| a == "--strict-mcp-config"));
    assert_eq!(after(&args, "--setting-sources"), Some(""));
    assert!(args.iter().any(|a| a == "--disable-slash-commands"));
    assert!(args.iter().any(|a| a == "--no-session-persistence"));
    assert_eq!(after(&args, "--model"), Some("m-small"));
    assert_eq!(after(&args, "--effort"), Some("low"));
    let schema: Value = serde_json::from_str(after(&args, "--json-schema").unwrap()).unwrap();
    assert_eq!(schema["properties"]["ok"]["type"], "boolean");
    assert!(
        std::fs::read_to_string(dir.path().join("bin/stdin"))
            .unwrap()
            .contains("check this")
    );
}

// spec: FS-MODEL-10
#[test]
fn fs_model_10_usage_limit_pauses() {
    let dir = tempdir().unwrap();
    let script = fake_claude(
        dir.path(),
        &json!({"type": "result", "subtype": "error", "is_error": true, "result": "Claude AI usage limit reached"}),
    );
    let c = config(&format!("{BASE}limits: {{providerRetries: 1}}\n"));
    let providers = sub_providers(&script, &c);
    let r = runner(c, providers, dir.path()).with_g0(Box::new(Unbound));
    let stop = r
        .call(&ask("g2.fact:e1", Role::Verifier, "x"), &Context::default())
        .unwrap_err();
    assert_eq!((stop.kind, stop.exit()), (StopKind::ProviderUnavailable, 4));
    assert_eq!(lines(&dir.path().join("bin/starts")).len(), 2);
}

// spec: FS-MODEL-10
#[test]
fn fs_model_10_other_error_fails_with_its_words() {
    let dir = tempdir().unwrap();
    let script = fake_claude(
        dir.path(),
        &json!({"type": "result", "subtype": "error", "is_error": true, "result": "unknown option --frobnicate"}),
    );
    let c = config(BASE);
    let providers = sub_providers(&script, &c);
    let r = runner(c, providers, dir.path()).with_g0(Box::new(Unbound));
    let stop = r
        .call(&ask("g2.fact:e1", Role::Verifier, "x"), &Context::default())
        .unwrap_err();
    assert_eq!((stop.kind, stop.exit()), (StopKind::ProviderFailed, 1));
    assert!(stop.diagnostic.params["message"].contains("frobnicate"));
}

// spec: FS-MODEL-10
#[test]
fn fs_model_10_pinned_model_among_helpers() {
    let dir = tempdir().unwrap();
    let mut answer = claude_answer("m-small", &json!("ok"));
    answer["modelUsage"] =
        json!({"helper-model": {"inputTokens": 3}, "m-small": {"inputTokens": 100}});
    let script = fake_claude(dir.path(), &answer);
    let c = config(BASE);
    let providers = sub_providers(&script, &c);
    let r = runner(c, providers, dir.path()).with_g0(Box::new(Unbound));
    let a = r
        .call(&ask("g2.fact:e1", Role::Verifier, "x"), &Context::default())
        .unwrap();
    assert_eq!(a.answer.model.as_deref(), Some("m-small"));
    let e = &entries(dir.path())[0];
    assert_eq!(
        (e["answeredBy"].as_str(), e["notional"].as_bool()),
        (Some("m-small"), Some(true))
    );
}

fn http_config(kind: &str, extra: &str) -> sherpa_model::ModelConfig {
    let text = BASE
        .replace(
            "sub: {kind: claude-code}",
            &format!("sub: {{kind: claude-code}}\n  net: {{kind: {kind}{extra}}}"),
        )
        .replace("low: {provider: sub", "low: {provider: net");
    config(&format!("{text}limits: {{providerRetries: 1}}\n"))
}

fn http_providers(c: &sherpa_model::ModelConfig, url: &str, key: Option<&Path>) -> Providers {
    let mut settings = BTreeMap::new();
    settings.insert(
        "net".to_string(),
        ProviderSettings {
            base_url: Some(url.to_string()),
            credential: key.map(|p| format!("file:{}", p.display())),
            ..ProviderSettings::default()
        },
    );
    Providers::from_config(c, &settings).unwrap().0
}

// spec: FS-MODEL-11
#[test]
fn fs_model_11_cache_mark_does_not_change_key() {
    let base = Prompt {
        system: vec![
            SystemPart::new("stable rules"),
            SystemPart::new("the check"),
        ],
        messages: vec![sherpa_model::Message::user("x")],
        tools: vec![],
        schema: None,
        effort: sherpa_model::Effort::Low,
        max_tokens: 100,
    };
    let mut marked = base.clone();
    marked.system[0].cache_mark = true;
    let label = common::label("g2.fact:e1");
    assert_eq!(
        call_key("m", &label, base.hash()),
        call_key("m", &label, marked.hash())
    );
}

// spec: FS-MODEL-11
#[test]
fn fs_model_11_retry_after_is_honoured() {
    let dir = tempdir().unwrap();
    let key = dir.path().join("key");
    std::fs::write(&key, "sk-ant-mock-key\n").unwrap();
    let server = mock(vec![
        (
            429,
            vec![("retry-after", "2".to_string())],
            json!({"error": {"message": "slow down"}}),
        ),
        (200, vec![], common::anthropic_ok("m-small", "fine")),
    ]);
    let c = http_config("anthropic", "");
    let r = runner(
        c.clone(),
        http_providers(&c, &server.url, Some(&key)),
        dir.path(),
    )
    .with_g0(Box::new(Unbound));
    r.register_secret("sk-ant-mock-key");
    let a = r
        .call(&ask("g2.fact:e1", Role::Verifier, "x"), &Context::default())
        .unwrap();
    assert_eq!(a.answer.text, "fine");
    let e = entries(dir.path());
    let kinds: Vec<&str> = e.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["retry", "call"]);
    assert_eq!(e[0]["waitMs"], 2000);
    let received = server.received.lock().unwrap();
    assert_eq!(received.len(), 2);
    let r0 = &received[0];
    assert_eq!(r0.path, "/v1/messages");
    assert!(
        r0.headers
            .iter()
            .any(|(k, v)| k == "x-api-key" && v == "sk-ant-mock-key")
    );
    assert_eq!(r0.body["model"], "m-small");
    assert_eq!(r0.body["output_config"]["effort"], "low");
    let log = std::fs::read_to_string(dir.path().join("runs/R1.jsonl")).unwrap();
    assert!(!log.contains("sk-ant-mock-key"));
}

// spec: FS-MODEL-11
#[test]
fn fs_model_11_other_refusal_fails_scrubbed() {
    let dir = tempdir().unwrap();
    let key = dir.path().join("key");
    std::fs::write(&key, "sk-ant-mock-key").unwrap();
    let server = mock(vec![(
        400,
        vec![],
        json!({"error": {"message": "max_tokens is too large for key sk-ant-mock-key"}}),
    )]);
    let c = http_config("anthropic", "");
    let r = runner(
        c.clone(),
        http_providers(&c, &server.url, Some(&key)),
        dir.path(),
    )
    .with_g0(Box::new(Unbound));
    r.register_secret("sk-ant-mock-key");
    let stop = r
        .call(&ask("g2.fact:e1", Role::Verifier, "x"), &Context::default())
        .unwrap_err();
    assert_eq!((stop.kind, stop.exit()), (StopKind::ProviderFailed, 1));
    assert!(stop.diagnostic.params["message"].contains("max_tokens is too large"));
    assert!(!stop.diagnostic.params["message"].contains("sk-ant-mock-key"));
}

// spec: FS-MODEL-12
#[test]
fn fs_model_12_json_object_puts_schema_in_words() {
    let dir = tempdir().unwrap();
    let server = mock(vec![(
        200,
        vec![],
        common::openai_ok("m-small", r#"{"ok": true}"#),
    )]);
    let c = http_config("openai-compatible", ", structuredOutput: json_object");
    let r = runner(c.clone(), http_providers(&c, &server.url, None), dir.path())
        .with_g0(Box::new(Unbound));
    let mut a = ask("g2.fact:e1", Role::Verifier, "x");
    a.schema = Some(
        json!({"type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"]}),
    );
    let answered = r.call(&a, &Context::default()).unwrap();
    assert_eq!(answered.answer.output, Some(json!({"ok": true})));
    let received = server.received.lock().unwrap();
    let body = &received[0].body;
    // The base address holds the version path (`…/v1`), as such servers document it.
    assert_eq!(received[0].path, "/chat/completions");
    assert_eq!(body["response_format"], json!({"type": "json_object"}));
    let systems: Vec<&str> = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "system")
        .filter_map(|m| m["content"].as_str())
        .collect();
    assert!(
        systems.iter().any(|s| s.contains("\"required\":[\"ok\"]")),
        "{systems:?}"
    );
    assert!(body.get("reasoning_effort").is_none());
}

// spec: FS-MODEL-12
#[test]
fn fs_model_12_bad_answer_fails_validation() {
    let dir = tempdir().unwrap();
    let server = mock(vec![(
        200,
        vec![],
        common::openai_ok("m-small", r#"{"other": 1}"#),
    )]);
    let c = http_config("openai-compatible", "");
    let r = runner(c.clone(), http_providers(&c, &server.url, None), dir.path())
        .with_g0(Box::new(Unbound));
    let mut a = ask("g2.fact:e1", Role::Verifier, "x");
    a.schema = Some(json!({"type": "object", "required": ["ok"]}));
    let stop = r.call(&a, &Context::default()).unwrap_err();
    assert_eq!((stop.kind, stop.exit()), (StopKind::OutputInvalid, 1));
    assert_eq!(
        server.received.lock().unwrap()[0].body["response_format"]["type"],
        "json_schema"
    );
}

// spec: FS-MODEL-12
#[test]
fn fs_model_12_server_down_is_unavailable() {
    let dir = tempdir().unwrap();
    // A port nobody listens on.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let c = http_config("openai-compatible", "");
    let r =
        runner(c.clone(), http_providers(&c, &url, None), dir.path()).with_g0(Box::new(Unbound));
    let stop = r
        .call(&ask("g2.fact:e1", Role::Verifier, "x"), &Context::default())
        .unwrap_err();
    assert_eq!((stop.kind, stop.exit()), (StopKind::ProviderUnavailable, 4));
}

// spec: FS-MODEL-09
#[test]
fn fs_model_09_missing_credential_names_the_provider() {
    let c = http_config("anthropic", "");
    let err = Providers::from_config(&c, &BTreeMap::new()).err().unwrap();
    assert!(err.contains("net") && err.contains("credential"), "{err}");
}
