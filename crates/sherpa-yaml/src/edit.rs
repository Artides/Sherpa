//! The IR editor (S7-R2, OD-30): `set` and `delete` by path on a YAML text, keeping everything the edit does not touch
//! as it was, comments and layout included. The edit is made on the text: the node is found by its range, and only the
//! pair or item it changes is written again, by the engine's own emitter. The paths and their errors are those of
//! eemeli/yaml's `setIn` and `deleteIn`, which the TypeScript engine's operations use; the bytes are not (no eemeli
//! compatibility, OD-30): the result reads as the same data.

use crate::compose::{Kind, Node, Pair};
use crate::document::SourceDocument;
use crate::scalars::Value as Scalar;
use crate::write::{double_quoted, inline, is_block, key_text, plain_ok, write_map, write_seq};
use serde_json::{Map, Value};

type R<T> = Result<T, String>;

/// A text being edited, as UTF-16 units: the ranges of the parsed nodes count them.
struct Text {
    buf: Vec<u16>,
}

impl Text {
    fn slice(&self, a: usize, b: usize) -> String {
        String::from_utf16_lossy(&self.buf[a.min(self.buf.len())..b.min(self.buf.len())])
    }

    fn line_start(&self, at: usize) -> usize {
        self.buf[..at.min(self.buf.len())]
            .iter()
            .rposition(|c| *c == u16::from(b'\n'))
            .map_or(0, |n| n + 1)
    }

    fn column(&self, at: usize) -> usize {
        at - self.line_start(at)
    }

    /// Where the line that holds `at` ends, after its line break; `at` itself when it starts a line.
    fn after_line(&self, at: usize) -> usize {
        if at > 0 && self.buf.get(at - 1) == Some(&u16::from(b'\n')) {
            return at;
        }
        match self.buf[at.min(self.buf.len())..]
            .iter()
            .position(|c| *c == u16::from(b'\n'))
        {
            Some(n) => at + n + 1,
            None => self.buf.len(),
        }
    }

    fn only_spaces(&self, a: usize, b: usize) -> bool {
        self.buf[a..b].iter().all(|c| *c == u16::from(b' '))
    }

    fn splice(&mut self, a: usize, b: usize, with: &str) {
        let units: Vec<u16> = with.encode_utf16().collect();
        self.buf.splice(a..b, units);
    }

    /// Puts `with` in place of `[a, b)`, keeping the line break the region ended with, and only that.
    fn replace(&mut self, a: usize, b: usize, with: &str) {
        let ended = b > a && self.buf.get(b - 1) == Some(&u16::from(b'\n'));
        let mut text = with.trim_end_matches('\n').to_string();
        if ended {
            text.push('\n');
        }
        self.splice(a, b, &text);
    }

    /// Inserts whole lines after the line that holds `at`.
    fn insert_lines(&mut self, at: usize, lines: &str) {
        let pos = self.after_line(at);
        if pos == self.buf.len() && pos > 0 && self.buf[pos - 1] != u16::from(b'\n') {
            self.splice(pos, pos, &format!("\n{lines}"));
        } else {
            self.splice(pos, pos, lines);
        }
    }
}

