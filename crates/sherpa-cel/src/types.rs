//! `registry.js`'s types: declarations interned by name, so that JavaScript's identity of declarations is equality of names.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primitive,
    Message,
    Dyn,
    List,
    Map,
    Optional,
    Param,
}

#[derive(Debug)]
pub struct Decl {
    pub kind: Kind,
    /// `type`: the base name (`list`, `map`, `int`, a message's name, `dyn<int>`).
    pub ty: String,
    pub name: String,
    pub key: Option<Type>,
    pub value: Option<Type>,
    pub has_dyn: bool,
    pub has_placeholder: bool,
}

#[derive(Debug, Clone)]
pub struct Type(pub Rc<Decl>);

impl PartialEq for Type {
    fn eq(&self, o: &Type) -> bool {
        Rc::ptr_eq(&self.0, &o.0) || self.0.name == o.0.name
    }
}
impl Eq for Type {}
impl std::hash::Hash for Type {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.name.hash(h)
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.name)
    }
}

impl Type {
    pub fn kind(&self) -> Kind {
        self.0.kind
    }
    pub fn name(&self) -> &str {
        &self.0.name
    }
    pub fn ty(&self) -> &str {
        &self.0.ty
    }
    pub fn key(&self) -> &Type {
        self.0.key.as_ref().expect("a key type")
    }
    pub fn value(&self) -> &Type {
        self.0.value.as_ref().expect("a value type")
    }
    pub fn value_opt(&self) -> Option<&Type> {
        self.0.value.as_ref()
    }
    pub fn has_dyn(&self) -> bool {
        self.0.has_dyn
    }
    pub fn has_placeholder(&self) -> bool {
        self.0.has_placeholder
    }
    pub fn is_dyn_or_bool(&self) -> bool {
        self.0.ty == "bool" || self.0.kind == Kind::Dyn
    }
    /// `unwrappedType`: `dyn<X>` is X; anything else itself.
    pub fn unwrapped(&self) -> Type {
        if self.0.kind == Kind::Dyn
            && let Some(v) = &self.0.value
        {
            return v.unwrapped();
        }
        self.clone()
    }
}

pub struct Types {
    known: RefCell<HashMap<String, Type>>,
}

fn decl(kind: Kind, ty: &str, name: String, key: Option<Type>, value: Option<Type>) -> Type {
    let has_dyn = kind == Kind::Dyn
        || value.as_ref().is_some_and(Type::has_dyn)
        || key.as_ref().is_some_and(Type::has_dyn);
    let has_placeholder = kind == Kind::Param
        || key.as_ref().is_some_and(Type::has_placeholder)
        || value.as_ref().is_some_and(Type::has_placeholder);
    Type(Rc::new(Decl {
        kind,
        ty: ty.to_string(),
        name,
        key,
        value,
        has_dyn,
        has_placeholder,
    }))
}

impl Default for Types {
    fn default() -> Self {
        Self::new()
    }
}

impl Types {
    pub fn new() -> Types {
        let t = Types {
            known: RefCell::new(HashMap::new()),
        };
        for p in [
            "string", "bool", "int", "uint", "double", "bytes", "null", "type",
        ] {
            t.put(decl(Kind::Primitive, p, p.into(), None, None));
        }
        let dyn_ = decl(Kind::Dyn, "dyn", "dyn".into(), None, None);
        t.put(dyn_.clone());
        let list = decl(
            Kind::List,
            "list",
            "list<dyn>".into(),
            None,
            Some(dyn_.clone()),
        );
        let map = decl(
            Kind::Map,
            "map",
            "map<dyn, dyn>".into(),
            Some(dyn_.clone()),
            Some(dyn_.clone()),
        );
        t.known.borrow_mut().insert("list".into(), list.clone());
        t.known.borrow_mut().insert("map".into(), map.clone());
        t.put(list);
        t.put(map);
        let optional = decl(
            Kind::Optional,
            "optional",
            "optional<dyn>".into(),
            None,
            Some(dyn_),
        );
        t.known.borrow_mut().insert("optional".into(), optional);
        t
    }

    fn put(&self, t: Type) -> Type {
        self.known
            .borrow_mut()
            .entry(t.name().to_string())
            .or_insert(t)
            .clone()
    }

    pub fn dyn_(&self) -> Type {
        self.get("dyn").unwrap()
    }

    /// `getType`, with unknown names refused.
    pub fn get(&self, name: &str) -> Result<Type, String> {
        self.parse(name, true)
    }

    /// A message type (`registerType`).
    pub fn message(&self, name: &str) -> Type {
        self.parse(name, false).unwrap()
    }

    pub fn list_of(&self, t: &Type) -> Type {
        self.get(&format!("list<{t}>")).unwrap()
    }
    pub fn map_of(&self, k: &Type, v: &Type) -> Type {
        self.get(&format!("map<{k}, {v}>")).unwrap()
    }
    pub fn optional_of(&self, t: &Type) -> Type {
        self.get(&format!("optional<{t}>")).unwrap()
    }

    /// `wrappedType`: `dyn<X>` of a type, itself for a dyn.
    pub fn wrapped(&self, t: &Type) -> Type {
        if t.kind() == Kind::Dyn {
            return t.clone();
        }
        let inner = t.unwrapped();
        let name = format!("dyn<{inner}>");
        if let Some(k) = self.known.borrow().get(&name) {
            return k.clone();
        }
        self.put(decl(Kind::Dyn, &name, name.clone(), None, Some(inner)))
    }

