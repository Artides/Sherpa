//! ajv 8.20.0 (MIT, Copyright (c) 2015-2021 Evgeny Poberezkin) as the engine configures it (`Ajv2020` with `allErrors`,
//! `strict`, `strictTypes: false`, `strictRequired: false`, `validateFormats: false`), for the keywords sherpa's schemas use.
//!
//! ajv generates a JavaScript function per schema; this port keeps its two stages. `compile` walks a schema as
//! `validateFunctionCode` does, keyword by keyword in the order of ajv's rule groups, and records what the generated code
//! would do as `Op`s. What ajv decides while generating stays decided once, as in ajv: whether a `$ref` is inlined or called,
//! and how the properties a schema has evaluated are tracked (a value known when compiling, or a variable set while
//! validating). `unevaluatedProperties` reports what that tracking gives, including where it differs from the
//! specification. `run` then executes the `Op`s on a document, the errors in the order the generated code adds them.

use serde_json::Value;
use sherpa_yaml::data::Data;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// An error object of ajv: the keyword, `instancePath`, and the parameters the engine's texts use.
#[derive(Clone, Debug, PartialEq)]
pub struct SchemaError {
    pub keyword: &'static str,
    pub instance_path: String,
    pub params: Params,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Params {
    None,
    Type(Value),
    Missing(String),
    Additional(String),
    Unevaluated(String),
    Allowed(Value),
    Limit(Value),
    Pattern(String),
    Unique(usize, usize),
    PropertyName(String),
}

/// Object.prototype's names: `props[key]` on an object is truthy for each of them.
const PROTO: &[&str] = &[
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// The rule groups of Ajv2020, each with its keywords in the order the vocabularies add them (`compile/rules.ts`,
/// `vocabularies/draft2020.ts`; `items` goes before `uniqueItems`; a keyword with several types is in each group).
const UNTYPED: &[&str] = &[
    "$dynamicAnchor",
    "$dynamicRef",
    "$recursiveAnchor",
    "$recursiveRef",
    "$comment",
    "id",
    "$ref",
    "type",
    "nullable",
    "const",
    "enum",
    "not",
    "anyOf",
    "oneOf",
    "allOf",
    "if",
    "then",
    "else",
];
const NUMBER: &[&str] = &[
    "maximum",
    "minimum",
    "exclusiveMaximum",
    "exclusiveMinimum",
    "multipleOf",
    "format",
];
const STRING: &[&str] = &["maxLength", "minLength", "pattern", "format"];
const ARRAY: &[&str] = &[
    "maxItems",
    "minItems",
    "items",
    "uniqueItems",
    "prefixItems",
    "contains",
    "maxContains",
    "minContains",
    "unevaluatedItems",
];
const OBJECT: &[&str] = &[
    "maxProperties",
    "minProperties",
    "required",
    "propertyNames",
    "additionalProperties",
    "dependencies",
    "properties",
    "patternProperties",
    "dependentRequired",
    "dependentSchemas",
    "unevaluatedProperties",
];
const GROUPS: &[(Option<&str>, &[&str])] = &[
    (None, UNTYPED),
    (Some("number"), NUMBER),
    (Some("string"), STRING),
    (Some("array"), ARRAY),
    (Some("object"), OBJECT),
];

/// `RULES.all`: a keyword with a definition.
fn is_rule(key: &str) -> bool {
    GROUPS.iter().any(|(_, kws)| kws.contains(&key))
}

fn has_rules(s: &Value) -> bool {
    match s {
        Value::Bool(b) => !b,
        Value::Object(o) => o.keys().any(|k| is_rule(k)),
        _ => false,
    }
}

fn has_rules_but_ref(s: &Value) -> bool {
    match s {
        Value::Bool(b) => !b,
        Value::Object(o) => o.keys().any(|k| k != "$ref" && is_rule(k)),
        _ => false,
    }
}

/// `alwaysValidSchema`.
fn always_valid(s: &Value) -> bool {
    match s {
        Value::Bool(b) => *b,
        Value::Object(o) => o.is_empty() || !has_rules(s),
        _ => false,
    }
}

fn group_used(s: &Value, kws: &[&str]) -> bool {
    s.as_object()
        .is_some_and(|o| kws.iter().any(|k| o.contains_key(*k)))
}

/// `hasRef` (compile/resolve.ts): whether a schema holds a reference anywhere.
fn has_ref(s: &Value) -> bool {
    match s {
        Value::Object(o) => o.iter().any(|(k, v)| {
            matches!(
                k.as_str(),
                "$ref" | "$recursiveRef" | "$recursiveAnchor" | "$dynamicRef" | "$dynamicAnchor"
            ) || match v {
                Value::Array(a) => a.iter().any(has_ref),
                Value::Object(_) => has_ref(v),
                _ => false,
            }
        }),
        _ => false,
    }
}

/// Object keys in JavaScript's order: index-like keys first, ascending, then the others in insertion order.
fn js_keys(o: &serde_json::Map<String, Value>) -> Vec<String> {
    let mut index: Vec<(u64, &String)> = o
        .keys()
        .filter(|k| sherpa_js::is_index(k))
        .map(|k| (k.parse().unwrap_or(0), k))
        .collect();
    index.sort();
    let mut out: Vec<String> = index.into_iter().map(|(_, k)| k.clone()).collect();
    out.extend(o.keys().filter(|k| !sherpa_js::is_index(k)).cloned());
    out
}

fn types_of(s: &Value) -> Vec<String> {
    let mut types: Vec<String> = match s.get("type") {
        Some(Value::String(t)) => vec![t.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|t| t.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    if !types.iter().any(|t| t == "null") && s.get("nullable") == Some(&Value::Bool(true)) {
        types.push("null".into());
    }
    types
}

// ---------------------------------------------------------------------------------------------------------------------
// Compiling

/// A schema object, by the document that holds it and its JSON pointer there: its identity, as a JavaScript object's.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Node {
    doc: usize,
    ptr: String,
}

/// A `SchemaEnv`.
struct Env {
    schema: Node,
    root: usize,
    base: String,
    validate: Option<usize>,
    /// `root.refs`, used on a root.
    refs: HashMap<String, Target>,
}

#[derive(Clone)]
enum Target {
    Inline(Node),
    Env(usize),
}

/// A JavaScript object used as a set of evaluated property names.
type Keys = Rc<RefCell<Vec<String>>>;

/// A value of `it.props` known when compiling.
#[derive(Clone)]
enum Static {
    True,
    Obj(Keys),
}

/// `it.props` while compiling: undefined, a value, or the variable the generated code keeps it in.
#[derive(Clone)]
enum PSt {
    Undef,
    Static(Static),
    Name(usize),
}

/// A variable's value while validating.
#[derive(Clone)]
enum Rv {
    Undef,
    True,
    Obj(Keys),
}

/// A static value as the generated code writes it: the keys it holds when the code is generated.
#[derive(Clone)]
enum Snap {
    True,
    Keys(Vec<String>),
}

fn snap(s: &Static) -> Snap {
    match s {
        Static::True => Snap::True,
        Static::Obj(k) => Snap::Keys(k.borrow().clone()),
    }
}

#[derive(Clone, Copy)]
struct Mode {
    all_errors: bool,
    create_errors: bool,
}

struct Sub {
    ops: Vec<Op>,
    mode: Mode,
}

struct Branch {
    sub: Option<Sub>,
    on_pass: Vec<Op>,
}

enum Unev {
    All,
    Static(Vec<String>),
    Name(usize),
}

enum Op {
    Type {
        types: Vec<String>,
        raw: Value,
    },
    IfType {
        ty: &'static str,
        body: Vec<Op>,
        else_raw: Option<Value>,
    },
    False,
    Const(Data, bool),
    Enum(Vec<(Data, bool)>, bool),
    Limit(&'static str, f64, Value),
    Length(&'static str, f64, Value),
    Pattern(fancy_regex::Regex, String),
    ItemsLimit(&'static str, f64, Value),
    PropsLimit(&'static str, f64, Value),
    Items(Sub),
    Unique(Vec<String>),
    Required(Vec<String>),
    Prop(String, Sub),
    Additional {
        props: Vec<String>,
        sub: Option<Sub>,
    },
    PropertyNames(Sub),
    Unevaluated {
        mode: Unev,
        sub: Option<Sub>,
        always: bool,
    },
    OneOf(Vec<Branch>),
    Sub(Sub),
    If {
        cond: Sub,
        merges: Vec<Op>,
        then: Option<(Sub, Vec<Op>)>,
        els: Option<(Sub, Vec<Op>)>,
    },
    Call {
        env: usize,
        on_success: Vec<Op>,
    },
    MergeNames(usize, usize),
    MergeToName(Snap, usize),
    Assign(usize, Snap),
    Load(usize, usize),
}

/// A compiled function: its code, and `validate.evaluated`.
struct Func {
    ops: Vec<Op>,
    names: usize,
    /// `evaluated.props` when it is known while compiling (`dynamicProps` false).
    props: Option<Option<Static>>,
    /// `evaluated.props` as the last call set it, when it is dynamic.
    slot: RefCell<Rv>,
    /// The variable that holds the function's props at its end, when they are dynamic.
    last: Option<usize>,
}

/// The function being compiled.
struct Fx {
    root: usize,
    base: String,
    names: usize,
}

/// A schema context: its `it.props` and its mode.
struct Cx {
    props: PSt,
    mode: Mode,
}

type R<T> = Result<T, String>;

/// The ajv instance of the engine: the schemas it has compiled stay compiled, as in the TypeScript engine's process.
pub struct Ajv {
    dir: PathBuf,
    docs: Vec<Value>,
    envs: Vec<Env>,
    funcs: Vec<Func>,
    /// `this.schemas` and `this.refs`: the roots, by their id.
    roots: HashMap<String, usize>,
    compiling: Vec<usize>,
    by_name: HashMap<String, usize>,
}

fn normalize_id(id: &str) -> String {
    id.strip_suffix('#').unwrap_or(id).to_string()
}

/// `resolveUrl` for the ids and references sherpa's schemas use: absolute, a fragment, or a path relative to the base.
fn resolve_url(base: &str, reference: &str) -> String {
    let reference = normalize_id(reference);
    let base = base.split('#').next().unwrap_or("");
    if reference.contains("://") {
        return reference;
    }
    if reference.starts_with('#') || reference.is_empty() {
        return format!("{base}{reference}");
    }
    match base.rfind('/') {
        Some(i) => format!("{}{}", &base[..=i], reference),
        None => reference,
    }
}

fn unescape_fragment(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&part[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out)
        .replace("~1", "/")
        .replace("~0", "~")
}

fn pointer_child(ptr: &str, key: &str) -> String {
    format!("{ptr}/{}", key.replace('~', "~0").replace('/', "~1"))
}

impl Ajv {
    /// The instance `schemaValidator` makes: `ir/common.schema.json` added, nothing compiled.
    pub fn new(dir: impl Into<PathBuf>) -> R<Ajv> {
        let mut ajv = Ajv {
            dir: dir.into(),
            docs: Vec::new(),
            envs: Vec::new(),
            funcs: Vec::new(),
            roots: HashMap::new(),
            compiling: Vec::new(),
            by_name: HashMap::new(),
        };
        let common = ajv.read("ir/common.schema.json")?;
        ajv.add_root(common)?;
        Ok(ajv)
    }

    /// `new Ajv2020({ allErrors: true, strict: true, strictTypes: false }).compile(schema)(data)`: a fresh instance with no
    /// schema added, as the checks of a profile's annotation and a pack's mark use one (0202).
    pub fn validate_once(schema: &Value, data: &Data) -> R<Vec<SchemaError>> {
        let mut ajv = Ajv {
            dir: PathBuf::new(),
            docs: vec![schema.clone()],
            envs: Vec::new(),
            funcs: Vec::new(),
            roots: HashMap::new(),
            compiling: Vec::new(),
            by_name: HashMap::new(),
        };
        let env = ajv.add_root(0)?;
        let env = ajv.compile_schema(env)?;
        let func = ajv.envs[env].validate.expect("compiled");
        let mut run = Run {
            ajv: &ajv,
            errors: Vec::new(),
        };
        run.call(func, data, "")?;
        Ok(run.errors.into_iter().flatten().collect())
    }

    /// The engine's schemas folder, beside this crate.
    pub fn engine() -> R<Ajv> {
        Ajv::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas"))
    }

    fn read(&mut self, name: &str) -> R<usize> {
        let path = self.dir.join(name);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read the schema {}: {e}", path.display()))?;
        let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        self.docs.push(value);
        Ok(self.docs.len() - 1)
    }

    fn add_root(&mut self, doc: usize) -> R<usize> {
        let id = self.docs[doc]
            .get("$id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let base = normalize_id(&id);
        if self.roots.contains_key(&base) {
            return Err(format!(r#"schema with key or id "{base}" already exists"#));
        }
        let env = self.envs.len();
        self.envs.push(Env {
            schema: Node {
                doc,
                ptr: String::new(),
            },
            root: env,
            base: base.clone(),
            validate: None,
            refs: HashMap::new(),
        });
        self.roots.insert(base, env);
        Ok(env)
    }

    fn value(&self, n: &Node) -> &Value {
        self.docs[n.doc].pointer(&n.ptr).unwrap_or(&Value::Null)
    }

    fn new_env(&mut self, schema: Node, root: usize, base: String) -> usize {
        self.envs.push(Env {
            schema,
            root,
            base,
            validate: None,
            refs: HashMap::new(),
        });
        self.envs.len() - 1
    }

    /// `schemaValidator(name)`: the function of a schema under the folder, compiled the first time.
    fn function_of(&mut self, name: &str) -> R<usize> {
        if let Some(&env) = self.by_name.get(name) {
            return self.envs[env]
                .validate
                .ok_or_else(|| "the schema did not compile".to_string());
        }
        let doc = self.read(name)?;
        let env = self.add_root(doc)?;
        self.by_name.insert(name.to_string(), env);
        let env = self.compile_schema(env)?;
        Ok(self.envs[env].validate.expect("compiled"))
    }

    fn same_env(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.envs[a], &self.envs[b]);
        a.schema == b.schema && a.root == b.root && a.base == b.base
    }

    /// `compileSchema`.
    fn compile_schema(&mut self, env: usize) -> R<usize> {
        if let Some(&c) = self.compiling.iter().find(|&&c| self.same_env(c, env)) {
            return Ok(c);
        }
        self.compiling.push(env);
        let result = self.function_code(env);
        self.compiling.retain(|&c| c != env);
        let func = result?;
        self.envs[env].validate = Some(func);
        Ok(env)
    }

    /// `validateFunctionCode`: the function of an env.
    fn function_code(&mut self, env: usize) -> R<usize> {
        let mut fx = Fx {
            root: self.envs[env].root,
            base: self.envs[env].base.clone(),
            names: 0,
        };
        let node = self.envs[env].schema.clone();
        let mode = Mode {
            all_errors: true,
            create_errors: true,
        };
        let (ops, props) = self.subschema(&mut fx, &node, mode)?;
        self.funcs.push(Func {
            ops,
            names: fx.names,
            last: match props {
                PSt::Name(n) => Some(n),
                _ => None,
            },
            props: match props {
                PSt::Name(_) => None,
                PSt::Undef => Some(None),
                PSt::Static(s) => Some(Some(s)),
            },
            slot: RefCell::new(Rv::Undef),
        });
        Ok(self.funcs.len() - 1)
    }

    /// `subschemaCode` (and `validateFunctionCode` at the top): the code of a schema in a fresh context.
    fn subschema(&mut self, fx: &mut Fx, node: &Node, mode: Mode) -> R<(Vec<Op>, PSt)> {
        let mut cx = Cx {
            props: PSt::Undef,
            mode,
        };
        let mut ops = Vec::new();
        let v = self.value(node).clone();
        if v.is_object() && has_rules(&v) {
            self.type_and_keywords(fx, &mut cx, node, &v, &mut ops)?;
        } else if v == Value::Bool(false) {
            ops.push(Op::False);
        }
        Ok((ops, cx.props))
    }

    fn type_and_keywords(
        &mut self,
        fx: &mut Fx,
        cx: &mut Cx,
        node: &Node,
        s: &Value,
        ops: &mut Vec<Op>,
    ) -> R<()> {
        let types = types_of(s);
        let has_rules_for = |t: &str| match t {
            "number" => group_used(s, NUMBER),
            "string" => group_used(s, STRING),
            "array" => group_used(s, ARRAY),
            "object" => group_used(s, OBJECT),
            _ => false,
        };
        let check = !types.is_empty() && !(types.len() == 1 && has_rules_for(&types[0]));
        if check {
            ops.push(Op::Type {
                types: types.clone(),
                raw: s["type"].clone(),
            });
        }
        // `schemaKeywords`
        if s.get("$ref").is_some() && !has_rules_but_ref(s) {
            return self.keyword(fx, cx, node, s, "$ref", ops);
        }
        for (ty, kws) in GROUPS {
            if !group_used(s, kws) {
                continue;
            }
            let mut body = Vec::new();
            for kw in kws.iter() {
                if s.get(*kw).is_some() {
                    self.keyword(fx, cx, node, s, kw, &mut body)?;
                }
            }
            match ty {
                Some(t) => {
                    let else_raw =
                        (types.len() == 1 && types[0] == *t && !check).then(|| s["type"].clone());
                    ops.push(Op::IfType {
                        ty: t,
                        body,
                        else_raw,
                    });
                }
                None => ops.extend(body),
            }
        }
        Ok(())
    }

    /// `makeMergeEvaluated` for props: the new `it.props`, with the code the merge generates.
    fn merge(
        &self,
        fx: &mut Fx,
        mode: Mode,
        out: &mut Vec<Op>,
        from: PSt,
        to: PSt,
        to_name: bool,
    ) -> R<PSt> {
        let mut emit = |op: Op| -> R<()> {
            if !mode.all_errors {
                return Err("gap(0202): evaluated properties tracked at run time in a schema ajv checks without allErrors".into());
            }
            out.push(op);
            Ok(())
        };
        let res = match (&to, &from) {
            (PSt::Undef, _) => from.clone(),
            (PSt::Name(t), PSt::Name(f)) => {
                emit(Op::MergeNames(*f, *t))?;
                to.clone()
            }
            (PSt::Name(t), PSt::Static(s)) => {
                emit(Op::MergeToName(snap(s), *t))?;
                to.clone()
            }
            (PSt::Name(_), PSt::Undef) => to.clone(),
            (PSt::Static(t), PSt::Name(f)) => {
                emit(Op::MergeToName(snap(t), *f))?;
                from.clone()
            }
            (PSt::Static(t), PSt::Static(f)) => PSt::Static(match f {
                Static::True => Static::True,
                Static::Obj(fk) => {
                    let mut keys = fk.borrow().clone();
                    if let Static::Obj(tk) = t {
                        for k in tk.borrow().iter() {
                            if !keys.contains(k) {
                                keys.push(k.clone());
                            }
                        }
                    }
                    Static::Obj(Rc::new(RefCell::new(keys)))
                }
            }),
            (PSt::Static(_), PSt::Undef) => to.clone(),
        };
        if to_name && !matches!(res, PSt::Name(_)) {
            let n = fx.names;
            fx.names += 1;
            let value = match &res {
                PSt::Static(s) => snap(s),
                _ => Snap::Keys(Vec::new()),
            };
            emit(Op::Assign(n, value))?;
            return Ok(PSt::Name(n));
        }
        Ok(res)
    }

    /// `KeywordCxt.mergeEvaluated`.
    fn merge_evaluated(
        &self,
        fx: &mut Fx,
        cx: &mut Cx,
        out: &mut Vec<Op>,
        sub: PSt,
        to_name: bool,
    ) -> R<()> {
        if !matches!(cx.props, PSt::Static(Static::True)) && !matches!(sub, PSt::Undef) {
            cx.props = self.merge(fx, cx.mode, out, sub, cx.props.clone(), to_name)?;
        }
        Ok(())
    }

    fn child(&self, node: &Node, keys: &[&str]) -> Node {
        let mut ptr = node.ptr.clone();
        for k in keys {
            ptr = pointer_child(&ptr, k);
        }
        Node { doc: node.doc, ptr }
    }

    fn keyword(
        &mut self,
        fx: &mut Fx,
        cx: &mut Cx,
        node: &Node,
        s: &Value,
        kw: &str,
        out: &mut Vec<Op>,
    ) -> R<()> {
        let v = &s[kw];
        let number = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
        match kw {
            "type" | "nullable" | "$comment" | "then" | "else" | "format" => {}
            "$ref" => self.reference(fx, cx, v.as_str().unwrap_or(""), out)?,
            "const" => out.push(Op::Const(to_data(v), v.is_object() || v.is_array())),
            "enum" => {
                let values = v.as_array().cloned().unwrap_or_default();
                if values.is_empty() {
                    return Err("enum must have non-empty array".into());
                }
                let deep = values.len() >= 200;
                out.push(Op::Enum(
                    values
                        .iter()
                        .map(|x| (to_data(x), x.is_object() || x.is_array()))
                        .collect(),
                    deep,
                ));
            }
            "maximum" | "minimum" | "exclusiveMaximum" | "exclusiveMinimum" => {
                let k = static_kw(kw);
                out.push(Op::Limit(k, number(v), v.clone()))
            }
            "maxLength" | "minLength" => out.push(Op::Length(static_kw(kw), number(v), v.clone())),
            "maxItems" | "minItems" => {
                out.push(Op::ItemsLimit(static_kw(kw), number(v), v.clone()))
            }
            "maxProperties" | "minProperties" => {
                out.push(Op::PropsLimit(static_kw(kw), number(v), v.clone()))
            }
            "pattern" => {
                let p = v.as_str().unwrap_or_default();
                let re = sherpa_cel::regexp::compile(p, true)
                    .ok_or_else(|| format!("gap(0202): the pattern {p} as JavaScript reads it"))?;
                out.push(Op::Pattern(re, p.to_string()));
            }
            "required" => {
                let list: Vec<String> = v
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                if list.iter().any(|p| PROTO.contains(&p.as_str())) {
                    return Err("gap(0202): a required property Object.prototype holds".into());
                }
                if !list.is_empty() {
                    out.push(Op::Required(list));
                }
            }
            "properties" => {
                let o = v.as_object().cloned().unwrap_or_default();
                let all: Vec<String> = js_keys(&o)
                    .into_iter()
                    .filter(|k| k != "__proto__")
                    .collect();
                if all.iter().any(|p| PROTO.contains(&p.as_str())) {
                    return Err("gap(0202): a property Object.prototype holds".into());
                }
                if !all.is_empty() && !matches!(cx.props, PSt::Static(Static::True)) {
                    let from = PSt::Static(Static::Obj(Rc::new(RefCell::new(all.clone()))));
                    cx.props = self.merge(fx, cx.mode, out, from, cx.props.clone(), false)?;
                }
                for p in all {
                    if always_valid(&o[&p]) {
                        continue;
                    }
                    let n = self.child(node, &["properties", &p]);
                    let (ops, _) = self.subschema(fx, &n, cx.mode)?;
                    out.push(Op::Prop(p, Sub { ops, mode: cx.mode }));
                }
            }
            "additionalProperties" => {
                cx.props = PSt::Static(Static::True);
                if always_valid(v) {
                    return Ok(());
                }
                if s.get("patternProperties").is_some() {
                    return Err("gap(0202): patternProperties".into());
                }
                let props: Vec<String> = s
                    .get("properties")
                    .and_then(Value::as_object)
                    .map(|o| {
                        js_keys(o)
                            .into_iter()
                            .filter(|k| k != "__proto__")
                            .collect()
                    })
                    .unwrap_or_default();
                let sub = if *v == Value::Bool(false) {
                    None
                } else {
                    let n = self.child(node, &["additionalProperties"]);
                    let (ops, _) = self.subschema(fx, &n, cx.mode)?;
                    Some(Sub { ops, mode: cx.mode })
                };
                out.push(Op::Additional { props, sub });
            }
            "propertyNames" => {
                if always_valid(v) {
                    return Ok(());
                }
                let n = self.child(node, &["propertyNames"]);
                let (ops, _) = self.subschema(fx, &n, cx.mode)?;
                out.push(Op::PropertyNames(Sub { ops, mode: cx.mode }));
            }
            "unevaluatedProperties" => {
                let mode = match &cx.props {
                    PSt::Name(n) => Some(Unev::Name(*n)),
                    PSt::Static(Static::True) => None,
                    PSt::Undef => Some(Unev::All),
                    PSt::Static(Static::Obj(k)) => Some(Unev::Static(k.borrow().clone())),
                };
                if let Some(mode) = mode {
                    let always = always_valid(v);
                    let sub = if *v == Value::Bool(false) || always {
                        None
                    } else {
                        let n = self.child(node, &["unevaluatedProperties"]);
                        let (ops, _) = self.subschema(fx, &n, cx.mode)?;
                        Some(Sub { ops, mode: cx.mode })
                    };
                    out.push(Op::Unevaluated { mode, sub, always });
                }
                cx.props = PSt::Static(Static::True);
            }
            "items" => {
                if s.get("prefixItems").is_some() {
                    return Err("gap(0202): prefixItems".into());
                }
                if always_valid(v) {
                    return Ok(());
                }
                let n = self.child(node, &["items"]);
                let (ops, _) = self.subschema(fx, &n, cx.mode)?;
                out.push(Op::Items(Sub { ops, mode: cx.mode }));
            }
            "uniqueItems" => {
                if *v == Value::Bool(true) {
                    let types = match s.get("items") {
                        Some(i @ Value::Object(_)) => types_of(i),
                        _ => Vec::new(),
                    };
                    out.push(Op::Unique(types));
                }
            }
            "allOf" => {
                let items = v.as_array().cloned().unwrap_or_default();
                for (i, item) in items.iter().enumerate() {
                    if always_valid(item) {
                        continue;
                    }
                    let n = self.child(node, &["allOf", &i.to_string()]);
                    let (ops, props) = self.subschema(fx, &n, cx.mode)?;
                    out.push(Op::Sub(Sub { ops, mode: cx.mode }));
                    self.merge_evaluated(fx, cx, out, props, false)?;
                }
            }
            "oneOf" => {
                let items = v.as_array().cloned().unwrap_or_default();
                let mut branches = Vec::new();
                for (i, item) in items.iter().enumerate() {
                    let mut on_pass = Vec::new();
                    let sub = if always_valid(item) {
                        None
                    } else {
                        let n = self.child(node, &["oneOf", &i.to_string()]);
                        let (ops, props) = self.subschema(fx, &n, cx.mode)?;
                        self.merge_evaluated(fx, cx, &mut on_pass, props, true)?;
                        Some(Sub { ops, mode: cx.mode })
                    };
                    branches.push(Branch { sub, on_pass });
                }
                out.push(Op::OneOf(branches));
            }
            "if" => {
                let has = |k: &str| s.get(k).is_some_and(|x| !always_valid(x));
                let (has_then, has_else) = (has("then"), has("else"));
                if !has_then && !has_else {
                    return Ok(());
                }
                let n = self.child(node, &["if"]);
                let cond_mode = Mode {
                    all_errors: false,
                    create_errors: false,
                };
                let (ops, props) = self.subschema(fx, &n, cond_mode)?;
                let mut merges = Vec::new();
                self.merge_evaluated(fx, cx, &mut merges, props, false)?;
                let cond = Sub {
                    ops,
                    mode: cond_mode,
                };
                let clause =
                    |me: &mut Ajv, fx: &mut Fx, cx: &mut Cx, k: &str| -> R<(Sub, Vec<Op>)> {
                        let n = me.child(node, &[k]);
                        let (ops, props) = me.subschema(fx, &n, cx.mode)?;
                        let mut merges = Vec::new();
                        if !matches!(cx.props, PSt::Static(Static::True)) {
                            me.merge_evaluated(fx, cx, &mut merges, props, true)?;
                        }
                        Ok((Sub { ops, mode: cx.mode }, merges))
                    };
                let then = if has_then {
                    Some(clause(self, fx, cx, "then")?)
                } else {
                    None
                };
                let els = if has_else {
                    Some(clause(self, fx, cx, "else")?)
                } else {
                    None
                };
                out.push(Op::If {
                    cond,
                    merges,
                    then,
                    els,
                });
            }
            other => return Err(format!("gap(0202): the keyword {other} is not ported")),
        }
        Ok(())
    }

    /// The `$ref` keyword.
    fn reference(&mut self, fx: &mut Fx, cx: &mut Cx, reference: &str, out: &mut Vec<Op>) -> R<()> {
        if (reference == "#" || reference == "#/") && fx.base == self.envs[fx.root].base {
            return Err("gap(0202): a reference to the root".into());
        }
        let target = self
            .resolve_ref(fx.root, &fx.base.clone(), reference)?
            .ok_or_else(|| format!("can't resolve reference {reference} from id {}", fx.base))?;
        match target {
            Target::Inline(n) => {
                let (ops, props) = self.subschema(fx, &n, cx.mode)?;
                out.push(Op::Sub(Sub { ops, mode: cx.mode }));
                self.merge_evaluated(fx, cx, out, props, false)?;
            }
            Target::Env(env) => {
                let mut on_success = Vec::new();
                if !matches!(cx.props, PSt::Static(Static::True)) {
                    let known = self.envs[env]
                        .validate
                        .and_then(|f| self.funcs[f].props.clone());
                    match known {
                        Some(Some(s)) => {
                            cx.props = self.merge(
                                fx,
                                cx.mode,
                                &mut on_success,
                                PSt::Static(s),
                                cx.props.clone(),
                                false,
                            )?;
                        }
                        Some(None) => {}
                        None => {
                            let n = fx.names;
                            fx.names += 1;
                            if !cx.mode.all_errors {
                                return Err("gap(0202): evaluated properties tracked at run time in a schema ajv checks without allErrors".into());
                            }
                            on_success.push(Op::Load(n, env));
                            cx.props = self.merge(
                                fx,
                                cx.mode,
                                &mut on_success,
                                PSt::Name(n),
                                cx.props.clone(),
                                true,
                            )?;
                        }
                    }
                }
                out.push(Op::Call { env, on_success });
            }
        }
        Ok(())
    }

    /// `resolveRef`.
    fn resolve_ref(&mut self, root: usize, base: &str, reference: &str) -> R<Option<Target>> {
        let full = resolve_url(base, reference);
        if let Some(t) = self.envs[root].refs.get(&full) {
            return Ok(Some(t.clone()));
        }
        let found = match self.roots.get(&normalize_id(&full)) {
            Some(&env) if !full.contains('#') => Some(env),
            _ => self.resolve_schema(root, &full)?,
        };
        let Some(env) = found else { return Ok(None) };
        let schema = self.value(&self.envs[env].schema.clone()).clone();
        let target = if !has_ref(&schema) {
            Target::Inline(self.envs[env].schema.clone())
        } else if self.envs[env].validate.is_some() {
            Target::Env(env)
        } else {
            Target::Env(self.compile_schema(env)?)
        };
        self.envs[root].refs.insert(full, target.clone());
        Ok(Some(target))
    }

    /// `resolveSchema`.
    fn resolve_schema(&mut self, root: usize, full: &str) -> R<Option<usize>> {
        let (path, fragment) = match full.split_once('#') {
            Some((p, f)) => (p.to_string(), Some(f.to_string())),
            None => (full.to_string(), None),
        };
        let root_schema = self.value(&self.envs[root].schema.clone()).clone();
        let non_empty = root_schema.as_object().is_some_and(|o| !o.is_empty());
        if non_empty && path == self.envs[root].base {
            return self.json_pointer(fragment.as_deref().unwrap_or(""), root);
        }
        let Some(&env) = self.roots.get(&path) else {
            return Ok(None);
        };
        if !self.value(&self.envs[env].schema.clone()).is_object() {
            return Ok(None);
        }
        if self.envs[env].validate.is_none() {
            self.compile_schema(env)?;
        }
        if fragment.as_deref().unwrap_or("").is_empty() {
            let schema = self.envs[env].schema.clone();
            let base = self.envs[root].base.clone();
            let id = self
                .value(&schema)
                .get("$id")
                .and_then(Value::as_str)
                .map(|i| resolve_url(&base, i))
                .unwrap_or(base);
            return Ok(Some(self.new_env(schema, root, id)));
        }
        self.json_pointer(fragment.as_deref().unwrap_or(""), env)
    }

    /// `getJsonPointer`.
    fn json_pointer(&mut self, fragment: &str, env: usize) -> R<Option<usize>> {
        let Some(rest) = fragment.strip_prefix('/') else {
            return Ok(None);
        };
        let mut node = self.envs[env].schema.clone();
        let mut base = self.envs[env].base.clone();
        let root = self.envs[env].root;
        for part in rest.split('/') {
            let v = self.value(&node);
            if v.is_boolean() {
                return Ok(None);
            }
            let key = unescape_fragment(part);
            let child = match v {
                Value::Object(o) => o.get(&key),
                Value::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i)),
                _ => None,
            };
            let Some(child) = child else { return Ok(None) };
            if let Some(id) = child.get("$id").and_then(Value::as_str)
                && !matches!(
                    part,
                    "properties" | "patternProperties" | "enum" | "dependencies" | "definitions"
                )
            {
                base = resolve_url(&base, id);
            }
            node = self.child(&node, &[&key]);
        }
        let v = self.value(&node).clone();
        let mut found = None;
        if let Some(r) = v.get("$ref").and_then(Value::as_str)
            && !has_rules_but_ref(&v)
        {
            let full = resolve_url(&base, r);
            found = self.resolve_schema(root, &full)?;
        }
        let found = match found {
            Some(e) => e,
            None => self.new_env(node, root, base),
        };
        let r = self.envs[found].root;
        Ok((self.envs[found].schema != self.envs[r].schema).then_some(found))
    }

    // -----------------------------------------------------------------------------------------------------------------
    // Validating

    /// Validates a document against a schema under the folder: ajv's errors, in its order.
    pub fn validate(&mut self, name: &str, data: &Data) -> R<Vec<SchemaError>> {
        let func = self.function_of(name)?;
        let mut run = Run {
            ajv: self,
            errors: Vec::new(),
        };
        run.call(func, data, "")?;
        Ok(run.errors.into_iter().flatten().collect())
    }
}

fn static_kw(kw: &str) -> &'static str {
    match kw {
        "maximum" => "maximum",
        "minimum" => "minimum",
        "exclusiveMaximum" => "exclusiveMaximum",
        "exclusiveMinimum" => "exclusiveMinimum",
        "maxLength" => "maxLength",
        "minLength" => "minLength",
        "maxItems" => "maxItems",
        "minItems" => "minItems",
        "maxProperties" => "maxProperties",
        _ => "minProperties",
    }
}

/// A schema value as a JavaScript value.
pub fn to_data(v: &Value) -> Data {
    match v {
        Value::Null => Data::Null,
        Value::Bool(b) => Data::Bool(*b),
        Value::Number(n) => Data::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Data::Str(s.encode_utf16().collect()),
        Value::Array(a) => Data::Seq(a.iter().map(to_data).collect()),
        Value::Object(o) => Data::Map(
            o.iter()
                .map(|(k, v)| (k.encode_utf16().collect(), to_data(v)))
                .collect(),
        ),
    }
}

/// The entries of an object in `for…in` order.
fn entries(m: &[(Vec<u16>, Data)]) -> Vec<&(Vec<u16>, Data)> {
    let key = |k: &Vec<u16>| String::from_utf16_lossy(k);
    let mut index: Vec<(u64, &(Vec<u16>, Data))> = m
        .iter()
        .filter(|(k, _)| sherpa_js::is_index(&key(k)))
        .map(|e| (key(&e.0).parse().unwrap_or(0), e))
        .collect();
    index.sort_by_key(|(i, _)| *i);
    let mut out: Vec<&(Vec<u16>, Data)> = index.into_iter().map(|(_, e)| e).collect();
    out.extend(m.iter().filter(|(k, _)| !sherpa_js::is_index(&key(k))));
    out
}

fn text(k: &[u16]) -> R<String> {
    String::from_utf16(k).map_err(|_| "gap(0202): a string cut inside a surrogate pair".to_string())
}

fn escape(k: &str) -> String {
    k.replace('~', "~0").replace('/', "~1")
}

fn is_type(t: &str, d: &Data) -> bool {
    match (t, d) {
        ("null", Data::Null) => true,
        ("boolean", Data::Bool(_)) => true,
        ("string", Data::Str(_)) => true,
        ("number", Data::Num(n)) => n.is_finite(),
        ("integer", Data::Num(n)) => n.is_finite() && n.fract() == 0.0,
        ("array", Data::Seq(_)) => true,
        ("object", Data::Map(_)) => true,
        _ => false,
    }
}

/// JavaScript's `===` between two values that are not both objects.
fn strict_eq(a: &Data, b: &Data) -> bool {
    match (a, b) {
        (Data::Null, Data::Null) => true,
        (Data::Bool(x), Data::Bool(y)) => x == y,
        (Data::Num(x), Data::Num(y)) => x == y,
        (Data::Str(x), Data::Str(y)) => x == y,
        _ => false,
    }
}

fn own<'a>(m: &'a [(Vec<u16>, Data)], key: &str) -> Option<&'a Data> {
    let k: Vec<u16> = key.encode_utf16().collect();
    m.iter().find(|(x, _)| *x == k).map(|(_, v)| v)
}

/// fast-deep-equal 3, as ajv's `equal`.
fn deep_equal(a: &Data, b: &Data) -> R<bool> {
    let object = |d: &Data| matches!(d, Data::Seq(_) | Data::Map(_));
    if !(object(a) && object(b)) {
        return Ok(match (a, b) {
            (Data::Num(x), Data::Num(y)) if x.is_nan() && y.is_nan() => true,
            _ => strict_eq(a, b),
        });
    }
    // `a.constructor !== b.constructor`: Array or Object, unless an object owns the key.
    let ctor = |d: &Data| match d {
        Data::Map(m) => own(m, "constructor")
            .map(|v| Some(v.clone()))
            .unwrap_or(None),
        _ => None,
    };
    match (ctor(a), ctor(b)) {
        (None, None) => {
            if matches!(a, Data::Seq(_)) != matches!(b, Data::Seq(_)) {
                return Ok(false);
            }
        }
        (Some(x), Some(y)) => {
            if object(&x) || object(&y) || !strict_eq(&x, &y) {
                return Ok(false);
            }
        }
        _ => return Ok(false),
    }
    match (a, b) {
        (Data::Seq(x), Data::Seq(y)) => {
            if x.len() != y.len() {
                return Ok(false);
            }
            for i in (0..x.len()).rev() {
                if !deep_equal(&x[i], &y[i])? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (Data::Map(x), Data::Map(y)) => {
            if own(x, "valueOf").is_some() || own(x, "toString").is_some() {
                return Err("gap(0202): an object that owns valueOf or toString, compared".into());
            }
            let keys = entries(x);
            if keys.len() != y.len() {
                return Ok(false);
            }
            for (k, _) in keys.iter().rev() {
                if !y.iter().any(|(q, _)| q == k) {
                    return Ok(false);
                }
            }
            for (k, v) in keys.iter().rev() {
                let other = &y.iter().find(|(q, _)| q == k).expect("checked").1;
                if !deep_equal(v, other)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// `ucs2length`: code points, a lone surrogate counting as one.
fn ucs2length(s: &[u16]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < s.len() {
        n += 1;
        let c = s[i];
        i += 1;
        if (0xd800..=0xdbff).contains(&c) && i < s.len() && (s[i] & 0xfc00) == 0xdc00 {
            i += 1;
        }
    }
    n
}

/// The key a value has as a property of an object (`String(item)`).
fn item_key(d: &Data) -> R<String> {
    Ok(match d {
        Data::Null => "null".into(),
        Data::Bool(b) => b.to_string(),
        Data::Num(n) => sherpa_js::js_number(*n),
        Data::Str(s) => text(s)?,
        _ => "[object Object]".into(),
    })
}

struct Run<'a> {
    ajv: &'a Ajv,
    errors: Vec<Option<SchemaError>>,
}

impl Run<'_> {
    fn push(&mut self, mode: Mode, keyword: &'static str, path: &str, params: Params) {
        self.errors.push(mode.create_errors.then(|| SchemaError {
            keyword,
            instance_path: path.to_string(),
            params,
        }));
    }

    /// A call of a compiled function: `resetEvaluated`, the code, `assignEvaluated`.
    fn call(&mut self, func: usize, data: &Data, path: &str) -> R<bool> {
        let f = &self.ajv.funcs[func];
        if f.props.is_none() {
            *f.slot.borrow_mut() = Rv::Undef;
        }
        let before = self.errors.len();
        let mut frame = vec![Rv::Undef; f.names];
        let mode = Mode {
            all_errors: true,
            create_errors: true,
        };
        let ops = &self.ajv.funcs[func].ops;
        self.ops(ops, &mut frame, data, path, mode)?;
        let f = &self.ajv.funcs[func];
        if let Some(n) = f.last {
            *f.slot.borrow_mut() = frame[n].clone();
        }
        Ok(self.errors.len() == before)
    }

    fn sub(&mut self, sub: &Sub, frame: &mut Vec<Rv>, data: &Data, path: &str) -> R<bool> {
        let before = self.errors.len();
        self.ops(&sub.ops, frame, data, path, sub.mode)?;
        Ok(self.errors.len() == before)
    }

    fn ops(
        &mut self,
        ops: &[Op],
        frame: &mut Vec<Rv>,
        data: &Data,
        path: &str,
        mode: Mode,
    ) -> R<()> {
        for op in ops {
            self.op(op, frame, data, path, mode)?;
        }
        Ok(())
    }

    fn op(&mut self, op: &Op, frame: &mut Vec<Rv>, data: &Data, path: &str, mode: Mode) -> R<()> {
        match op {
            Op::Type { types, raw } => {
                if !types.iter().any(|t| is_type(t, data)) {
                    self.push(mode, "type", path, Params::Type(raw.clone()));
                }
            }
            Op::IfType { ty, body, else_raw } => {
                if is_type(ty, data) {
                    self.ops(body, frame, data, path, mode)?;
                } else if let Some(raw) = else_raw {
                    self.push(mode, "type", path, Params::Type(raw.clone()));
                }
            }
            Op::False => self.push(mode, "false schema", path, Params::None),
            Op::Const(value, object) => {
                let ok = if *object {
                    deep_equal(data, value)?
                } else {
                    strict_eq(value, data)
                };
                if !ok {
                    self.push(mode, "const", path, Params::Allowed(from_data(value)));
                }
            }
            Op::Enum(values, deep) => {
                let mut ok = false;
                for (v, object) in values {
                    if if *deep || *object {
                        deep_equal(data, v)?
                    } else {
                        strict_eq(data, v)
                    } {
                        ok = true;
                        break;
                    }
                }
                if !ok {
                    let all = Value::Array(values.iter().map(|(v, _)| from_data(v)).collect());
                    self.push(mode, "enum", path, Params::Allowed(all));
                }
            }
            Op::Limit(kw, limit, raw) => {
                let Data::Num(x) = data else { return Ok(()) };
                let fail = x.is_nan()
                    || match *kw {
                        "maximum" => x > limit,
                        "minimum" => x < limit,
                        "exclusiveMaximum" => x >= limit,
                        _ => x <= limit,
                    };
                if fail {
                    self.push(mode, kw, path, Params::Limit(raw.clone()));
                }
            }
            Op::Length(kw, limit, raw) => {
                let Data::Str(s) = data else { return Ok(()) };
                let n = ucs2length(s) as f64;
                let fail = if *kw == "maxLength" {
                    n > *limit
                } else {
                    n < *limit
                };
                if fail {
                    self.push(mode, kw, path, Params::Limit(raw.clone()));
                }
            }
            Op::Pattern(re, source) => {
                let Data::Str(s) = data else { return Ok(()) };
                let s = text(s)?;
                let found = re.is_match(&s).map_err(|_| {
                    "gap(0202): a pattern the regular expression engine gave up on".to_string()
                })?;
                if !found {
                    self.push(mode, "pattern", path, Params::Pattern(source.clone()));
                }
            }
            Op::ItemsLimit(kw, limit, raw) => {
                let Data::Seq(a) = data else { return Ok(()) };
                let n = a.len() as f64;
                if if *kw == "maxItems" {
                    n > *limit
                } else {
                    n < *limit
                } {
                    self.push(mode, kw, path, Params::Limit(raw.clone()));
                }
            }
            Op::PropsLimit(kw, limit, raw) => {
                let Data::Map(m) = data else { return Ok(()) };
                let n = m.len() as f64;
                if if *kw == "maxProperties" {
                    n > *limit
                } else {
                    n < *limit
                } {
                    self.push(mode, kw, path, Params::Limit(raw.clone()));
                }
            }
            Op::Items(sub) => {
                let Data::Seq(a) = data else { return Ok(()) };
                for (i, item) in a.iter().enumerate() {
                    self.sub(sub, frame, item, &format!("{path}/{i}"))?;
                }
            }
            Op::Unique(types) => {
                let Data::Seq(a) = data else { return Ok(()) };
                if a.len() <= 1 {
                    return Ok(());
                }
                let simple =
                    !types.is_empty() && !types.iter().any(|t| t == "object" || t == "array");
                if simple {
                    let mut seen: HashMap<String, usize> = HashMap::new();
                    for i in (0..a.len()).rev() {
                        let item = &a[i];
                        if !types.iter().any(|t| is_type(t, item)) {
                            continue;
                        }
                        let mut key = item_key(item)?;
                        if types.len() > 1 && matches!(item, Data::Str(_)) {
                            key.push('_');
                        }
                        if key == "__proto__" {
                            continue;
                        }
                        if let Some(&j) = seen.get(&key) {
                            self.push(mode, "uniqueItems", path, Params::Unique(i, j));
                            break;
                        }
                        seen.insert(key, i);
                    }
                } else {
                    'outer: for i in (0..a.len()).rev() {
                        for j in (0..i).rev() {
                            if deep_equal(&a[i], &a[j])? {
                                self.push(mode, "uniqueItems", path, Params::Unique(i, j));
                                break 'outer;
                            }
                        }
                    }
                }
            }
            Op::Required(list) => {
                let Data::Map(m) = data else { return Ok(()) };
                for p in list {
                    if own(m, p).is_none() {
                        self.push(mode, "required", path, Params::Missing(p.clone()));
                    }
                }
            }
            Op::Prop(name, sub) => {
                let Data::Map(m) = data else { return Ok(()) };
                if let Some(v) = own(m, name) {
                    self.sub(sub, frame, v, &format!("{path}/{}", escape(name)))?;
                }
            }
            Op::Additional { props, sub } => {
                let Data::Map(m) = data else { return Ok(()) };
                for (k, v) in entries(m) {
                    let k = text(k)?;
                    if props.contains(&k) {
                        continue;
                    }
                    match sub {
                        None => {
                            self.push(mode, "additionalProperties", path, Params::Additional(k))
                        }
                        Some(sub) => {
                            self.sub(sub, frame, v, &format!("{path}/{}", escape(&k)))?;
                        }
                    }
                }
            }
            Op::PropertyNames(sub) => {
                let Data::Map(m) = data else { return Ok(()) };
                for (k, _) in entries(m) {
                    let key = Data::Str(k.clone());
                    if !self.sub(sub, frame, &key, path)? {
                        let k = text(k)?;
                        self.push(mode, "propertyNames", path, Params::PropertyName(k));
                    }
                }
            }
            Op::Unevaluated {
                mode: u,
                sub,
                always,
            } => {
                let Data::Map(m) = data else { return Ok(()) };
                let dynamic = match u {
                    Unev::Name(n) => Some(frame[*n].clone()),
                    _ => None,
                };
                if matches!(dynamic, Some(Rv::True)) {
                    return Ok(());
                }
                for (k, v) in entries(m) {
                    let k = text(k)?;
                    let unevaluated = match (u, &dynamic) {
                        (Unev::All, _) => true,
                        (Unev::Static(keys), _) => !keys.contains(&k),
                        (Unev::Name(_), Some(Rv::Obj(keys))) => {
                            !(keys.borrow().contains(&k) || PROTO.contains(&k.as_str()))
                        }
                        _ => true,
                    };
                    if !unevaluated {
                        continue;
                    }
                    match sub {
                        None if !*always => {
                            self.push(mode, "unevaluatedProperties", path, Params::Unevaluated(k))
                        }
                        None => {}
                        Some(sub) => {
                            self.sub(sub, frame, v, &format!("{path}/{}", escape(&k)))?;
                        }
                    }
                }
            }
            Op::OneOf(branches) => {
                let before = self.errors.len();
                let mut valid = false;
                for (i, b) in branches.iter().enumerate() {
                    let ok = match &b.sub {
                        None => true,
                        Some(s) => self.sub(s, frame, data, path)?,
                    };
                    // Each branch's code sits in the `else` of the one before: a second passing branch ends the loop.
                    if i > 0 && ok && valid {
                        valid = false;
                        break;
                    } else if ok {
                        valid = true;
                        self.ops(&b.on_pass, frame, data, path, mode)?;
                    }
                }
                if valid {
                    self.errors.truncate(before);
                } else {
                    self.push(mode, "oneOf", path, Params::None);
                }
            }
            Op::Sub(sub) => {
                self.sub(sub, frame, data, path)?;
            }
            Op::If {
                cond,
                merges,
                then,
                els,
            } => {
                let before = self.errors.len();
                let passed = self.sub(cond, frame, data, path)?;
                self.ops(merges, frame, data, path, mode)?;
                self.errors.truncate(before);
                let clause = if passed { then } else { els };
                if let Some((sub, merges)) = clause {
                    let ok = self.sub(sub, frame, data, path)?;
                    if ok {
                        self.ops(merges, frame, data, path, mode)?;
                    } else {
                        self.push(mode, "if", path, Params::None);
                    }
                }
            }
            Op::Call { env, on_success } => {
                let func = self.ajv.envs[*env]
                    .validate
                    .ok_or_else(|| "a schema called before it compiled".to_string())?;
                if self.call(func, data, path)? {
                    self.ops(on_success, frame, data, path, mode)?;
                }
            }
            Op::MergeNames(from, to) => {
                let f = frame[*from].clone();
                if !matches!(frame[*to], Rv::True) && !matches!(f, Rv::Undef) {
                    match f {
                        Rv::True => frame[*to] = Rv::True,
                        Rv::Obj(fk) => {
                            let keys = object_of(&mut frame[*to]);
                            let add: Vec<String> = fk.borrow().clone();
                            let mut k = keys.borrow_mut();
                            for x in add {
                                if !k.contains(&x) {
                                    k.push(x);
                                }
                            }
                        }
                        Rv::Undef => {}
                    }
                }
            }
            Op::MergeToName(from, to) => {
                if !matches!(frame[*to], Rv::True) {
                    match from {
                        Snap::True => frame[*to] = Rv::True,
                        Snap::Keys(add) => {
                            let keys = object_of(&mut frame[*to]);
                            let mut k = keys.borrow_mut();
                            for x in add {
                                if !k.contains(x) {
                                    k.push(x.clone());
                                }
                            }
                        }
                    }
                }
            }
            Op::Assign(n, value) => {
                frame[*n] = match value {
                    Snap::True => Rv::True,
                    Snap::Keys(k) => Rv::Obj(Rc::new(RefCell::new(k.clone()))),
                };
            }
            Op::Load(n, env) => {
                let func = self.ajv.envs[*env].validate.expect("compiled");
                let f = &self.ajv.funcs[func];
                frame[*n] = match &f.props {
                    Some(None) => Rv::Undef,
                    Some(Some(Static::True)) => Rv::True,
                    Some(Some(Static::Obj(k))) => Rv::Obj(k.clone()),
                    None => f.slot.borrow().clone(),
                };
            }
        }
        Ok(())
    }
}

/// `to = to || {}`: the object a variable holds, made when it holds none.
fn object_of(v: &mut Rv) -> Keys {
    if let Rv::Obj(k) = v {
        return k.clone();
    }
    let k: Keys = Rc::new(RefCell::new(Vec::new()));
    *v = Rv::Obj(k.clone());
    k
}

fn from_data(d: &Data) -> Value {
    d.to_json()
}
