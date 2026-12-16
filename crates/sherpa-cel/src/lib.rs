//! CEL as the TypeScript engine (`ts-oracle-2`) checks and evaluates it: a line-by-line port of `@marcbachmann/cel-js` 8.0.0
//! (MIT, Copyright (c) 2025 Marc Bachmann; see LICENSE-cel-js), and the engine's facade over it (`src/core/cel/cel.ts`):
//! IR types declared to CEL, JSON values converted at the boundary, errors in the engine's words (0191). Decision 0201
//! records why it is a port and what it does not reproduce.

mod ast;
mod builtins;
mod check;
mod error;
mod eval;
pub mod irtype;
pub mod jsnum;
mod parser;
pub mod regexp;
mod registry;
mod types;
mod value;

use base64::Engine;
use error::CelErr;
use irtype::{DefKind, NoTypes, Resolver, TypeExpr, parse_type};
use registry::{Handler, Registry};
use serde_json::Value as Json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use value::{Obj, Value};

pub const TS: &str = "google.protobuf.Timestamp";
pub const GPD: &str = "google.protobuf.Duration";

pub const CHECK_FALLBACK: &str = "the expression is not valid CEL";
pub const EVAL_FALLBACK: &str = "the expression could not be evaluated";

/// The variables an expression may read: name to IR type reference, in the order they were given.
pub type Scope = Vec<(String, String)>;

#[derive(Debug, Clone, PartialEq)]
pub enum CheckResult {
    Ok(String),
    Err(String),
}

const RESERVED_VARS: [&str; 19] = [
    "as",
    "break",
    "const",
    "continue",
    "else",
    "for",
    "function",
    "if",
    "import",
    "let",
    "loop",
    "package",
    "namespace",
    "return",
    "var",
    "void",
    "while",
    "__proto__",
    "prototype",
];

fn cel_text(err: &CelErr, stage_check: bool) -> String {
    let fallback = || {
        if stage_check {
            CHECK_FALLBACK
        } else {
            EVAL_FALLBACK
        }
        .to_string()
    };
    let Some(code) = err.code else {
        return fallback();
    };
    let text = match code {
        "unexpected_token" | "unexpected_character" => "the expression is not valid CEL syntax",
        "unterminated_string" | "unterminated_triple_quoted_string" => {
            "the expression has a string that is not closed"
        }
        "newline_in_string" => "the expression has a line break inside a string",
        "invalid_number" | "invalid_exponent" => "the expression has a number that is not valid",
        "reserved_identifier" => "the expression uses a reserved word as a name",
        "unknown_variable" => "the name {0} is not in scope",
        "no_such_overload" | "no_matching_overload" => "no operator or function applies to {0}",
        "invalid_index_type" => "a list index must be an int, not {0}",
        "cannot_index_type" => "a value of type {0} has no fields",
        "invalid_macro_argument" => {
            "a macro is given an argument it does not take, such as has() on something that is not a field"
        }
        "invalid_condition_type" => "a condition must be a bool, not {0}",
        "invalid_comparison_type" => "these values cannot be compared",
        "no_such_key" => "the map has no key {0}",
        "index_out_of_bounds" => "the index {0} is out of bounds of a list of {1}",
        "division_by_zero" => "division by zero",
        "modulo_by_zero" => "modulo by zero",
        "numeric_overflow" => "an integer overflows",
        "int_conversion_error" => "int() cannot convert the value",
        "uint_conversion_error" => "uint() cannot convert the value",
        "invalid_regular_expression" => "the regular expression {0} is not valid",
        "invalid_timestamp" => "timestamp() takes a date and time in RFC 3339",
        "invalid_duration" => "duration() cannot read {0}",
        _ => return fallback(),
    };
    let line = err.message.split('\n').next().unwrap_or("");
    let facts = facts(code, line);
    if text.contains('{') && facts.is_empty() {
        return fallback();
    }
    let mut out = text.to_string();
    for (i, f) in facts.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), &f.replace("matchesUnicode", "matches"));
    }
    out
}

