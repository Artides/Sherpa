//! `evaluator.js` and the `evaluate` halves of `operators.js` and `macros.js`, over a checked tree.

use crate::ast::{CompKind, Node, Op};
use crate::builtins::{strict_eq, truthy};
use crate::check::{Info, Static};
use crate::error::CelErr;
use crate::registry::{Found, Handler, Registry};
use crate::types::{Kind, Type};
use crate::value::{Message, Value, property_key};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type R = Result<Value, CelErr>;

struct Frame {
    var: String,
    value: Value,
    accu: Option<Value>,
}

pub struct Ev<'a> {
    pub reg: &'a Registry,
    info: &'a HashMap<usize, Info>,
    values: &'a HashMap<String, Value>,
    frames: RefCell<Vec<Frame>>,
    converted: RefCell<HashMap<String, Value>>,
    /// Variables whose value the port could not read as JavaScript does (0201): reading one is a known gap.
    pub uncertain: std::collections::HashSet<String>,
}

fn e(code: &'static str, msg: String) -> CelErr {
    CelErr::coded(code, msg)
}

/// `${key}` of a key; a timestamp's is a known gap of the port (0201).
fn key_of(v: &Value) -> Result<String, CelErr> {
    property_key(v).ok_or_else(|| CelErr::engine("gap(0201): a timestamp written as a map key"))
}

