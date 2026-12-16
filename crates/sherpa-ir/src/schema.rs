//! The JSON Schemas of the four kinds, generated from the typed model (FS-IR-08).

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use serde_json::Value;

use crate::model::{CompositionBody, Doc, DomainBody, FeatureBody, Kind, PortBody};

/// The `$id` prefix of the IR schemas.
pub const ID_BASE: &str = "sherpa://schemas/ir/1.0/";

/// The schema of `kind`: draft 2020-12, every element map closed, `kind` fixed to the kind.
#[must_use]
pub fn schema(kind: Kind) -> Value {
    let generator = SchemaSettings::draft2020_12().into_generator();
    let schema: Schema = match kind {
        Kind::Domain => generator.into_root_schema_for::<Doc<DomainBody>>(),
        Kind::Port => generator.into_root_schema_for::<Doc<PortBody>>(),
        Kind::Feature => generator.into_root_schema_for::<Doc<FeatureBody>>(),
        Kind::Composition => generator.into_root_schema_for::<Doc<CompositionBody>>(),
    };
    let mut value = schema.to_value();
    close_objects(&mut value);
    no_null(&mut value);
    if let Value::Object(root) = &mut value {
        root.insert(
            "$id".into(),
            Value::String(format!("{ID_BASE}{}.schema.json", kind.name())),
        );
        root.insert(
            "title".into(),
            Value::String(format!("IR 1.0 {} file", kind.name())),
        );
        if let Some(Value::Object(props)) = root.get_mut("properties") {
            props.insert(
                "kind".into(),
                serde_json::json!({"const": kind.name(), "description": "The kind of the body."}),
            );
            props.insert("sherpa".into(), serde_json::json!({"type": "string", "description": "The format version, `\"1.0\"`."}));
        }
    }
    value
}

/// Every object schema that lists properties and says nothing about others gets
/// `additionalProperties: false` (FS-IR-08: every element map is closed). Maps keyed by data (`with`,
/// `assign`, `implementations`, annotation values) have no `properties` and stay open.
fn close_objects(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if map.contains_key("properties") && !map.contains_key("additionalProperties") {
                map.insert("additionalProperties".into(), Value::Bool(false));
            }
            for (key, child) in map.iter_mut() {
                // Profile annotations and marks are validated by their own schemas.
                if key == "profiles" || key == "marks" || key == "bindings" {
                    continue;
                }
                close_objects(child);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(close_objects),
        _ => {}
    }
}

/// An optional key may be absent but is never `null`: the engine never writes one, and a `null`
/// would satisfy a `required` that a variant rule relies on (FS-IR-07). Strips the `null` that
/// schemars adds to every `Option`.
fn no_null(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::Array(types)) = map.get_mut("type") {
                types.retain(|t| t != "null");
                if let [only] = types.as_slice() {
                    let only = only.clone();
                    map.insert("type".into(), only);
                }
            }
            for key in ["anyOf", "oneOf"] {
                if let Some(Value::Array(branches)) = map.get_mut(key) {
                    branches.retain(|b| b.get("type").and_then(Value::as_str) != Some("null"));
                    if let [only] = branches.as_slice() {
                        let only = only.clone();
                        map.remove(key);
                        if let Value::Object(inner) = only {
                            for (k, v) in inner {
                                map.entry(k).or_insert(v);
                            }
                        }
                    }
                }
            }
            if let Some(Value::Array(options)) = map.get_mut("enum") {
                options.retain(|o| !o.is_null());
            }
            for (key, child) in map.iter_mut() {
                if key == "profiles" || key == "marks" || key == "bindings" {
                    continue;
                }
                no_null(child);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(no_null),
        _ => {}
    }
}

/// The draft 2020-12 schema of `T` with every object closed and no `null`, as the IR's own schemas
/// are made (FS-IR-08): for other typed files the engine reads strictly, such as pack manifests.
#[must_use]
pub fn closed_schema<T: JsonSchema>() -> Value {
    let mut value = SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    close_objects(&mut value);
    no_null(&mut value);
    value
}

/// The schema of a type alone, for tests.
#[must_use]
pub fn schema_of<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

