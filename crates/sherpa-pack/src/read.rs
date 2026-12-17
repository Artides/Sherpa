//! Reading tool output with a pack's read rules (FS-PACK-19, FS-PACK-21): the problems a format,
//! lint or build reports, the tests a run reports, and the lines generated tests print.

use std::collections::BTreeMap;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use crate::load::Pack;
use crate::model::ReadRules;
use crate::template::RenderError;

/// The prefix of an observation line (FS-PACK-19).
pub const OBSERVED: &str = "SCENARIO-OBSERVED ";
/// The prefix of a view line (FS-PACK-19).
pub const VIEW: &str = "VIEW-LINE ";
/// The prefix of a contract line (FS-PACK-19).
pub const CONTRACT: &str = "PORT-CONTRACT ";

/// One problem a tool reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// What the tool said.
    pub message: String,
    /// The file it names, as the tool wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The line it names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One test a run reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestLine {
    /// The test's name.
    pub name: String,
    /// Whether it passed: its `result` group equals the pack's `passed`.
    pub passed: bool,
}

/// One line a generated test printed after a fixed prefix.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Printed {
    /// The line's JSON.
    pub value: Value,
    /// Its position among the output's lines, from 1.
    pub line: usize,
}

/// Why a read rule could not be used.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// A pattern did not compile (the pack's check refuses this; kept for templates rendered here).
    #[error("the read rule {rule} is not a pattern: {detail}")]
    Pattern {
        /// The rule.
        rule: String,
        /// The compiler's message.
        detail: String,
    },
    /// A template entry did not render.
    #[error("the read rule {} did not render: {}", .0.template, .0.detail)]
    Render(RenderError),
}

fn compiled(rule: &str, pattern: &str) -> Result<Regex, ReadError> {
    Regex::new(pattern).map_err(|e| ReadError::Pattern {
        rule: rule.to_owned(),
        detail: e.to_string(),
    })
}

/// The problems in `output`: for each line, the first `problems` pattern that matches with a
/// `message` group reports one problem (FS-PACK-21).
///
/// # Errors
///
/// [`ReadError::Pattern`] when a pattern does not compile.
pub fn problems(rules: &ReadRules, output: &str) -> Result<Vec<Problem>, ReadError> {
    let patterns = rules
        .problems
        .iter()
        .enumerate()
        .map(|(i, p)| compiled(&format!("problems/{i}"), p))
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for line in output.lines() {
        if let Some(c) = patterns.iter().find_map(|p| p.captures(line)) {
            let Some(message) = c.name("message") else {
                continue;
            };
            out.push(Problem {
                message: message.as_str().trim().to_owned(),
                file: c.name("file").map(|m| m.as_str().to_owned()),
                line: c.name("line").and_then(|m| m.as_str().parse().ok()),
            });
        }
    }
    Ok(out)
}

/// The tests `output` reports, by name; a test reported twice keeps its last result.
///
/// # Errors
///
/// [`ReadError::Pattern`] when the `test` pattern does not compile.
pub fn tests(rules: &ReadRules, output: &str) -> Result<BTreeMap<String, bool>, ReadError> {
    let pattern = compiled("test", &rules.test)?;
    let mut out = BTreeMap::new();
    for line in output.lines() {
        if let Some(c) = pattern.captures(line)
            && let (Some(name), Some(result)) = (c.name("name"), c.name("result"))
        {
            out.insert(name.as_str().to_owned(), result.as_str() == rules.passed);
        }
    }
    Ok(out)
}

/// The test name of the scenario `scenario` (the pack's `testName`, FS-PACK-19).
///
/// # Errors
///
/// [`ReadError::Render`] when the template does not render.
pub fn test_name(pack: &Pack, scenario: &str) -> Result<String, ReadError> {
    pack.templates
        .render_inline(
            "read/testName",
            &pack.manifest.read.test_name,
            &serde_json::json!({ "scenario": scenario }),
        )
        .map_err(ReadError::Render)
}

