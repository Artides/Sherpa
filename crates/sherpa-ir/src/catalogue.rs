//! String catalogues (`format: strings`): RFC 4180 CSV, a `key` column, then one column per language.

use std::collections::{BTreeMap, BTreeSet};

/// A catalogue: for each key, its text in each language that has one (empty cells left out).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalogue {
    /// The languages of the header, in order.
    pub languages: Vec<String>,
    /// Text by key, then by language.
    pub texts: BTreeMap<String, BTreeMap<String, String>>,
}

impl Catalogue {
    /// Reads a catalogue's text.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let rows = rows(text);
        let Some((head, body)) = rows.split_first() else {
            return Self::default();
        };
        let languages: Vec<String> = head.iter().skip(1).cloned().collect();
        let mut texts = BTreeMap::new();
        for row in body {
            let Some(key) = row.first() else { continue };
            let by_language = languages
                .iter()
                .zip(row.iter().skip(1))
                .filter(|(_, t)| !t.is_empty())
                .map(|(l, t)| (l.clone(), t.clone()))
                .collect();
            texts.insert(key.clone(), by_language);
        }
        Self { languages, texts }
    }

    /// The text of `key` in `language`.
    #[must_use]
    pub fn text(&self, key: &str, language: &str) -> Option<&str> {
        self.texts.get(key)?.get(language).map(String::as_str)
    }
}

/// The names of the `{name}` placeholders of a text.
#[must_use]
pub fn placeholders(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        out.insert(after[..close].to_owned());
        rest = &after[close + 1..];
    }
    out
}

/// Replaces each `{name}` placeholder of `text` with its argument; a placeholder with no argument is
/// kept as written.
#[must_use]
pub fn fill(text: &str, args: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            rest = &rest[open..];
            break;
        };
        let name = &after[..close];
        if let Some(value) = args.get(name) {
            out.push_str(value);
        } else {
            out.push('{');
            out.push_str(name);
            out.push('}');
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// RFC 4180 rows: commas, double-quoted fields with `""` escapes, LF or CRLF line ends.
#[must_use]
pub fn rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match (quoted, ch) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (false, '"') if field.is_empty() => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (_, _) => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}
