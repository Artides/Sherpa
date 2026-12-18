//! `file.read` and `file.provenance` (FS-PROTO-36, Q-PROTO-11).

use base64::Engine as _;
use serde_json::{Value, json};

use super::Host;
use crate::catalogue;
use crate::outcome::Outcome;
use crate::params::{Params, inside};

/// The largest file `file.read` serves.
pub const MAX_FILE: u64 = 8 * 1024 * 1024;

/// The project paths `file.read` never serves.
const FORBIDDEN: &[&str] = &[".git", ".sherpa/cache", ".sherpa/run"];

fn forbidden(rel: &std::path::Path) -> bool {
    FORBIDDEN.iter().any(|f| rel.starts_with(f))
}

/// `file.read`: a file of the project, text as text, other bytes in base64, with its version.
pub fn read(host: &dyn Host, params: &Params) -> Outcome {
    let Some(rel) = params.text("path") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    let path = match inside(host.root(), rel) {
        Ok(p) => p,
        Err(o) => return *o,
    };
    let relative = path.strip_prefix(host.root()).unwrap_or(&path);
    let in_home = host
        .home()
        .and_then(|h| h.canonicalize().ok())
        .zip(path.canonicalize().ok())
        .is_some_and(|(h, p)| p.starts_with(h));
    if forbidden(relative) || in_home {
        return Outcome::rule(&catalogue::FORBIDDEN).with("path", rel);
    }
    let Ok(meta) = std::fs::metadata(&path) else {
        return Outcome::failed(2, "file/unknown").with("path", rel);
    };
    if meta.len() > MAX_FILE {
        return Outcome::rule(&catalogue::TOO_LARGE).with("path", rel);
    }
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => return Outcome::failed(1, "file/unreadable").with("why", e.to_string()),
    };
    let version = super::reads::version_of(&bytes);
    let content = match String::from_utf8(bytes) {
        Ok(text) => json!({"text": text}),
        Err(e) => json!({"base64": base64::engine::general_purpose::STANDARD.encode(e.as_bytes())}),
    };
    let mut out = json!({"path": rel, "version": version});
    if let (Value::Object(o), Value::Object(c)) = (&mut out, content) {
        o.extend(c);
    }
    Outcome::ok(out)
}

/// `file.provenance`: the generation lock's entry of a file under `generated/<target>/`.
pub fn provenance(host: &dyn Host, params: &Params) -> Outcome {
    let Some(rel) = params.text("path") else {
        return Outcome::rule(&catalogue::PARAMS);
    };
    if let Err(o) = inside(host.root(), rel) {
        return *o;
    }
    let mut parts = rel.trim_start_matches("./").splitn(3, '/');
    let (Some("generated"), Some(target), Some(file)) = (parts.next(), parts.next(), parts.next())
    else {
        return Outcome::ok(json!({"path": rel, "provenance": "unknown"}));
    };
    let lock = host.root().join(format!(".sherpa/locks/{target}.json"));
    let entry = std::fs::read(&lock)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| find_entry(&v, file));
    let Some(mut entry) = entry else {
        return Outcome::ok(json!({"path": rel, "target": target, "provenance": "unknown"}));
    };
    // FS-PROTO-36: the entry's element (the unit ID's last part, when it names one) and the
    // unit's state against the plan (FS-GEN-16), when the host can plan.
    if let Value::Object(o) = &mut entry {
        let element = o
            .get("unit")
            .and_then(Value::as_str)
            .and_then(|u| u.splitn(3, '/').nth(2))
            .map(str::to_owned);
        if let Some(e) = element {
            o.insert("element".to_owned(), json!(e));
        }
        if let Some(state) = super::generation::unit_state(host, target, file) {
            o.insert("state".to_owned(), json!(state));
        }
    }
    Outcome::ok(json!({"path": rel, "target": target, "provenance": entry}))
}

/// The lock's entry for `file`, wherever the lock lists files.
fn find_entry(lock: &Value, file: &str) -> Option<Value> {
    match lock {
        Value::Object(o) => {
            if let Some(Value::Object(files)) = o.get("files")
                && let Some(e) = files.get(file)
            {
                return Some(e.clone());
            }
            if o.get("path").and_then(Value::as_str) == Some(file) {
                return Some(lock.clone());
            }
            o.values().find_map(|v| find_entry(v, file))
        }
        Value::Array(a) => a.iter().find_map(|v| find_entry(v, file)),
        _ => None,
    }
}