fn facts(code: &str, line: &str) -> Vec<String> {
    // JavaScript's `.` stops at four line terminators, and its `\S` is not Unicode's.
    let re = |p: &str| {
        regex::Regex::new(&p.replace('.', r"[^\n\r\x{2028}\x{2029}]").replace(r"\S", r"[^\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]")).unwrap().captures(line).map(|c| c.iter().skip(1).map(|m| m.map(|m| m.as_str().to_string()).unwrap_or_default()).collect::<Vec<_>>()).unwrap_or_default()
    };
    match code {
        "unknown_variable" => re(r"Unknown variable: (\S+)"),
        "no_such_overload" => re(r"no such overload: (.+)$"),
        "no_matching_overload" => re(r"found no matching overload for '(.+)'$"),
        "invalid_index_type" | "invalid_condition_type" => re(r"got '(.+)'$"),
        "cannot_index_type" => re(r"Cannot index type '(.+)'$"),
        "no_such_key" => match line.strip_prefix("No such key: ") {
            Some(rest)
                if !rest.starts_with("index out of bounds")
                    && !rest.is_empty()
                    && !rest.contains(['\r', '\u{2028}', '\u{2029}']) =>
            {
                vec![rest.to_string()]
            }
            _ => Vec::new(),
        },
        "index_out_of_bounds" => re(r"index (\d+) >= size (\d+)"),
        "invalid_regular_expression" => re(r"Invalid regular expression: (.*)$"),
        "invalid_duration" => re(r"Invalid duration string: (.*)$"),
        _ => Vec::new(),
    }
}

