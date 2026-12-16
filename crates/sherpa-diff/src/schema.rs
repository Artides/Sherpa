//! C5 (S7-R2): schema-aware mutants of the repository's YAML files, each asked as `schema.validate` against the schema
//! its kind names. A mutant changes the data where the schemas decide something (a property removed or added, a value of
//! another type, an enum or `kind` swapped, an item repeated) and is written back as YAML; some are also edited as text,
//! so that positions and syntax errors are compared too.

use crate::generate::{Rng, mutate};
use serde_json::{Map, Value, json};
use std::path::Path;

/// The schemas, under `schemas/`.
const SCHEMAS: &[&str] = &[
    "ir/domain.schema.json",
    "ir/feature.schema.json",
    "ir/port.schema.json",
    "ir/composition.schema.json",
    "approval.schema.json",
    "brief.schema.json",
    "config.schema.json",
    "conventions.schema.json",
    "decisions.schema.json",
    "finding.schema.json",
    "interview.schema.json",
    "pack.schema.json",
    "profile.schema.json",
    "release.schema.json",
    "rules.schema.json",
    "verdict.schema.json",
];

/// The schema a file is read with: the IR schema of its `kind`, or one its path names.
fn schema_for(path: &str, data: &Value) -> &'static str {
    if let Some(kind) = data.get("kind").and_then(Value::as_str) {
        for s in &SCHEMAS[..4] {
            if s.trim_start_matches("ir/").starts_with(&format!("{kind}.")) {
                return s;
            }
        }
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    let pairs: &[(&str, &str)] = &[
        ("approval", "approval.schema.json"),
        ("brief", "brief.schema.json"),
        ("sherpa.yaml", "config.schema.json"),
        ("conventions", "conventions.schema.json"),
        ("decisions", "decisions.schema.json"),
        ("finding", "finding.schema.json"),
        ("interview", "interview.schema.json"),
        ("pack.yaml", "pack.schema.json"),
        ("profile", "profile.schema.json"),
        ("release", "release.schema.json"),
        ("rules", "rules.schema.json"),
        ("verdict", "verdict.schema.json"),
    ];
    for (needle, schema) in pairs {
        if path.contains(needle) || name.contains(needle) {
            return schema;
        }
    }
    "config.schema.json"
}

struct Base {
    text: String,
    data: Value,
    schema: &'static str,
}

fn corpus(repo: &Path) -> Vec<Base> {
    let skip = ["node_modules", "target", "ide", ".git"];
    let mut files: Vec<std::path::PathBuf> = walkdir::WalkDir::new(repo)
        .into_iter()
        .filter_entry(|e| {
            !(e.depth() == 1 && skip.contains(&e.file_name().to_string_lossy().as_ref()))
        })
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|x| x == "yaml" || x == "yml")
        })
        .map(|e| e.into_path())
        .collect();
    files.sort();
    let mut out = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(doc) = sherpa_yaml::document::SourceDocument::parse(&text) else {
            continue;
        };
        if !doc.syntax.is_empty() || !doc.value.is_object() {
            continue;
        }
        let p = path.to_string_lossy().into_owned();
        let schema = schema_for(&p, &doc.value);
        out.push(Base {
            text,
            data: doc.value,
            schema,
        });
    }
    out
}

