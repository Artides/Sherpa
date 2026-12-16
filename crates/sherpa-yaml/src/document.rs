//! `SourceDocument` (src/core/ir/document.ts): a YAML file parsed, with the engine's diagnostics for its syntax errors.

use crate::compose::{Composer, Doc, YamlError};
use crate::cst::Parser;
use crate::data::{Data, to_js};
use serde_json::{Value as Json, json};

pub struct SourceDocument {
    pub doc: Doc,
    pub data: Data,
    /// The document's value as `toJS` gives it, whatever its kind (as `parse` gives it); `null` when there are errors.
    pub value: serde_json::Value,
    pub syntax: Vec<YamlError>,
    line_starts: Vec<usize>,
}

/// The engine's rule and text for a code of eemeli/yaml (`yamlProblem`, src/core/messages.ts).
pub fn yaml_problem(code: &str) -> (&'static str, &'static str) {
    match code {
        "DUPLICATE_KEY" => ("yaml/duplicate-key", "a key appears twice in the same map"),
        "MULTIPLE_DOCS" => (
            "yaml/multiple-documents",
            "the file holds more than one YAML document",
        ),
        "TAB_AS_INDENT" | "BAD_INDENT" => ("yaml/indentation", "the indentation is not valid here"),
        _ => ("yaml/syntax", "this is not valid YAML"),
    }
}

impl SourceDocument {
    /// Parses a text; an error `toJS` throws is returned as its text.
    pub fn parse(text: &str) -> Result<SourceDocument, String> {
        let buf: Vec<u16> = text.encode_utf16().collect();
        let parser = Parser::parse(&buf);
        let line_starts = parser.line_starts.clone();
        let doc = Composer::parse(parser.out, buf.len());
        let syntax = doc.errors.clone();
        let data = if syntax.is_empty() {
            match &doc.contents {
                Some(contents) => to_js(contents, &buf)?,
                None => Data::Null,
            }
        } else {
            Data::Map(Vec::new())
        };
        let value = if syntax.is_empty() {
            data.to_json()
        } else {
            serde_json::Value::Null
        };
        let data = if matches!(data, Data::Map(_)) {
            data
        } else {
            Data::Map(Vec::new())
        };
        Ok(SourceDocument {
            value,
            doc,
            data,
            syntax,
            line_starts,
        })
    }

    /// `LineCounter.linePos` as a zero-based position.
    pub fn position(&self, offset: usize) -> (i64, i64) {
        let ls = &self.line_starts;
        let (mut low, mut high) = (0usize, ls.len());
        while low < high {
            let mid = (low + high) >> 1;
            if ls[mid] < offset {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let (line, col) = if ls.get(low) == Some(&offset) {
            (low as i64 + 1, 1)
        } else if low == 0 {
            (0, offset as i64)
        } else {
            let start = ls[low - 1];
            (low as i64, offset as i64 - start as i64 + 1)
        };
        (line - 1, col - 1)
    }

    pub fn range(&self, from: usize, to: usize) -> Json {
        let (a, b) = (self.position(from), self.position(to));
        json!({"start": {"line": a.0, "character": a.1}, "end": {"line": b.0, "character": b.1}})
    }

    /// The diagnostics of the syntax errors, as the probe's `yaml.parse` shows them.
    pub fn diagnostics(&self) -> Vec<Json> {
        self.syntax
            .iter()
            .map(|e| {
                let (rule, message) = yaml_problem(e.code);
                json!({"ruleId": rule, "message": message, "range": self.range(e.pos.0, e.pos.1)})
            })
            .collect()
    }
}
