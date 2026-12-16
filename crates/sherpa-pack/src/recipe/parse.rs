//! The parsers of captures and read steps (FS-PACK-31; decision 0209).

use std::collections::BTreeMap;
use std::io::Cursor;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sherpa_expr::{Key, Val};

use crate::model::Parse;

/// The value `bytes` give under `how`, or why they cannot be read.
pub(super) fn parse(
    bytes: &[u8],
    how: Parse,
    pattern: Option<&str>,
    elements: Option<&str>,
) -> Result<Val, String> {
    let strings = |items: Vec<String>| Val::List(items.into_iter().map(Val::String).collect());
    match how {
        Parse::Text => text(bytes).map(|t| Val::String(t.to_owned())),
        Parse::Lines => Ok(strings(text(bytes)?.lines().map(str::to_owned).collect())),
        Parse::Regex => regex(text(bytes)?, pattern.ok_or("no pattern")?),
        Parse::Json => serde_json::from_slice::<serde_json::Value>(bytes)
            .map(|v| Val::from_json(&v))
            .map_err(|e| e.to_string()),
        Parse::Jsonl => text(bytes)?
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                serde_json::from_str::<serde_json::Value>(l)
                    .map(|v| Val::from_json(&v))
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<_, _>>()
            .map(Val::List),
        Parse::Plist => plist::Value::from_reader(Cursor::new(bytes))
            .map(|v| from_plist(&v))
            .map_err(|e| e.to_string()),
        Parse::Xml => xml(text(bytes)?, elements),
    }
}

fn text(bytes: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(bytes).map_err(|e| format!("not UTF-8: {e}"))
}

/// One map per match, from each named group to the text it matched; `""` for a group that did not
/// take part.
fn regex(text: &str, pattern: &str) -> Result<Val, String> {
    let re = regex::Regex::new(pattern).map_err(|e| e.to_string())?;
    let names: Vec<&str> = re.capture_names().flatten().collect();
    Ok(Val::List(
        re.captures_iter(text)
            .map(|caps| {
                Val::Map(
                    names
                        .iter()
                        .map(|n| {
                            let matched = caps.name(n).map_or("", |m| m.as_str());
                            (
                                Key::String((*n).to_owned()),
                                Val::String(matched.to_owned()),
                            )
                        })
                        .collect(),
                )
            })
            .collect(),
    ))
}

/// A property list as `json`: dates as RFC 3339 strings, data as base64 strings.
fn from_plist(v: &plist::Value) -> Val {
    match v {
        plist::Value::Array(a) => Val::List(a.iter().map(from_plist).collect()),
        plist::Value::Dictionary(d) => Val::Map(
            d.iter()
                .map(|(k, v)| (Key::String(k.clone()), from_plist(v)))
                .collect(),
        ),
        plist::Value::Boolean(b) => Val::Bool(*b),
        plist::Value::Data(d) => Val::String(STANDARD.encode(d)),
        plist::Value::Date(d) => Val::String(d.to_xml_format()),
        plist::Value::Real(r) => Val::Double(*r),
        plist::Value::Integer(i) => i.as_signed().map_or_else(
            || Val::String(i.as_unsigned().unwrap_or_default().to_string()),
            Val::Int,
        ),
        plist::Value::String(s) => Val::String(s.clone()),
        plist::Value::Uid(u) => Val::String(u.get().to_string()),
        _ => Val::Unit,
    }
}

/// An XML document as `json`: the root element, or with `elements` the list of every element of
/// that name at any depth, in document order.
fn xml(text: &str, elements: Option<&str>) -> Result<Val, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    Ok(match elements {
        None => element(root),
        Some(name) => Val::List(
            root.descendants()
                .filter(|n| n.is_element() && qualified(*n, n.tag_name()) == name)
                .map(element)
                .collect(),
        ),
    })
}

/// A name with the prefix the document gives its namespace (`android:name`).
fn qualified(node: roxmltree::Node<'_, '_>, name: roxmltree::ExpandedName<'_, '_>) -> String {
    match name.namespace().and_then(|ns| node.lookup_prefix(ns)) {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}:{}", name.name()),
        _ => name.name().to_owned(),
    }
}

/// `{name, attributes, children, text}`: `text` is the element's own text, its direct text children
/// joined and trimmed.
fn element(node: roxmltree::Node<'_, '_>) -> Val {
    let attributes = node
        .attributes()
        .map(|a| {
            let name = match a.namespace().and_then(|ns| node.lookup_prefix(ns)) {
                Some(prefix) if !prefix.is_empty() => format!("{prefix}:{}", a.name()),
                _ => a.name().to_owned(),
            };
            (Key::String(name), Val::String(a.value().to_owned()))
        })
        .collect();
    let children = node
        .children()
        .filter(roxmltree::Node::is_element)
        .map(element)
        .collect();
    let own: String = node
        .children()
        .filter_map(|n| n.text().filter(|_| n.is_text()))
        .collect();
    let field = |k: &str, v: Val| (Key::String(k.to_owned()), v);
    Val::Map(BTreeMap::from([
        field("name", Val::String(qualified(node, node.tag_name()))),
        field("attributes", Val::Map(attributes)),
        field("children", Val::List(children)),
        field("text", Val::String(own.trim().to_owned())),
    ]))
}
