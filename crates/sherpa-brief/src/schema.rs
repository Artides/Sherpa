//! The JSON Schemas of the records, generated from their types as the IR's are (FS-BRIEF-03,
//! [02-ir.md] FS-IR-08): draft 2020-12, every object closed, no `null`.

use std::sync::OnceLock;

use serde_json::{Map, Value, json};

use crate::model::{Brief, Conventions, DecisionLog, Link};

/// The `$id` prefix of these schemas.
pub const ID_BASE: &str = "sherpa://schemas/brief/1.0/";

/// The records that have a schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Record {
    /// `<brief>.brief.yaml`.
    Brief,
    /// `<brief>.<n>.<kind>.yaml`.
    Link,
    /// `.sherpa/decisions/<brief>.yaml`.
    Decisions,
    /// `.sherpa/conventions.yaml`.
    Conventions,
}

impl Record {
    /// Every record with a schema.
    pub const ALL: [Self; 4] = [Self::Brief, Self::Link, Self::Decisions, Self::Conventions];

    /// The record's name, as `record:` writes it and as its schema file is named.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Brief => "brief",
            Self::Link => "link",
            Self::Decisions => "decisions",
            Self::Conventions => "conventions",
        }
    }
}

/// The schema of `record`.
#[must_use]
pub fn schema(record: Record) -> Value {
    let mut value = match record {
        Record::Brief => sherpa_ir::schema::closed_schema::<Brief>(),
        Record::Link => sherpa_ir::schema::closed_schema::<Link>(),
        Record::Decisions => sherpa_ir::schema::closed_schema::<DecisionLog>(),
        Record::Conventions => sherpa_ir::schema::closed_schema::<Conventions>(),
    };
    if let Value::Object(root) = &mut value {
        root.insert(
            "$id".into(),
            Value::String(format!("{ID_BASE}{}.schema.json", record.name())),
        );
        root.insert(
            "title".into(),
            Value::String(format!("Brief 1.0 {} record", record.name())),
        );
        if let Some(Value::Object(defs)) = root.get_mut("$defs") {
            turn_by_kind(defs);
            topic_keys(defs);
        }
    }
    value
}

/// A cached validator of `record`'s schema.
#[must_use]
pub fn validator(record: Record) -> Option<&'static jsonschema::Validator> {
    static VALIDATORS: OnceLock<Vec<Option<jsonschema::Validator>>> = OnceLock::new();
    let all = VALIDATORS.get_or_init(|| {
        Record::ALL
            .into_iter()
            .map(|r| jsonschema::validator_for(&schema(r)).ok())
            .collect()
    });
    let index = Record::ALL.iter().position(|r| *r == record)?;
    all.get(index).and_then(Option::as_ref)
}

/// A turn's fields depend on its kind (FS-BRIEF-02): the generated `oneOf` of the flattened kinds
/// becomes one `if kind = … then <exactly that kind's fields>` per kind, so a failure is reported
/// inside the kind (a missing `author`, an unknown key) rather than as a failed `oneOf`. A question
/// holds `topic` or `about`, not both.
fn turn_by_kind(defs: &mut Map<String, Value>) {
    let Some(Value::Object(turn)) = defs.get("Turn").cloned() else {
        return;
    };
    let shared = turn.get("properties").cloned().unwrap_or_else(|| json!({}));
    let Some(Value::Array(branches)) = turn.get("oneOf") else {
        return;
    };
    let mut kinds = Vec::new();
    let mut cases = Vec::new();
    let mut used = Vec::new();
    for branch in branches {
        let Some(kind) = branch.pointer("/properties/kind/const").cloned() else {
            continue;
        };
        let Some(name) = branch
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|r| r.strip_prefix("#/$defs/"))
        else {
            continue;
        };
        let Some(Value::Object(fields)) = defs.get(name).cloned() else {
            continue;
        };
        used.push(name.to_owned());
        let mut properties = shared.as_object().cloned().unwrap_or_default();
        properties.insert("kind".into(), json!({"const": kind.clone()}));
        if let Some(Value::Object(own)) = fields.get("properties") {
            properties.extend(own.clone());
        }
        let mut required = vec![json!("n"), json!("by"), json!("kind")];
        if let Some(Value::Array(own)) = fields.get("required") {
            required.extend(own.iter().cloned());
        }
        let mut then = json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        });
        if kind == "question"
            && let Value::Object(t) = &mut then
        {
            t.insert(
                "oneOf".into(),
                json!([{"required": ["topic"]}, {"required": ["about"]}]),
            );
        }
        if let Some(text) = branch.get("description")
            && let Value::Object(t) = &mut then
        {
            t.insert("description".into(), text.clone());
        }
        cases.push(json!({
            "if": {"properties": {"kind": {"const": kind.clone()}}, "required": ["kind"]},
            "then": then,
        }));
        kinds.push(kind);
    }
    let mut properties = shared.as_object().cloned().unwrap_or_default();
    properties.insert(
        "kind".into(),
        json!({"enum": kinds, "description": "The turn's kind."}),
    );
    let rewritten = json!({
        "type": "object",
        "description": turn.get("description").cloned().unwrap_or(Value::Null),
        "properties": properties,
        "required": ["n", "by", "kind"],
        "allOf": cases,
    });
    defs.insert("Turn".into(), rewritten);
    for name in used {
        defs.remove(&name);
    }
}

/// The keys of a `settled` map are topics.
fn topic_keys(defs: &mut Map<String, Value>) {
    fn walk(value: &mut Value) {
        match value {
            Value::Object(map) => {
                if let Some(Value::Object(settled)) = map.get_mut("settled") {
                    settled.insert("propertyNames".into(), json!({"$ref": "#/$defs/Topic"}));
                }
                map.values_mut().for_each(walk);
            }
            Value::Array(items) => items.iter_mut().for_each(walk),
            _ => {}
        }
    }
    defs.values_mut().for_each(walk);
}
