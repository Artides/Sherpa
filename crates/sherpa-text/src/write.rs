//! The deterministic YAML writer: the same data always gives the same bytes, and reading them back
//! gives the same data.
//!
//! Style is fixed: block mappings and sequences indented by two spaces, keys in the data's order,
//! strings plain when that reads back as the same string, literal blocks for multi-line text, and
//! double quotes otherwise. Empty collections are written `{}` and `[]`.

use std::fmt::Write as _;

use serde_json::{Map, Value};

use crate::node::Value as Yaml;
use crate::read::resolve_plain;

/// Why a value cannot be written.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum WriteError {
    /// An integer above `i64::MAX`, which sherpa's reader does not accept.
    #[error("the integer {0} does not fit in 64 signed bits")]
    IntegerRange(u64),
}

/// The YAML text of `value`, ending with a newline.
///
/// # Errors
///
/// [`WriteError::IntegerRange`] for an unsigned integer above `i64::MAX`.
pub fn to_yaml(value: &Value) -> Result<String, WriteError> {
    let mut out = String::new();
    match value {
        Value::Object(map) if !map.is_empty() => write_map(map, 0, &mut out)?,
        Value::Array(items) if !items.is_empty() => write_seq(items, 0, &mut out)?,
        _ => {
            write_inline(value, 0, &mut out)?;
            out.push('\n');
        }
    }
    Ok(out)
}

fn indent(out: &mut String, n: usize) {
    out.extend(std::iter::repeat_n(' ', n));
}

fn is_block(value: &Value) -> bool {
    matches!(value, Value::Object(m) if !m.is_empty())
        || matches!(value, Value::Array(a) if !a.is_empty())
}

fn write_map(map: &Map<String, Value>, at: usize, out: &mut String) -> Result<(), WriteError> {
    for (i, (key, value)) in map.iter().enumerate() {
        if i > 0 {
            indent(out, at);
        }
        write_string(key, at, false, out);
        out.push(':');
        match value {
            Value::Object(m) if !m.is_empty() => {
                out.push('\n');
                indent(out, at + 2);
                write_map(m, at + 2, out)?;
            }
            Value::Array(a) if !a.is_empty() => {
                out.push('\n');
                indent(out, at + 2);
                write_seq(a, at + 2, out)?;
            }
            _ => {
                out.push(' ');
                write_inline(value, at + 2, out)?;
                out.push('\n');
            }
        }
    }
    Ok(())
}

fn write_seq(items: &[Value], at: usize, out: &mut String) -> Result<(), WriteError> {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            indent(out, at);
        }
        out.push_str("- ");
        if is_block(item) {
            match item {
                Value::Object(m) => write_map(m, at + 2, out)?,
                Value::Array(a) => write_seq(a, at + 2, out)?,
                _ => {}
            }
        } else {
            write_inline(item, at + 2, out)?;
            out.push('\n');
        }
    }
    Ok(())
}

/// A scalar or an empty collection. `at` is the indentation of the value's lines, for literal blocks.
fn write_inline(value: &Value, at: usize, out: &mut String) -> Result<(), WriteError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                let _ = write!(out, "{i}");
            } else if let Some(u) = n.as_u64() {
                return Err(WriteError::IntegerRange(u));
            } else if let Some(f) = n.as_f64() {
                write_float(f, out);
            }
        }
        Value::String(s) => write_string(s, at, true, out),
        Value::Array(_) => out.push_str("[]"),
        Value::Object(_) => out.push_str("{}"),
    }
    Ok(())
}

fn write_float(f: f64, out: &mut String) {
    let text = f.to_string();
    // A float must read back as a float: `1` would be an integer.
    if text.contains(['.', 'e', 'E']) {
        out.push_str(&text);
    } else {
        let _ = write!(out, "{text}.0");
    }
}

fn write_string(s: &str, at: usize, allow_block: bool, out: &mut String) {
    if allow_block && literal_block_fits(s) {
        let trailing = s.len() - s.trim_end_matches('\n').len();
        out.push_str(match trailing {
            0 => "|-",
            1 => "|",
            _ => "|+",
        });
        out.push('\n');
        let body = s.strip_suffix('\n').unwrap_or(s);
        for line in body.split('\n') {
            if !line.is_empty() {
                indent(out, at);
                out.push_str(line);
            }
            out.push('\n');
        }
        // The newline after the last content line is the block's own; drop ours.
        out.pop();
    } else if plain_fits(s) {
        out.push_str(s);
    } else {
        write_quoted(s, out);
    }
}