/// Every string a schema or a corpus file holds: enum values, `const`s, property names, so that mutants reach the
/// branches the schemas take.
fn words(repo: &Path, bases: &[Base]) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) if s.len() < 60 => out.push(s.clone()),
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => {
                for (k, x) in o {
                    out.push(k.clone());
                    walk(x, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in SCHEMAS.iter().chain(["ir/common.schema.json"].iter()) {
        if let Ok(t) = std::fs::read_to_string(repo.join("schemas").join(s))
            && let Ok(v) = serde_json::from_str::<Value>(&t)
        {
            walk(&v, &mut out);
        }
    }
    for b in bases {
        walk(&b.data, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

/// The paths of every node of a value.
fn paths(v: &Value, here: &mut Vec<Value>, out: &mut Vec<Vec<Value>>) {
    out.push(here.clone());
    match v {
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                here.push(json!(i));
                paths(x, here, out);
                here.pop();
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                here.push(json!(k));
                paths(x, here, out);
                here.pop();
            }
        }
        _ => {}
    }
}

fn at<'a>(v: &'a mut Value, path: &[Value]) -> Option<&'a mut Value> {
    let mut cur = v;
    for p in path {
        cur = match (cur, p) {
            (Value::Array(a), Value::Number(i)) => a.get_mut(i.as_u64()? as usize)?,
            (Value::Object(o), Value::String(k)) => o.get_mut(k)?,
            _ => return None,
        };
    }
    Some(cur)
}

fn random_value(rng: &mut Rng, words: &[String], depth: u32) -> Value {
    match rng.below(if depth > 1 { 9 } else { 12 }) {
        0 => Value::Null,
        1 => json!(rng.below(2) == 0),
        2 => json!(*rng.pick(&[0.0, 1.0, -1.0, 1.5, 2.0, 100.0, 1e21, -0.5])),
        3 => json!(rng.below(5)),
        4 => json!(""),
        5 => json!(
            rng.pick(&[
                "x",
                "Some Name",
                "UPPER",
                "a b",
                "1",
                "true",
                "~",
                "a/b",
                "a~b",
                "é"
            ])
            .to_string()
        ),
        6..=8 => json!(rng.pick(words).clone()),
        9 => Value::Array(Vec::new()),
        10 => Value::Array(
            (0..1 + rng.below(3))
                .map(|_| random_value(rng, words, depth + 1))
                .collect(),
        ),
        _ => {
            let mut m = Map::new();
            for _ in 0..1 + rng.below(3) {
                m.insert(rng.pick(words).clone(), random_value(rng, words, depth + 1));
            }
            Value::Object(m)
        }
    }
}

/// One structural edit of a document.
fn edit(rng: &mut Rng, data: &mut Value, words: &[String]) {
    let mut all = Vec::new();
    paths(data, &mut Vec::new(), &mut all);
    let path = rng.pick(&all).clone();
    let Some(node) = at(data, &path) else { return };
    match rng.below(9) {
        // Remove a property or an item.
        0 | 1 => match node {
            Value::Object(o) if !o.is_empty() => {
                let k = o
                    .keys()
                    .nth(rng.below(o.len() as u64) as usize)
                    .cloned()
                    .unwrap_or_default();
                o.shift_remove(&k);
            }
            Value::Array(a) if !a.is_empty() => {
                a.remove(rng.below(a.len() as u64) as usize);
            }
            _ => {}
        },
        // Add a property, known somewhere or not.
        2 => {
            if let Value::Object(o) = node {
                let k = if rng.below(4) == 0 {
                    "unknownField".to_string()
                } else {
                    rng.pick(words).clone()
                };
                o.insert(k, random_value(rng, words, 0));
            }
        }
        // A value of another type, or a word the schemas or the corpus hold.
        3 | 4 => *node = random_value(rng, words, 0),
        5 => {
            if node.is_string() {
                *node = json!(rng.pick(words).clone());
            } else {
                *node = random_value(rng, words, 1);
            }
        }
        // An item repeated, or a list emptied.
        6 => {
            if let Value::Array(a) = node {
                if let Some(x) = a.first().cloned() {
                    a.push(x);
                } else {
                    a.push(random_value(rng, words, 1));
                }
            }
        }
        7 => match node {
            Value::Array(a) => a.clear(),
            Value::Object(o) => o.clear(),
            _ => {}
        },
        // A `kind` changed where there is one.
        _ => {
            if let Value::Object(o) = node
                && o.contains_key("kind")
            {
                let kinds = [
                    "text",
                    "input",
                    "action",
                    "list",
                    "group",
                    "progress",
                    "message",
                    "entity",
                    "value",
                    "enum",
                    "domain",
                    "feature",
                    "port",
                    "composition",
                    "inference",
                ];
                o.insert("kind".into(), json!(rng.pick(&kinds).to_string()));
            }
        }
    }
}

/// `n` requests: every corpus file as it is, then mutants.
pub fn requests(repo: &Path, n: usize, seed: u64) -> Vec<Value> {
    let bases = corpus(repo);
    let words = words(repo, &bases);
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (text, schema) = if i < bases.len() {
            (bases[i].text.clone(), bases[i].schema)
        } else {
            let b = rng.pick(&bases);
            let schema = if rng.below(20) == 0 {
                *rng.pick(SCHEMAS)
            } else {
                b.schema
            };
            match rng.below(10) {
                0..=1 => (mutate(&mut rng, &b.text), schema),
                _ => {
                    let mut data = b.data.clone();
                    for _ in 0..1 + rng.below(3) {
                        edit(&mut rng, &mut data, &words);
                    }
                    let text = sherpa_yaml::write::stringify(&data);
                    if rng.below(8) == 0 {
                        (mutate(&mut rng, &text), schema)
                    } else {
                        (text, schema)
                    }
                }
            }
        };
        out.push(json!({"id": i, "verb": "schema.validate", "text": text, "schema": schema}));
    }
    out
}
