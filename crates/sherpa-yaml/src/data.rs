//! `toJS` of eemeli/yaml 2.9.1 (ISC licence, Copyright Eemeli Aro) for the options the engine uses: maps become objects whose
//! keys are strings (in JavaScript's order), aliases resolve to their anchor's value, at most 100 alias expansions.

use crate::compose::{Kind, Node, anchors_in_order};
use crate::scalars::{U16s, Value, u};
use serde_json::{Map, Value as Json};
use std::collections::HashMap;

/// A value as the engine holds it after `toJS`.
#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    Null,
    Bool(bool),
    Num(f64),
    Str(U16s),
    Seq(Vec<Data>),
    /// An object's own properties in the order they were first set; `to_json` gives JavaScript's order.
    Map(Vec<(U16s, Data)>),
}

impl Data {
    /// As `JSON.stringify` and a parse would give it back: keys in JavaScript's order, numbers that are not finite as null.
    pub fn to_json(&self) -> Json {
        match self {
            Data::Null => Json::Null,
            Data::Bool(b) => Json::Bool(*b),
            Data::Num(n) => sherpa_js::json_number(*n),
            Data::Str(s) => Json::String(String::from_utf16_lossy(s)),
            Data::Seq(items) => Json::Array(items.iter().map(Data::to_json).collect()),
            Data::Map(entries) => {
                let mut out = Map::new();
                let keys: Vec<String> = entries
                    .iter()
                    .map(|(k, _)| String::from_utf16_lossy(k))
                    .collect();
                let mut index: Vec<(u64, usize)> = Vec::new();
                for (i, k) in keys.iter().enumerate() {
                    if sherpa_js::is_index(k) {
                        index.push((k.parse().unwrap_or(0), i));
                    }
                }
                index.sort();
                for (_, i) in &index {
                    out.insert(keys[*i].clone(), entries[*i].1.to_json());
                }
                for (i, k) in keys.iter().enumerate() {
                    if !sherpa_js::is_index(k) {
                        out.insert(k.clone(), entries[i].1.to_json());
                    }
                }
                Json::Object(out)
            }
        }
    }
}

struct AnchorData {
    alias_count: f64,
    count: f64,
    res: Option<Data>,
}

struct Ctx<'a> {
    text: &'a [u16],
    order: Vec<(usize, Option<U16s>, bool)>,
    nodes: HashMap<usize, &'a Node>,
    anchors: HashMap<usize, AnchorData>,
}

fn index<'a>(node: &'a Node, nodes: &mut HashMap<usize, &'a Node>) {
    nodes.insert(node.id, node);
    match &node.kind {
        Kind::Map(pairs) => {
            for p in pairs {
                index(&p.key, nodes);
                if let Some(v) = &p.value {
                    index(v, nodes);
                }
            }
        }
        Kind::Seq(items) => {
            for n in items {
                index(n, nodes);
            }
        }
        _ => {}
    }
}

/// The data of a document's contents, or the text of the error `toJS` throws.
pub fn to_js(contents: &Node, text: &[u16]) -> Result<Data, String> {
    let mut order = Vec::new();
    anchors_in_order(contents, &mut order);
    // `hasAnchor` needs a non-empty anchor.
    order.retain(|(_, anchor, alias)| *alias || anchor.as_ref().is_some_and(|a| !a.is_empty()));
    let mut nodes = HashMap::new();
    index(contents, &mut nodes);
    let mut ctx = Ctx {
        order,
        nodes,
        anchors: HashMap::new(),
        text,
    };
    convert(&mut ctx, contents)
}

fn has_anchor(node: &Node) -> bool {
    !matches!(node.kind, Kind::Alias(_)) && node.anchor.as_ref().is_some_and(|a| !a.is_empty())
}

fn convert(ctx: &mut Ctx, node: &Node) -> Result<Data, String> {
    if has_anchor(node) {
        ctx.anchors.insert(
            node.id,
            AnchorData {
                alias_count: 0.0,
                count: 1.0,
                res: None,
            },
        );
        let res = to_json(ctx, node)?;
        if let Some(d) = ctx.anchors.get_mut(&node.id) {
            d.res = Some(res.clone());
        }
        return Ok(res);
    }
    to_json(ctx, node)
}