/// A literal block keeps the text exactly when it has a line break, no character that needs escaping,
/// a first line that does not start with a space (which would need an indentation indicator), and no
/// line that starts with a tab.
fn literal_block_fits(s: &str) -> bool {
    s.contains('\n')
        && !s.trim_end_matches('\n').is_empty()
        && !s.starts_with([' ', '\n'])
        && !s.split('\n').any(|line| line.starts_with('\t'))
        && s.chars()
            .all(|c| c == '\n' || c == '\t' || !needs_escape(c))
}

/// Plain style keeps the text when it reads back as this same string.
fn plain_fits(s: &str) -> bool {
    const INDICATORS: &[char] = &[
        '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@',
        '`',
    ];
    !s.is_empty()
        && !s.starts_with(INDICATORS)
        && !s.starts_with(char::is_whitespace)
        && !s.ends_with(char::is_whitespace)
        && !s.ends_with(':')
        && !s.contains(": ")
        && !s.contains(" #")
        && !s.contains('\t')
        && s.chars().all(|c| !needs_escape(c) && c != '\n')
        && matches!(resolve_plain(s), Ok(Yaml::Str(_)))
}

fn needs_escape(c: char) -> bool {
    c.is_control() || matches!(c, '\u{feff}' | '\u{2028}' | '\u{2029}')
}

fn write_quoted(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if needs_escape(c) => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::read;
    use proptest::prelude::*;
    use serde_json::json;

    fn round_trip(value: &Value) -> Value {
        let text = to_yaml(value).unwrap();
        let source = read(&text, "f.yaml");
        assert!(source.is_clean(), "{text}\n{:?}", source.diagnostics);
        source.root.map_or(Value::Null, |n| n.to_json())
    }

    // spec: FS-REC-05
    #[test]
    fn writes_a_fixed_style() {
        let value = json!({
            "kind": "feature",
            "id": "lend.loans",
            "title": "Prêts: 😀",
            "count": 2,
            "ratio": 1.0,
            "empty": [],
            "none": {},
            "flag": "true",
            "screens": [{"id": "List", "notes": "Two\nlines\n", "tags": ["a", "b"]}, "plain"],
        });
        let text = to_yaml(&value).unwrap();
        assert_eq!(
            text,
            "kind: feature\nid: lend.loans\ntitle: \"Prêts: 😀\"\ncount: 2\nratio: 1.0\nempty: []\nnone: {}\nflag: \"true\"\nscreens:\n  - id: List\n    notes: |\n      Two\n      lines\n    tags:\n      - a\n      - b\n  - plain\n"
        );
        assert_eq!(round_trip(&value), value);
    }

    // spec: FS-REC-05
    #[test]
    fn literal_block_chomping() {
        for s in ["a\nb", "a\nb\n", "a\nb\n\n", "a\n\nb\n", "tab\there\nx"] {
            assert_eq!(round_trip(&json!({ "t": s })), json!({ "t": s }), "{s:?}");
        }
    }

    #[test]
    fn large_unsigned_integers_are_refused() {
        assert_eq!(
            to_yaml(&json!({"n": u64::MAX})),
            Err(WriteError::IntegerRange(u64::MAX))
        );
    }

    fn arb_json() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::Bool),
            any::<i64>().prop_map(Value::from),
            any::<f64>()
                .prop_filter("finite", |f| f.is_finite())
                .prop_map(Value::from),
            any::<String>().prop_map(Value::String),
            "[ -~\n\t:#'\"-]{0,12}".prop_map(Value::String),
        ];
        leaf.prop_recursive(4, 48, 6, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
                prop::collection::vec((any::<String>(), inner), 0..5)
                    .prop_map(|entries| Value::Object(entries.into_iter().collect())),
            ]
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2000))]

        // spec: FS-REC-06
        #[test]
        fn read_of_write_is_identity(value in arb_json()) {
            prop_assert_eq!(round_trip(&value), value);
        }

        // spec: FS-REC-05
        #[test]
        fn writing_is_deterministic(value in arb_json()) {
            prop_assert_eq!(to_yaml(&value).unwrap(), to_yaml(&value).unwrap());
        }
    }
}
