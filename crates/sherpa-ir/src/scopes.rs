//! `ir/scopes.ts`, the CSV and token helpers of `assets/`, and `containsQuote`.

use crate::js::*;
use serde_json::Value as Json;

/// The types of a list of fields or parameters, by name.
pub fn field_scope(fields: Option<&Json>) -> Scope {
    let mut s = Scope::default();
    for f in arr(fields) {
        s.set(&text(at(f, "id")), &text(at(f, "type")));
    }
    s
}

/// What an expression of a screen may read.
pub fn screen_scope(screen: &Json, with_derived: bool) -> Scope {
    let vs = at(screen, "viewState");
    let mut s = Scope::of(&[("state", "string")]);
    s = s.merged(&field_scope(at(screen, "params")));
    s = s.merged(&field_scope(get(vs, "fields")));
    if with_derived {
        s = s.merged(&field_scope(get(vs, "derived")));
    }
    s
}

pub fn event_of<'a>(machine: Option<&'a Json>, id: &str) -> Option<&'a Json> {
    arr(get(machine, "events"))
        .iter()
        .find(|e| is(at(e, "id"), id))
}

/// `lowerFirst` of a type's ID: the name its invariants use for the value.
pub fn subject_name(type_id: &str) -> String {
    let units: Vec<u16> = type_id.encode_utf16().collect();
    match units.first() {
        None => String::new(),
        Some(&c) => {
            let first = String::from_utf16_lossy(&[c]).to_lowercase();
            format!("{first}{}", String::from_utf16_lossy(&units[1..]))
        }
    }
}

pub fn states_of(transition: &Json) -> Vec<String> {
    match at(transition, "from") {
        Some(Json::Array(a)) => a.iter().map(|x| text(Some(x))).collect(),
        other => vec![text(other)],
    }
}

/// `statesOf(t).includes(state)`, where a non-string `from` never matches.
pub fn leaves(transition: &Json, state: &str) -> bool {
    match at(transition, "from") {
        Some(Json::Array(a)) => a.iter().any(|x| is(Some(x), state)),
        other => is(other, state),
    }
}

pub fn is_terminal(machine: Option<&Json>, state: &str) -> bool {
    arr(get(machine, "states"))
        .iter()
        .any(|s| is(at(s, "id"), state) && at(s, "terminal") == Some(&Json::Bool(true)))
}

pub fn is_ignored(machine: Option<&Json>, state: &str, event: &str) -> bool {
    arr(get(machine, "ignored")).iter().any(|ig| {
        arr(at(ig, "states")).iter().any(|s| is(Some(s), state))
            && arr(at(ig, "events")).iter().any(|e| is(Some(e), event))
    })
}

/// A node of a view, with its path, the item variables of the lists around it and those lists.
pub struct Walked<'a> {
    pub node: &'a Json,
    pub path: Path,
    pub items: Scope,
}

/// Every node of a view, depth first.
pub fn walk_nodes<'a>(nodes: Option<&'a Json>, path: &[Part]) -> Vec<Walked<'a>> {
    let mut out = Vec::new();
    fn go<'a>(nodes: Option<&'a Json>, path: &[Part], items: &Scope, out: &mut Vec<Walked<'a>>) {
        for (n, node) in arr(nodes).iter().enumerate() {
            let here = with(path, &[i(n)]);
            out.push(Walked {
                node,
                path: here.clone(),
                items: items.clone(),
            });
            if truthy(at(node, "children")) {
                let inner = if is(at(node, "kind"), "list") && truthy(at(node, "items")) {
                    let mut s = items.clone();
                    s.set(&text(get(at(node, "items"), "as")), "dyn");
                    s
                } else {
                    items.clone()
                };
                go(
                    at(node, "children"),
                    &with(&here, &[k("children")]),
                    &inner,
                    out,
                );
            }
        }
    }
    go(nodes, path, &Scope::default(), &mut out);
    out
}

/// Splits `alias.name`.
pub fn split_ref(r: &str) -> (Option<String>, String) {
    match r.find('.') {
        Some(d) => (Some(r[..d].to_string()), r[d + 1..].to_string()),
        None => (None, r.to_string()),
    }
}

