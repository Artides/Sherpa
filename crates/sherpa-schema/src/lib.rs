//! JSON Schema as the TypeScript engine checks it (S7-R2, 0202): ajv 8 with the engine's options, for the keywords
//! sherpa's schemas use (`ajv`), and the engine's diagnostics over it (`src/core/ir/validate.ts`, `schemaText` in
//! `src/core/messages.ts`, `rangeAt` in `src/core/ir/document.ts`).

pub mod ajv;

pub use ajv::{Ajv, Params, SchemaError};
use serde_json::{Value, json};
use sherpa_yaml::compose::{Kind, Node};
use sherpa_yaml::document::SourceDocument;
use sherpa_yaml::scalars::Value as Scalar;

/// `JSON.stringify` of a schema value: JavaScript's numbers, object keys in JavaScript's order.
pub fn js_stringify(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() {
                sherpa_js::js_number(x)
            } else {
                "null".into()
            }
        }
        Value::String(s) => js_string(s),
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(js_stringify).collect::<Vec<_>>().join(",")
        ),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().filter(|k| sherpa_js::is_index(k)).collect();
            keys.sort_by_key(|k| k.parse::<u64>().unwrap_or(0));
            keys.extend(o.keys().filter(|k| !sherpa_js::is_index(k)));
            format!(
                "{{{}}}",
                keys.iter()
                    .map(|k| format!("{}:{}", js_string(k), js_stringify(&o[k.as_str()])))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
    }
}

