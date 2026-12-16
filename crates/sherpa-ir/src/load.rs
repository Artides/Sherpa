//! Loading one IR file: read, check the format, validate against its kind's schema, deserialize
//! (FS-IR-01…07). Every stage returns located diagnostics; a file with any error is left out.

use std::sync::OnceLock;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_text::Node;

use crate::model::{IrFile, Kind};
use crate::schema;

/// A file whose `sherpa` is not `"1.0"`.
pub const FORMAT: RuleId = RuleId::new("ir/format");
/// The only format this engine reads.
pub const FORMAT_VERSION: &str = "1.0";

/// What loading one file gave.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// The file, when it read, validated and deserialized with no error.
    pub file: Option<IrFile>,
    /// The tree read, for locating later diagnostics; `None` when the text did not read.
    pub tree: Option<Node>,
    /// What was found, in the order found.
    pub diagnostics: Vec<Diagnostic>,
}

/// Loads the text of an IR file; `path` is put on the diagnostics.
#[must_use]
pub fn load(text: &str, path: &str) -> Loaded {
    let source = sherpa_text::read(text, path);
    let mut diagnostics: Vec<Diagnostic> = source.diagnostics.into_iter().map(yaml_rule).collect();
    let Some(tree) = source.root else {
        if diagnostics.is_empty() {
            diagnostics.push(
                Diagnostic::error(RuleId::new("ir/yaml/syntax"))
                    .at(path, None)
                    .with("reason", "empty file"),
            );
        }
        return Loaded {
            file: None,
            tree: None,
            diagnostics,
        };
    };
    if !diagnostics.is_empty() {
        return Loaded {
            file: None,
            tree: Some(tree),
            diagnostics,
        };
    }
    let data = tree.to_json();
    let locate = |pointer: &str| tree.at_pointer(pointer).map(|n| n.span);
    match data.get("sherpa") {
        Some(Value::String(v)) if v == FORMAT_VERSION => {}
        other => {
            let found = other.map_or_else(|| "missing".to_owned(), ToString::to_string);
            diagnostics.push(
                Diagnostic::error(FORMAT)
                    .at(path, locate("/sherpa"))
                    .pointer("/sherpa")
                    .with("found", found),
            );
            return Loaded {
                file: None,
                tree: Some(tree),
                diagnostics,
            };
        }
    }
    let kind = match data.get("kind").and_then(Value::as_str) {
        Some("domain") => Kind::Domain,
        Some("port") => Kind::Port,
        Some("feature") => Kind::Feature,
        Some("composition") => Kind::Composition,
        _ => {
            diagnostics.push(
                Diagnostic::error(RuleId::new("schema/enum"))
                    .at(path, locate("/kind"))
                    .pointer("/kind")
                    .with("allowed", "domain, port, feature, composition"),
            );
            return Loaded {
                file: None,
                tree: Some(tree),
                diagnostics,
            };
        }
    };
    for (pointer, keyword, params) in validate(kind, &data) {
        let span = locate(&pointer).or_else(|| tree.key_at_pointer(&pointer).map(|k| k.span));
        let mut d = Diagnostic::error(RuleId::owned(format!("schema/{keyword}")))
            .at(path, span)
            .pointer(pointer);
        for (k, v) in params {
            d = d.with(k, v);
        }
        diagnostics.push(d);
    }
    if !diagnostics.is_empty() {
        return Loaded {
            file: None,
            tree: Some(tree),
            diagnostics,
        };
    }
    match IrFile::from_json(kind, data) {
        Ok(file) => Loaded {
            file: Some(file),
            tree: Some(tree),
            diagnostics,
        },
        Err(e) => {
            // FS-IR-07 says this cannot happen; if it does, the file is still refused, located at its root.
            diagnostics.push(
                Diagnostic::error(RuleId::new("ir/deserialize"))
                    .at(path, Some(tree.span))
                    .with("reason", e.to_string()),
            );
            Loaded {
                file: None,
                tree: Some(tree),
                diagnostics,
            }
        }
    }
}