/// `unicodeMatches`: every `.matches(` outside a string literal becomes the engine's `matchesUnicode` (0059).
pub fn unicode_matches(expr: &str) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' {
                i += 1;
                if let Some(n) = chars.get(i) {
                    out.push(*n);
                }
            } else if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
            out.push(c);
        } else if chars[i..].starts_with(&['.', 'm', 'a', 't', 'c', 'h', 'e', 's', '(']) {
            out.push_str(".matchesUnicode(");
            i += 8;
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

enum Declaration {
    Type(String),
    Schema(Vec<(String, String)>),
}

/// CEL for the IR, as `class Cel` of `cel.ts`.
pub struct Cel {
    resolve: Rc<dyn Resolver>,
    environments: RefCell<HashMap<String, Rc<Result<Registry, CelErr>>>>,
}

impl Default for Cel {
    fn default() -> Self {
        Cel::new(Rc::new(NoTypes))
    }
}

impl Cel {
    pub fn new(resolve: Rc<dyn Resolver>) -> Cel {
        Cel {
            resolve,
            environments: RefCell::new(HashMap::new()),
        }
    }

    fn def(&self, t: &TypeExpr) -> Option<irtype::TypeDef> {
        match t {
            TypeExpr::Named { alias, name } => self.resolve.resolve(alias.as_deref(), name),
            _ => None,
        }
    }

    fn scalar(&self, t: &TypeExpr) -> String {
        match t {
            TypeExpr::Prim(n) if n == "timestamp" => TS.into(),
            TypeExpr::Prim(n) if n == "duration" => GPD.into(),
            TypeExpr::Prim(n) => n.clone(),
            TypeExpr::Named { .. } => {
                if self.def(t).is_some_and(|d| d.kind == DefKind::Enum) {
                    "string".into()
                } else {
                    "map<string, dyn>".into()
                }
            }
            TypeExpr::List(i) => format!("list<{}>", self.scalar(i)),
            TypeExpr::Map(k, v) => format!("map<{}, {}>", self.scalar(k), self.scalar(v)),
            TypeExpr::Unit => "dyn".into(),
        }
    }

    fn declaration(&self, r: &str) -> Declaration {
        let Some(t) = parse_type(r) else {
            return Declaration::Type("dyn".into());
        };
        if let Some(def) = self.def(&t)
            && def.kind != DefKind::Enum
            && let Some(fields) = &def.fields
        {
            let inner = Cel::new(def.resolve.clone());
            return Declaration::Schema(
                fields
                    .iter()
                    .map(|(id, ty)| {
                        (
                            id.clone(),
                            parse_type(ty)
                                .map(|t| inner.scalar(&t))
                                .unwrap_or_else(|| "dyn".into()),
                        )
                    })
                    .collect(),
            );
        }
        Declaration::Type(self.scalar(&t))
    }

    fn environment(&self, scope: &Scope) -> Rc<Result<Registry, CelErr>> {
        let mut entries = scope.clone();
        entries.sort();
        let key = serde_json::to_string(&entries).unwrap();
        if let Some(e) = self.environments.borrow().get(&key) {
            return e.clone();
        }
        let env = Rc::new(self.build(scope));
        self.environments.borrow_mut().insert(key, env.clone());
        env
    }

    fn build(&self, scope: &Scope) -> Result<Registry, CelErr> {
        let mut r = Registry::global();
        r.function(
            "string.matchesUnicode(string): bool",
            Handler::F(builtins::matches_unicode),
        );
        let mut seen: Vec<&str> = Vec::new();
        for (name, reference) in scope {
            if seen.contains(&name.as_str()) {
                continue;
            }
            seen.push(name);
            let ty = match self.declaration(reference) {
                Declaration::Type(t) => r.types.get(&t).map_err(CelErr::js)?,
                Declaration::Schema(fields) => {
                    let type_name = format!("${name}");
                    if r.objects.contains_key(&type_name) {
                        return Err(CelErr::js(format!("type '{type_name}' already registered")));
                    }
                    let mut typed = Vec::new();
                    for (f, t) in fields {
                        typed.push((f, r.types.get(&t).map_err(CelErr::js)?));
                    }
                    r.register_type(&type_name, Some(typed));
                    r.types.message(&type_name)
                }
            };
            if name.is_empty()
                || RESERVED_VARS.contains(&name.as_str())
                || r.vars.contains_key(name)
            {
                return Err(CelErr::js(format!(
                    "Invalid variable declaration: '{name}'"
                )));
            }
            r.vars
                .insert(name.clone(), registry::VarDecl { ty, constant: None });
        }
        Ok(r)
    }

    /// Type-checks an expression.
    pub fn check(&self, expr: &str, scope: &Scope) -> CheckResult {
        let env = self.environment(scope);
        let reg = match &*env {
            Ok(r) => r,
            Err(e) => return CheckResult::Err(cel_text(e, true)),
        };
        let out = parser::parse(&unicode_matches(expr)).and_then(|node| {
            let mut c = check::Checker::new(reg);
            let t = c.check(&node)?;
            // `#formatTypeForCheck`: the name as it is, placeholders included.
            Ok(match t.name() {
                "list<dyn>" => "list".to_string(),
                "map<dyn, dyn>" => "map".to_string(),
                n => n.to_string(),
            })
        });
        match out {
            Ok(t) => CheckResult::Ok(t),
            Err(e) => CheckResult::Err(cel_text(&e, true)),
        }
    }

    /// Evaluates an expression: JSON values in, a JSON value out; an error is the engine's text.
    pub fn evaluate(
        &self,
        expr: &str,
        scope: &Scope,
        values: &serde_json::Map<String, Json>,
    ) -> Result<Json, String> {
        let mut context: HashMap<String, Value> = HashMap::new();
        let mut uncertain = std::collections::HashSet::new();
        for (name, reference) in scope {
            let Some(v) = values.get(name) else {
                return Err(format!("no value for {name}"));
            };
            let v = match parse_type(reference) {
                Some(t) => match self.to_cel(v, &t) {
                    Err(gap) if gap.starts_with("gap(0201)") => {
                        uncertain.insert(name.clone());
                        Value::Null
                    }
                    other => other?,
                },
                None => from_json(v),
            };
            context.insert(name.clone(), v);
        }
        let env = self.environment(scope);
        let reg = match &*env {
            Ok(r) => r,
            Err(e) => return Err(cel_text(e, false)),
        };
        let run = || -> Result<Json, CelErr> {
            let node = parser::parse(&unicode_matches(expr))?;
            let mut c = check::Checker::new(reg);
            c.check(&node)?;
            let mut ev = eval::Ev::new(reg, &c.info, &context);
            ev.uncertain = uncertain.clone();
            let v = ev.run(&node)?;
            from_cel(&v)
        };
        run().map_err(|e| {
            if e.engine {
                e.message
            } else {
                cel_text(&e, false)
            }
        })
    }

    fn to_cel(&self, v: &Json, t: &TypeExpr) -> Result<Value, String> {
        Ok(match t {
            TypeExpr::Prim(n) if matches!(n.as_str(), "timestamp" | "duration" | "bytes") => {
                let Json::String(s) = v else {
                    return Ok(from_json(v));
                };
                match n.as_str() {
                    "timestamp" => Value::Timestamp(builtins::js_date(s).map_err(|e| e.message)?),
                    // The library's own error, raised outside the engine's wording, with its frame of the expression `duration(s)`.
                    "duration" => Value::Duration(builtins::parse_duration(s).map_err(|e| {
                        format!("{}\n\n>    1 | duration(s)\n         ^", e.message)
                    })?),
                    _ => Value::Bytes(Rc::new(node_base64(s)), false),
                }
            }
            TypeExpr::Prim(n) if n == "int" => match v {
                // JSON.parse reads a Number: a large integer is the double nearest to it, then made a BigInt exactly.
                Json::Number(x) => {
                    let f = x.as_f64().unwrap_or(f64::NAN);
                    if f.is_finite() && f.trunc() == f {
                        if f.abs() >= 1.7e38 {
                            return Err("gap(0201): an integer beyond the port's range".into());
                        }
                        Value::Int(f as i128)
                    } else {
                        Value::Double(f)
                    }
                }
                _ => from_json(v),
            },
            TypeExpr::List(item) => match v {
                Json::Array(a) => Value::list(
                    a.iter()
                        .map(|x| self.to_cel(x, item))
                        .collect::<Result<_, _>>()?,
                ),
                _ => from_json(v),
            },
            TypeExpr::Map(_, item) => match v {
                Json::Object(o) => {
                    let mut m = Obj::default();
                    for (k, x) in o {
                        m.set(k.clone(), self.to_cel(x, item)?);
                    }
                    Value::Map(Rc::new(m))
                }
                _ => from_json(v),
            },
            TypeExpr::Named { .. } => {
                let def = self.def(t);
                let (Some(def), Json::Object(o)) = (def, v) else {
                    return Ok(from_json(v));
                };
                let Some(fields) = &def.fields else {
                    return Ok(from_json(v));
                };
                let inner = Cel::new(def.resolve.clone());
                let mut m = Obj::default();
                for (k, x) in o {
                    let conv = match fields
                        .iter()
                        .find(|(f, _)| f == k)
                        .and_then(|(_, ft)| parse_type(ft))
                    {
                        Some(ft) => inner.to_cel(x, &ft)?,
                        None => from_json(x),
                    };
                    m.set(k.clone(), conv);
                }
                Value::Map(Rc::new(m))
            }
            _ => from_json(v),
        })
    }
}

fn from_json(v: &Json) -> Value {
    builtins::from_json(v)
}

/// `Buffer.from(s, "base64")`: either alphabet, anything else skipped, stopping at the padding.
fn node_base64(s: &str) -> Vec<u8> {
    let mut bits: u32 = 0;
    let mut n = 0;
    let mut out = Vec::new();
    // Node keeps the low byte of each UTF-16 unit.
    for c in s.encode_utf16().map(|u| (u & 0xff) as u8) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        bits = (bits << 6) | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    out
}

/// A Number as `JSON.stringify` writes it, read back as JSON: integers below 1e21 are written without a fraction.
fn number(d: f64) -> Json {
    if !d.is_finite() {
        return Json::Null;
    }
    serde_json::from_str(&sherpa_js::js_number(d)).unwrap_or(Json::Null)
}

/// `fromCel`: what the evaluation returns, as a JSON value.
fn from_cel(v: &Value) -> Result<Json, CelErr> {
    const SAFE: i128 = 9_007_199_254_740_991;
    Ok(match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => {
            if *i > SAFE || *i < -SAFE {
                return Err(CelErr::engine(format!(
                    "the integer {i} cannot be written exactly in a vector"
                )));
            }
            Json::from(*i as i64)
        }
        Value::Double(d) => number(*d),
        Value::Str(s) => Json::String(s.to_string()),
        Value::Bytes(b, _) => Json::String(base64::engine::general_purpose::STANDARD.encode(&**b)),
        Value::Timestamp(t) => {
            if t.is_nan() {
                return Err(CelErr::js("Invalid time value"));
            }
            Json::String(sherpa_store::clock::to_iso(*t as i64).replace(".000Z", "Z"))
        }
        Value::Duration(d) => {
            if d.nanos.trunc() != d.nanos || !d.nanos.is_finite() {
                return Err(CelErr::js("not an integer"));
            }
            let total = d.seconds * 1_000_000_000 + d.nanos as i128;
            let abs = total.abs();
            let fraction = format!("{:09}", abs % 1_000_000_000);
            let fraction = fraction.trim_end_matches('0');
            Json::String(format!(
                "{}{}{}s",
                if total < 0 { "-" } else { "" },
                abs / 1_000_000_000,
                if fraction.is_empty() {
                    String::new()
                } else {
                    format!(".{fraction}")
                }
            ))
        }
        Value::List(items) => Json::Array(items.iter().map(from_cel).collect::<Result<_, _>>()?),
        Value::Map(m) => {
            let mut out = serde_json::Map::new();
            for (k, x) in &m.entries {
                // `out["__proto__"] = …` sets the prototype, or nothing: never an own key.
                let value = from_cel(x)?;
                if k != "__proto__" {
                    out.insert(k.clone(), value);
                }
            }
            Json::Object(out)
        }
        Value::Message(m) => {
            let mut out = serde_json::Map::new();
            for f in &m.fields {
                if let Some(x) = m.get(f) {
                    out.insert(f.clone(), from_cel(&x)?);
                }
            }
            Json::Object(out)
        }
        Value::Uint(_) | Value::Type(_) | Value::Namespace(_) | Value::Optional(_) => {
            Json::Object(serde_json::Map::new())
        }
    })
}