/// A path step as text, as JavaScript writes it in a template.
fn step_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => sherpa_js::js_number(n.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

fn not_a_collection(key: &Value, rest: &[Value]) -> String {
    format!(
        "Expected YAML collection at {}. Remaining path: {}",
        step_text(key),
        rest.iter().map(step_text).collect::<Vec<_>>().join(",")
    )
}

/// `Number(text)`, for the texts a path holds.
fn js_number_of(s: &str) -> f64 {
    let t = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = t.strip_prefix(prefix) {
            return u128::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if t.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) {
        t.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// `asItemIndex`: a whole number, or a text that is one.
fn item_index(key: &Value) -> Option<usize> {
    let n = match key {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) if !s.is_empty() => js_number_of(s),
        _ => return None,
    };
    (n.fract() == 0.0 && n >= 0.0 && n.is_finite()).then_some(n as usize)
}

/// Whether a pair's key is the path step, as `findPair` compares them (`===` on the scalar's value).
fn key_is(pair: &Pair, key: &Value) -> bool {
    match (&pair.key.kind, key) {
        (Kind::Scalar(Scalar::Str(s)), Value::String(k)) => {
            *s == k.encode_utf16().collect::<Vec<u16>>()
        }
        (Kind::Scalar(Scalar::Num(a)), Value::Number(b)) => Some(*a) == b.as_f64(),
        (Kind::Scalar(Scalar::Bool(a)), Value::Bool(b)) => a == b,
        (Kind::Scalar(Scalar::Null), Value::Null) => true,
        _ => false,
    }
}

fn is_collection(n: &Node) -> bool {
    matches!(n.kind, Kind::Map(_) | Kind::Seq(_))
}

/// `collectionFromPath`: the value at the end of the steps not there yet. A hole of a list is null.
fn from_path(rest: &[Value], value: &Value) -> Value {
    let mut v = value.clone();
    for k in rest.iter().rev() {
        v = match k {
            Value::Number(n) if n.as_f64().is_some_and(|x| x.fract() == 0.0 && x >= 0.0) => {
                let i = n.as_f64().unwrap_or(0.0) as usize;
                let mut a = vec![Value::Null; i];
                a.push(v);
                Value::Array(a)
            }
            _ => {
                let mut m = Map::new();
                m.insert(step_text(k), v);
                Value::Object(m)
            }
        };
    }
    v
}

/// A value in a flow collection.
fn flow(v: &Value) -> String {
    match v {
        Value::String(s) => {
            if plain_ok(s) {
                s.clone()
            } else {
                double_quoted(s)
            }
        }
        Value::Array(a) => format!("[{}]", a.iter().map(flow).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, x)| format!("{}: {}", key_text(k), flow(x)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        other => inline(other, ""),
    }
}

fn one(key: &str, value: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert(key.to_string(), value.clone());
    m
}

/// The end of a pair's text: its value's, or its key's and the `:` after it.
fn pair_end(t: &Text, pair: &Pair) -> usize {
    match &pair.value {
        Some(v) => v.range[1].max(pair.key.range[1]),
        None => {
            let from = pair.key.range[1];
            t.buf[from..]
                .iter()
                .position(|c| *c == u16::from(b':'))
                .map_or(from, |n| from + n + 1)
        }
    }
}

/// The `-` of a block sequence's item.
fn dash_of(t: &Text, item: &Node) -> usize {
    let mut at = item.range[0];
    while at > 0 && t.buf[at - 1] == u16::from(b' ') {
        at -= 1;
    }
    if at > 0 && t.buf[at - 1] == u16::from(b'-') {
        at - 1
    } else {
        item.range[0]
    }
}

/// A comment on the line of a key, between the key and a value that starts on a later line.
fn key_comment(t: &Text, pair: &Pair) -> String {
    let Some(v) = &pair.value else {
        return String::new();
    };
    let between = &t.buf[pair.key.range[1]..v.range[0].max(pair.key.range[1])];
    let line_end = between
        .iter()
        .position(|c| *c == u16::from(b'\n'))
        .unwrap_or(between.len());
    match between[..line_end]
        .iter()
        .position(|c| *c == u16::from(b'#'))
    {
        Some(n) if line_end < between.len() => format!(
            " {}",
            String::from_utf16_lossy(&between[n..line_end]).trim_end()
        ),
        _ => String::new(),
    }
}

fn set_pair(t: &mut Text, map: &Node, pair: &Pair, value: &Value) {
    if map.flow {
        match &pair.value {
            Some(v) => {
                let pad = if v.range[0] > 0 && t.buf[v.range[0] - 1] == u16::from(b':') {
                    " "
                } else {
                    ""
                };
                t.splice(v.range[0], v.range[1], &format!("{pad}{}", flow(value)));
            }
            None => {
                let end = pair_end(t, pair);
                t.splice(end, end, &format!(" {}", flow(value)));
            }
        }
        return;
    }
    let start = pair.key.range[0];
    let indent = " ".repeat(t.column(start));
    let inner = format!("{indent}  ");
    let key = t.slice(pair.key.range[0], pair.key.range[1]);
    let comment = key_comment(t, pair);
    let text = if is_block(value) {
        let mut body = String::new();
        match value {
            Value::Object(m) => write_map(m, &inner, &mut body),
            Value::Array(a) => write_seq(a, &inner, &mut body),
            _ => {}
        }
        format!("{key}:{comment}\n{body}")
    } else {
        format!("{key}: {}{comment}", inline(value, &inner))
    };
    let end = pair_end(t, pair);
    t.replace(start, end, &text);
}

fn add_pair(t: &mut Text, map: &Node, pairs: &[Pair], key: &str, value: &Value) {
    if map.flow {
        let entry = format!("{}: {}", key_text(key), flow(value));
        match pairs.last() {
            None => t.splice(map.range[0], map.range[1], &format!("{{{entry}}}")),
            Some(last) => {
                let end = pair_end(t, last);
                t.splice(end, end, &format!(", {entry}"));
            }
        }
        return;
    }
    let Some(first) = pairs.first() else { return };
    let indent = " ".repeat(t.column(first.key.range[0]));
    let mut lines = String::new();
    write_map(&one(key, value), &indent, &mut lines);
    let end = pair_end(t, pairs.last().unwrap_or(first));
    t.insert_lines(
        end.saturating_sub(usize::from(end > 0 && t.buf[end - 1] == u16::from(b'\n'))),
        &lines,
    );
}

fn set_item(t: &mut Text, seq: &Node, item: &Node, value: &Value) {
    if seq.flow {
        t.splice(item.range[0], item.range[1], &flow(value));
        return;
    }
    let dash = dash_of(t, item);
    let indent = " ".repeat(t.column(dash));
    let mut lines = String::new();
    write_seq(std::slice::from_ref(value), &indent, &mut lines);
    t.replace(
        dash,
        item.range[1].max(dash + 1),
        lines.trim_start_matches(' '),
    );
}

fn add_items(t: &mut Text, seq: &Node, items: &[Node], values: &[Value]) {
    if seq.flow {
        let text = values.iter().map(flow).collect::<Vec<_>>().join(", ");
        match items.last() {
            None => t.splice(seq.range[0], seq.range[1], &format!("[{text}]")),
            Some(last) => t.splice(last.range[1], last.range[1], &format!(", {text}")),
        }
        return;
    }
    let Some(first) = items.first() else { return };
    let indent = " ".repeat(t.column(dash_of(t, first)));
    let mut lines = String::new();
    write_seq(values, &indent, &mut lines);
    let end = items.last().unwrap_or(first).range[1];
    t.insert_lines(
        end.saturating_sub(usize::from(end > 0 && t.buf[end - 1] == u16::from(b'\n'))),
        &lines,
    );
}

/// A collection left with nothing: `{}` or `[]` in its place.
fn empty(t: &mut Text, node: &Node, with: &str) {
    t.replace(node.range[0], node.range[1], with);
}

fn remove_pair(t: &mut Text, map: &Node, pairs: &[Pair], n: usize) {
    if pairs.len() == 1 {
        return empty(t, map, "{}");
    }
    let pair = &pairs[n];
    let end = pair_end(t, pair);
    if map.flow {
        if n + 1 < pairs.len() {
            t.splice(pair.key.range[0], pairs[n + 1].key.range[0], "");
        } else {
            t.splice(pair_end(t, &pairs[n - 1]), end, "");
        }
        return;
    }
    let start = pair.key.range[0];
    let line = t.line_start(start);
    if t.only_spaces(line, start) {
        let to = t.after_line(end.saturating_sub(usize::from(
            end > start && t.buf[end - 1] == u16::from(b'\n'),
        )));
        t.splice(line, to, "");
    } else {
        t.splice(start, pairs[n + 1].key.range[0], "");
    }
}

fn remove_item(t: &mut Text, seq: &Node, items: &[Node], n: usize) {
    if items.len() == 1 {
        return empty(t, seq, "[]");
    }
    let item = &items[n];
    if seq.flow {
        if n + 1 < items.len() {
            t.splice(item.range[0], items[n + 1].range[0], "");
        } else {
            t.splice(items[n - 1].range[1], item.range[1], "");
        }
        return;
    }
    let dash = dash_of(t, item);
    let line = t.line_start(dash);
    let end = item.range[1].max(dash + 1);
    if t.only_spaces(line, dash) {
        let to = t.after_line(end.saturating_sub(usize::from(t.buf[end - 1] == u16::from(b'\n'))));
        t.splice(line, to, "");
    } else {
        t.splice(dash, dash_of(t, &items[n + 1]), "");
    }
}

fn set_node(t: &mut Text, node: &Node, path: &[Value], value: &Value) -> R<()> {
    let (key, rest) = (&path[0], &path[1..]);
    match &node.kind {
        Kind::Map(pairs) => {
            let found = pairs.iter().find(|p| key_is(p, key));
            match (found, rest.is_empty()) {
                (Some(p), true) => set_pair(t, node, p, value),
                (None, true) => add_pair(t, node, pairs, &step_text(key), value),
                (Some(p), false) => match &p.value {
                    Some(v) if is_collection(v) => return set_node(t, v, rest, value),
                    None => set_pair(t, node, p, &from_path(rest, value)),
                    Some(_) => return Err(not_a_collection(key, rest)),
                },
                (None, false) => add_pair(t, node, pairs, &step_text(key), &from_path(rest, value)),
            }
        }
        Kind::Seq(items) => {
            let index = item_index(key);
            let value = if rest.is_empty() {
                value.clone()
            } else {
                match index.and_then(|i| items.get(i)) {
                    Some(v) if is_collection(v) => return set_node(t, v, rest, value),
                    Some(_) => return Err(not_a_collection(key, rest)),
                    None => from_path(rest, value),
                }
            };
            let Some(i) = index else {
                return Err(format!("Expected a valid index, not {}.", step_text(key)));
            };
            match items.get(i) {
                Some(item) => set_item(t, node, item, &value),
                None => {
                    let mut values = vec![Value::Null; i - items.len()];
                    values.push(value);
                    add_items(t, node, items, &values);
                }
            }
        }
        _ => return Err(not_a_collection(key, rest)),
    }
    Ok(())
}

fn delete_node(t: &mut Text, node: &Node, path: &[Value]) -> R<()> {
    let (key, rest) = (&path[0], &path[1..]);
    let child = match &node.kind {
        Kind::Map(pairs) => {
            let found = pairs.iter().position(|p| key_is(p, key));
            if rest.is_empty() {
                if let Some(n) = found {
                    remove_pair(t, node, pairs, n);
                }
                return Ok(());
            }
            found.and_then(|n| pairs[n].value.as_ref())
        }
        Kind::Seq(items) => {
            let index = item_index(key);
            if rest.is_empty() {
                if let Some(n) = index.filter(|n| *n < items.len()) {
                    remove_item(t, node, items, n);
                }
                return Ok(());
            }
            index.and_then(|i| items.get(i))
        }
        _ => None,
    };
    match child {
        Some(c) if is_collection(c) => delete_node(t, c, rest),
        _ => Err(not_a_collection(key, rest)),
    }
}

fn parsed(text: &str) -> R<SourceDocument> {
    let doc = SourceDocument::parse(text)?;
    if !doc.syntax.is_empty() {
        return Err("Document with errors cannot be stringified".into());
    }
    Ok(doc)
}

const NOT_A_DOCUMENT_COLLECTION: &str = "Expected a YAML collection as document contents";

/// `doc.setIn(path, value)`.
pub fn set_in(text: &str, path: &[Value], value: &Value) -> R<String> {
    let doc = parsed(text)?;
    if path.is_empty() {
        return Ok(crate::write::stringify(value));
    }
    let mut t = Text {
        buf: text.encode_utf16().collect(),
    };
    match &doc.doc.contents {
        None => {
            let mut out = text.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&crate::write::stringify(&from_path(path, value)));
            return Ok(out);
        }
        Some(node) if is_collection(node) => set_node(&mut t, node, path, value)?,
        Some(node)
            if matches!(node.kind, Kind::Scalar(Scalar::Null))
                && node.range[0] == node.range[1] =>
        {
            t.splice(
                node.range[0],
                node.range[1],
                &crate::write::stringify(&from_path(path, value)),
            );
        }
        Some(_) => return Err(NOT_A_DOCUMENT_COLLECTION.into()),
    }
    Ok(String::from_utf16_lossy(&t.buf))
}

/// `doc.deleteIn(path)`.
pub fn delete_in(text: &str, path: &[Value]) -> R<String> {
    let doc = parsed(text)?;
    if path.is_empty() {
        return Ok(if doc.doc.contents.is_none() {
            text.to_string()
        } else {
            String::new()
        });
    }
    let mut t = Text {
        buf: text.encode_utf16().collect(),
    };
    match &doc.doc.contents {
        Some(node) if is_collection(node) => delete_node(&mut t, node, path)?,
        _ => return Err(NOT_A_DOCUMENT_COLLECTION.into()),
    }
    Ok(String::from_utf16_lossy(&t.buf))
}

/// A `set` operation of the log: the paths removed, then the values set, each on the text the one before gave.
pub fn apply_set(text: &str, set: &[(Vec<Value>, Value)], remove: &[Vec<Value>]) -> R<String> {
    let mut out = text.to_string();
    for path in remove {
        out = delete_in(&out, path)?;
    }
    for (path, value) in set {
        out = set_in(&out, path, value)?;
    }
    Ok(out)
}