/// `parseCsv`, over UTF-16 units as JavaScript reads the text.
pub fn parse_csv(src: &str) -> Vec<Vec<String>> {
    let t: Vec<u16> = src.encode_utf16().collect();
    let s = |v: &[u16]| String::from_utf16_lossy(v);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field: Vec<u16> = Vec::new();
    let mut quoted = false;
    let q = '"' as u16;
    let mut n = 0;
    while n < t.len() {
        let c = t[n];
        if quoted {
            if c == q && t.get(n + 1) == Some(&q) {
                field.push(q);
                n += 1;
            } else if c == q {
                quoted = false;
            } else {
                field.push(c);
            }
        } else if c == q && field.is_empty() {
            quoted = true;
        } else if c == ',' as u16 {
            row.push(s(&field));
            field.clear();
        } else if c == '\n' as u16 || c == '\r' as u16 {
            if c == '\r' as u16 && t.get(n + 1) == Some(&('\n' as u16)) {
                n += 1;
            }
            row.push(s(&field));
            field.clear();
            if row.len() > 1 || !row[0].is_empty() {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            field.push(c);
        }
        n += 1;
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(s(&field));
        rows.push(row);
    }
    rows
}

pub struct Catalog {
    pub languages: Vec<String>,
    /// key to language to text, in the order the keys were first written.
    pub texts: Vec<(String, Vec<(String, String)>)>,
}

impl Catalog {
    pub fn text(&self, key: &str) -> Option<&Vec<(String, String)>> {
        self.texts.iter().find(|(k, _)| k == key).map(|(_, t)| t)
    }
}

/// `parseCatalog`: the catalog, or why it is not one.
pub fn parse_catalog(src: &str) -> Result<Catalog, String> {
    let rows = parse_csv(src);
    let Some(header) = rows.first() else {
        return Err("the first line must be \"key\" followed by one language per column".into());
    };
    if header[0] != "key" || header.len() < 2 {
        return Err("the first line must be \"key\" followed by one language per column".into());
    }
    let languages: Vec<String> = header[1..].to_vec();
    let mut texts: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for row in &rows[1..] {
        let key = row.first().cloned().unwrap_or_default();
        if texts.iter().any(|(k, _)| *k == key) {
            return Err(format!("the key {key} is written twice"));
        }
        let mut entry: Vec<(String, String)> = Vec::new();
        for (n, language) in languages.iter().enumerate() {
            let value = row.get(n + 1).cloned().unwrap_or_default();
            match entry.iter_mut().find(|(l, _)| l == language) {
                Some(e) => e.1 = value,
                None => entry.push((language.clone(), value)),
            }
        }
        texts.push((key, entry));
    }
    Ok(Catalog { languages, texts })
}

/// The placeholders of a text, written `{name}`, sorted and without repeats.
pub fn placeholders(src: &str) -> Vec<String> {
    let re = regex::Regex::new(r"\{([A-Za-z][A-Za-z0-9]*)\}").expect("a fixed pattern");
    let mut found: Vec<String> = re.captures_iter(src).map(|c| c[1].to_string()).collect();
    found.sort_by(|a, b| sherpa_js::compare_utf16(a, b));
    found.dedup();
    found
}

/// `tokensByType` then `tokenIndex`: the value a profile constraint reads as `tokens`.
pub fn token_index(tree: &Json) -> Json {
    let mut by_type: Vec<(String, Vec<String>)> = Vec::new();
    fn visit(
        node: &Json,
        path: &mut Vec<String>,
        inherited: Option<String>,
        out: &mut Vec<(String, Vec<String>)>,
    ) {
        let Json::Object(record) = node else { return };
        let ty = match record.get("$type") {
            Some(Json::String(t)) => Some(t.clone()),
            _ => inherited,
        };
        if record.contains_key("$value") {
            if let Some(t) = ty {
                let p = path.join(".");
                match out.iter_mut().find(|(k, _)| *k == t) {
                    Some(e) => e.1.push(p),
                    None => out.push((t, vec![p])),
                }
            }
            return;
        }
        for (name, child) in sherpa_js::js_entries(record) {
            if !name.starts_with('$') {
                path.push(name.clone());
                visit(child, path, ty.clone(), out);
                path.pop();
            }
        }
    }
    visit(tree, &mut Vec::new(), None, &mut by_type);
    let mut index = Obj::new();
    for key in ["durations", "cubicBeziers", "transitions"] {
        index.insert(key.into(), Json::Array(Vec::new()));
    }
    for (t, paths) in by_type {
        index.insert(
            format!("{t}s"),
            Json::Array(paths.into_iter().map(Json::String).collect()),
        );
    }
    Json::Object(index)
}

/// `containsQuote`: white space squeezed, an empty quote is in nothing.
pub fn contains_quote(src: &str, quote: &str) -> bool {
    let squeeze = |s: &str| {
        s.split(crate::scopes::is_js_space)
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let q = squeeze(quote);
    !q.is_empty() && squeeze(src).contains(&q)
}

/// JavaScript's `\s`.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}
