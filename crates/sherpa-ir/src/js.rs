//! What the TypeScript engine does with a parsed document's values, written once: `asArray`, property reads, `String(x)`
//! in a message, `JSON.stringify`, and the diagnostics it makes.

use serde_json::{Map, Value as Json};
pub use sherpa_schema::Part;
use sherpa_yaml::document::SourceDocument;

pub type Obj = Map<String, Json>;

/// A path into a document: property names and indices.
pub type Path = Vec<Part>;

/// Builds a path: `path![k("types"), i(0)]`.
pub fn k(s: &str) -> Part {
    Part::Key(s.to_string())
}

pub fn i(n: usize) -> Part {
    Part::Index(n as f64)
}

pub fn with(path: &[Part], more: &[Part]) -> Path {
    let mut p = path.to_vec();
    p.extend_from_slice(more);
    p
}

/// `asArray`.
pub fn arr(v: Option<&Json>) -> &[Json] {
    match v {
        Some(Json::Array(a)) => a,
        _ => &[],
    }
}

/// `value[key]` on what may be an object.
pub fn get<'a>(v: Option<&'a Json>, key: &str) -> Option<&'a Json> {
    match v {
        Some(Json::Object(o)) => o.get(key),
        _ => None,
    }
}

/// `value[key]` on an object.
pub fn at<'a>(v: &'a Json, key: &str) -> Option<&'a Json> {
    get(Some(v), key)
}

pub fn str_at<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    at(v, key).and_then(Json::as_str)
}

/// A value's `id` when it is a string.
pub fn id_of(v: &Json) -> Option<&str> {
    str_at(v, "id")
}

/// `x === "text"`.
pub fn is(v: Option<&Json>, text: &str) -> bool {
    v.and_then(Json::as_str) == Some(text)
}

/// JavaScript truthiness.
pub fn truthy(v: Option<&Json>) -> bool {
    match v {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(Json::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Json::String(s)) => !s.is_empty(),
        _ => true,
    }
}

