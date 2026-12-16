//! The hashes of an IR file (FS-IR-10): data, content and interface, each purpose-tagged canonical JSON.

use serde::Serialize;
use serde_json::Value;
use sherpa_base::{CanonicalError, Hash, Hashed, hash_of};

#[derive(Serialize)]
#[serde(transparent)]
struct Data<'a>(&'a Value);

impl Hashed for Data<'_> {
    const PURPOSE: &'static str = "ir-data/1";
}

#[derive(Serialize)]
#[serde(transparent)]
struct Content<'a>(&'a Value);

impl Hashed for Content<'_> {
    const PURPOSE: &'static str = "ir-content/1";
}

#[derive(Serialize)]
#[serde(transparent)]
struct Interface<'a>(&'a Value);

impl Hashed for Interface<'_> {
    const PURPOSE: &'static str = "ir-interface/1";
}

/// The hash of a file's whole data.
///
/// # Errors
///
/// When the data has no canonical form (an unsafe integer).
pub fn data_hash(data: &Value) -> Result<Hash, CanonicalError> {
    hash_of(&Data(data))
}

/// The hash of a file's data without `status` and `frozen`: equal for a draft and its freeze.
///
/// # Errors
///
/// When the data has no canonical form.
pub fn content_hash(data: &Value) -> Result<Hash, CanonicalError> {
    let mut content = data.clone();
    if let Value::Object(map) = &mut content {
        map.remove("status");
        map.remove("frozen");
    }
    hash_of(&Content(&content))
}

/// The hash of the interfaces of named elements, given as `[id, interface]` pairs in ID order.
///
/// # Errors
///
/// When the interfaces have no canonical form.
pub fn interface_hash(interfaces: &Value) -> Result<Hash, CanonicalError> {
    hash_of(&Interface(interfaces))
}

/// An element's interface: its data without prose (`title`, `description`, `rationale`) and without
/// `origin` and `annotations`, at every depth. Two versions with equal interfaces behave the same for a
/// dependent.
#[must_use]
pub fn interface_of(element: &Value) -> Value {
    match element {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| {
                    !matches!(
                        k.as_str(),
                        "title" | "description" | "rationale" | "origin" | "annotations"
                    )
                })
                .map(|(k, v)| (k.clone(), interface_of(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(interface_of).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // spec: FS-IR-10
    #[test]
    fn fs_ir_10_freeze_keeps_the_content_hash() {
        let draft = json!({"id": "a", "version": "0.1.0", "status": "draft", "title": "A"});
        let frozen = json!({"id": "a", "version": "0.1.0", "status": "frozen", "title": "A",
            "frozen": {"hash": "sha256:00", "act": "A-1", "at": "2027-01-01T00:00:00.000Z"}});
        assert_eq!(
            content_hash(&draft).unwrap(),
            content_hash(&frozen).unwrap()
        );
        assert_ne!(data_hash(&draft).unwrap(), data_hash(&frozen).unwrap());
        assert_ne!(data_hash(&draft).unwrap(), content_hash(&draft).unwrap());
    }

    #[test]
    fn interface_drops_prose() {
        let a = json!({"id": "Loan", "title": "Loan", "fields": [{"id": "x", "description": "d", "type": "int"}]});
        let b = json!({"id": "Loan", "title": "A loan", "fields": [{"id": "x", "description": "other", "type": "int"}]});
        assert_eq!(interface_of(&a), interface_of(&b));
    }
}