/// The IR's rule for a diagnostic of the strict YAML reader: `ir/yaml/…` (FS-IR-03).
#[must_use]
pub fn yaml_rule(mut d: Diagnostic) -> Diagnostic {
    let rule = match d.rule.as_str() {
        "yaml/duplicate-key" => "ir/yaml/duplicate-key",
        "yaml/anchor" | "yaml/alias" => "ir/yaml/anchor",
        "yaml/tag" => "ir/yaml/tag",
        "yaml/multiple-documents" => "ir/yaml/documents",
        _ => "ir/yaml/syntax",
    };
    d.rule = RuleId::new(rule);
    d
}

/// A schema failure: the instance's JSON Pointer, the keyword and its parameters.
pub type Failure = (String, String, Vec<(String, String)>);

fn validator(kind: Kind) -> Option<&'static jsonschema::Validator> {
    static VALIDATORS: OnceLock<Vec<Option<jsonschema::Validator>>> = OnceLock::new();
    let all = VALIDATORS.get_or_init(|| {
        [Kind::Domain, Kind::Port, Kind::Feature, Kind::Composition]
            .into_iter()
            .map(|k| jsonschema::validator_for(&schema::schema(k)).ok())
            .collect()
    });
    let index = match kind {
        Kind::Domain => 0,
        Kind::Port => 1,
        Kind::Feature => 2,
        Kind::Composition => 3,
    };
    all.get(index).and_then(Option::as_ref)
}

/// Validates `data` against the schema of `kind` (FS-IR-04). A failing externally tagged sum type
/// whose value has exactly one key that names a variant reports that variant's failures only.
#[must_use]
pub fn validate(kind: Kind, data: &Value) -> Vec<Failure> {
    let Some(validator) = validator(kind) else {
        return vec![(
            String::new(),
            "schema".into(),
            vec![("reason".into(), "the schema does not compile".into())],
        )];
    };
    validate_with(validator, data)
}

/// Validates `data` with `validator`, reporting failures as [`validate`] does.
#[must_use]
pub fn validate_with(validator: &jsonschema::Validator, data: &Value) -> Vec<Failure> {
    let mut out = Vec::new();
    for error in validator.iter_errors(data) {
        collect(&error, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn collect(error: &jsonschema::ValidationError<'_>, out: &mut Vec<Failure>) {
    use jsonschema::error::ValidationErrorKind as K;
    let pointer = error.instance_path().as_str().to_owned();
    match error.kind() {
        K::OneOfNotValid { context } | K::AnyOf { context } => {
            if let Some(branch) = tagged_branch(&pointer, error.instance(), context) {
                for e in branch {
                    collect(e, out);
                }
                return;
            }
            // A documented closed set is generated as `oneOf` of constants: it is an enum.
            let constants = !context.is_empty()
                && context.iter().all(|branch| {
                    branch
                        .iter()
                        .all(|e| matches!(e.kind(), K::Constant { .. }))
                });
            let keyword = if constants { "enum" } else { "oneOf" };
            out.push((pointer, keyword.into(), Vec::new()));
        }
        K::Required { property } => {
            let name = property
                .as_str()
                .map_or_else(|| property.to_string(), str::to_owned);
            out.push((pointer, "required".into(), vec![("property".into(), name)]));
        }
        K::AdditionalProperties { unexpected } => {
            for name in unexpected {
                let at = format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"));
                out.push((
                    at,
                    "additionalProperties".into(),
                    vec![("property".into(), name.clone())],
                ));
            }
        }
        other => out.push((pointer, other.keyword().to_owned(), Vec::new())),
    }
}

/// For a one-key map, the errors of the branch whose tag is that key: the branch that does not fail
/// on the key itself (its failures are all inside the value).
fn tagged_branch<'e>(
    pointer: &str,
    instance: &Value,
    context: &'e [Vec<jsonschema::ValidationError<'static>>],
) -> Option<&'e [jsonschema::ValidationError<'static>]> {
    let Value::Object(map) = instance else {
        return None;
    };
    if map.len() != 1 {
        return None;
    }
    let key = map.keys().next()?;
    let inside = format!("{pointer}/{key}");
    let mut matches = context.iter().filter(|errors| {
        !errors.is_empty()
            && errors
                .iter()
                .all(|e| e.instance_path().as_str().starts_with(&inside))
    });
    let branch = matches.next()?;
    matches.next().is_none().then_some(branch.as_slice())
}
