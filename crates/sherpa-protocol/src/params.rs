//! Parameters are named, typed and checked before anything runs (FS-PROTO-03), and none carries
//! key material (FS-PROTO-04).

use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};
use sherpa_base::RecordId;
use sherpa_base::record_id::{Kind as IdKind, MALFORMED};

use crate::catalogue;
use crate::outcome::Outcome;
use crate::table::{Method, Ty};

/// The checked parameters of one call.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Params(pub Map<String, Value>);

impl Params {
    /// The string `name`, when given.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name).and_then(Value::as_str)
    }

    /// The boolean `name`, false when not given.
    #[must_use]
    pub fn flag(&self, name: &str) -> bool {
        self.0.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    /// The count `name`, when given.
    #[must_use]
    pub fn count(&self, name: &str) -> Option<u64> {
        self.0.get(name).and_then(Value::as_u64)
    }

    /// The list `name`, empty when not given.
    #[must_use]
    pub fn list(&self, name: &str) -> Vec<String> {
        self.0
            .get(name)
            .and_then(Value::as_array)
            .map_or_default(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
    }

    /// The JSON value `name`, when given.
    #[must_use]
    pub fn json(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }

    /// The flow ID `name`, when given (checked already).
    #[must_use]
    pub fn flow_id(&self, name: &str) -> Option<RecordId> {
        self.text(name).and_then(|t| t.parse().ok())
    }
}

fn bad(name: &str, why: &str) -> Outcome {
    Outcome::rule(&catalogue::PARAMS)
        .with("param", name)
        .with("why", why)
}

/// Checks `params` against `method` (FS-PROTO-03, FS-PROTO-04): an object of named members, each
/// declared and of its type, every required one given, no key material anywhere.
///
/// # Errors
///
/// The outcome refusing the call: `rpc/params`, `id/malformed` or `rpc/key-material` (exit 2).
pub fn check(method: &Method, params: Option<&Value>) -> Result<Params, Box<Outcome>> {
    let given = match params {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(m)) => m.clone(),
        Some(_) => return Err(Box::new(bad("params", "positional parameters are refused"))),
    };
    if let Some(found) = key_material(&Value::Object(given.clone())) {
        return Err(Box::new(
            Outcome::rule(&catalogue::KEY_MATERIAL).with("param", found),
        ));
    }
    let declared = method.params();
    for name in given.keys() {
        if !declared.iter().any(|p| p.name == name) {
            return Err(Box::new(bad(name, "unknown parameter")));
        }
    }
    for p in &declared {
        let Some(value) = given.get(p.name) else {
            if p.required {
                return Err(Box::new(bad(p.name, "missing")));
            }
            continue;
        };
        typed(p.name, p.ty, value)?;
    }
    Ok(Params(given))
}

fn typed(name: &str, ty: Ty, value: &Value) -> Result<(), Box<Outcome>> {
    let ok = match ty {
        Ty::Text | Ty::Path | Ty::KeyPath => value.is_string(),
        Ty::FlowId => {
            let Some(text) = value.as_str() else {
                return Err(Box::new(bad(name, "not a string")));
            };
            if RecordId::parse_as(text, IdKind::Flow).is_err() {
                return Err(Box::new(
                    Outcome::failed(2, MALFORMED.as_str())
                        .with("param", name)
                        .with("id", text),
                ));
            }
            true
        }
        Ty::Hash => value
            .as_str()
            .is_some_and(|t| t.parse::<sherpa_base::Hash>().is_ok()),
        Ty::Bool => value.is_boolean(),
        Ty::Count => value.is_u64(),
        Ty::List => value
            .as_array()
            .is_some_and(|a| a.iter().all(Value::is_string)),
        Ty::OneOf(values) => value.as_str().is_some_and(|v| values.contains(&v)),
        Ty::Json => !value.is_null(),
    };
    if ok {
        Ok(())
    } else {
        Err(Box::new(bad(name, &format!("expected {}", ty.name()))))
    }
}

/// Whether `text` holds key material: a key's armour, `PRIVATE KEY`, or a public key line.
#[must_use]
pub fn is_key_material(text: &str) -> bool {
    const MARKS: &[&str] = &[
        "PRIVATE KEY",
        "-----BEGIN ",
        "ssh-ed25519 AAAA",
        "ssh-rsa AAAA",
        "ecdsa-sha2-nistp256 AAAA",
        "sk-ssh-ed25519@openssh.com AAAA",
    ];
    MARKS.iter().any(|m| text.contains(m))
}

/// The name of the first member holding key material, at any depth, or a `key` with a line
/// break.
fn key_material(value: &Value) -> Option<String> {
    match value {
        Value::Object(m) => m.iter().find_map(|(k, v)| {
            if k == "key" && v.as_str().is_some_and(|s| s.contains('\n')) {
                return Some(k.clone());
            }
            if v.as_str().is_some_and(is_key_material) {
                return Some(k.clone());
            }
            key_material(v)
        }),
        Value::Array(a) => a.iter().find_map(key_material),
        Value::String(s) if is_key_material(s) => Some(String::new()),
        _ => None,
    }
}

/// The absolute path of `rel` under `root` (FS-PROTO-03): refused when it is absolute or leaves
/// the root after resolving `..` and links.
///
/// # Errors
///
/// `path/outside-root` (exit 2).
pub fn inside(root: &Path, rel: &str) -> Result<PathBuf, Box<Outcome>> {
    let refuse = || Box::new(Outcome::rule(&catalogue::OUTSIDE_ROOT).with("path", rel));
    let given = Path::new(rel);
    if given.is_absolute() {
        return Err(refuse());
    }
    let mut parts: Vec<&std::ffi::OsStr> = Vec::new();
    for c in given.components() {
        match c {
            Component::Normal(p) => parts.push(p),
            Component::CurDir => {}
            Component::ParentDir => {
                if parts.pop().is_none() {
                    return Err(refuse());
                }
            }
            Component::RootDir | Component::Prefix(_) => return Err(refuse()),
        }
    }
    let joined: PathBuf = parts.iter().fold(root.to_path_buf(), |p, c| p.join(c));
    // Links: the deepest existing ancestor must resolve under the root.
    let real_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut probe = joined.clone();
    loop {
        if let Ok(real) = probe.canonicalize() {
            if !real.starts_with(&real_root) {
                return Err(refuse());
            }
            break;
        }
        if !probe.pop() {
            break;
        }
    }
    Ok(joined)
}
