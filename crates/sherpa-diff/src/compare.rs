//! Compares two normalised observations as data: numbers by value (their spelling is formatting, N9), everything else exactly.

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Difference {
    /// Where, as a JSON-pointer-like path into the observation (`/files/.sherpa/ir/notes.feature.yaml/yaml/status`).
    pub at: String,
    pub left: Option<Value>,
    pub right: Option<Value>,
}

pub fn differences(left: &Value, right: &Value) -> Vec<Difference> {
    let mut out = Vec::new();
    walk("", Some(left), Some(right), &mut out);
    out
}

fn walk(at: &str, l: Option<&Value>, r: Option<&Value>, out: &mut Vec<Difference>) {
    match (l, r) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                walk(
                    &format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")),
                    a.get(k),
                    b.get(k),
                    out,
                );
            }
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            for i in 0..a.len().max(b.len()) {
                walk(&format!("{at}/{i}"), a.get(i), b.get(i), out);
            }
        }
        (Some(Value::Number(a)), Some(Value::Number(b))) if a.as_f64() == b.as_f64() => {}
        (Some(a), Some(b)) if a == b => {}
        (None, None) => {}
        _ => out.push(Difference {
            at: at.to_string(),
            left: l.cloned(),
            right: r.cloned(),
        }),
    }
}

/// A difference for a person: its place and both values, each cut to a line.
pub fn show(d: &Difference) -> String {
    let cut = |v: &Option<Value>| -> String {
        match v {
            None => "(absent)".into(),
            Some(v) => {
                let s = v.to_string();
                if s.chars().count() > 160 {
                    format!("{}…", s.chars().take(160).collect::<String>())
                } else {
                    s
                }
            }
        }
    };
    format!(
        "{}\n    oracle:    {}\n    candidate: {}",
        d.at,
        cut(&d.left),
        cut(&d.right)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_compare_by_value_and_everything_else_exactly() {
        assert!(
            differences(
                &json!({"a": 1, "b": [1.0, "x"]}),
                &json!({"b": [1, "x"], "a": 1.0})
            )
            .is_empty()
        );
        let d = differences(
            &json!({"a": "x", "b": [1]}),
            &json!({"a": "y", "b": [1, 2], "c": null}),
        );
        let at: Vec<&str> = d.iter().map(|d| d.at.as_str()).collect();
        assert_eq!(at, ["/a", "/b/1", "/c"]);
    }

    #[test]
    fn a_key_with_a_slash_is_escaped_in_the_path() {
        let d = differences(
            &json!({"files": {"a/b.yaml": 1}}),
            &json!({"files": {"a/b.yaml": 2}}),
        );
        assert_eq!(d[0].at, "/files/a~1b.yaml");
    }
}
