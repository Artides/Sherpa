//! A finding of a deterministic check, in the shape a language server publishes: positions are zero-based, `character`
//! counts UTF-16 code units.

use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub character: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Information,
    Hint,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Information => "information",
            Severity::Hint => "hint",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    /// Path of the file, as given to the check.
    pub file: String,
    pub range: Range,
    pub severity: Severity,
    /// Stable ID of the rule, such as `schema/required`.
    pub rule_id: String,
    pub message: String,
}

impl Diagnostic {
    /// As the TypeScript engine writes it.
    pub fn to_json(&self) -> Value {
        let pos = |p: Position| json!({"line": p.line, "character": p.character});
        json!({
            "file": self.file,
            "range": {"start": pos(self.range.start), "end": pos(self.range.end)},
            "severity": self.severity.as_str(),
            "ruleId": self.rule_id,
            "message": self.message,
        })
    }
}

pub fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(|d| d.severity == Severity::Error)
}
