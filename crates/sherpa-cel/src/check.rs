//! `type-checker.js` and the `check` halves of `operators.js` and `macros.js`. What a node's check decides (its type, the
//! overload it calls when its operand types are known) is kept for evaluation.

use crate::ast::{CompKind, Node, Op};
use crate::error::CelErr;
use crate::registry::{Found, Handler, Match, Registry, UnH};
use crate::types::{Kind, Type};
use crate::value::Value;
use std::collections::HashMap;

#[derive(Clone)]
pub enum Static {
    Bin(Found),
    Un(UnH),
    Fn(Handler),
}

#[derive(Clone)]
pub struct Info {
    pub ty: Type,
    pub stat: Option<Static>,
    pub lstatic: Option<Type>,
    pub rstatic: Option<Type>,
    pub constant: Option<Value>,
    /// A comprehension's or a bind's variable type.
    pub iter: Option<Type>,
}

impl Info {
    fn of(ty: Type) -> Info {
        Info {
            ty,
            stat: None,
            lstatic: None,
            rstatic: None,
            constant: None,
            iter: None,
        }
    }
}

struct Frame {
    var: String,
    ty: Type,
    accu: Option<Type>,
}

pub struct Checker<'a> {
    pub reg: &'a Registry,
    pub info: HashMap<usize, Info>,
    frames: Vec<Frame>,
}

fn e(code: &'static str, msg: String) -> CelErr {
    CelErr::coded(code, msg)
}

