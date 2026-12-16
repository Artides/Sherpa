//! Reading YAML into a [`Node`] tree, with a diagnostic for everything sherpa does not accept.

use saphyr_parser::{Event, Parser, ScalarStyle, Span as YamlSpan};
use sherpa_base::{Diagnostic, Pos, RuleId, Span};

use crate::lines::LineIndex;
use crate::node::{Key, Node, Value};

/// The YAML is not well formed.
pub const SYNTAX: RuleId = RuleId::new("yaml/syntax");
/// A mapping has the same key twice.
pub const DUPLICATE_KEY: RuleId = RuleId::new("yaml/duplicate-key");
/// An anchor (`&name`) or an alias (`*name`): sherpa's files never share nodes.
pub const ANCHOR: RuleId = RuleId::new("yaml/anchor");
/// A tag (`!name`): types come from the schema, never from the text.
pub const TAG: RuleId = RuleId::new("yaml/tag");
/// More than one document in a file.
pub const MULTIPLE_DOCUMENTS: RuleId = RuleId::new("yaml/multiple-documents");
/// A key that is a sequence or a mapping.
pub const COMPLEX_KEY: RuleId = RuleId::new("yaml/complex-key");
/// An integer that does not fit in 64 bits.
pub const NUMBER_RANGE: RuleId = RuleId::new("yaml/number-out-of-range");

/// What reading a text gave: the tree, when there is one, and the diagnostics. A file with any error
/// diagnostic must not be used, even if a tree is present (it holds what could be read, for tools).
#[derive(Debug, Clone)]
pub struct Source {
    /// The document, or `None` for an empty text or a syntax error.
    pub root: Option<Node>,
    /// What was refused, in the order found.
    pub diagnostics: Vec<Diagnostic>,
}

impl Source {
    /// Whether the text was read without any diagnostic.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

enum Frame {
    Seq {
        start: Pos,
        items: Vec<Node>,
    },
    Map {
        start: Pos,
        entries: Vec<(Key, Node)>,
        key: Pending,
    },
}

/// What a mapping waits for next.
enum Pending {
    /// A key.
    Key,
    /// The value of this key.
    Value(Key),
    /// The value of a refused key, to be dropped.
    Skip,
}

/// Reads `text`. Every diagnostic is located; `file` is the project-relative path put on them.
#[must_use]
pub fn read(text: &str, file: &str) -> Source {
    let index = LineIndex::new(text);
    let mut reader = Reader {
        index: &index,
        file,
        diagnostics: Vec::new(),
        stack: Vec::new(),
        root: None,
        documents: 0,
    };
    for item in Parser::new_from_str(text) {
        match item {
            Ok((event, span)) => {
                if !reader.event(event, span) {
                    break;
                }
            }
            Err(error) => {
                let at = index.pos(error.marker().line(), error.marker().col());
                reader.diagnostics.push(
                    Diagnostic::error(SYNTAX)
                        .at(file, Some(Span { start: at, end: at }))
                        .with("reason", error.info()),
                );
                return Source {
                    root: None,
                    diagnostics: reader.diagnostics,
                };
            }
        }
    }
    Source {
        root: reader.root,
        diagnostics: reader.diagnostics,
    }
}

struct Reader<'a, 't> {
    index: &'a LineIndex<'t>,
    file: &'a str,
    diagnostics: Vec<Diagnostic>,
    stack: Vec<Frame>,
    root: Option<Node>,
    documents: usize,
}

impl Reader<'_, '_> {
    fn span(&self, span: &YamlSpan) -> Span {
        Span {
            start: self.index.pos(span.start.line(), span.start.col()),
            end: self.index.pos(span.end.line(), span.end.col()),
        }
    }

    fn refuse(&mut self, rule: RuleId, span: Span) {
        self.diagnostics
            .push(Diagnostic::error(rule).at(self.file, Some(span)));
    }

    fn properties(&mut self, anchor: usize, tagged: bool, span: Span) {
        if anchor != 0 {
            self.refuse(ANCHOR, span);
        }
        if tagged {
            self.refuse(TAG, span);
        }
    }

