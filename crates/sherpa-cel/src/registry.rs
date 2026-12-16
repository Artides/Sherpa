//! `registry.js`: declarations of functions, operators, object types and variables, and how a call finds its overload.

use crate::builtins as b;
use crate::error::CelErr;
use crate::eval::Ev;
use crate::types::{Kind, Type, Types, split_by_comma};
use crate::value::Value;
use std::collections::HashMap;
use std::rc::Rc;

pub type FnH = fn(&Ev, &[Value]) -> Result<Value, CelErr>;
pub type BinH = fn(&Ev, &Value, &Value) -> Result<Value, CelErr>;
pub type UnH = fn(&Value) -> Result<Value, CelErr>;

#[derive(Clone)]
pub enum Handler {
    F(FnH),
    /// `type(X)`: the `Type` object named.
    TypeOf(Rc<str>),
}

#[derive(Clone, Copy)]
pub struct OpH {
    pub f: BinH,
    pub swap: bool,
    pub not: bool,
}

impl OpH {
    pub fn call(&self, ev: &Ev, a: &Value, b: &Value) -> Result<Value, CelErr> {
        let r = if self.swap {
            (self.f)(ev, b, a)?
        } else {
            (self.f)(ev, a, b)?
        };
        if self.not {
            return Ok(Value::Bool(!b::truthy(&r)));
        }
        Ok(r)
    }
}

pub struct FnDecl {
    pub receiver: Option<Type>,
    pub args: Vec<Type>,
    pub ret: Type,
    pub handler: Handler,
    pub placeholder: bool,
    pub key: String,
}

#[derive(Clone)]
pub enum OpKind {
    Bin(OpH),
    Un(UnH),
}

pub struct OpDecl {
    pub op: String,
    pub left: Type,
    pub right: Option<Type>,
    pub ret: Type,
    pub kind: OpKind,
    pub placeholder: bool,
}

/// An overload found for two operand types.
#[derive(Clone)]
pub struct Found {
    pub ret: Type,
    /// `None`: the strict equality cel-js falls back to for `dyn == x`.
    pub h: Option<OpH>,
    pub not: bool,
}

pub struct ObjType {
    pub fields: Option<Vec<(String, Type)>>,
}

#[derive(Clone)]
pub struct VarDecl {
    pub ty: Type,
    pub constant: Option<Value>,
}

pub struct Registry {
    pub types: Types,
    fns: Vec<FnDecl>,
    ops: Vec<OpDecl>,
    pub objects: HashMap<String, ObjType>,
    pub vars: HashMap<String, VarDecl>,
}

pub enum Match<'a> {
    Decl(&'a FnDecl),
    Templated(&'a FnDecl, Type),
}

impl Match<'_> {
    pub fn decl(&self) -> &FnDecl {
        match self {
            Match::Decl(d) | Match::Templated(d, _) => d,
        }
    }
    pub fn ret(&self) -> Type {
        match self {
            Match::Decl(d) => d.ret.clone(),
            Match::Templated(_, t) => t.clone(),
        }
    }
}

fn parse_signature(sig: &str) -> (Option<String>, String, Vec<String>, String) {
    let (head, ret) = sig.rsplit_once("):").expect("a signature");
    let (call, args) = head.split_once('(').expect("a signature");
    let (receiver, name) = match call.rsplit_once('.') {
        Some((r, n)) => (Some(r.to_string()), n.to_string()),
        None => (None, call.to_string()),
    };
    (receiver, name, split_by_comma(args), ret.trim().to_string())
}

pub const RELATIONAL: [&str; 7] = ["<", "<=", ">", ">=", "==", "!=", "in"];

impl Registry {
    pub fn function(&mut self, sig: &str, handler: Handler) {
        let (receiver, name, args, ret) = parse_signature(sig);
        let receiver = receiver.map(|r| self.types.get(&r).expect("a known receiver"));
        let args: Vec<Type> = args
            .iter()
            .map(|a| {
                if a == "ast" {
                    self.types.message("ast")
                } else {
                    self.types.get(a).expect("a known argument type")
                }
            })
            .collect();
        let ret = self.types.get(&ret).expect("a known return type");
        let placeholder = ret.has_placeholder()
            || receiver.as_ref().is_some_and(Type::has_placeholder)
            || args.iter().any(Type::has_placeholder);
        let key = format!(
            "{}:{}:{}",
            if receiver.is_some() { "rcall" } else { "call" },
            name,
            args.len()
        );
        self.fns.push(FnDecl {
            receiver,
            args,
            ret,
            handler,
            placeholder,
            key,
        });
    }