/// Says why a string is not the wire form of the type, or nothing when it is (`wireProblem`).
pub fn wire_problem(name: &str, value: &str) -> Option<String> {
    let pattern = match name {
        "timestamp" => r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,3})?Z$",
        "duration" => r"^-?\d+(\.\d{1,9})?s$",
        _ => r"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$",
    };
    // JavaScript's `\d` and `$`: ASCII digits, and the end of the text or before a final line feed is not allowed.
    let re = regex::Regex::new(&pattern.replace(r"\d", "[0-9]").replace('$', r"\z"))
        .expect("a fixed pattern");
    if !re.is_match(value) {
        let example = match name {
            "timestamp" => "2026-01-02T03:04:05Z",
            "duration" => "90s",
            _ => "base64",
        };
        return Some(format!(
            "is not a {name} as it is written on the wire ({example})"
        ));
    }
    if name == "timestamp" && !builtins::js_date(value).is_ok_and(|t| t.is_finite()) {
        return Some("is not a date that exists".into());
    }
    None
}

fn is_js_integer(v: &Json) -> bool {
    v.as_f64().is_some_and(|f| f.is_finite() && f.trunc() == f)
}

impl Cel {
    /// Type-checks an expression and compares its type with the one expected: what is wrong, if anything.
    pub fn expects(&self, expr: &str, scope: &Scope, expected: &str) -> Option<String> {
        let actual = match self.check(expr, scope) {
            CheckResult::Ok(t) => t,
            CheckResult::Err(m) => return Some(m),
        };
        let Some(t) = parse_type(expected) else {
            return Some(format!("unknown type {expected}"));
        };
        if self.compatible(&actual, &t) {
            None
        } else {
            Some(format!("has type {actual}, expected {expected}"))
        }
    }

