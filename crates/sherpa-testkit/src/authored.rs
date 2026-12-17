//! Authored model answers keyed by call label (16-reference-app.md FS-APP-43…45): a label gets the
//! answer written for it, or the answer of the longest key with one `*` that it matches (the part
//! before the star a prefix, the part after it a suffix). A label with no answer gets none, so a
//! call nobody planned stops the test.

use std::collections::BTreeMap;

use serde_json::Value;

/// Answers by label.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Authored {
    answers: BTreeMap<String, Value>,
}

impl Authored {
    /// No answer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The answers in YAML `text` (`answers: {<label>: <output>}`).
    ///
    /// # Errors
    ///
    /// A message when the text does not read.
    pub fn parse(text: &str, file: &str) -> Result<Self, String> {
        let source = sherpa_text::read(text, file);
        if let Some(d) = source.diagnostics.first() {
            return Err(d.rule.to_string());
        }
        let value = source.root.map_or(Value::Null, |n| n.to_json());
        let Some(map) = value.get("answers").and_then(Value::as_object) else {
            return Err(format!("{file} has no `answers` map"));
        };
        Ok(Self {
            answers: map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        })
    }

    /// The same answers with `label` (or a `prefix*` key) answered by `output`.
    pub fn insert(&mut self, label: impl Into<String>, output: Value) {
        self.answers.insert(label.into(), output);
    }

    /// Adds every answer of `other`, replacing those with the same key.
    pub fn extend(&mut self, other: Self) {
        self.answers.extend(other.answers);
    }

    /// The answer to the call labelled `label`.
    #[must_use]
    pub fn get(&self, label: &str) -> Option<&Value> {
        self.answers.get(label).or_else(|| {
            self.answers
                .iter()
                .filter_map(|(k, v)| k.split_once('*').map(|(p, s)| (k, p, s, v)))
                .filter(|(_, p, s, _)| {
                    label.len() >= p.len() + s.len() && label.starts_with(p) && label.ends_with(s)
                })
                .max_by_key(|(k, ..)| k.len())
                .map(|(.., v)| v)
        })
    }
}