/// `String(x)`, as a template literal writes a value.
pub fn text(v: Option<&Json>) -> String {
    match v {
        None => "undefined".into(),
        Some(Json::Null) => "null".into(),
        Some(Json::Bool(b)) => b.to_string(),
        Some(Json::Number(n)) => sherpa_js::js_number(n.as_f64().unwrap_or(f64::NAN)),
        Some(Json::String(s)) => s.clone(),
        Some(Json::Array(a)) => a
            .iter()
            .map(|x| match x {
                Json::Null => String::new(),
                other => text(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Json::Object(_)) => "[object Object]".into(),
    }
}

/// `JSON.stringify(x)`; `undefined` gives nothing, which a template writes as `undefined`.
pub fn stringify(v: Option<&Json>) -> String {
    match v {
        None => "undefined".into(),
        Some(x) => sherpa_js::stringify(x),
    }
}

/// The IDs of a list: `list.map((e) => e["id"])`, a missing one kept as nothing.
pub fn ids(v: Option<&Json>) -> Vec<Option<String>> {
    arr(v)
        .iter()
        .map(|e| at(e, "id").map(|x| text(Some(x))))
        .collect()
}

/// The string IDs of a list.
pub fn sids(v: Option<&Json>) -> Vec<String> {
    arr(v)
        .iter()
        .filter_map(|e| id_of(e).map(str::to_string))
        .collect()
}

/// `Object.entries(x ?? {})`, in JavaScript's key order.
pub fn entries(v: Option<&Json>) -> Vec<(&String, &Json)> {
    match v {
        Some(Json::Object(o)) => sherpa_js::js_entries(o),
        _ => Vec::new(),
    }
}

/// `key in object`, for an object of the data.
pub fn has(v: Option<&Json>, key: &str) -> bool {
    matches!(v, Some(Json::Object(o)) if o.contains_key(key))
}

/// A diagnostic, as `finding` makes it.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub file: String,
    pub range: Json,
    pub severity: &'static str,
    pub rule: String,
    pub message: String,
}

impl Diagnostic {
    pub fn to_json(&self) -> Json {
        serde_json::json!({
            "file": self.file,
            "range": self.range,
            "severity": self.severity,
            "ruleId": self.rule,
            "message": self.message,
        })
    }

    pub fn at_start(file: &str, rule: &str, message: String) -> Diagnostic {
        Diagnostic {
            file: file.to_string(),
            range: start(),
            severity: "error",
            rule: rule.to_string(),
            message,
        }
    }
}

pub fn start() -> Json {
    serde_json::json!({"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}})
}

pub fn has_errors(list: &[Diagnostic]) -> bool {
    list.iter().any(|d| d.severity == "error")
}

/// A YAML file as the engine reads it: its path, its text, the parse and the data.
pub struct Source {
    pub file: String,
    pub text: String,
    pub doc: SourceDocument,
    /// The data when it parsed and is an object, else `{}`.
    pub data: Json,
}

impl Source {
    pub fn new(file: &str, text: &str) -> Result<Source, String> {
        let doc = SourceDocument::parse(text)?;
        let data = if doc.syntax.is_empty() && doc.value.is_object() {
            doc.value.clone()
        } else {
            Json::Object(Obj::new())
        };
        Ok(Source {
            file: file.to_string(),
            text: text.to_string(),
            doc,
            data,
        })
    }

    pub fn finding(&self, path: &[Part], rule: &str, message: String) -> Diagnostic {
        self.finding_as(path, rule, message, "error")
    }

    pub fn finding_as(
        &self,
        path: &[Part],
        rule: &str,
        message: String,
        severity: &'static str,
    ) -> Diagnostic {
        Diagnostic {
            file: self.file.clone(),
            range: sherpa_schema::range_at(&self.doc, path),
            severity,
            rule: rule.to_string(),
            message,
        }
    }

    /// The syntax diagnostics, with the file.
    pub fn syntax(&self) -> Vec<Diagnostic> {
        self.doc
            .diagnostics()
            .into_iter()
            .map(|d| Diagnostic {
                file: self.file.clone(),
                range: d["range"].clone(),
                severity: "error",
                rule: d["ruleId"].as_str().unwrap_or_default().to_string(),
                message: d["message"].as_str().unwrap_or_default().to_string(),
            })
            .collect()
    }
}

/// `readFileSync(path, "utf8")`.
pub fn read_text(path: &std::path::Path) -> Result<String, String> {
    std::fs::read(path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| match e.kind() {
            // Node's own text for a missing file (0205).
            std::io::ErrorKind::NotFound => format!(
                "ENOENT: no such file or directory, open '{}'",
                path.display()
            ),
            _ => format!("ENOENT: {}: {e}", path.display()),
        })
}

/// The engine's `sha256` of bytes.
pub fn sha256(bytes: &[u8]) -> String {
    sherpa_js::sha256(bytes)
}

/// `hashOf`.
pub fn hash_of(v: &Json) -> String {
    sherpa_js::hash_of(v)
}

/// `compareVersions`.
pub fn compare_versions(a: &str, b: &str) -> f64 {
    let pa: Vec<f64> = a
        .split('.')
        .map(sherpa_cel::jsnum::string_to_number)
        .collect();
    let pb: Vec<f64> = b
        .split('.')
        .map(sherpa_cel::jsnum::string_to_number)
        .collect();
    for i in 0..3 {
        let d = pa.get(i).copied().unwrap_or(0.0) - pb.get(i).copied().unwrap_or(0.0);
        if d != 0.0 {
            return d;
        }
    }
    0.0
}

/// `satisfies`.
pub fn satisfies(version: &str, range: &str) -> bool {
    let op = if range.starts_with('^') || range.starts_with('~') {
        &range[..1]
    } else {
        ""
    };
    let base = &range[op.len()..];
    // `compareVersions(...) === 0`: NaN is never equal.
    let cmp = compare_versions(version, base);
    if op.is_empty() {
        return cmp == 0.0;
    }
    if cmp < 0.0 {
        return false;
    }
    let two = |v: &str| {
        let p: Vec<f64> = v
            .split('.')
            .map(sherpa_cel::jsnum::string_to_number)
            .collect();
        (
            p.first().copied().unwrap_or(0.0),
            p.get(1).copied().unwrap_or(0.0),
        )
    };
    let (vm, vn) = two(version);
    let (bm, bn) = two(base);
    if op == "~" {
        return vm == bm && vn == bn;
    }
    if bm > 0.0 {
        return vm == bm;
    }
    vm == 0.0 && vn == bn
}

/// A JavaScript scope: names to type references, in insertion order; a later value replaces an earlier one in place.
#[derive(Clone, Default, Debug)]
pub struct Scope(pub Vec<(String, String)>);

impl Scope {
    pub fn set(&mut self, name: &str, ty: &str) {
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some(e) => e.1 = ty.to_string(),
            None => self.0.push((name.to_string(), ty.to_string())),
        }
    }

    pub fn merged(&self, other: &Scope) -> Scope {
        let mut out = self.clone();
        for (n, t) in &other.0 {
            out.set(n, t);
        }
        out
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t.as_str())
    }

    pub fn of(pairs: &[(&str, &str)]) -> Scope {
        let mut s = Scope::default();
        for (n, t) in pairs {
            s.set(n, t);
        }
        s
    }
}

/// `{ ...a, ...b }` of two objects.
pub fn spread(a: &Obj, b: &Obj) -> Obj {
    let mut out = a.clone();
    for (k, v) in b {
        out.insert(k.clone(), v.clone());
    }
    out
}
