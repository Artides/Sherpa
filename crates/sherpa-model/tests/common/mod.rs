//! Helpers for the model tests: configurations, runners, a fake `claude` and a mock HTTP server.
//! Nothing here reaches a real model.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use sherpa_base::{FixedClock, Timestamp};
use sherpa_model::provider::ProviderSettings;
use sherpa_model::{
    Ask, CallCache, Label, Message, ModelConfig, Providers, Recording, Role, RunLog, Runner,
    SystemPart,
};

/// The base configuration: three tiers on the subscription, three priced models.
pub const BASE: &str = "
providers:
  sub: {kind: claude-code}
models:
  m-big: {inputPerMTok: 4, outputPerMTok: 20}
  m-mid: {inputPerMTok: 2, outputPerMTok: 10}
  m-small: {inputPerMTok: 1, outputPerMTok: 5}
tiers:
  top: {provider: sub, model: m-big, effort: high}
  balanced: {provider: sub, model: m-mid, effort: medium}
  low: {provider: sub, model: m-small, effort: low}
";

pub fn yaml(text: &str) -> Value {
    let source = sherpa_text::read(text, "config.yaml");
    assert!(source.is_clean(), "{:?}", source.diagnostics);
    source.root.map_or(Value::Null, |n| n.to_json())
}

/// Loads `text` as a configuration; gives it and the diagnostics' rules with their pointers.
pub fn load(text: &str) -> (Option<ModelConfig>, Vec<(String, String)>) {
    let (config, diags) = ModelConfig::load(&yaml(text), ".sherpa/config.yaml");
    let rules = diags
        .iter()
        .map(|d| (d.rule.to_string(), d.pointer.clone().unwrap_or_default()))
        .collect();
    (config, rules)
}

pub fn config(text: &str) -> ModelConfig {
    let (c, d) = load(text);
    c.unwrap_or_else(|| panic!("the configuration does not load: {d:?}"))
}

pub fn clock() -> Box<dyn sherpa_base::Clock + Send + Sync> {
    Box::new(FixedClock::new(
        "2026-12-17T10:00:00Z".parse::<Timestamp>().unwrap(),
    ))
}

/// A runner over `config` with `providers`, its cache and run log in `dir`.
pub fn runner(config: ModelConfig, providers: Providers, dir: &Path) -> Runner {
    Runner::new(
        config,
        providers,
        CallCache::new(dir.join("cache/calls")),
        RunLog::open(dir.join("runs/R1.jsonl"), "R1", clock()),
    )
    .with_capture(None)
}

pub fn recording(text: &str) -> Arc<Recording> {
    Arc::new(Recording::parse(text, "recording.yaml").unwrap())
}

pub fn every(p: Arc<Recording>) -> Providers {
    Providers::Every(p)
}

pub fn label(s: &str) -> Label {
    Label::parse(s).unwrap()
}

pub fn ask(l: &str, role: Role, text: &str) -> Ask {
    Ask {
        label: label(l),
        role,
        system: vec![SystemPart::new("You check things.")],
        messages: vec![Message::user(text)],
        tools: vec![],
        schema: None,
    }
}

pub fn entries(dir: &Path) -> Vec<serde_json::Map<String, Value>> {
    RunLog::entries(&dir.join("runs/R1.jsonl"))
}

pub fn kinds(dir: &Path) -> Vec<String> {
    entries(dir)
        .iter()
        .map(|e| e["kind"].as_str().unwrap().to_string())
        .collect()
}

/// A fake `claude` in `dir`: records its arguments, environment and input, then prints
/// `response.json` (or sleeps first when a `sleep` file holds seconds).
pub fn fake_claude(dir: &Path, response: &Value) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("response.json"), response.to_string()).unwrap();
    let script = bin.join("claude");
    let b = bin.display();
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho started >> '{b}/starts'\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{b}/args'\nenv > '{b}/env'\ncat > '{b}/stdin'\nif [ -f '{b}/sleep' ]; then sleep $(cat '{b}/sleep'); fi\ncat '{b}/response.json'\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    script
}

pub fn claude_answer(model: &str, output: &Value) -> Value {
    serde_json::json!({
        "type": "result", "subtype": "success", "is_error": false,
        "result": output.to_string(), "structured_output": output,
        "usage": {"input_tokens": 100, "output_tokens": 20},
        "modelUsage": {model: {"inputTokens": 100}},
    })
}

pub fn sub_providers(script: &Path, config: &ModelConfig) -> Providers {
    let mut settings = BTreeMap::new();
    settings.insert(
        "sub".to_string(),
        ProviderSettings {
            command: Some(script.to_path_buf()),
            ..ProviderSettings::default()
        },
    );
    Providers::from_config(config, &settings).unwrap().0
}

/// A request a mock server received.
#[derive(Clone, Debug)]
pub struct Received {
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

/// A mock HTTP server answering `responses` in turn (the last one repeats).
pub struct Mock {
    pub url: String,
    pub received: Arc<Mutex<Vec<Received>>>,
}

/// A mock reply: status, extra headers, body.
pub type Reply = (u16, Vec<(&'static str, String)>, Value);

pub fn mock(responses: Vec<Reply>) -> Mock {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&received);
    std::thread::spawn(move || {
        let mut n = 0;
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let path = line
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_string();
            let mut headers = Vec::new();
            let mut length = 0;
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                let h = h.trim_end();
                if h.is_empty() {
                    break;
                }
                if let Some((k, v)) = h.split_once(':') {
                    let (k, v) = (k.trim().to_lowercase(), v.trim().to_string());
                    if k == "content-length" {
                        length = v.parse().unwrap();
                    }
                    headers.push((k, v));
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            log.lock().unwrap().push(Received {
                path,
                headers,
                body: serde_json::from_slice(&body).unwrap_or(Value::Null),
            });
            let (status, extra, json) = responses[n.min(responses.len() - 1)].clone();
            n += 1;
            let text = json.to_string();
            let mut out = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n",
                text.len()
            );
            for (k, v) in extra {
                let _ = write!(out, "{k}: {v}\r\n");
            }
            out.push_str("\r\n");
            out.push_str(&text);
            let _ = stream.write_all(out.as_bytes());
        }
    });
    Mock { url, received }
}

pub fn anthropic_ok(model: &str, text: &str) -> Value {
    serde_json::json!({
        "model": model, "stop_reason": "end_turn",
        "content": [{"type": "text", "text": text}],
        "usage": {"input_tokens": 10, "output_tokens": 5},
    })
}

pub fn openai_ok(model: &str, text: &str) -> Value {
    serde_json::json!({
        "model": model,
        "choices": [{"message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 5},
    })
}
