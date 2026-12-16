//! Diagnostics: what a check found, where, and under which rule. Diagnostics are data; the words a
//! person reads come from the message catalogue, keyed by the rule.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// A position in a text: byte offset, 1-based line, and 1-based column counted in Unicode scalar values.
/// `utf16` is the column in UTF-16 code units, for clients that count that way.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub struct Pos {
    /// Byte offset from the start of the text.
    pub byte: usize,
    /// Line, from 1.
    pub line: usize,
    /// Column in Unicode scalar values, from 1.
    pub column: usize,
    /// Column in UTF-16 code units, from 1.
    pub utf16: usize,
}

/// A range of a text, `start` inclusive and `end` exclusive.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub struct Span {
    /// Where the range starts.
    pub start: Pos,
    /// Where the range ends.
    pub end: Pos,
}

/// The identity of a rule, such as `ir/duplicate-id`. Stable across versions and the key of the
/// message catalogue; tests assert rule IDs, never message texts.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RuleId(Cow<'static, str>);

impl RuleId {
    /// A rule ID known at compile time.
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self(Cow::Borrowed(id))
    }

    /// The text of the ID.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A rule ID built at run time, such as `schema/required`.
    #[must_use]
    pub fn owned(id: String) -> Self {
        Self(Cow::Owned(id))
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// How much a diagnostic matters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Blocks: the thing checked is not valid.
    Error,
    /// Does not block; a person should know.
    Warning,
}

/// One finding of a deterministic check.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    /// The rule that fired.
    pub rule: RuleId,
    /// How much it matters.
    pub severity: Severity,
    /// The project-relative path of the file, when the diagnostic is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Where in the file.
    /// The JSON Pointer of the value at fault, in the file's data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Where the value at fault is in the text.
    pub span: Option<Span>,
    /// The values the message is built from, by name (sorted, so the diagnostic is deterministic).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
}

impl Diagnostic {
    /// An error under `rule` with no location yet.
    #[must_use]
    pub const fn error(rule: RuleId) -> Self {
        Self {
            rule,
            severity: Severity::Error,
            file: None,
            pointer: None,
            span: None,
            params: BTreeMap::new(),
        }
    }

    /// A warning under `rule`.
    #[must_use]
    pub const fn warning(rule: RuleId) -> Self {
        let mut d = Self::error(rule);
        d.severity = Severity::Warning;
        d
    }

    /// The same diagnostic at a JSON Pointer.
    #[must_use]
    pub fn pointer(mut self, pointer: impl Into<String>) -> Self {
        self.pointer = Some(pointer.into());
        self
    }

    /// The same diagnostic, located in `file` at `span`.
    #[must_use]
    pub fn at(mut self, file: impl Into<String>, span: Option<Span>) -> Self {
        self.file = Some(file.into());
        self.span = span;
        self
    }

    /// The same diagnostic with one more message parameter.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.insert(name.into(), value.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_compactly_and_deterministically() {
        let d = Diagnostic::error(RuleId::new("ir/duplicate-id"))
            .at("lend.loans.yaml", None)
            .with("id", "lend.loans")
            .with("count", "2");
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            r#"{"rule":"ir/duplicate-id","severity":"error","file":"lend.loans.yaml","params":{"count":"2","id":"lend.loans"}}"#
        );
    }
}