impl<'a> Checker<'a> {
    pub fn new(reg: &'a Registry) -> Checker<'a> {
        Checker {
            reg,
            info: HashMap::new(),
            frames: Vec::new(),
        }
    }

    fn t(&self, name: &str) -> Type {
        self.reg.types.get(name).unwrap()
    }

    fn fmt(&self, t: &Type) -> String {
        self.reg.types.format(t)
    }

    /// `formatTypeList`: a bare placeholder formats as `undefined`, which `join` writes as nothing.
    fn fmt_in_list(&self, t: &Type) -> String {
        match self.fmt(t) {
            u if u == "undefined" => String::new(),
            other => other,
        }
    }

    pub fn debug_type(&self, v: &Value) -> Result<Type, CelErr> {
        self.reg.types.get(&v.type_name()).map_err(CelErr::js)
    }

    fn accu(&self) -> Type {
        self.frames
            .last()
            .and_then(|f| f.accu.clone())
            .unwrap_or_else(|| self.reg.types.dyn_())
    }

    pub fn check(&mut self, n: &Node) -> Result<Type, CelErr> {
        if let Some(i) = self.info.get(&n.id) {
            return Ok(i.ty.clone());
        }
        let info = self.check_node(n)?;
        let ty = info.ty.clone();
        self.info.insert(n.id, info);
        Ok(ty)
    }

    fn check_node(&mut self, n: &Node) -> Result<Info, CelErr> {
        let r = self.reg;
        Ok(match &n.op {
            Op::Value(v) => Info::of(self.debug_type(v)?),
            Op::Id(name) => {
                if let Some(f) = self.frames.iter().rev().find(|f| &f.var == name) {
                    return Ok(Info::of(f.ty.clone()));
                }
                let Some(var) = r.vars.get(name) else {
                    return Err(e("unknown_variable", format!("Unknown variable: {name}")));
                };
                match &var.constant {
                    Some(v) => Info {
                        constant: Some(v.clone()),
                        ..Info::of(self.debug_type(v)?)
                    },
                    None => Info::of(var.ty.clone()),
                }
            }
            Op::Field(left, name) => {
                let lt = self.check(left)?;
                Info::of(self.access(lt, &self.t("string"), Some(name.as_str()))?)
            }
            Op::Index(left, idx) => {
                let lt = self.check(left)?;
                let it = self.check(idx)?;
                let key = match &idx.op {
                    Op::Value(Value::Str(s)) => Some(s.to_string()),
                    _ => None,
                };
                Info::of(self.access(lt, &it, key.as_deref())?)
            }
            Op::Call(name, args) => {
                let cands = r.candidates(false, name, args.len());
                let mut types = Vec::new();
                for a in args {
                    types.push(self.check(a)?);
                }
                let Some(m) = r.find_function(&cands, &types, None) else {
                    let list: Vec<String> = types.iter().map(|t| self.fmt_in_list(t)).collect();
                    return Err(e(
                        "no_matching_overload",
                        format!(
                            "found no matching overload for '{name}({})'",
                            list.join(", ")
                        ),
                    ));
                };
                let direct = !types.iter().any(Type::has_dyn);
                Info {
                    stat: direct.then(|| Static::Fn(m.decl().handler.clone())),
                    ..Info::of(m.ret())
                }
            }
            Op::RCall(name, recv, args) => {
                let rt = self.check(recv)?;
                let cands = r.candidates(true, name, args.len());
                let mut types = Vec::new();
                for a in args {
                    types.push(self.check(a)?);
                }
                if rt.kind() == Kind::Dyn
                    && let Some(ret) = r.candidates_return(&cands)
                {
                    return Ok(Info::of(ret));
                }
                let Some(m) = r.find_function(&cands, &types, Some(&rt)) else {
                    let list: Vec<String> = types.iter().map(|t| self.fmt_in_list(t)).collect();
                    return Err(e(
                        "no_matching_overload",
                        format!(
                            "found no matching overload for '{}.{name}({})'",
                            rt.ty(),
                            list.join(", ")
                        ),
                    ));
                };
                let direct = !rt.has_placeholder() && !types.iter().any(Type::has_dyn);
                let ret = match &m {
                    Match::Decl(d) => d.ret.clone(),
                    Match::Templated(_, t) => t.clone(),
                };
                Info {
                    stat: direct.then(|| Static::Fn(m.decl().handler.clone())),
                    ..Info::of(ret)
                }
            }
            Op::List(items) => {
                if items.is_empty() {
                    return Ok(Info::of(self.t("list<T>")));
                }
                let mut vt = self.check(&items[0])?;
                for it in &items[1..] {
                    let t = self.check(it)?;
                    vt = r.types.unify(&vt, &t).unwrap_or_else(|| r.types.dyn_());
                }
                Info::of(r.types.list_of(&vt))
            }
            Op::Map(entries) => {
                if entries.is_empty() {
                    return Ok(Info::of(self.t("map<K, V>")));
                }
                let mut kt = self.check(&entries[0].0)?;
                let mut vt = self.check(&entries[0].1)?;
                for (k, v) in &entries[1..] {
                    let t = self.check(k)?;
                    kt = r.types.unify(&kt, &t).unwrap_or_else(|| r.types.dyn_());
                    let t = self.check(v)?;
                    vt = r.types.unify(&vt, &t).unwrap_or_else(|| r.types.dyn_());
                }
                Info::of(r.types.map_of(&kt, &vt))
            }
            Op::Not(a) | Op::Neg(a) => {
                let op = if matches!(n.op, Op::Not(_)) {
                    "!_"
                } else {
                    "-_"
                };
                let t = self.check(a)?;
                if t.kind() == Kind::Dyn {
                    return Ok(Info::of(r.op_return(op).unwrap_or_else(|| r.types.dyn_())));
                }
                let Some((h, ret)) = r.find_unary(op, &t) else {
                    return Err(e(
                        "no_such_overload",
                        format!("no such overload: {}{}", &op[..1], self.fmt(&t)),
                    ));
                };
                Info {
                    stat: Some(Static::Un(h)),
                    ..Info::of(ret)
                }
            }
            Op::Binary(op, a, b) => {
                let lt = self.check(a)?;
                let rt = self.check(b)?;
                let found = if lt.has_dyn() || rt.has_dyn() {
                    None
                } else {
                    r.find_binary(op.text(), &lt, &rt)?
                };
                if let Some(f) = found {
                    return Ok(Info {
                        stat: Some(Static::Bin(f.clone())),
                        ..Info::of(f.ret)
                    });
                }
                let ty = r.check_binary(op.text(), &lt, &rt);
                let lstatic = (!lt.has_dyn()).then(|| lt.clone());
                let rstatic = (!rt.has_dyn()).then(|| rt.clone());
                match ty {
                    Some(ty) => Info {
                        lstatic,
                        rstatic,
                        ..Info::of(ty)
                    },
                    None => {
                        return Err(e(
                            "no_such_overload",
                            format!(
                                "no such overload: {} {} {}",
                                self.fmt(&lt),
                                op.text(),
                                self.fmt(&rt)
                            ),
                        ));
                    }
                }
            }
            Op::And(a, b) | Op::Or(a, b) => {
                let lt = self.check(a)?;
                let rt = self.check(b)?;
                for t in [&lt, &rt] {
                    if !t.is_dyn_or_bool() {
                        return Err(e(
                            "invalid_logical_operand",
                            format!(
                                "Logical operator requires bool operands, got '{}'",
                                self.fmt(t)
                            ),
                        ));
                    }
                }
                Info::of(self.t("bool"))
            }
            Op::Ternary(c, a, b, label) => {
                let ct = self.check(c)?;
                if !ct.is_dyn_or_bool() {
                    return Err(e(
                        "invalid_condition_type",
                        format!(
                            "{}, got '{}'",
                            label.unwrap_or("Ternary condition must be bool"),
                            self.fmt(&ct)
                        ),
                    ));
                }
                let lt = self.check(a)?;
                let rt = self.check(b)?;
                match r.types.unify(&lt, &rt) {
                    Some(t) => Info::of(t),
                    None => {
                        return Err(e(
                            "incompatible_ternary_branches",
                            format!(
                                "Ternary branches must have the same type, got '{}' and '{}'",
                                self.fmt(&lt),
                                self.fmt(&rt)
                            ),
                        ));
                    }
                }
            }
            Op::Comp(c) => {
                let it = self.check(&c.iterable)?;
                let elem = match it.kind() {
                    Kind::Dyn => it.clone(),
                    Kind::List => it.value().clone(),
                    Kind::Map => it.key().clone(),
                    _ => {
                        return Err(e(
                            "invalid_comprehension_range",
                            format!(
                                "Expression of type '{}' cannot be range of a comprehension (must be list, map, or dynamic).",
                                self.fmt(&it)
                            ),
                        ));
                    }
                };
                let accu = self.check(&c.init)?;
                self.frames.push(Frame {
                    var: c.var.clone(),
                    ty: elem.clone(),
                    accu: Some(accu),
                });
                let step = self.check(&c.step);
                self.frames.pop();
                let step = step?;
                let ty = if matches!(
                    c.kind,
                    CompKind::All | CompKind::Exists | CompKind::ExistsOne
                ) {
                    self.t("bool")
                } else {
                    step
                };
                Info {
                    iter: Some(elem),
                    ..Info::of(ty)
                }
            }
            Op::AccuValue | Op::AccuInc => Info::of(self.accu()),
            Op::AccuPush(a) => {
                let lt = self.accu();
                let it = self.check(a)?;
                if lt.kind() == Kind::List && lt.value().kind() != Kind::Param {
                    return Ok(Info::of(lt));
                }
                Info::of(r.types.list_of(&it))
            }
            Op::Has(arg) => {
                let invalid = || e("invalid_macro_argument", "has() invalid argument".into());
                let Op::Field(..) = &arg.op else {
                    return Err(invalid());
                };
                let mut node: &Node = arg;
                while let Op::Field(left, _) = &node.op {
                    node = left;
                }
                if !matches!(node.op, Op::Id(_)) {
                    return Err(invalid());
                }
                self.check(node)?;
                Info::of(self.t("bool"))
            }
            Op::Bind(var, val, exp) => {
                let vt = self.check(val)?;
                self.frames.push(Frame {
                    var: var.clone(),
                    ty: vt.clone(),
                    accu: None,
                });
                let t = self.check(exp);
                self.frames.pop();
                Info {
                    iter: Some(vt),
                    ..Info::of(t?)
                }
            }
            Op::OptOr(recv, arg) => {
                let l = self.optional(recv, "optional.or(optional) receiver")?;
                let rt = self.optional(arg, "optional.or(optional) argument")?;
                match r.types.unify(&l, &rt) {
                    Some(t) => Info::of(t),
                    None => {
                        return Err(e(
                            "incompatible_argument_type",
                            format!(
                                "optional.or(optional) argument must be compatible type, got '{l}' and '{rt}'"
                            ),
                        ));
                    }
                }
            }
            Op::OptOrValue(recv, arg) => {
                let l = self
                    .optional(recv, "optional.orValue() receiver")?
                    .value()
                    .clone();
                let rt = self.check(arg)?;
                match r.types.unify(&l, &rt) {
                    Some(t) => Info::of(t),
                    None => {
                        return Err(e(
                            "incompatible_argument_type",
                            format!(
                                "optional.orValue(value) argument must be compatible type, got '{l}' and '{rt}'"
                            ),
                        ));
                    }
                }
            }
        })
    }

    fn optional(&mut self, n: &Node, what: &str) -> Result<Type, CelErr> {
        let t = self.check(n)?;
        match t.kind() {
            Kind::Optional => Ok(t),
            Kind::Dyn => Ok(self.t("optional")),
            _ => Err(e(
                "optional_expected",
                format!("{what} must be optional, got '{t}'"),
            )),
        }
    }

    /// `checkAccessOnType`.
    fn access(&self, left: Type, index: &Type, key: Option<&str>) -> Result<Type, CelErr> {
        if left.kind() == Kind::Optional {
            let inner = self.access(left.value().clone(), index, key)?;
            return Ok(self.reg.types.optional_of(&inner));
        }
        if left.name() == "dyn" {
            return Ok(left);
        }
        let index_name = index.ty();
        if left.kind() == Kind::List {
            if index_name == "int" || index_name == "dyn" {
                return Ok(left.value().clone());
            }
            return Err(e(
                "invalid_index_type",
                format!("List index must be int, got '{index_name}'"),
            ));
        }
        if left.kind() == Kind::Map {
            return Ok(left.value().clone());
        }
        if let Some(obj) = self.reg.objects.get(left.name()) {
            if !(index_name == "string" || index_name == "dyn") {
                return Err(e(
                    "invalid_index_type",
                    format!(
                        "Cannot index type '{}' with type '{index_name}'",
                        left.name()
                    ),
                ));
            }
            if let (Some(fields), Some(key)) = (&obj.fields, key) {
                if let Some((_, t)) = fields.iter().find(|(f, _)| f == key) {
                    return Ok(t.clone());
                }
                return Err(e("no_such_key", format!("No such key: {key}")));
            }
            return Ok(self.reg.types.dyn_());
        }
        Err(e(
            "cannot_index_type",
            format!("Cannot index type '{}'", self.fmt(&left)),
        ))
    }
}
