//! The values cel-js evaluates with, as JavaScript holds them: a BigInt is an `Int`, a Number a `Double`, an object with
//! string keys a `Map` (JavaScript's own key order), a `Date` a `Timestamp` of milliseconds (NaN when invalid).

use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct Duration {
    /// A BigInt.
    pub seconds: i128,
    /// A Number, which can be negative and `-0`.
    pub nanos: f64,
}

/// A plain JavaScript object: index-like keys first in numeric order, the others in the order they were set.
#[derive(Debug, Clone, Default)]
pub struct Obj {
    pub entries: Vec<(String, Value)>,
}

impl Obj {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn has(&self, key: &str) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }
    pub fn set(&mut self, key: String, value: Value) {
        if let Some(slot) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
            return;
        }
        if sherpa_js::is_index(&key) {
            let n: u64 = key.parse().unwrap_or(0);
            let at = self
                .entries
                .iter()
                .position(|(k, _)| !sherpa_js::is_index(k) || k.parse::<u64>().unwrap_or(0) > n)
                .unwrap_or(self.entries.len());
            self.entries.insert(at, (key, value));
        } else {
            self.entries.push((key, value));
        }
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.entries.iter().map(|(k, _)| k)
    }
}

/// An object of a type declared with fields (a variable of an IR entity): only its declared fields can be read.
#[derive(Debug, Clone)]
pub struct Message {
    pub type_name: String,
    pub fields: Vec<String>,
    pub raw: Rc<Obj>,
}

impl Message {
    pub fn get(&self, field: &str) -> Option<Value> {
        if !self.fields.iter().any(|f| f == field) {
            return None;
        }
        self.raw.get(field).cloned()
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i128),
    Uint(i128),
    Double(f64),
    Str(Rc<str>),
    /// The bytes, and whether they are a Node `Buffer` rather than a plain `Uint8Array`.
    Bytes(Rc<Vec<u8>>, bool),
    Timestamp(f64),
    Duration(Duration),
    List(Rc<Vec<Value>>),
    Map(Rc<Obj>),
    Message(Rc<Message>),
    /// A `Type` object, by its name.
    Type(Rc<str>),
    /// An instance of a namespace class (`CelNamespace`, `OptionalNamespace`).
    Namespace(&'static str),
    Optional(Option<Box<Value>>),
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }
    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(items))
    }
    /// The name of the type `debugType` gives the value.
    pub fn type_name(&self) -> String {
        match self {
            Value::Null => "null".into(),
            Value::Bool(_) => "bool".into(),
            Value::Int(_) => "int".into(),
            Value::Uint(_) => "uint".into(),
            Value::Double(_) => "double".into(),
            Value::Str(_) => "string".into(),
            Value::Bytes(..) => "bytes".into(),
            Value::Timestamp(_) => crate::TS.into(),
            Value::Duration(_) => crate::GPD.into(),
            Value::List(_) => "list<dyn>".into(),
            Value::Map(_) => "map<dyn, dyn>".into(),
            Value::Message(m) => m.type_name.clone(),
            Value::Type(_) => "type".into(),
            Value::Namespace(n) => (*n).into(),
            Value::Optional(_) => "optional<dyn>".into(),
        }
    }
}

/// `String(v)` of a BigInt or a Number.
pub fn num_text(v: &Value) -> String {
    match v {
        Value::Int(i) | Value::Uint(i) => i.to_string(),
        Value::Double(d) => sherpa_js::js_number(*d),
        _ => String::new(),
    }
}

/// Lengths and positions of JavaScript strings are in UTF-16 code units.
pub fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
pub fn from_u16s(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

/// `String(x)` as an object's key: what a map literal's key becomes. `None` for what the port does not spell.
pub fn property_key(v: &Value) -> Option<String> {
    Some(match v {
        Value::Str(s) => s.to_string(),
        Value::Int(_) | Value::Uint(_) | Value::Double(_) => num_text(v),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        // A `Buffer` (what `bytes(string)` makes) is its UTF-8 text; a `Uint8Array` its numbers.
        Value::Bytes(b, true) => String::from_utf8_lossy(b).into_owned(),
        Value::Bytes(b, false) => b
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(","),
        Value::Duration(d) => duration_string(d),
        Value::List(items) => {
            let mut parts = Vec::new();
            for i in items.iter() {
                parts.push(match i {
                    Value::Null => String::new(),
                    other => property_key(other)?,
                });
            }
            parts.join(",")
        }
        Value::Map(_) | Value::Namespace(_) => "[object Object]".into(),
        Value::Message(_) => "[object Map]".into(),
        Value::Optional(_) => "[object optional]".into(),
        Value::Type(n) => format!("Type<{n}>"),
        // `Date.prototype.toString` names the local time zone in the words of ICU: not ported (0201).
        Value::Timestamp(_) => return None,
    })
}

/// `Duration.prototype.toString` of cel-js: the seconds, then the fraction as `toLocaleString` writes it less its first
/// character (so `-0.5` loses its sign and keeps its zero).
pub fn duration_string(d: &Duration) -> String {
    let frac = if d.nanos == 0.0 {
        String::new()
    } else {
        let x = d.nanos / 1_000_000_000.0;
        let mut t = format!("{:.9}", x.abs());
        while t.ends_with('0') {
            t.pop();
        }
        if t.ends_with('.') {
            t.pop();
        }
        let t = if x < 0.0 { format!("-{t}") } else { t };
        t.chars().skip(1).collect()
    };
    format!("{}{frac}s", d.seconds)
}