    fn f(&mut self, sig: &str, h: FnH) {
        self.function(sig, Handler::F(h));
    }

    fn unary(&mut self, op: &str, t: &str, h: UnH) {
        let ty = self.types.get(t).unwrap();
        self.ops.push(OpDecl {
            op: format!("{op}_"),
            left: ty.clone(),
            right: None,
            ret: ty,
            kind: OpKind::Un(h),
            placeholder: false,
        });
    }

    fn binary(&mut self, l: &str, op: &str, r: &str, f: BinH, ret: Option<&str>) {
        let ret = ret.map(String::from).unwrap_or_else(|| {
            if RELATIONAL.contains(&op) {
                "bool".into()
            } else {
                l.into()
            }
        });
        let mut left = self.types.get(l).unwrap();
        let mut right = self.types.get(r).unwrap();
        let ret = self.types.get(&ret).unwrap();
        if left.kind() == Kind::Dyn && left.value_opt().is_some() {
            right = self.types.wrapped(&right);
        } else if right.kind() == Kind::Dyn && right.value_opt().is_some() {
            left = self.types.wrapped(&left);
        }
        let placeholder = left.has_placeholder() || right.has_placeholder();
        let mk = |op: &str, left: &Type, right: &Type, swap: bool, not: bool| OpDecl {
            op: op.into(),
            left: left.clone(),
            right: Some(right.clone()),
            ret: ret.clone(),
            kind: OpKind::Bin(OpH { f, swap, not }),
            placeholder,
        };
        if op == "==" {
            self.ops.push(mk("!=", &left, &right, false, true));
            if left != right {
                self.ops.push(mk("==", &right, &left, true, false));
                self.ops.push(mk("!=", &right, &left, true, true));
            }
        }
        self.ops.push(mk(op, &left, &right, false, false));
    }

    pub fn register_type(&mut self, name: &str, fields: Option<Vec<(String, Type)>>) {
        self.types.message(name);
        self.objects.insert(name.into(), ObjType { fields });
        self.function(
            &format!("type({name}): type"),
            Handler::TypeOf(Rc::from(name)),
        );
    }

    pub fn constant(&mut self, name: &str, ty: &str, value: Option<Value>) {
        let ty = self.types.get(ty).unwrap();
        self.vars.insert(
            name.into(),
            VarDecl {
                ty,
                constant: value,
            },
        );
    }

