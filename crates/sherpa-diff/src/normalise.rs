//! The normalisation catalogue (`diff/normalise.toml`, N1–N13): what may differ between two runs and is not behaviour.

use regex::Regex;
use serde_json::{Map, Value};

/// The rules as the catalogue gives them, with the paths of one run.
pub struct Rules {
    /// Absolute path → placeholder (N1), longest first so a path inside another is replaced whole.
    pub paths: Vec<(String, String)>,
    pub durations: Vec<String>,
    pub identity: Vec<String>,
    pub lock_file: String,
    pub lock_fields: Vec<(String, String)>,
    pub host_error: (Regex, String),
}

impl Rules {
    pub fn load(catalogue: &str, mut paths: Vec<(String, String)>) -> anyhow::Result<Rules> {
        let t: toml::Value = toml::from_str(catalogue)?;
        let list = |table: &str, key: &str| -> Vec<String> {
            t.get(table)
                .and_then(|v| v.get(key))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let text = |table: &str, key: &str| -> String {
            t.get(table)
                .and_then(|v| v.get(key))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        paths.retain(|(p, _)| p.len() > 1);
        paths.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
        let fields = t
            .get("n4")
            .and_then(|v| v.get("fields"))
            .and_then(|v| v.as_table())
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Rules {
            paths,
            durations: list("n2", "keys"),
            identity: list("n5", "keys"),
            lock_file: text("n4", "file"),
            lock_fields: fields,
            host_error: (
                Regex::new(&text("n7", "pattern"))?,
                text("n7", "replacement"),
            ),
        })
    }

    /// The observation with the catalogue applied.
    pub fn apply(&self, observed: &Value) -> Value {
        let mut v = observed.clone();
        if let Some(files) = v.get_mut("files").and_then(Value::as_object_mut)
            && let Some(lock) = files.get_mut(&self.lock_file)
        {
            for (field, placeholder) in &self.lock_fields {
                if let Some(slot) = find_field(lock, field) {
                    *slot = Value::String(placeholder.clone());
                }
            }
        }
        self.walk(&mut v, None);
        v
    }

    fn walk(&self, v: &mut Value, key: Option<&str>) {
        match v {
            Value::String(s) => {
                if let Some(k) = key
                    && self.identity.iter().any(|i| i == k)
                {
                    *s = "<VERSION>".into();
                    return;
                }
                *s = self.text(s);
            }
            Value::Number(_) => {
                if key.is_some_and(|k| self.durations.iter().any(|d| d == k)) {
                    *v = Value::from(0);
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|i| self.walk(i, None)),
            Value::Object(map) => {
                // Keys are paths too (a file tree): renamed as their values are.
                let entries: Vec<(String, Value)> = std::mem::take(map).into_iter().collect();
                let mut out = Map::new();
                for (k, mut child) in entries {
                    self.walk(&mut child, Some(&k));
                    out.insert(self.text(&k), child);
                }
                *map = out;
            }
            _ => {}
        }
    }

    /// N1 and N7 on a text. A hash is never rewritten.
    pub fn text(&self, s: &str) -> String {
        if s.starts_with("sha256:") {
            return s.to_string();
        }
        let mut out = s.to_string();
        for (path, placeholder) in &self.paths {
            if out.contains(path.as_str()) {
                out = out.replace(path.as_str(), placeholder);
            }
        }
        self.host_error
            .0
            .replace_all(&out, self.host_error.1.as_str())
            .into_owned()
    }
}

/// A field of a lock file, whether it was read as JSON or as text lines.
fn find_field<'a>(v: &'a mut Value, field: &str) -> Option<&'a mut Value> {
    match v {
        Value::Object(m) => {
            if m.contains_key(field) {
                return m.get_mut(field);
            }
            m.values_mut().find_map(|c| find_field(c, field))
        }
        Value::Array(a) => a.iter_mut().find_map(|c| find_field(c, field)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rules() -> Rules {
        let catalogue = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../diff/normalise.toml"
        ))
        .unwrap();
        Rules::load(
            &catalogue,
            vec![
                ("/tmp/x".into(), "<ROOT>".into()),
                ("/tmp/x/home".into(), "<HOME>".into()),
            ],
        )
        .unwrap()
    }

    #[test]
    fn paths_become_placeholders_longest_first_in_values_and_keys_but_never_in_hashes() {
        let v = rules()
            .apply(&json!({"/tmp/x/a": "at /tmp/x/home/s and /tmp/x/b", "h": "sha256:/tmp/x"}));
        assert_eq!(
            v,
            json!({"<ROOT>/a": "at <HOME>/s and <ROOT>/b", "h": "sha256:/tmp/x"})
        );
    }

    #[test]
    fn listed_durations_and_the_version_are_neutral_and_nothing_else_is() {
        let v = rules()
            .apply(&json!({"latencyMs": 12, "costUsd": 0.5, "engineVersion": "0.1.0", "count": 3}));
        assert_eq!(
            v,
            json!({"latencyMs": 0, "costUsd": 0.5, "engineVersion": "<VERSION>", "count": 3})
        );
    }

    #[test]
    fn a_host_error_after_the_engine_prefix_is_neutral() {
        assert_eq!(
            rules().text("xcodebuild could not start (ENOENT: spawn xcodebuild)"),
            "xcodebuild could not start (<HOST-ERROR>)"
        );
    }
}