    fn parse(&self, s: &str, require_known: bool) -> Result<Type, String> {
        if let Some(t) = self.known.borrow().get(s) {
            return Ok(t.clone());
        }
        if s.is_empty() {
            return Err("Invalid type: must be a string".into());
        }
        if s.len() == 1 && s.as_bytes()[0].is_ascii_uppercase() {
            return Ok(self.put(decl(Kind::Param, s, s.into(), None, None)));
        }
        let generic = ["dyn", "list", "map", "optional"].iter().find_map(|k| {
            s.strip_prefix(&format!("{k}<"))
                .and_then(|r| r.strip_suffix('>'))
                .filter(|r| !r.is_empty())
                .map(|r| (*k, r.trim()))
        });
        let Some((kind, inner)) = generic else {
            if require_known {
                return Err(format!("Unknown type: {s}"));
            }
            return Ok(self.put(decl(Kind::Message, s, s.into(), None, None)));
        };
        match kind {
            "dyn" => {
                let t = self.parse(inner, require_known)?;
                Ok(self.wrapped(&t))
            }
            "list" => {
                let v = self.parse(inner, require_known)?;
                let name = format!("list<{v}>");
                if let Some(t) = self.known.borrow().get(&name) {
                    return Ok(t.clone());
                }
                Ok(self.put(decl(Kind::List, "list", name, None, Some(v))))
            }
            "map" => {
                let parts = split_by_comma(inner);
                if parts.len() != 2 {
                    return Err(format!("Invalid map type: {s}"));
                }
                let k = self.parse(&parts[0], require_known)?;
                let v = self.parse(&parts[1], require_known)?;
                let name = format!("map<{k}, {v}>");
                if let Some(t) = self.known.borrow().get(&name) {
                    return Ok(t.clone());
                }
                Ok(self.put(decl(Kind::Map, "map", name, Some(k), Some(v))))
            }
            _ => {
                let v = self.parse(inner, require_known)?;
                let name = format!("optional<{v}>");
                if let Some(t) = self.known.borrow().get(&name) {
                    return Ok(t.clone());
                }
                Ok(self.put(decl(Kind::Optional, "optional", name, None, Some(v))))
            }
        }
    }

    /// `unify`.
    pub fn unify(&self, t1: &Type, t2: &Type) -> Option<Type> {
        if t1 == t2 || t1.kind() == Kind::Dyn || t2.kind() == Kind::Param {
            return Some(t1.clone());
        }
        if t2.kind() == Kind::Dyn || t1.kind() == Kind::Param {
            return Some(t2.clone());
        }
        if t1.kind() != t2.kind() {
            return None;
        }
        if !(t1.has_placeholder() || t2.has_placeholder() || t1.has_dyn() || t2.has_dyn()) {
            return None;
        }
        let value = self.unify(t1.value(), t2.value())?;
        match t1.kind() {
            Kind::Optional => Some(self.optional_of(&value)),
            Kind::List => Some(self.list_of(&value)),
            Kind::Map => {
                let key = self.unify(t1.key(), t2.key())?;
                Some(self.map_of(&key, &value))
            }
            _ => None,
        }
    }

    /// `templated`.
    pub fn templated(&self, t: &Type, bind: &HashMap<String, Type>) -> Type {
        if !t.has_placeholder() {
            return t.clone();
        }
        match t.kind() {
            Kind::Dyn => self.templated(t.value(), bind),
            Kind::Param => bind.get(t.name()).cloned().unwrap_or_else(|| t.clone()),
            Kind::Map => self.map_of(
                &self.templated(t.key(), bind),
                &self.templated(t.value(), bind),
            ),
            Kind::List => self.list_of(&self.templated(t.value(), bind)),
            Kind::Optional => self.optional_of(&self.templated(t.value(), bind)),
            _ => t.clone(),
        }
    }

    /// `matches`.
    pub fn matches(&self, s: &Type, o: &Type) -> bool {
        let s = s.unwrapped();
        let o = o.unwrapped();
        if s == o || s.kind() == Kind::Dyn || o.kind() == Kind::Dyn || o.kind() == Kind::Param {
            return true;
        }
        match s.kind() {
            Kind::Dyn | Kind::Param => true,
            Kind::List => o.kind() == Kind::List && self.matches(s.value(), o.value()),
            Kind::Map => {
                o.kind() == Kind::Map
                    && self.matches(s.key(), o.key())
                    && self.matches(s.value(), o.value())
            }
            Kind::Optional => o.kind() == Kind::Optional && self.matches(s.value(), o.value()),
            _ => s.name() == o.name(),
        }
    }

    pub fn matches_both(&self, a: &Type, b: &Type) -> bool {
        self.matches(a, b) && self.matches(b, a)
    }

    /// `formatType`: placeholders shown as dyn.
    pub fn format(&self, t: &Type) -> String {
        if !t.has_placeholder() {
            return t.name().to_string();
        }
        // The binding holds the name `dyn`, not its declaration: a bare placeholder comes out as a string, whose `.name` is
        // `undefined`.
        let mut bare = t.clone();
        while bare.kind() == Kind::Dyn && bare.value_opt().is_some() {
            bare = bare.value().clone();
        }
        if bare.kind() == Kind::Param {
            return "undefined".into();
        }
        let bind: HashMap<String, Type> = ["A", "T", "K", "V"]
            .iter()
            .map(|n| (n.to_string(), self.dyn_()))
            .collect();
        self.templated(t, &bind).name().to_string()
    }
}

pub fn split_by_comma(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(current.trim().to_string());
                current.clear();
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    if !current.is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}