    /// The registry every environment starts from (`functions.js`, `overloads.js`, `macros.js`).
    pub fn global() -> Registry {
        let mut r = Registry {
            types: Types::new(),
            fns: Vec::new(),
            ops: Vec::new(),
            objects: HashMap::new(),
            vars: HashMap::new(),
        };
        for n in ["uint", "type", "optional", "bytes"] {
            r.objects.insert(n.into(), ObjType { fields: None });
        }
        for (k, n) in [
            ("string", "string"),
            ("bool", "bool"),
            ("int", "int"),
            ("uint", "uint"),
            ("double", "double"),
            ("map", "map"),
            ("list", "list"),
            ("bytes", "bytes"),
            ("null_type", "null"),
            ("type", "type"),
        ] {
            r.constant(k, "type", Some(Value::Type(Rc::from(n))));
        }
        // functions.js
        r.f("dyn(dyn): dyn", b::identity);
        for n in [
            "string", "bool", "int", "uint", "double", "map", "list", "bytes", "null", "type",
        ] {
            r.function(&format!("type({n}): type"), Handler::TypeOf(Rc::from(n)));
        }
        r.f("bool(bool): bool", b::identity);
        r.f("bool(string): bool", b::bool_of_string);
        r.f("size(string): int", b::size_string);
        r.f("size(bytes): int", b::size_bytes);
        r.f("size(list): int", b::size_list);
        r.f("size(map): int", b::size_map);
        r.f("string.size(): int", b::size_string);
        r.f("bytes.size(): int", b::size_bytes);
        r.f("list.size(): int", b::size_list);
        r.f("map.size(): int", b::size_map);
        r.f("bytes(string): bytes", b::bytes_of_string);
        r.f("bytes(bytes): bytes", b::identity);
        r.f("double(double): double", b::identity);
        r.f("double(int): double", b::double_of_int);
        r.f("double(uint): double", b::double_of_int);
        r.f("double(string): double", b::double_of_string);
        r.f("int(int): int", b::identity);
        r.f("int(double): int", b::int_of_double);
        r.f("int(string): int", b::int_of_string);
        r.f("uint(uint): uint", b::identity);
        r.f("uint(int): uint", b::uint_of_int);
        r.f("uint(double): uint", b::uint_of_double);
        r.f("uint(string): uint", b::uint_of_string);
        r.f("string(string): string", b::identity);
        r.f("string(bool): string", b::string_of);
        r.f("string(int): string", b::string_of);
        r.f("string(uint): string", b::string_of);
        r.f("string(bytes): string", b::string_of_bytes);
        r.f("string(double): string", b::string_of_double);
        r.f("string.startsWith(string): bool", b::starts_with);
        r.f("string.endsWith(string): bool", b::ends_with);
        r.f("string.contains(string): bool", b::contains);
        r.f("string.lowerAscii(): string", b::lower);
        r.f("string.upperAscii(): string", b::upper);
        r.f("string.trim(): string", b::trim);
        r.f("string.indexOf(string): int", b::index_of);
        r.f("string.indexOf(string, int): int", b::index_of_from);
        r.f("string.lastIndexOf(string): int", b::last_index_of);
        r.f(
            "string.lastIndexOf(string, int): int",
            b::last_index_of_from,
        );
        r.f("string.substring(int): string", b::substring1);
        r.f("string.substring(int, int): string", b::substring2);
        r.f("string.matches(string): bool", b::matches_js);
        r.f("string.split(string): list<string>", b::split1);
        r.f("string.split(string, int): list<string>", b::split2);
        r.f("list<string>.join(): string", b::join0);
        r.f("list<string>.join(string): string", b::join1);
        r.f("bytes.json(): map", b::bytes_json);
        r.f("bytes.hex(): string", b::bytes_hex);
        r.f("bytes.string(): string", b::string_of_bytes);
        r.f("bytes.base64(): string", b::bytes_base64);
        r.f("bytes.at(int): int", b::bytes_at);
        r.register_type(crate::TS, None);
        r.register_type(crate::GPD, None);
        let mut protobuf = crate::value::Obj::default();
        protobuf.set("Duration".into(), Value::Type(Rc::from(crate::GPD)));
        protobuf.set("Timestamp".into(), Value::Type(Rc::from(crate::TS)));
        let mut google = crate::value::Obj::default();
        google.set("protobuf".into(), Value::Map(Rc::new(protobuf)));
        r.constant(
            "google",
            "map<string, map<string, type>>",
            Some(Value::Map(Rc::new(google))),
        );
        let ts = crate::TS;
        r.f(&format!("timestamp(string): {ts}"), b::timestamp_of_string);
        r.f(&format!("timestamp(int): {ts}"), b::timestamp_of_int);
        for (m, plain, zoned) in b::TS_GETTERS {
            r.f(&format!("{ts}.{m}(): int"), *plain);
            r.f(&format!("{ts}.{m}(string): int"), *zoned);
        }
        let gpd = crate::GPD;
        r.f(&format!("duration(string): {gpd}"), b::duration_of_string);
        r.f(&format!("{gpd}.getHours(): int"), b::dur_hours);
        r.f(&format!("{gpd}.getMinutes(): int"), b::dur_minutes);
        r.f(&format!("{gpd}.getSeconds(): int"), b::dur_seconds);
        r.f(&format!("{gpd}.getMilliseconds(): int"), b::dur_millis);
        // optional.js, with optional types off: `optional` is a variable with no value.
        r.register_type("OptionalNamespace", None);
        r.constant("optional", "OptionalNamespace", None);
        r.f("optional.hasValue(): bool", b::opt_has_value);
        r.f("optional<A>.value(): A", b::opt_value);
        r.f("OptionalNamespace.none(): optional<T>", b::opt_none);
        r.f("OptionalNamespace.of(A): optional<A>", b::opt_of);
        r.f("optional.or(ast): optional<dyn>", b::never);
        r.f("optional.orValue(ast): dyn", b::never);
        // overloads.js
        r.unary("!", "bool", b::not);
        r.unary("-", "int", b::neg_int);
        r.binary("dyn<int>", "==", "double", b::loose_eq, None);
        r.binary("dyn<int>", "==", "uint", b::loose_eq, None);
        r.binary("int", "*", "int", b::int_mul, None);
        r.binary("int", "+", "int", b::int_add, None);
        r.binary("int", "-", "int", b::int_sub, None);
        r.binary("int", "/", "int", b::int_div, None);
        r.binary("int", "%", "int", b::int_mod, None);
        r.unary("-", "double", b::neg_double);
        r.binary("double", "*", "double", b::dbl_mul, None);
        r.binary("double", "+", "double", b::dbl_add, None);
        r.binary("double", "-", "double", b::dbl_sub, None);
        r.binary("double", "/", "double", b::dbl_div, None);
        r.binary("string", "+", "string", b::str_add, None);
        r.binary("list<V>", "+", "list<V>", b::list_add, None);
        r.binary("bytes", "+", "bytes", b::bytes_add, None);
        r.binary(gpd, "+", gpd, b::dur_add, None);
        r.binary(gpd, "-", gpd, b::dur_sub, None);
        r.binary(gpd, "==", gpd, b::dur_eq, None);
        r.binary(ts, "==", ts, b::ts_eq, None);
        r.binary(ts, "-", ts, b::ts_sub_ts, Some(gpd));
        r.binary(ts, "-", gpd, b::ts_sub_dur, None);
        r.binary(ts, "+", gpd, b::ts_add_dur, None);
        r.binary(gpd, "+", ts, b::dur_add_ts, None);
        r.binary("V", "in", "list<V>", b::list_in, None);
        r.binary("K", "in", "map<K, V>", b::map_in, None);
        for t in ["type", "null", "bool", "string", "int", "double"] {
            r.binary(t, "==", t, b::strict_eq_h, None);
        }
        r.binary("bytes", "==", "bytes", b::bytes_eq, None);
        r.binary("list<V>", "==", "list<V>", b::list_eq, None);
        r.binary("map<K, V>", "==", "map<K, V>", b::map_eq, None);
        r.binary("uint", "==", "uint", b::loose_eq, None);
        r.binary("dyn<uint>", "==", "double", b::loose_eq, None);
        r.binary("uint", "+", "uint", b::uint_add, None);
        r.binary("uint", "-", "uint", b::uint_sub, None);
        r.binary("uint", "*", "uint", b::uint_mul, None);
        r.binary("uint", "/", "uint", b::uint_div, None);
        r.binary("uint", "%", "uint", b::uint_mod, None);
        for (l, rt) in [
            ("bool", "bool"),
            ("int", "int"),
            ("uint", "uint"),
            ("double", "double"),
            ("string", "string"),
            (ts, ts),
            (gpd, gpd),
            ("int", "uint"),
            ("int", "double"),
            ("double", "int"),
            ("double", "uint"),
            ("uint", "int"),
            ("uint", "double"),
        ] {
            r.binary(l, "<", rt, b::lt, None);
            r.binary(l, "<=", rt, b::le, None);
            r.binary(l, ">", rt, b::gt, None);
            r.binary(l, ">=", rt, b::ge, None);
        }
        // macros.js
        r.f("has(ast): bool", b::never);
        r.f("list.all(ast, ast): bool", b::never);
        r.f("list.exists(ast, ast): bool", b::never);
        r.f("list.exists_one(ast, ast): bool", b::never);
        r.f("list.map(ast, ast): list<dyn>", b::never);
        r.f("list.map(ast, ast, ast): list<dyn>", b::never);
        r.f("list.filter(ast, ast): list<dyn>", b::never);
        r.register_type("CelNamespace", None);
        r.constant(
            "cel",
            "CelNamespace",
            Some(Value::Namespace("CelNamespace")),
        );
        r.f("CelNamespace.bind(ast, dyn, ast): dyn", b::never);
        r
    }