/// The field reference of the four kinds, in Markdown, generated from their schemas (FS-IR-08).
#[must_use]
pub fn reference() -> String {
    let sections: Vec<(String, Value)> =
        [Kind::Domain, Kind::Port, Kind::Feature, Kind::Composition]
            .into_iter()
            .map(|kind| (format!("{} file", kind.name()), schema(kind)))
            .collect();
    reference_of(
        "# IR 1.0 field reference\n\nGenerated from the engine's typed model by `SHERPA_BLESS=1 cargo test -p sherpa-ir --test schemas`. Do not edit.\n",
        &sections,
    )
}

/// A Markdown reference of `sections` (a title and a generated schema each): one table per section,
/// then every definition they use, after the text `intro`.
#[must_use]
pub fn reference_of(intro: &str, sections: &[(String, Value)]) -> String {
    use std::collections::BTreeMap;
    use std::fmt::Write as _;

    let mut out = String::from(intro);
    let mut defs: BTreeMap<String, Value> = BTreeMap::new();
    for (title, schema) in sections {
        let _ = write!(out, "\n## {title}\n\n");
        table(&mut out, schema);
        if let Some(Value::Object(d)) = schema.get("$defs") {
            for (name, def) in d {
                defs.entry(name.clone()).or_insert_with(|| def.clone());
            }
        }
    }
    out.push_str("\n## Definitions\n");
    for (name, def) in &defs {
        let _ = write!(out, "\n### {name}\n\n");
        if let Some(text) = def.get("description").and_then(Value::as_str) {
            let _ = write!(out, "{}\n\n", text.replace('\n', " "));
        }
        if def.get("properties").is_some() {
            table(&mut out, def);
        } else if let Some(Value::Array(variants)) = def.get("oneOf").or_else(|| def.get("anyOf")) {
            for v in variants {
                let tag = v
                    .get("required")
                    .and_then(|r| r.get(0))
                    .and_then(Value::as_str)
                    .or_else(|| v.get("const").and_then(Value::as_str))
                    .or_else(|| v.get("enum").and_then(|e| e.get(0)).and_then(Value::as_str))
                    .unwrap_or("…");
                let text = v
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .replace('\n', " ");
                let _ = writeln!(out, "- `{tag}`: {text}");
            }
        } else if let Some(Value::Array(values)) = def.get("enum") {
            let names: Vec<String> = values
                .iter()
                .filter_map(Value::as_str)
                .map(|v| format!("`{v}`"))
                .collect();
            let _ = writeln!(out, "One of {}.", names.join(", "));
        } else if let Some(t) = def.get("type").and_then(Value::as_str) {
            let _ = writeln!(out, "A {t}.");
        }
    }
    out
}

fn table(out: &mut String, schema: &Value) {
    use std::fmt::Write as _;

    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |r| r.iter().filter_map(Value::as_str).collect());
    out.push_str("| Key | Required | Type | Meaning |\n|---|---|---|---|\n");
    if let Some(Value::Object(props)) = schema.get("properties") {
        for (key, prop) in props {
            let text = prop
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .replace('\n', " ")
                .replace('|', "\\|");
            let yes = if required.contains(&key.as_str()) {
                "yes"
            } else {
                ""
            };
            let _ = writeln!(out, "| `{key}` | {yes} | {} | {text} |", type_of(prop));
        }
    }
}

fn type_of(prop: &Value) -> String {
    if let Some(r) = prop.get("$ref").and_then(Value::as_str) {
        return r.rsplit('/').next().unwrap_or(r).to_owned();
    }
    if let Some(Value::Array(all)) = prop
        .get("allOf")
        .or_else(|| prop.get("anyOf"))
        .or_else(|| prop.get("oneOf"))
    {
        let parts: Vec<String> = all.iter().map(type_of).filter(|t| t != "null").collect();
        return parts.join(" or ");
    }
    if let Some(c) = prop.get("const") {
        return format!("`{c}`");
    }
    match prop.get("type") {
        Some(Value::String(t)) if t == "array" => {
            format!(
                "list of {}",
                prop.get("items").map_or_else(|| "any".to_owned(), type_of)
            )
        }
        Some(Value::String(t)) if t == "object" => match prop.get("additionalProperties") {
            Some(v @ Value::Object(_)) => format!("map of {}", type_of(v)),
            _ => "map".to_owned(),
        },
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(ts)) => ts
            .iter()
            .filter_map(Value::as_str)
            .filter(|t| *t != "null")
            .collect::<Vec<_>>()
            .join(" or "),
        _ => "any".to_owned(),
    }
}