    fn compatible(&self, actual: &str, expected: &TypeExpr) -> bool {
        if actual == "dyn" || matches!(expected, TypeExpr::Unit) {
            return true;
        }
        match expected {
            TypeExpr::Prim(_) => actual == self.scalar(expected),
            TypeExpr::Named { .. } => {
                if self.def(expected).is_some_and(|d| d.kind == DefKind::Enum) {
                    return actual == "string";
                }
                !["string", "int", "uint", "double", "bool", "bytes"].contains(&actual)
                    && !actual.starts_with("list<")
            }
            TypeExpr::List(item) => match actual
                .strip_prefix("list<")
                .and_then(|r| r.strip_suffix('>'))
                .filter(|r| !r.is_empty())
            {
                Some(inner) => inner == "T" || self.compatible(inner, item),
                None => false,
            },
            TypeExpr::Map(..) => actual.starts_with("map<"),
            TypeExpr::Unit => true,
        }
    }

    /// Says why a JSON value is not a value of the type, or nothing when it is (`conforms`).
    pub fn conforms(&self, value: &Json, reference: &str) -> Option<String> {
        match parse_type(reference) {
            Some(t) => self.conforms_to(value, &t, ""),
            None => Some(format!("unknown type {reference}")),
        }
    }

    fn conforms_to(&self, value: &Json, t: &TypeExpr, at: &str) -> Option<String> {
        let w = if at.is_empty() {
            "the value".to_string()
        } else {
            at.to_string()
        };
        match t {
            TypeExpr::Unit => None,
            TypeExpr::Prim(n) => match n.as_str() {
                "string" => (!value.is_string()).then(|| format!("{w} is not a string")),
                "bytes" | "timestamp" | "duration" => match value {
                    Json::String(s) => wire_problem(n, s).map(|p| format!("{w} {p}")),
                    _ => Some(format!("{w} is not a {n}")),
                },
                "bool" => (!value.is_boolean()).then(|| format!("{w} is not a bool")),
                "int" => (!is_js_integer(value)).then(|| format!("{w} is not an int")),
                "double" => (!value.is_number()).then(|| format!("{w} is not a double")),
                _ => None,
            },
            TypeExpr::List(item) => {
                let Json::Array(a) = value else {
                    return Some(format!("{w} is not a list"));
                };
                a.iter()
                    .enumerate()
                    .find_map(|(i, x)| self.conforms_to(x, item, &format!("{at}[{i}]")))
            }
            TypeExpr::Map(_, item) => {
                let Json::Object(o) = value else {
                    return Some(format!("{w} is not a map"));
                };
                sherpa_js::js_entries(o).into_iter().find_map(|(k, x)| {
                    self.conforms_to(
                        x,
                        item,
                        &format!("{at}[{}]", serde_json::to_string(k).unwrap_or_default()),
                    )
                })
            }
            TypeExpr::Named { .. } => {
                let Some(def) = self.def(t) else {
                    return Some(format!("unknown type {}", irtype::show_type(t)));
                };
                if def.kind == DefKind::Enum {
                    let ok = value.as_str().is_some_and(|s| {
                        def.values
                            .as_ref()
                            .is_some_and(|v| v.iter().any(|x| x == s))
                    });
                    return (!ok).then(|| {
                        format!(
                            "{w} is not a value of {}: {}",
                            def.id,
                            sherpa_js::stringify(value)
                        )
                    });
                }
                let Json::Object(record) = value else {
                    return Some(format!("{w} is not a {}", def.id));
                };
                let fields = def.fields.clone().unwrap_or_default();
                for (k, _) in sherpa_js::js_entries(record) {
                    if !fields.iter().any(|(f, _)| f == k) {
                        return Some(format!(
                            "{w} has the field {k}, which {} does not have",
                            def.id
                        ));
                    }
                }
                let inner = Cel::new(def.resolve.clone());
                for (f, ty) in &fields {
                    let Some(v) = record.get(f) else {
                        return Some(format!("{w} lacks the field {f} of {}", def.id));
                    };
                    let Some(ft) = parse_type(ty) else {
                        return Some(format!("unknown type {ty}"));
                    };
                    let here = format!("{at}.{f}");
                    let here = here.strip_prefix('.').unwrap_or(&here);
                    if let Some(p) = inner.conforms_to(v, &ft, here) {
                        return Some(p);
                    }
                }
                None
            }
        }
    }
}

/// `new Date(text).getTime()`: NaN for a date JavaScript cannot read, or a known gap (0201) for a text V8 reads with its
/// older rules.
pub fn date_ms(text: &str) -> Result<f64, String> {
    builtins::js_date(text).map_err(|e| e.message)
}