impl<'a> Ev<'a> {
    pub fn new(
        reg: &'a Registry,
        info: &'a HashMap<usize, Info>,
        values: &'a HashMap<String, Value>,
    ) -> Ev<'a> {
        Ev {
            reg,
            info,
            values,
            frames: RefCell::new(Vec::new()),
            converted: RefCell::new(HashMap::new()),
            uncertain: Default::default(),
        }
    }

    fn info(&self, n: &Node) -> &Info {
        &self.info[&n.id]
    }

    pub fn debug_type(&self, v: &Value) -> Result<Type, CelErr> {
        // An object that owns a `constructor` key: `v.constructor` is that key's value, which names no type.
        if let Value::Map(m) = v
            && m.has("constructor")
        {
            return Err(e("unsupported_type", "Unsupported type: object".into()));
        }
        self.reg.types.get(&v.type_name()).map_err(CelErr::js)
    }

    pub fn debug_type_deep(&self, v: &Value) -> Result<Type, CelErr> {
        let t = self.debug_type(v)?;
        match v {
            Value::List(items) => match items.first() {
                None => Ok(t),
                Some(f) => Ok(self.reg.types.list_of(&self.debug_type_deep(f)?)),
            },
            Value::Map(m) => match m.entries.first() {
                None => Ok(t),
                Some((k, x)) => Ok(self.reg.types.map_of(
                    &self.debug_type_deep(&Value::str(k))?,
                    &self.debug_type_deep(x)?,
                )),
            },
            _ => Ok(t),
        }
    }

    fn runtime_type(&self, v: &Value, checked: &Type) -> Result<Type, CelErr> {
        if !checked.has_dyn() {
            return Ok(checked.clone());
        }
        self.debug_type_deep(v)
    }

    /// `matchesValueType`.
    pub fn matches(&self, t: &Type, v: &Value) -> Result<bool, CelErr> {
        // An own `constructor` key: `null` passes the switch of `dyn`, anything else reaches `debugType`, which throws; a map
        // is told by its constructor, so it is not one.
        let own_ctor = match v {
            Value::Map(m) => m.get("constructor"),
            _ => None,
        };
        Ok(match t.name() {
            "string" => matches!(v, Value::Str(_)),
            "int" => matches!(v, Value::Int(_)),
            "double" => matches!(v, Value::Double(_)),
            "bool" => matches!(v, Value::Bool(_)),
            "null" => matches!(v, Value::Null),
            "bytes" => matches!(v, Value::Bytes(..)),
            "uint" => matches!(v, Value::Uint(_)),
            "type" => matches!(v, Value::Type(_)),
            _ => match t.kind() {
                Kind::Dyn | Kind::Param => match own_ctor {
                    None | Some(Value::Null) => true,
                    Some(_) => {
                        self.debug_type(v)?;
                        true
                    }
                },
                Kind::List => matches!(v, Value::List(_)),
                Kind::Map => matches!(v, Value::Map(_)) && own_ctor.is_none(),
                Kind::Optional => matches!(v, Value::Optional(_)),
                Kind::Message => self.debug_type(v)?.name() == t.name(),
                Kind::Primitive => false,
            },
        })
    }

    /// A plain object given where a type with fields is declared becomes an instance of that type.
    fn convert(&self, t: &Type, v: &Value) -> Option<Value> {
        if t.kind() != Kind::Message {
            return None;
        }
        let Value::Map(m) = v else { return None };
        let fields = self.reg.objects.get(t.name())?.fields.as_ref()?;
        Some(Value::Message(Rc::new(Message {
            type_name: t.name().into(),
            fields: fields.iter().map(|(f, _)| f.clone()).collect(),
            raw: m.clone(),
        })))
    }

    pub fn apply_found(&self, f: &Found, a: &Value, b: &Value) -> R {
        match &f.h {
            Some(h) => h.call(self, a, b),
            None => Ok(Value::Bool(strict_eq(a, b) != f.not)),
        }
    }

    fn call_handler(&self, h: &Handler, args: &[Value]) -> R {
        match h {
            Handler::F(f) => f(self, args),
            Handler::TypeOf(n) => Ok(Value::Type(n.clone())),
        }
    }

    /// `resolveAstArray`: the last first.
    fn all(&self, nodes: &[&Node]) -> Result<Vec<Value>, CelErr> {
        let mut out = vec![Value::Null; nodes.len()];
        for i in (0..nodes.len()).rev() {
            out[i] = self.run(nodes[i])?;
        }
        Ok(out)
    }

    fn set_iter(&self, var: &str, t: &Type, v: Value) -> R {
        if self.matches(t, &v)? {
            return Ok(v);
        }
        if let Some(c) = self.convert(t, &v) {
            return Ok(c);
        }
        Err(e(
            "variable_type_mismatch",
            format!(
                "Variable '{var}' is not of type '{t}', got '{}'",
                self.debug_type(&v)?
            ),
        ))
    }

    pub fn run(&self, n: &Node) -> R {
        let info = self.info(n);
        match &n.op {
            Op::Value(v) => Ok(v.clone()),
            Op::Id(name) => {
                if let Some(f) = self.frames.borrow().iter().rev().find(|f| &f.var == name) {
                    return Ok(f.value.clone());
                }
                if let Some(c) = &info.constant {
                    return Ok(c.clone());
                }
                if self.uncertain.contains(name) {
                    return Err(CelErr::engine(
                        "gap(0201): a value the port does not read as JavaScript does",
                    ));
                }
                if let Some(c) = self.converted.borrow().get(name) {
                    return Ok(c.clone());
                }
                let Some(v) = self.values.get(name) else {
                    return Err(e("unknown_variable", format!("Unknown variable: {name}")));
                };
                if self.matches(&info.ty, v)? {
                    return Ok(v.clone());
                }
                if let Some(c) = self.convert(&info.ty, v) {
                    self.converted.borrow_mut().insert(name.clone(), c.clone());
                    return Ok(c);
                }
                Err(e(
                    "variable_type_mismatch",
                    format!(
                        "Variable '{name}' is not of type '{}', got '{}'",
                        info.ty,
                        self.debug_type(v)?
                    ),
                ))
            }
            Op::Field(left, name) => {
                let l = self.run(left)?;
                self.access(&l, &Value::str(name), &self.info(left).ty)
            }
            Op::Index(left, idx) => {
                let l = self.run(left)?;
                let k = self.run(idx)?;
                self.access(&l, &k, &self.info(left).ty)
            }
            Op::Call(name, args) => {
                let nodes: Vec<&Node> = args.iter().collect();
                let vals = self.all(&nodes)?;
                if let Some(Static::Fn(h)) = &info.stat {
                    return self.call_handler(h, &vals);
                }
                let mut types = Vec::new();
                for (v, a) in vals.iter().zip(args) {
                    types.push(self.runtime_type(v, &self.info(a).ty)?);
                }
                let cands = self.reg.candidates(false, name, args.len());
                match self.reg.find_function(&cands, &types, None) {
                    Some(m) => self.call_handler(&m.decl().handler, &vals),
                    None => Err(e(
                        "no_matching_overload",
                        format!(
                            "found no matching overload for '{name}({})'",
                            types
                                .iter()
                                .map(|t| t.unwrapped().name().to_string())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )),
                }
            }
            Op::RCall(name, recv, args) => {
                let mut nodes: Vec<&Node> = vec![recv];
                nodes.extend(args.iter());
                let vals = self.all(&nodes)?;
                if let Some(Static::Fn(h)) = &info.stat {
                    return self.call_handler(h, &vals);
                }
                let mut types = Vec::new();
                for (v, a) in vals[1..].iter().zip(args) {
                    types.push(self.runtime_type(v, &self.info(a).ty)?);
                }
                let rt = self.runtime_type(&vals[0], &self.info(recv).ty)?;
                let cands = self.reg.candidates(true, name, args.len());
                match self.reg.find_function(&cands, &types, Some(&rt)) {
                    Some(m) => self.call_handler(&m.decl().handler, &vals),
                    None => Err(e(
                        "no_matching_overload",
                        format!(
                            "found no matching overload for '{}.{name}({})'",
                            rt.ty(),
                            types
                                .iter()
                                .map(|t| t.unwrapped().name().to_string())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )),
                }
            }
            Op::List(items) => {
                let nodes: Vec<&Node> = items.iter().collect();
                Ok(Value::list(self.all(&nodes)?))
            }
            Op::Map(entries) => {
                let mut pairs = Vec::new();
                for (k, v) in entries {
                    let k = self.run(k)?;
                    let v = self.run(v)?;
                    pairs.push((k, v));
                }
                let mut obj = crate::value::Obj::default();
                for (k, v) in pairs {
                    if let Value::Str(s) = &k
                        && matches!(&**s, "__proto__" | "constructor" | "prototype")
                    {
                        continue;
                    }
                    obj.set(key_of(&k)?, v);
                }
                Ok(Value::Map(Rc::new(obj)))
            }
            Op::Not(a) | Op::Neg(a) => {
                let v = self.run(a)?;
                if let Some(Static::Un(h)) = &info.stat {
                    return h(&v);
                }
                let op = if matches!(n.op, Op::Not(_)) {
                    "!_"
                } else {
                    "-_"
                };
                let t = self.runtime_type(&v, &self.info(a).ty)?;
                match self.reg.find_unary(op, &t) {
                    Some((h, _)) => h(&v),
                    None => Err(e(
                        "no_such_overload",
                        format!("no such overload: {}{t}", &op[..1]),
                    )),
                }
            }
            Op::Binary(op, a, b) => {
                let l = self.run(a)?;
                let r = self.run(b)?;
                if let Some(Static::Bin(f)) = &info.stat {
                    return self.apply_found(f, &l, &r);
                }
                let lt = match &info.lstatic {
                    Some(t) => t.clone(),
                    None => self.reg.types.wrapped(&self.debug_type_deep(&l)?),
                };
                let rt = match &info.rstatic {
                    Some(t) => t.clone(),
                    None => self.reg.types.wrapped(&self.debug_type_deep(&r)?),
                };
                match self.reg.find_binary(op.text(), &lt, &rt)? {
                    Some(f) => self.apply_found(&f, &l, &r),
                    None => Err(e(
                        "no_such_overload",
                        format!("no such overload: {lt} {} {rt}", op.text()),
                    )),
                }
            }
            Op::Or(a, b) | Op::And(a, b) => {
                let exp = matches!(n.op, Op::Or(..));
                let l = self.run(a);
                if let Ok(Value::Bool(x)) = &l {
                    if *x == exp {
                        return Ok(Value::Bool(exp));
                    }
                    let r = self.run(b)?;
                    if let Value::Bool(_) = r {
                        return Ok(r);
                    }
                    return self.logical(exp, l, r);
                }
                let r = self.run(b)?;
                self.logical(exp, l, r)
            }
            Op::Ternary(c, a, b, label) => {
                let cv = self.run(c)?;
                match cv {
                    Value::Bool(true) => self.run(a),
                    Value::Bool(false) => self.run(b),
                    other => Err(e(
                        "invalid_condition_type",
                        format!(
                            "{}, got '{}'",
                            label.unwrap_or("Ternary condition must be bool"),
                            self.debug_type_deep(&other)?
                        ),
                    )),
                }
            }
            Op::Comp(c) => {
                let coll = self.run(&c.iterable)?;
                let items: Vec<Value> = match &coll {
                    Value::List(l) => l.to_vec(),
                    Value::Map(m) => m.keys().map(|k| Value::str(k)).collect(),
                    Value::Message(m) => m
                        .fields
                        .iter()
                        .filter(|f| m.raw.has(f))
                        .map(|f| Value::str(f))
                        .collect(),
                    Value::Bytes(b, _) => {
                        (0..b.len()).map(|i| Value::str(&i.to_string())).collect()
                    }
                    Value::Null
                    | Value::Str(_)
                    | Value::Int(_)
                    | Value::Double(_)
                    | Value::Bool(_) => {
                        return Err(e(
                            "invalid_comprehension_range",
                            format!(
                                "Expression of type '{}' cannot be range of a comprehension (must be list, map, or dynamic).",
                                self.debug_type(&coll)?
                            ),
                        ));
                    }
                    _ => Vec::new(),
                };
                let iter_t = info.iter.clone().unwrap();
                let init = self.run(&c.init)?;
                self.frames.borrow_mut().push(Frame {
                    var: c.var.clone(),
                    value: Value::Null,
                    accu: Some(init.clone()),
                });
                let out = self.comprehension(c.kind, &c.var, &iter_t, &c.step, items, init);
                self.frames.borrow_mut().pop();
                out
            }
            Op::AccuValue => Ok(self
                .frames
                .borrow()
                .last()
                .and_then(|f| f.accu.clone())
                .unwrap_or(Value::Null)),
            Op::AccuInc => {
                let mut frames = self.frames.borrow_mut();
                let f = frames.last_mut().unwrap();
                let next = match &f.accu {
                    Some(Value::Double(d)) => Value::Double(d + 1.0),
                    _ => Value::Double(f64::NAN),
                };
                f.accu = Some(next.clone());
                Ok(next)
            }
            Op::AccuPush(a) => {
                let v = self.run(a)?;
                let mut frames = self.frames.borrow_mut();
                let f = frames.last_mut().unwrap();
                if let Some(Value::List(l)) = &mut f.accu {
                    Rc::make_mut(l).push(v);
                }
                Ok(f.accu.clone().unwrap_or(Value::Null))
            }
            Op::Has(arg) => {
                let mut props: Vec<&Node> = Vec::new();
                let mut node: &Node = arg;
                while let Op::Field(left, _) = &node.op {
                    props.push(node);
                    node = left;
                }
                let mut obj = Some(self.run(node)?);
                for i in (0..props.len()).rev() {
                    let Op::Field(_, key) = &props[i].op else {
                        unreachable!()
                    };
                    let cur = obj.take().unwrap();
                    obj = self.field_lazy(&self.debug_type(&cur)?, &cur, &Value::str(key))?;
                    if obj.is_some() {
                        continue;
                    }
                    if i > 0 {
                        return Err(e("no_such_key", format!("No such key: {key}")));
                    }
                    break;
                }
                Ok(Value::Bool(obj.is_some()))
            }
            Op::Bind(var, val, exp) => {
                let v = self.run(val)?;
                let v = self.set_iter(var, info.iter.as_ref().unwrap(), v)?;
                self.frames.borrow_mut().push(Frame {
                    var: var.clone(),
                    value: v,
                    accu: None,
                });
                let out = self.run(exp);
                self.frames.borrow_mut().pop();
                out
            }
            Op::OptOr(recv, _) | Op::OptOrValue(recv, _) => {
                let v = self.run(recv)?;
                let what = if matches!(n.op, Op::OptOr(..)) {
                    "optional.or(optional)"
                } else {
                    "optional.orValue(value)"
                };
                match v {
                    Value::Optional(_) => Err(CelErr::js("optional values are not ported")),
                    _ => Err(e(
                        "optional_expected",
                        format!("{what} receiver must be optional"),
                    )),
                }
            }
        }
    }

    fn logical(&self, exp: bool, left: R, right: Value) -> R {
        match right {
            Value::Bool(x) if x == exp => Ok(Value::Bool(exp)),
            Value::Bool(x) => {
                if let Ok(Value::Bool(l)) = &left
                    && *l == x
                {
                    return Ok(Value::Bool(x));
                }
                match left {
                    Err(err) => Err(err),
                    Ok(l) => Err(e(
                        "invalid_logical_operand",
                        format!(
                            "Logical operator requires bool operands, got '{}'",
                            self.debug_type_deep(&l)?
                        ),
                    )),
                }
            }
            other => Err(e(
                "invalid_logical_operand",
                format!(
                    "Logical operator requires bool operands, got '{}'",
                    self.debug_type_deep(&other)?
                ),
            )),
        }
    }

    fn comprehension(
        &self,
        kind: CompKind,
        var: &str,
        iter_t: &Type,
        step: &Node,
        items: Vec<Value>,
        init: Value,
    ) -> R {
        let set = |v: Value| -> Result<(), CelErr> {
            let v = self.set_iter(var, iter_t, v)?;
            self.frames.borrow_mut().last_mut().unwrap().value = v;
            Ok(())
        };
        match kind {
            CompKind::Map | CompKind::Filter | CompKind::ExistsOne => {
                let mut accu = init;
                for item in items {
                    set(item)?;
                    accu = self.run(step)?;
                }
                if kind == CompKind::ExistsOne {
                    return Ok(Value::Bool(matches!(accu, Value::Double(d) if d == 1.0)));
                }
                Ok(accu)
            }
            CompKind::All | CompKind::Exists => {
                let condition = |a: &Value| {
                    if kind == CompKind::All {
                        truthy(a)
                    } else {
                        !truthy(a)
                    }
                };
                let mut accu = init;
                let mut error: Option<CelErr> = None;
                for item in items {
                    if !condition(&accu) {
                        return Ok(accu);
                    }
                    set(item)?;
                    match self.run(step) {
                        Err(err) => {
                            if error.is_none() {
                                error = Some(err);
                            }
                        }
                        Ok(v) => accu = v,
                    }
                }
                if let Some(err) = error
                    && condition(&accu)
                {
                    return Err(err);
                }
                Ok(accu)
            }
        }
    }

    /// Field access: through the left's checked type when it is known (`fieldAccessStatic`), by the value otherwise.
    fn access(&self, obj: &Value, key: &Value, checked: &Type) -> R {
        if checked.name() != "dyn" {
            return match self.field_lazy(checked, obj, key)? {
                Some(v) => Ok(v),
                None => Err(e("no_such_key", format!("No such key: {}", key_of(key)?))),
            };
        }
        let found = match obj {
            Value::Null => None,
            // An object that owns a `constructor` key hides its own constructor, and cel-js then fails to read it.
            Value::Map(m) if m.has("constructor") => {
                return Err(CelErr::js("an object with its own constructor key"));
            }
            Value::Map(m) => m.get(&key_of(key)?).cloned(),
            Value::List(_) => self.field_lazy(&self.reg.types.get("list").unwrap(), obj, key)?,
            Value::Str(_) | Value::Int(_) | Value::Double(_) | Value::Bool(_) => None,
            other => self.field_lazy(&self.debug_type(other)?, obj, key)?,
        };
        match found {
            // `(ev.debugType(v), v)`: the value read must have a type.
            Some(v) => {
                self.debug_type(&v)?;
                Ok(v)
            }
            None => Err(e("no_such_key", format!("No such key: {}", key_of(key)?))),
        }
    }

    /// `fieldLazy` of a type: the value, or nothing.
    fn field_lazy(&self, t: &Type, obj: &Value, key: &Value) -> Result<Option<Value>, CelErr> {
        match t.kind() {
            Kind::List => {
                let idx = match key {
                    Value::Int(i) => *i as f64,
                    Value::Double(d) => *d,
                    _ => return Ok(None),
                };
                let Value::List(items) = obj else {
                    return Ok(None);
                };
                let found = (idx >= 0.0 && idx.trunc() == idx && (idx as usize) < items.len())
                    .then(|| items[idx as usize].clone());
                let Some(v) = found else {
                    // `obj.length || obj.size`: an empty list's size is `undefined`.
                    let size = if items.is_empty() {
                        "undefined".to_string()
                    } else {
                        items.len().to_string()
                    };
                    let where_ = if idx < 0.0 {
                        "< 0".to_string()
                    } else {
                        format!(">= size {size}")
                    };
                    return Err(e(
                        "index_out_of_bounds",
                        format!(
                            "No such key: index out of bounds, index {} {where_}",
                            sherpa_js::js_number(idx)
                        ),
                    ));
                };
                if self.matches(t.value(), &v)? {
                    return Ok(Some(v));
                }
                Err(e(
                    "list_item_type_mismatch",
                    format!(
                        "List item with index '{}' is not of type '{}', got '{}'",
                        sherpa_js::js_number(idx),
                        t.value(),
                        self.debug_type(&v)?
                    ),
                ))
            }
            Kind::Map => {
                let found = match obj {
                    Value::Map(m) => m.get(&key_of(key)?).cloned(),
                    Value::Message(m) => m.get(&key_of(key)?),
                    _ => None,
                };
                let Some(v) = found else { return Ok(None) };
                if self.matches(t.value(), &v)? {
                    return Ok(Some(v));
                }
                Err(e(
                    "field_type_mismatch",
                    format!(
                        "Field '{}' is not of type '{}', got '{}'",
                        key_of(key)?,
                        t.value(),
                        self.debug_type(&v)?
                    ),
                ))
            }
            Kind::Message => {
                let Value::Message(m) = obj else {
                    return Ok(None);
                };
                let k = key_of(key)?;
                let Some((_, ft)) = self
                    .reg
                    .objects
                    .get(&m.type_name)
                    .and_then(|o| o.fields.as_ref())
                    .and_then(|f| f.iter().find(|(n, _)| *n == k))
                else {
                    return Ok(None);
                };
                let Some(v) = m.get(&k) else { return Ok(None) };
                if self.matches(ft, &v)? {
                    return Ok(Some(v));
                }
                Err(e(
                    "field_type_mismatch",
                    format!(
                        "Field '{k}' is not of type '{ft}', got '{}'",
                        self.debug_type(&v)?
                    ),
                ))
            }
            _ => Ok(None),
        }
    }
}