    /// Handles one event; `false` stops reading.
    fn event(&mut self, event: Event<'_>, yaml_span: YamlSpan) -> bool {
        let span = self.span(&yaml_span);
        match event {
            Event::DocumentStart(_) => {
                self.documents += 1;
                if self.documents > 1 {
                    self.refuse(MULTIPLE_DOCUMENTS, span);
                    return false;
                }
            }
            Event::MappingStart(anchor, tag) => {
                self.properties(anchor, tag.is_some(), span);
                self.stack.push(Frame::Map {
                    start: span.start,
                    entries: Vec::new(),
                    key: Pending::Key,
                });
            }
            Event::SequenceStart(anchor, tag) => {
                self.properties(anchor, tag.is_some(), span);
                self.stack.push(Frame::Seq {
                    start: span.start,
                    items: Vec::new(),
                });
            }
            Event::MappingEnd => {
                if let Some(Frame::Map { start, entries, .. }) = self.stack.pop() {
                    self.complete(Node {
                        value: Value::Map(entries),
                        span: Span {
                            start,
                            end: span.start,
                        },
                    });
                }
            }
            Event::SequenceEnd => {
                if let Some(Frame::Seq { start, items }) = self.stack.pop() {
                    self.complete(Node {
                        value: Value::Seq(items),
                        span: Span {
                            start,
                            end: span.start,
                        },
                    });
                }
            }
            Event::Scalar(text, style, anchor, tag) => {
                self.properties(anchor, tag.is_some(), span);
                if let Some(Frame::Map {
                    key: key @ Pending::Key,
                    ..
                }) = self.stack.last_mut()
                {
                    *key = Pending::Value(Key {
                        text: text.into_owned(),
                        span,
                    });
                    return true;
                }
                let value = self.scalar(&text, style, span);
                self.complete(Node { value, span });
            }
            Event::Alias(_) => {
                self.refuse(ANCHOR, span);
                self.complete(Node {
                    value: Value::Null,
                    span,
                });
            }
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => {}
        }
        true
    }

    /// Places a finished node in its parent, or as the root.
    fn complete(&mut self, node: Node) {
        match self.stack.last_mut() {
            None => self.root = Some(node),
            Some(Frame::Seq { items, .. }) => items.push(node),
            Some(Frame::Map { entries, key, .. }) => match std::mem::replace(key, Pending::Key) {
                Pending::Key => {
                    // A collection used as a key: refused, and its value is dropped.
                    *key = Pending::Skip;
                    self.diagnostics
                        .push(Diagnostic::error(COMPLEX_KEY).at(self.file, Some(node.span)));
                }
                Pending::Skip => {}
                Pending::Value(k) => {
                    if entries.iter().any(|(existing, _)| existing.text == k.text) {
                        let diagnostic = Diagnostic::error(DUPLICATE_KEY)
                            .at(self.file, Some(k.span))
                            .with("key", k.text);
                        self.diagnostics.push(diagnostic);
                    } else {
                        entries.push((k, node));
                    }
                }
            },
        }
    }

    fn scalar(&mut self, text: &str, style: ScalarStyle, span: Span) -> Value {
        if style != ScalarStyle::Plain {
            return Value::Str(text.to_owned());
        }
        resolve_plain(text).unwrap_or_else(|OutOfRange| {
            self.diagnostics.push(
                Diagnostic::error(NUMBER_RANGE)
                    .at(self.file, Some(span))
                    .with("text", text),
            );
            Value::Str(text.to_owned())
        })
    }
}

/// A plain scalar that is an integer outside 64 signed bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OutOfRange;

/// The YAML 1.2 core schema's resolution of a plain scalar.
pub(crate) fn resolve_plain(text: &str) -> Result<Value, OutOfRange> {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Ok(Value::Null),
        "true" | "True" | "TRUE" => return Ok(Value::Bool(true)),
        "false" | "False" | "FALSE" => return Ok(Value::Bool(false)),
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" => {
            return Ok(Value::Float(f64::INFINITY));
        }
        "-.inf" | "-.Inf" | "-.INF" => return Ok(Value::Float(f64::NEG_INFINITY)),
        ".nan" | ".NaN" | ".NAN" => return Ok(Value::Float(f64::NAN)),
        _ => {}
    }
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        return text.parse::<i64>().map(Value::Int).map_err(|_| OutOfRange);
    }
    for (prefix, radix) in [("0o", 8), ("0x", 16)] {
        if let Some(rest) = text.strip_prefix(prefix)
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_digit(radix))
        {
            return i64::from_str_radix(rest, radix)
                .map(Value::Int)
                .map_err(|_| OutOfRange);
        }
    }
    if is_core_float(digits)
        && let Ok(f) = text.parse::<f64>()
    {
        return Ok(Value::Float(f));
    }
    Ok(Value::Str(text.to_owned()))
}