/// The JSON values printed after `prefix` in `output`, in order. A line whose JSON does not parse
/// is kept as a string, so that the engine can name it.
#[must_use]
pub fn printed(prefix: &str, output: &str) -> Vec<Printed> {
    output
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let at = l.find(prefix)?;
            let text = &l[at + prefix.len()..];
            let value = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into()));
            Some(Printed { value, line: i + 1 })
        })
        .collect()
}

/// `text` with every comment removed, except lines the pack's trace mark matches (FS-PACK-21).
/// A line left with only blanks by the removal is dropped; code lines keep their text. Comment
/// markers inside string literals are not told apart: generated code keeps none there.
///
/// # Errors
///
/// [`ReadError`] when the pack's mark pattern does not compile.
// spec: FS-PACK-21
pub fn without_comments(rules: &ReadRules, text: &str) -> Result<String, ReadError> {
    let Some(syntax) = &rules.comments else {
        return Ok(text.to_owned());
    };
    let mark = if rules.mark.is_empty() {
        None
    } else {
        Some(compiled("mark", &rules.mark)?)
    };
    let mut out = Vec::new();
    let mut in_block = false;
    for line in text.lines() {
        if !in_block && mark.as_ref().is_some_and(|m| m.is_match(line)) {
            out.push(line.to_owned());
            continue;
        }
        let mut kept = String::new();
        let mut rest = line;
        let mut removed = false;
        loop {
            if in_block {
                let end = syntax
                    .block_end
                    .as_deref()
                    .and_then(|e| rest.find(e).map(|i| i + e.len()));
                removed = true;
                let Some(i) = end else {
                    rest = "";
                    break;
                };
                rest = &rest[i..];
                in_block = false;
            }
            let block = syntax
                .block_start
                .as_deref()
                .and_then(|b| rest.find(b).map(|i| (i, b.len())));
            let single = syntax.line.as_deref().and_then(|l| rest.find(l));
            match (block, single) {
                (Some((b, len)), l) if l.is_none_or(|l| b < l) => {
                    kept.push_str(&rest[..b]);
                    rest = &rest[b + len..];
                    in_block = true;
                }
                (_, Some(l)) => {
                    kept.push_str(&rest[..l]);
                    rest = "";
                    removed = true;
                    break;
                }
                _ => break,
            }
        }
        kept.push_str(rest);
        if removed && kept.trim().is_empty() {
            continue;
        }
        out.push(kept.trim_end().to_owned());
    }
    let mut joined = out.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> ReadRules {
        ReadRules {
            sources: r"\.swift$".to_owned(),
            problems: vec![
                r"^(?<file>[^:]+):(?<line>\d+):\d+: error: (?<message>.+)$".to_owned(),
                r"^error: (?<message>.+)$".to_owned(),
            ],
            test: r"Test Case '-\[\S+ (?<name>\w+)\]' (?<result>passed|failed)".to_owned(),
            passed: "passed".to_owned(),
            test_name: "test_{{ scenario }}".to_owned(),
            public: String::new(),
            import: String::new(),
            module_import: String::new(),
            dependency: None,
            dependency_files: None,
            factory: None,
            mark: String::new(),
            comments: None,
        }
    }

    #[test]
    fn a_line_with_no_message_reports_nothing() {
        let p = problems(&rules(), "warning: x\nA.swift:3:1: error: no\n").unwrap_or_default();
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn printed_lines_keep_their_place() {
        let out = "x\nSCENARIO-OBSERVED {\"a\":1}\nSCENARIO-OBSERVED nope\n";
        let p = printed(OBSERVED, out);
        let lines: Vec<usize> = p.iter().map(|x| x.line).collect();
        assert_eq!(lines, [2, 3]);
        assert_eq!(
            p.last().map(|x| &x.value),
            Some(&Value::String("nope".to_owned()))
        );
    }
}
