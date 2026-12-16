//! The IR's type references (`ir/types.ts`): `string`, `Note`, `domain.Note`, `list<T>`, `map<K, V>`, `unit`.

use std::rc::Rc;

pub const PRIMITIVES: [&str; 7] = [
    "string",
    "int",
    "double",
    "bool",
    "bytes",
    "timestamp",
    "duration",
];

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr {
    Prim(String),
    Unit,
    List(Box<TypeExpr>),
    Map(Box<TypeExpr>, Box<TypeExpr>),
    Named { alias: Option<String>, name: String },
}

fn js_trim(s: &str) -> &str {
    crate::jsnum::js_trim(s)
}

pub fn parse_type(r: &str) -> Option<TypeExpr> {
    let text = js_trim(r);
    if text == "unit" {
        return Some(TypeExpr::Unit);
    }
    if PRIMITIVES.contains(&text) {
        return Some(TypeExpr::Prim(text.into()));
    }
    if let Some(inner) = text
        .strip_prefix("list<")
        .and_then(|t| t.strip_suffix('>'))
        .filter(|t| !t.is_empty())
    {
        return parse_type(inner).map(|t| TypeExpr::List(Box::new(t)));
    }
    if let Some(inner) = text
        .strip_prefix("map<")
        .and_then(|t| t.strip_suffix('>'))
        .filter(|t| !t.is_empty())
    {
        let mut depth = 0i32;
        for (i, c) in inner.char_indices() {
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                ',' if depth == 0 => {
                    let key = parse_type(&inner[..i]);
                    let value = parse_type(&inner[i + 1..]);
                    return match (key, value) {
                        (Some(k), Some(v)) => Some(TypeExpr::Map(Box::new(k), Box::new(v))),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
        return None;
    }
    let ident = |s: &str, lower_first: bool| {
        let mut cs = s.chars();
        cs.next().is_some_and(|c| {
            if lower_first {
                c.is_ascii_lowercase()
            } else {
                c.is_ascii_alphabetic()
            }
        }) && cs.all(|c| c.is_ascii_alphanumeric())
    };
    match text.split_once('.') {
        Some((a, n)) if ident(a, true) && ident(n, false) => Some(TypeExpr::Named {
            alias: Some(a.into()),
            name: n.into(),
        }),
        None if ident(text, false) => Some(TypeExpr::Named {
            alias: None,
            name: text.into(),
        }),
        _ => None,
    }
}

pub fn show_type(t: &TypeExpr) -> String {
    match t {
        TypeExpr::Prim(n) => n.clone(),
        TypeExpr::Unit => "unit".into(),
        TypeExpr::List(i) => format!("list<{}>", show_type(i)),
        TypeExpr::Map(k, v) => format!("map<{}, {}>", show_type(k), show_type(v)),
        TypeExpr::Named {
            alias: Some(a),
            name,
        } => format!("{a}.{name}"),
        TypeExpr::Named { alias: None, name } => name.clone(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    Entity,
    Value,
    Enum,
}

/// A named type as the IR declares it, with the resolver of the file it lives in.
#[derive(Clone)]
pub struct TypeDef {
    pub id: String,
    pub kind: DefKind,
    pub fields: Option<Vec<(String, String)>>,
    pub values: Option<Vec<String>>,
    pub resolve: Rc<dyn Resolver>,
}

/// Finds the definition of a named type, as seen from one IR file.
pub trait Resolver {
    fn resolve(&self, alias: Option<&str>, name: &str) -> Option<TypeDef>;
}

/// The resolver of an expression with no IR: no named type exists.
pub struct NoTypes;

impl Resolver for NoTypes {
    fn resolve(&self, _: Option<&str>, _: &str) -> Option<TypeDef> {
        None
    }
}