/// `(\.[0-9]+ | [0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?`, without the sign.
fn is_core_float(text: &str) -> bool {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(i) => (&text[..i], Some(&text[i + 1..])),
        None => (text, None),
    };
    let mantissa_ok = match mantissa.split_once('.') {
        Some((int, frac)) => {
            (!int.is_empty() || !frac.is_empty())
                && int.bytes().all(|b| b.is_ascii_digit())
                && frac.bytes().all(|b| b.is_ascii_digit())
                && !(int.is_empty() && frac.is_empty())
        }
        None => !mantissa.is_empty() && mantissa.bytes().all(|b| b.is_ascii_digit()),
    };
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && e.bytes().all(|b| b.is_ascii_digit())
    });
    mantissa_ok && exponent_ok && (mantissa.contains('.') || exponent.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(text: &str) -> Vec<String> {
        read(text, "f.yaml")
            .diagnostics
            .iter()
            .map(|d| d.rule.to_string())
            .collect()
    }

    #[test]
    fn reads_a_small_document_with_spans() {
        let text = "kind: feature\nid: lend.loans\ntitle: \"Prêts 😀\"\nscreens:\n  - id: List\n    title: |\n      Two\n      lines\n";
        let source = read(text, "lend.loans.yaml");
        assert!(source.is_clean(), "{:?}", source.diagnostics);
        let root = source.root.unwrap();
        let title = root.at_pointer("/title").unwrap();
        assert_eq!(title.value, Value::Str("Prêts 😀".into()));
        assert_eq!(
            &text[title.span.start.byte..title.span.end.byte],
            "\"Prêts 😀\""
        );
        let inner = root.at_pointer("/screens/0/title").unwrap();
        assert_eq!(inner.value, Value::Str("Two\nlines\n".into()));
        let key = root.key_at_pointer("/screens/0/id").unwrap();
        assert_eq!((key.span.start.line, key.span.start.column), (5, 5));
        assert_eq!(
            root.to_json(),
            serde_json::json!({"kind": "feature", "id": "lend.loans", "title": "Prêts 😀", "screens": [{"id": "List", "title": "Two\nlines\n"}]})
        );
    }

    // spec: FS-REC-06
    #[test]
    fn refuses_what_sherpa_does_not_accept() {
        assert_eq!(rules("a: 1\na: 2\n"), ["yaml/duplicate-key"]);
        assert_eq!(rules("a: &x 1\nb: *x\n"), ["yaml/anchor", "yaml/anchor"]);
        assert_eq!(rules("a: !custom 1\n"), ["yaml/tag"]);
        assert_eq!(rules("a: 1\n---\nb: 2\n"), ["yaml/multiple-documents"]);
        assert_eq!(rules("? [a, b]\n: 1\n"), ["yaml/complex-key"]);
        assert_eq!(
            rules("a: 99999999999999999999\n"),
            ["yaml/number-out-of-range"]
        );
        let syntax = read("a: [1, 2\n", "f.yaml");
        assert!(syntax.root.is_none());
        assert_eq!(syntax.diagnostics[0].rule.as_str(), "yaml/syntax");
        assert_eq!(syntax.diagnostics[0].file.as_deref(), Some("f.yaml"));
    }

    #[test]
    fn plain_scalars_follow_the_core_schema() {
        let root = read("a: yes\nb: 0o17\nc: 1e3\nd: ~\ne: '1'\nf: -2\ng: .5\nh: 0x1F\ni: TRUE\nj: 1.\nk: .inf\nl: 1_000\nm:\n", "f").root.unwrap();
        let get = |k: &str| root.at_pointer(&format!("/{k}")).unwrap().value.clone();
        assert_eq!(get("a"), Value::Str("yes".into()));
        assert_eq!(get("b"), Value::Int(15));
        assert_eq!(get("c"), Value::Float(1000.0));
        assert_eq!(get("d"), Value::Null);
        assert_eq!(get("e"), Value::Str("1".into()));
        assert_eq!(get("f"), Value::Int(-2));
        assert_eq!(get("g"), Value::Float(0.5));
        assert_eq!(get("h"), Value::Int(31));
        assert_eq!(get("i"), Value::Bool(true));
        assert_eq!(get("j"), Value::Float(1.0));
        assert_eq!(get("k"), Value::Float(f64::INFINITY));
        assert_eq!(get("l"), Value::Str("1_000".into()));
        assert_eq!(get("m"), Value::Null);
    }

    #[test]
    fn an_empty_text_has_no_root() {
        let source = read("", "f");
        assert!(source.root.is_none());
        assert!(source.is_clean());
    }
}