fn js_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `String(x)` of a schema number.
fn js_value_string(v: &Value) -> String {
    match v {
        Value::Number(n) => sherpa_js::js_number(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        other => js_stringify(other),
    }
}

fn plural(n: &Value, word: &str) -> String {
    let one = n.as_f64() == Some(1.0);
    format!(
        "{} {word}{}",
        js_value_string(n),
        if one { "" } else { "s" }
    )
}

fn article(t: &str) -> String {
    if t.starts_with(['a', 'e', 'i', 'o', 'u']) {
        format!("an {t}")
    } else {
        format!("a {t}")
    }
}

/// `schemaText`: the engine's text for an error, `where` being its place (`root` at the top).
pub fn schema_text(e: &SchemaError, root: &str) -> String {
    let w = if e.instance_path.is_empty() {
        root.to_string()
    } else {
        e.instance_path.clone()
    };
    let limit = match &e.params {
        Params::Limit(l) => l.clone(),
        _ => Value::Null,
    };
    match (e.keyword, &e.params) {
        ("required", Params::Missing(p)) => format!(r#"{w} lacks the property "{p}""#),
        ("unevaluatedProperties", Params::Unevaluated(p))
        | ("additionalProperties", Params::Additional(p)) => {
            format!(r#"{w} has the property "{p}", which the schema does not know"#)
        }
        ("enum", Params::Allowed(v)) => format!("{w} must be one of {}", js_stringify(v)),
        ("const", Params::Allowed(v)) => format!("{w} must be {}", js_stringify(v)),
        ("false schema", _) => format!("{w} is not allowed here"),
        ("type", Params::Type(t)) => {
            let types: Vec<String> = match t {
                Value::Array(a) => a.iter().map(js_value_string).collect(),
                other => js_value_string(other)
                    .split(',')
                    .map(str::to_string)
                    .collect(),
            };
            format!(
                "{w} must be {}",
                types
                    .iter()
                    .map(|t| article(t))
                    .collect::<Vec<_>>()
                    .join(" or ")
            )
        }
        ("minLength", _) => format!("{w} must have at least {}", plural(&limit, "character")),
        ("maxLength", _) => format!("{w} must have at most {}", plural(&limit, "character")),
        ("pattern", Params::Pattern(p)) => format!("{w} does not match the pattern {p}"),
        ("minimum", _) => format!("{w} must be at least {}", js_value_string(&limit)),
        ("maximum", _) => format!("{w} must be at most {}", js_value_string(&limit)),
        ("exclusiveMinimum", _) => format!("{w} must be more than {}", js_value_string(&limit)),
        ("exclusiveMaximum", _) => format!("{w} must be less than {}", js_value_string(&limit)),
        ("minItems", _) => format!("{w} must have at least {}", plural(&limit, "item")),
        ("maxItems", _) => format!("{w} must have at most {}", plural(&limit, "item")),
        ("uniqueItems", Params::Unique(i, j)) => {
            format!("{w} has the same item twice, at {j} and {i}")
        }
        ("minProperties", _) => format!("{w} must have at least {}", plural(&limit, "property"))
            .replace("propertys", "properties"),
        ("maxProperties", _) => format!("{w} must have at most {}", plural(&limit, "property"))
            .replace("propertys", "properties"),
        ("propertyNames", Params::PropertyName(p)) => {
            format!(r#"{w} has the property "{p}", whose name is not valid"#)
        }
        ("oneOf", _) => format!("{w} must match exactly one of its forms"),
        ("anyOf", _) => format!("{w} must match one of its forms"),
        (k, _) => format!("{w} is not valid ({k})"),
    }
}

/// A part of a path: a property, or an index (`pointerToPath` reads a part of digits as a number).
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Key(String),
    Index(f64),
}

/// `pointerToPath`.
pub fn pointer_to_path(pointer: &str) -> Vec<Part> {
    if pointer.is_empty() {
        return Vec::new();
    }
    pointer[1..]
        .split('/')
        .map(|p| p.replace("~1", "/").replace("~0", "~"))
        .map(|p| {
            let number = p == "0"
                || (p.starts_with(|c: char| ('1'..='9').contains(&c))
                    && p.bytes().all(|b| b.is_ascii_digit()));
            if number {
                Part::Index(p.parse::<f64>().unwrap_or(f64::NAN))
            } else {
                Part::Key(p)
            }
        })
        .collect()
}

/// `Collection.get(key, true)` of eemeli/yaml: a map's value by `findPair`, a sequence's item by `asItemIndex`.
fn get<'a>(node: &'a Node, part: &Part) -> Option<&'a Node> {
    match &node.kind {
        Kind::Map(pairs) => {
            let wanted = match part {
                Part::Key(k) => Scalar::Str(k.encode_utf16().collect()),
                Part::Index(n) => Scalar::Num(*n),
            };
            let pair = pairs.iter().find(|p| match &p.key.kind {
                Kind::Scalar(v) => v.strict_equals(&wanted),
                _ => false,
            })?;
            pair.value.as_ref()
        }
        Kind::Seq(items) => {
            let idx = match part {
                Part::Index(n) => *n,
                Part::Key(k) if !k.is_empty() => sherpa_cel::jsnum::string_to_number(k),
                Part::Key(_) => return None,
            };
            if idx.is_finite() && idx.fract() == 0.0 && idx >= 0.0 {
                items.get(idx as usize)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn is_collection(n: &Node) -> bool {
    matches!(n.kind, Kind::Map(_) | Kind::Seq(_))
}

/// `Document.getIn(path, true)`.
fn get_in<'a>(contents: Option<&'a Node>, path: &[Part]) -> Option<&'a Node> {
    let mut node = contents?;
    if !is_collection(node) {
        return None;
    }
    for (i, part) in path.iter().enumerate() {
        let next = get(node, part)?;
        if i + 1 == path.len() {
            return Some(next);
        }
        if !is_collection(next) {
            return None;
        }
        node = next;
    }
    Some(node)
}

/// `rangeAt`: the range of the deepest node that exists on the path; a missing property is reported on its parent.
pub fn range_at(doc: &SourceDocument, path: &[Part]) -> Value {
    for depth in (0..=path.len()).rev() {
        let node = if depth == 0 {
            doc.doc.contents.as_ref()
        } else {
            get_in(doc.doc.contents.as_ref(), &path[..depth])
        };
        if let Some(n) = node {
            return doc.range(n.range[0], n.range[1]);
        }
    }
    json!({"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}})
}

/// `validateAgainst`: the diagnostics of a parsed document against a schema under the engine's folder, as the probe shows
/// them (rule, text, range): the syntax errors when there are some, otherwise the schema's errors without the composite
/// keywords' and without repeats.
pub fn validate_against(
    ajv: &mut Ajv,
    doc: &SourceDocument,
    schema: &str,
) -> Result<Vec<Value>, String> {
    if !doc.syntax.is_empty() {
        return Ok(doc.diagnostics());
    }
    let errors = ajv.validate(schema, &doc.data)?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for e in errors {
        if matches!(e.keyword, "if" | "allOf" | "anyOf") {
            continue;
        }
        let message = schema_text(&e, "the file");
        if !seen.insert(format!("{}|{message}", e.instance_path)) {
            continue;
        }
        out.push(json!({
            "ruleId": format!("schema/{}", e.keyword.replace(' ', "-")),
            "message": message,
            "range": range_at(doc, &pointer_to_path(&e.instance_path)),
        }));
    }
    Ok(out)
}