    pub fn candidates(&self, receiver: bool, name: &str, argc: usize) -> Vec<&FnDecl> {
        let key = format!(
            "{}:{}:{}",
            if receiver { "rcall" } else { "call" },
            name,
            argc
        );
        self.fns.iter().filter(|d| d.key == key).collect()
    }

    /// `Candidates.returnType`.
    pub fn candidates_return(&self, list: &[&FnDecl]) -> Option<Type> {
        let mut rt: Option<Type> = None;
        for d in list {
            let cur = rt.clone().unwrap_or_else(|| d.ret.clone());
            rt = Some(
                self.types
                    .unify(&cur, &d.ret)
                    .unwrap_or_else(|| self.types.dyn_()),
            );
        }
        rt
    }

    pub fn find_function<'a>(
        &self,
        list: &[&'a FnDecl],
        args: &[Type],
        receiver: Option<&Type>,
    ) -> Option<Match<'a>> {
        for d in list {
            if let Some(m) = self.matches_function(d, args, receiver) {
                return Some(m);
            }
        }
        None
    }

    fn matches_function<'a>(
        &self,
        f: &'a FnDecl,
        args: &[Type],
        receiver: Option<&Type>,
    ) -> Option<Match<'a>> {
        if f.placeholder {
            let mut bind = HashMap::new();
            if let (Some(r), Some(fr)) = (receiver, &f.receiver)
                && self.match_placeholders(fr, r, &mut bind).is_none()
            {
                return None;
            }
            for (i, a) in args.iter().enumerate() {
                self.match_placeholders(&f.args[i], a, &mut bind)?;
            }
            return Some(Match::Templated(f, self.types.templated(&f.ret, &bind)));
        }
        if let (Some(r), Some(fr)) = (receiver, &f.receiver)
            && !self.types.matches(r, fr)
        {
            return None;
        }
        (args.len() == f.args.len()
            && f.args
                .iter()
                .zip(args)
                .all(|(t, a)| self.types.matches(t, a)))
        .then_some(Match::Decl(f))
    }

    fn match_placeholders(
        &self,
        declared: &Type,
        actual: &Type,
        bind: &mut HashMap<String, Type>,
    ) -> Option<Type> {
        if !declared.has_placeholder() {
            return self.types.matches(actual, declared).then(|| actual.clone());
        }
        let as_dyn = actual.kind() == Kind::Dyn;
        if !self.collect(declared, Some(actual), bind, as_dyn) {
            return None;
        }
        if as_dyn {
            return Some(actual.clone());
        }
        self.types
            .matches(actual, &self.types.templated(declared, bind))
            .then(|| actual.clone())
    }

    fn collect(
        &self,
        dec: &Type,
        act: Option<&Type>,
        bind: &mut HashMap<String, Type>,
        from_dyn: bool,
    ) -> bool {
        if !dec.has_placeholder() {
            return true;
        }
        let Some(act) = act else { return false };
        let as_dyn = from_dyn || act.kind() == Kind::Dyn;
        let mut act = act.unwrapped();
        match dec.kind() {
            Kind::Param => {
                let ty = if as_dyn { self.types.dyn_() } else { act };
                match bind.get(dec.name()) {
                    None => {
                        bind.insert(dec.name().into(), ty);
                        true
                    }
                    Some(e) => {
                        e.kind() == Kind::Dyn
                            || ty.kind() == Kind::Dyn
                            || self.types.matches_both(e, &ty)
                    }
                }
            }
            Kind::List | Kind::Optional => {
                if act.name() == "dyn" {
                    act = dec.clone();
                }
                if act.kind() != dec.kind() {
                    return false;
                }
                self.collect(dec.value(), act.value_opt(), bind, as_dyn)
            }
            Kind::Map => {
                if act.name() == "dyn" {
                    act = dec.clone();
                }
                if act.kind() != Kind::Map {
                    return false;
                }
                self.collect(dec.key(), act.0.key.as_ref(), bind, as_dyn)
                    && self.collect(dec.value(), act.value_opt(), bind, as_dyn)
            }
            _ => true,
        }
    }

    pub fn op_candidates(&self, op: &str) -> Vec<&OpDecl> {
        self.ops.iter().filter(|d| d.op == op).collect()
    }

    pub fn op_return(&self, op: &str) -> Option<Type> {
        let mut rt: Option<Type> = None;
        for d in self.op_candidates(op) {
            let cur = rt.clone().unwrap_or_else(|| d.ret.clone());
            rt = Some(
                self.types
                    .unify(&cur, &d.ret)
                    .unwrap_or_else(|| self.types.dyn_()),
            );
        }
        rt
    }

    pub fn find_unary(&self, op: &str, left: &Type) -> Option<(UnH, Type)> {
        self.op_candidates(op)
            .into_iter()
            .find(|d| &d.left == left)
            .and_then(|d| match d.kind {
                OpKind::Un(h) => Some((h, d.ret.clone())),
                _ => None,
            })
    }

    fn binary_overloads(&self, op: &str, l: &Type, r: &Type) -> Vec<Found> {
        let decls = self.op_candidates(op);
        let mut found = Vec::new();
        for d in &decls {
            let OpKind::Bin(h) = d.kind else { continue };
            let right = d.right.as_ref().unwrap();
            if &d.left == l && right == r {
                return vec![Found {
                    ret: d.ret.clone(),
                    h: Some(h),
                    not: false,
                }];
            }
            if let Some(f) = self.match_binary(d, h, l, r) {
                found.push(f);
            }
        }
        if found.is_empty() {
            let first = decls.first().map(|d| d.op.as_str());
            if (first == Some("==") || first == Some("!=")) && l.kind() == Kind::Dyn {
                return vec![Found {
                    ret: self.types.get("bool").unwrap(),
                    h: None,
                    not: first == Some("!="),
                }];
            }
        }
        found
    }

    fn match_binary(&self, d: &OpDecl, h: OpH, l: &Type, r: &Type) -> Option<Found> {
        let mut bind = HashMap::new();
        self.match_placeholders(&d.left, l, &mut bind)?;
        self.match_placeholders(d.right.as_ref().unwrap(), r, &mut bind)?;
        if (d.op == "==" || d.op == "!=")
            && d.left.kind() == Kind::Dyn
            && d.left.value_opt().is_some()
            && l.kind() != Kind::Dyn
            && r.kind() != Kind::Dyn
        {
            return None;
        }
        let ret = if d.placeholder {
            self.types.templated(&d.ret, &bind)
        } else {
            d.ret.clone()
        };
        Some(Found {
            ret,
            h: Some(h),
            not: false,
        })
    }

    /// `Candidates.findBinaryOverload`.
    pub fn find_binary(
        &self,
        op: &str,
        left: &Type,
        right: &Type,
    ) -> Result<Option<Found>, CelErr> {
        let (mut l, mut r) = (left.clone(), right.clone());
        if l.kind() == Kind::Dyn && l.value_opt().is_some() {
            r = self.types.wrapped(&r);
        } else if r.kind() == Kind::Dyn && r.value_opt().is_some() {
            l = self.types.wrapped(&l);
        }
        let mut found = self.binary_overloads(op, &l, &r);
        match found.len() {
            0 => Ok(None),
            1 => Ok(found.pop()),
            _ => Err(CelErr::js("Operator overload overlaps")),
        }
    }

    /// `Candidates.checkBinaryOverload`.
    pub fn check_binary(&self, op: &str, left: &Type, right: &Type) -> Option<Type> {
        let found = self.binary_overloads(op, left, right);
        let mut it = found.into_iter();
        let mut rt = it.next()?.ret;
        for f in it {
            rt = self
                .types
                .unify(&rt, &f.ret)
                .unwrap_or_else(|| self.types.dyn_());
        }
        Some(rt)
    }
}