/// `Alias.resolve`: the last anchored node before the alias with its name.
fn resolve_alias(ctx: &Ctx, alias_id: usize, name: &U16s) -> Option<usize> {
    let mut found = None;
    for (id, anchor, _) in &ctx.order {
        if *id == alias_id {
            break;
        }
        if anchor.as_ref() == Some(name) {
            found = Some(*id);
        }
    }
    found
}

fn alias_count(ctx: &Ctx, node: &Node) -> f64 {
    match &node.kind {
        Kind::Alias(name) => {
            let source = resolve_alias(ctx, node.id, name);
            source
                .and_then(|s| ctx.anchors.get(&s))
                .map(|a| a.count * a.alias_count)
                .unwrap_or(0.0)
        }
        Kind::Map(pairs) => pairs
            .iter()
            .map(|p| {
                let k = alias_count(ctx, &p.key);
                let v = p.value.as_ref().map(|v| alias_count(ctx, v)).unwrap_or(1.0);
                k.max(v)
            })
            .fold(0.0, f64::max),
        Kind::Seq(items) => items
            .iter()
            .map(|n| alias_count(ctx, n))
            .fold(0.0, f64::max),
        Kind::Scalar(_) => 1.0,
    }
}

fn to_json(ctx: &mut Ctx, node: &Node) -> Result<Data, String> {
    match &node.kind {
        Kind::Scalar(v) => Ok(match v {
            Value::Null => Data::Null,
            Value::Bool(b) => Data::Bool(*b),
            Value::Num(n) => Data::Num(*n),
            Value::Str(s) => Data::Str(s.clone()),
        }),
        Kind::Seq(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(convert(ctx, item)?);
            }
            Ok(Data::Seq(out))
        }
        Kind::Map(pairs) => {
            let mut out: Vec<(U16s, Data)> = Vec::new();
            for pair in pairs {
                let js_key = convert(ctx, &pair.key)?;
                let key = string_key(&pair.key, &js_key, ctx.text)?;
                let value = match &pair.value {
                    Some(v) => convert(ctx, v)?,
                    None => Data::Null,
                };
                match out.iter_mut().find(|(k, _)| *k == key) {
                    Some(entry) => entry.1 = value,
                    None => out.push((key, value)),
                }
            }
            Ok(Data::Map(out))
        }
        Kind::Alias(name) => {
            let Some(found) = resolve_alias(ctx, node.id, name) else {
                return Err(format!(
                    "Unresolved alias (the anchor must be set before the alias): {}",
                    String::from_utf16_lossy(name)
                ));
            };
            if !ctx.anchors.contains_key(&found) {
                let target = ctx.nodes[&found];
                convert(ctx, target)?;
            }
            let target = ctx.nodes[&found];
            let needs_count = ctx
                .anchors
                .get(&found)
                .is_some_and(|d| d.alias_count == 0.0);
            let computed = if needs_count {
                alias_count(ctx, target)
            } else {
                0.0
            };
            let data = ctx.anchors.get_mut(&found).unwrap();
            let Some(res) = data.res.clone() else {
                // The anchored collection holds this alias: JavaScript makes a circular structure here (a gap, 0198).
                return Err(format!(
                    "{}: an alias refers to the collection that holds it",
                    crate::key::GAP
                ));
            };
            data.count += 1.0;
            if needs_count {
                data.alias_count = computed;
            }
            if data.count * data.alias_count > 100.0 {
                return Err("Excessive alias count indicates a resource exhaustion attack".into());
            }
            Ok(res)
        }
    }
}

/// `stringifyKey`: the property name of a map key.
fn string_key(key: &Node, js_key: &Data, text: &[u16]) -> Result<U16s, String> {
    Ok(match js_key {
        Data::Null => Vec::new(),
        Data::Str(s) => s.clone(),
        Data::Num(n) => u(&sherpa_js::js_number(*n)),
        Data::Bool(b) => u(if *b { "true" } else { "false" }),
        Data::Seq(_) | Data::Map(_) => match &key.kind {
            Kind::Alias(name) => {
                let mut s = u("*");
                s.extend(name);
                s
            }
            _ => u(&crate::key::stringify_key(key, text)?),
        },
    })
}
