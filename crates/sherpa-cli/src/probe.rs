//! The probe (S7-R0-06): one JSON request per line on stdin, one JSON answer per line, for the differential harness. The
//! verbs are those of `src/cli/probe.ts`, ported slice by slice; a verb not ported yet is answered as an unknown verb would be.
//! Deleted at the cutover.

use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn verb(name: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "json.canonical" => Ok(Value::String(sherpa_js::canonical_json(
            r.get("value").unwrap_or(&Value::Null),
        ))),
        "hash" => Ok(Value::String(match r.get("text") {
            Some(Value::String(t)) => sherpa_js::sha256(t.as_bytes()),
            _ => sherpa_js::hash_of(r.get("value").unwrap_or(&Value::Null)),
        })),
        "yaml.parse" => {
            let text = r.get("text").and_then(Value::as_str).unwrap_or_default();
            sherpa_yaml::document::SourceDocument::parse(text)
                .map(|d| json!({"data": d.data.to_json(), "diagnostics": d.diagnostics()}))
        }
        "tokens.estimate" => {
            let texts: Vec<&str> = r
                .get("texts")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            Ok(Value::from(sherpa_js::tokens_estimate(&texts)))
        }
        _ => return None,
    })
}

/// Answers one request line.
pub fn answer(line: &str) -> String {
    let request: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return json!({"id": null, "ok": false, "error": "the request is not valid JSON"})
                .to_string();
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let name = request
        .get("verb")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match verb(name, &request) {
        None => json!({"id": id, "ok": false, "error": format!("the probe has no verb {}", js_string(request.get("verb")))}).to_string(),
        Some(Ok(result)) => json!({"id": id, "ok": true, "result": result}).to_string(),
        Some(Err(error)) => json!({"id": id, "ok": false, "error": error}).to_string(),
    }
}

/// `String(x)` of a request's field, for the texts that quote it.
fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => sherpa_js::js_number(n.as_f64().unwrap_or(f64::NAN)),
        Some(other) => other.to_string(),
    }
}

/// Reads requests until stdin closes.
pub fn probe() -> u8 {
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let _ = writeln!(out, "{}", answer(&line));
    }
    0
}
