//! IR edits (S7-R2): every IR file of the repository and the fixtures, edited by random `set` and `delete` paths as the
//! operation log edits them (`yaml.document.set`, `yaml.document.delete`). The bytes are not compared (OD-30): what the
//! harness compares is the data the result reads as, the comments it keeps and the errors.

use crate::generate::Rng;
use serde_json::{Map, Value, json};
use std::path::Path;

/// The IR files: the sample's, its frozen copies, the fixtures'.
pub fn corpus(repo: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut visit = |dir: &Path| {
        for e in walkdir::WalkDir::new(dir)
            .sort_by_file_name()
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "yaml")
                && let Ok(text) = std::fs::read_to_string(p)
                && ["domain", "feature", "port", "composition"]
                    .iter()
                    .any(|k| text.contains(&format!("\nkind: {k}\n")))
            {
                out.push(text);
            }
        }
    };
    visit(&repo.join("examples/notes/.sherpa/ir"));
    visit(&repo.join("test/fixtures"));
    out
}

fn paths(v: &Value, here: &mut Vec<Value>, out: &mut Vec<(Vec<Value>, Value)>) {
    out.push((here.clone(), v.clone()));
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                here.push(json!(k));
                paths(x, here, out);
                here.pop();
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                here.push(json!(i));
                paths(x, here, out);
                here.pop();
            }
        }
        _ => {}
    }
}

const STRINGS: &[&str] = &[
    "x",
    "",
    " lead",
    "trail ",
    "a: b",
    "#not a comment",
    "- item",
    "multi\nline\ntext",
    "line\n",
    "yes",
    "null",
    "0x1F",
    "1e3",
    "'quoted'",
    "\"dq\"",
    "tab\there",
    "é ü 😀",
    "{flow}",
    "[x]",
    "a # b",
    "@at",
    "`tick`",
    "%pct",
    "--- doc",
    "...",
    "ends:",
    "key: value\nnext: line",
    "  indented\n  text\n",
];

const KEYS: &[&str] = &[
    "id",
    "title",
    "description",
    "newKey",
    "x-y",
    "0",
    "1",
    "true",
    "a b",
    "with:colon",
    "#hash",
    "é",
];

fn random_value(rng: &mut Rng, depth: u32) -> Value {
    match rng.below(if depth > 1 { 7 } else { 10 }) {
        0 => json!(rng.below(1000) as i64 - 10),
        1 => json!(1.5),
        2 => json!(rng.below(2) == 0),
        3 => Value::Null,
        4..=6 => json!(rng.pick(STRINGS).to_string()),
        7 => Value::Array(
            (0..rng.below(4))
                .map(|_| random_value(rng, depth + 1))
                .collect(),
        ),
        _ => {
            let mut m = Map::new();
            for _ in 0..rng.below(4) {
                m.insert(rng.pick(KEYS).to_string(), random_value(rng, depth + 1));
            }
            Value::Object(m)
        }
    }
}

/// `per` requests for each IR file of the corpus.
pub fn requests(repo: &Path, per: usize, seed: u64) -> Vec<Value> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::new();
    for text in corpus(repo) {
        let data = sherpa_yaml::document::SourceDocument::parse(&text)
            .map(|d| d.data.to_json())
            .unwrap_or(Value::Null);
        let mut all = Vec::new();
        paths(&data, &mut Vec::new(), &mut all);
        for _ in 0..per {
            let (base, node) = rng.pick(&all).clone();
            let mut path = base.clone();
            let delete = rng.below(10) < 4;
            match rng.below(20) {
                // An existing path.
                0..=10 => {}
                // A new key, or an item past the end, or a path through it.
                11..=15 => match &node {
                    Value::Array(a) => path.push(json!(a.len() + rng.below(2) as usize)),
                    _ => path.push(json!(rng.pick(KEYS).to_string())),
                },
                16 | 17 => {
                    path.push(json!(rng.pick(KEYS).to_string()));
                    path.push(json!(rng.below(2)));
                    path.push(json!("deep"));
                }
                // A step a sequence cannot take, a path through a scalar.
                _ => {
                    path.push(json!(["x", "-1", "1.5", "0"][rng.below(4) as usize]));
                    if rng.below(2) == 0 {
                        path.push(json!("y"));
                    }
                }
            }
            let id = out.len();
            if delete {
                out.push(
                    json!({"id": id, "verb": "yaml.document.delete", "text": text, "path": path}),
                );
            } else {
                out.push(json!({"id": id, "verb": "yaml.document.set", "text": text, "path": path, "value": random_value(&mut rng, 0)}));
            }
        }
    }
    out
}

/// The comments of a text: whole-line comments, and the comments after a value on lines with no quote.
pub fn comments(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with('#') {
            out.push(t.trim_end().to_string());
        } else if !line.contains(['"', '\''])
            && let Some(n) = line.find(" #")
        {
            out.push(line[n + 1..].trim_end().to_string());
        }
    }
    out.sort();
    out
}

/// Whether the candidate's answer is the oracle's as the editor promises: the same data, every comment the oracle kept,
/// the same error.
pub fn same(oracle: &Value, candidate: &Value) -> Result<(), String> {
    match (oracle.get("ok"), candidate.get("ok")) {
        (Some(Value::Bool(true)), Some(Value::Bool(true))) => {}
        _ => {
            return if oracle == candidate {
                Ok(())
            } else {
                Err("a different answer".into())
            };
        }
    }
    let (a, b) = (
        oracle["result"].as_str().unwrap_or_default(),
        candidate["result"].as_str().unwrap_or_default(),
    );
    let read = |t: &str| {
        sherpa_yaml::document::SourceDocument::parse(t).map(|d| (d.value.clone(), d.syntax.len()))
    };
    let (Ok((da, ea)), Ok((db, eb))) = (read(a), read(b)) else {
        return Err("a text that cannot be read".into());
    };
    if eb > 0 && ea == 0 {
        return Err("the candidate's text has syntax errors".into());
    }
    if da != db {
        return Err("other data".into());
    }
    let mut kept = comments(b);
    for c in comments(a) {
        match kept.iter().position(|x| *x == c) {
            Some(n) => {
                kept.remove(n);
            }
            None => return Err(format!("the comment {c:?} is lost")),
        }
    }
    Ok(())
}
