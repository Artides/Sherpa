//! YAML as the Rust engine writes it (S7-R1, 0198). Not the TypeScript engine's bytes (OD-30): a block-style writer whose
//! output the TypeScript engine's parser, and this crate's, read back as the same data.

use crate::scalars::CoreTag;
use serde_json::Value;

/// The YAML text of a value, ending with a newline.
pub fn stringify(value: &Value) -> String {
    let mut out = String::new();
    match value {
        Value::Object(map) if !map.is_empty() => write_map(map, "", &mut out),
        Value::Array(items) if !items.is_empty() => write_seq(items, "", &mut out),
        _ => {
            out.push_str(&inline(value, ""));
            out.push('\n');
        }
    }
    out
}

/// A value that fits after `key: ` or `- `, or None for a non-empty collection.
pub(crate) fn inline(value: &Value, indent: &str) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => sherpa_js::js_number(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => string(s, indent),
        Value::Array(_) => "[]".into(),
        Value::Object(_) => "{}".into(),
    }
}

pub(crate) fn is_block(value: &Value) -> bool {
    matches!(value, Value::Array(a) if !a.is_empty())
        || matches!(value, Value::Object(m) if !m.is_empty())
}

pub(crate) fn write_map(map: &serde_json::Map<String, Value>, indent: &str, out: &mut String) {
    let mut first = true;
    for (key, value) in map {
        // The first entry of a map that is a sequence item follows its `- `.
        if !first || out.is_empty() || out.ends_with('\n') {
            out.push_str(indent);
        }
        first = false;
        let k = key_text(key);
        let explicit = k.encode_utf16().count() > 1000;
        if explicit {
            out.push_str(&format!("? {k}\n{indent}:"));
        } else {
            out.push_str(&k);
            out.push(':');
        }
        let inner = format!("{indent}  ");
        match value {
            Value::Object(m) if !m.is_empty() => {
                out.push('\n');
                write_map(m, &inner, out);
            }
            Value::Array(a) if !a.is_empty() => {
                out.push('\n');
                write_seq(a, &inner, out);
            }
            _ => {
                out.push(' ');
                out.push_str(&inline(value, &inner));
                out.push('\n');
            }
        }
    }
}

pub(crate) fn write_seq(items: &[Value], indent: &str, out: &mut String) {
    for item in items {
        out.push_str(indent);
        out.push_str("- ");
        let inner = format!("{indent}  ");
        match item {
            Value::Object(m) if !m.is_empty() => write_map(m, &inner, out),
            Value::Array(a) if !a.is_empty() => {
                // A sequence in a sequence: `- - x`, the inner items under the first one.
                let mut nested = String::new();
                write_seq(a, &inner, &mut nested);
                out.push_str(nested.trim_start_matches(' '));
            }
            _ => {
                out.push_str(&inline(item, &inner));
                out.push('\n');
            }
        }
    }
    let _ = is_block;
}

/// A key: plain when nothing could read it otherwise, else double-quoted.
pub(crate) fn key_text(key: &str) -> String {
    if plain_ok(key) {
        key.into()
    } else {
        double_quoted(key)
    }
}

/// Whether a string can be written plain and read back as the same string, wherever it stands (at the start of a line too).
pub(crate) fn plain_ok(s: &str) -> bool {
    let Some(first) = s.chars().next() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric() || first == '_' || first == '/' || first == '(') {
        return false;
    }
    if s.ends_with(' ') || s.contains("  ") {
        return false;
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || " _./()+-@=".contains(c))
    {
        return false;
    }
    !CoreTag::DEFAULTS
        .into_iter()
        .any(|t| t != CoreTag::Str && t.test(s))
}

/// A string value: plain, a literal block for text of several lines, or double-quoted.
pub(crate) fn string(s: &str, indent: &str) -> String {
    if plain_ok(s) {
        return s.into();
    }
    if let Some(block) = literal_block(s, indent) {
        return block;
    }
    double_quoted(s)
}

/// YAML's printable characters (1.2, c-printable) less the line breaks a literal block would change.
fn printable(c: char) -> bool {
    matches!(c as u32, 0x09 | 0x0A | 0x20..=0x7E | 0xA0..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
        && c != '\u{FEFF}'
}

/// A literal block (`|`, `|-` or `|+`) for a string of several lines, when it reads back as the same string.
fn literal_block(s: &str, indent: &str) -> Option<String> {
    if !s.contains('\n') || !s.chars().all(printable) {
        return None;
    }
    let body = s.trim_end_matches('\n');
    let trailing = s.len() - body.len();
    if body.is_empty() {
        return None;
    }
    let lines: Vec<&str> = body.split('\n').collect();
    // The first line with text sets the indentation: one that starts with a space or a tab would lose it; the clipped and kept blocks lose trailing
    // spaces of lines only of spaces at the end: those strings are quoted instead.
    let first = lines.iter().find(|l| !l.is_empty());
    if first.is_none_or(|l| l.starts_with([' ', '\t']))
        || lines.last().is_some_and(|l| l.trim().is_empty())
    {
        return None;
    }
    let chomp = match trailing {
        0 => "-",
        1 => "",
        _ => "+",
    };
    let inner = if indent.is_empty() {
        "  ".to_string()
    } else {
        indent.to_string()
    };
    let mut out = format!("|{chomp}");
    for line in &lines {
        out.push('\n');
        if !line.is_empty() {
            out.push_str(&inner);
            out.push_str(line);
        }
    }
    for _ in 1..trailing {
        out.push('\n');
    }
    Some(out)
}

/// A double-quoted string: every character outside printable ASCII and the printable rest of Unicode is escaped.
pub(crate) fn double_quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c if (c as u32) < 0x20 || (0x7F..0xA0).contains(&(c as u32)) || !printable(c) => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{unit:04X}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
