//! Evaluating a checked expression (FS-EXPR-08, FS-EXPR-18…26, FS-EXPR-39).
//!
//! The evaluator walks the tree the checker accepted, so it meets only the profile. A result is a value
//! or an error with its kind and the span of the sub-expression that produced it; nothing panics and
//! nothing outside the variables is read (FS-EXPR-27).

use std::collections::BTreeMap;
use std::ops::Range;

use cel_core::{BinaryOp, Expr, SpannedExpr, UnaryOp};

use crate::schema::Schema;
use crate::time;
use crate::ty::Ty;
use crate::value::{Key, RecordVal, Val, compare, equals};

/// The kind of an evaluation error (FS-EXPR-39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalKind {
    /// `int` arithmetic or conversion outside 64 bits.
    Overflow,
    /// `int` `/` or `%` by zero.
    DivisionByZero,
    /// A list or string index outside its range.
    Index,
    /// A map indexed by an absent key.
    NoSuchKey,
    /// A conversion that fails.
    Conversion,
    /// A timestamp or duration outside its range.
    Range,
    /// `value()` of none.
    NoValue,
    /// A map literal whose computed keys repeat.
    DuplicateKey,
    /// A time value finer than a millisecond, written.
    Precision,
    /// An `int` or `double` that cannot be written.
    Unrepresentable,
    /// The tree is not one the checker accepts: a fault of the engine, never of the expression.
    Internal,
    /// A `json` value of another kind than its use (the recipe place only, FS-PACK-32).
    Type,
}

impl EvalKind {
    /// The rule ID.
    #[must_use]
    pub const fn rule(self) -> &'static str {
        match self {
            Self::Overflow => "expr/eval-overflow",
            Self::DivisionByZero => "expr/eval-division-by-zero",
            Self::Index => "expr/eval-index",
            Self::NoSuchKey => "expr/eval-no-such-key",
            Self::Conversion => "expr/eval-conversion",
            Self::Range => "expr/eval-range",
            Self::NoValue => "expr/eval-no-value",
            Self::DuplicateKey => "expr/eval-duplicate-key",
            Self::Precision => "expr/eval-precision",
            Self::Unrepresentable => "expr/eval-unrepresentable",
            Self::Internal => "expr/eval-internal",
            Self::Type => "expr/eval-type",
        }
    }
}

/// An evaluation error, located in the expression's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalError {
    /// What went wrong.
    pub kind: EvalKind,
    /// The sub-expression that produced it.
    pub span: Range<usize>,
}

type Res = Result<Val, EvalError>;

pub(crate) struct Evaluator<'a> {
    schema: &'a Schema,
    /// Variables, innermost last; a comprehension's accumulator may hold an error (FS-EXPR-22).
    frames: Vec<(String, Res)>,
}

fn err(kind: EvalKind, e: &SpannedExpr) -> EvalError {
    EvalError {
        kind,
        span: e.span.clone(),
    }
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn as_int(v: &Val, at: &SpannedExpr) -> Result<i64, EvalError> {
    match v {
        Val::Int(i) => Ok(*i),
        _ => Err(err(EvalKind::Internal, at)),
    }
}

fn as_str<'v>(v: &'v Val, at: &SpannedExpr) -> Result<&'v str, EvalError> {
    match v {
        Val::String(s) => Ok(s),
        _ => Err(err(EvalKind::Internal, at)),
    }
}

/// A character position as an index into `len` characters, `0..=len`.
fn position(i: i64, len: usize, at: &SpannedExpr) -> Result<usize, EvalError> {
    usize::try_from(i)
        .ok()
        .filter(|&p| p <= len)
        .ok_or_else(|| err(EvalKind::Index, at))
}

fn find(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    (from..=hay.len().saturating_sub(needle.len()))
        .find(|&i| hay.get(i..i + needle.len()) == Some(needle))
}

fn rfind(hay: &[char], needle: &[char], upto: usize) -> Option<usize> {
    let last = upto.min(hay.len().saturating_sub(needle.len()));
    (0..=last)
        .rev()
        .find(|&i| hay.get(i..i + needle.len()) == Some(needle))
}

impl<'a> Evaluator<'a> {
    pub(crate) fn new(schema: &'a Schema, vars: impl IntoIterator<Item = (String, Val)>) -> Self {
        Self {
            schema,
            frames: vars.into_iter().map(|(n, v)| (n, Ok(v))).collect(),
        }
    }

    fn lookup(&self, name: &str, at: &SpannedExpr) -> Res {
        self.frames
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map_or_else(|| Err(err(EvalKind::Internal, at)), |(_, v)| v.clone())
    }

    fn bound(&mut self, name: &str, value: Res, e: &SpannedExpr) -> Res {
        self.frames.push((name.to_owned(), value));
        let out = self.eval(e);
        self.frames.pop();
        out
    }

    pub(crate) fn eval(&mut self, e: &SpannedExpr) -> Res {
        match &e.node {
            Expr::Null => Ok(Val::Unit),
            Expr::Bool(b) => Ok(Val::Bool(*b)),
            Expr::Int(i) => Ok(Val::Int(*i)),
            Expr::Float(f) => Ok(Val::Double(*f)),
            Expr::String(s) => Ok(Val::String(s.clone())),
            Expr::Bytes(b) => Ok(Val::Bytes(b.clone())),
            Expr::Ident(name) => self.lookup(name, e),
            Expr::List(items) => items
                .iter()
                .map(|i| self.eval(&i.expr))
                .collect::<Result<_, _>>()
                .map(Val::List),
            Expr::Map(entries) => {
                let mut map = BTreeMap::new();
                for entry in entries {
                    let k = self.eval(&entry.key)?;
                    let v = self.eval(&entry.value)?;
                    let k = Key::of(&k).ok_or_else(|| err(EvalKind::Internal, &entry.key))?;
                    if map.insert(k, v).is_some() {
                        return Err(err(EvalKind::DuplicateKey, &entry.key));
                    }
                }
                Ok(Val::Map(map))
            }
            Expr::Unary { op, expr } => self.unary(*op, expr, e),
            Expr::Binary { op, left, right } => self.binary(*op, left, right, e),
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => match self.eval(cond)? {
                Val::Bool(true) => self.eval(then_expr),
                Val::Bool(false) => self.eval(else_expr),
                _ => Err(err(EvalKind::Internal, cond)),
            },
            Expr::Member { expr, field, .. } => {
                let target = self.eval(expr)?;
                self.select(&target, field, e)
            }
            Expr::Index { expr, index, .. } => {
                let target = self.eval(expr)?;
                let index = self.eval(index)?;
                Self::index(&target, &index, e)
            }
            Expr::MemberTestOnly { expr, field } => match self.eval(expr)? {
                Val::Record(r) => Ok(Val::Bool(r.fields.contains_key(field))),
                Val::Map(m) => Ok(Val::Bool(m.contains_key(&Key::String(field.clone())))),
                _ => Err(err(EvalKind::Internal, e)),
            },
            Expr::Struct { type_name, fields } => self.construct(type_name, fields, e),
            Expr::Comprehension(c) => self.comprehension(c, e),
            Expr::Call { expr, args } => self.call(expr, args, e),
            _ => Err(err(EvalKind::Internal, e)),
        }
    }

    fn unary(&mut self, op: UnaryOp, operand: &SpannedExpr, e: &SpannedExpr) -> Res {
        match (op, self.eval(operand)?) {
            (UnaryOp::Not, Val::Bool(b)) => Ok(Val::Bool(!b)),
            (UnaryOp::Neg, Val::Int(i)) => i
                .checked_neg()
                .map(Val::Int)
                .ok_or_else(|| err(EvalKind::Overflow, e)),
            (UnaryOp::Neg, Val::Double(d)) => Ok(Val::Double(-d)),
            (UnaryOp::Neg, Val::Duration(d)) => Ok(Val::Duration(-d)),
            _ => Err(err(EvalKind::Internal, e)),
        }
    }

    /// `&&` and `||` absorb an error when the other operand decides the result; otherwise the
    /// leftmost error wins (FS-EXPR-39).
    fn logical(
        &mut self,
        and: bool,
        left: &SpannedExpr,
        right: &SpannedExpr,
        e: &SpannedExpr,
    ) -> Res {
        let decides = |v: &Res| matches!(v, Ok(Val::Bool(b)) if *b != and);
        let l = self.eval(left);
        if decides(&l) {
            return l;
        }
        let r = self.eval(right);
        if decides(&r) {
            return r;
        }
        match (l?, r?) {
            (Val::Bool(_), Val::Bool(_)) => Ok(Val::Bool(and)),
            _ => Err(err(EvalKind::Internal, e)),
        }
    }

    fn binary(
        &mut self,
        op: BinaryOp,
        left: &SpannedExpr,
        right: &SpannedExpr,
        e: &SpannedExpr,
    ) -> Res {
        match op {
            BinaryOp::And => return self.logical(true, left, right, e),
            BinaryOp::Or => return self.logical(false, left, right, e),
            _ => {}
        }
        let l = self.eval(left)?;
        let r = self.eval(right)?;
        let ordered = |o: Option<std::cmp::Ordering>, want: fn(std::cmp::Ordering) -> bool| {
            Ok(Val::Bool(o.is_some_and(want)))
        };
        match op {
            BinaryOp::Eq => Ok(Val::Bool(equals(&l, &r))),
            BinaryOp::Ne => Ok(Val::Bool(!equals(&l, &r))),
            BinaryOp::Lt => ordered(compare(&l, &r), std::cmp::Ordering::is_lt),
            BinaryOp::Le => ordered(compare(&l, &r), std::cmp::Ordering::is_le),
            BinaryOp::Gt => ordered(compare(&l, &r), std::cmp::Ordering::is_gt),
            BinaryOp::Ge => ordered(compare(&l, &r), std::cmp::Ordering::is_ge),
            BinaryOp::In => match &r {
                Val::List(items) => Ok(Val::Bool(items.iter().any(|i| equals(&l, i)))),
                Val::Map(m) => Ok(Val::Bool(Key::of(&l).is_some_and(|k| m.contains_key(&k)))),
                _ => Err(err(EvalKind::Internal, e)),
            },
            _ => arithmetic(op, l, r, e),
        }
    }

    fn select(&self, target: &Val, field: &str, e: &SpannedExpr) -> Res {
        match target {
            Val::Record(r) => {
                let optional = matches!(self.schema.field(&r.ty, field), Some(Ty::Optional(_)));
                match (r.fields.get(field), optional) {
                    (Some(v), true) => Ok(Val::Optional(Some(Box::new(v.clone())))),
                    (None, true) => Ok(Val::Optional(None)),
                    (Some(v), false) => Ok(v.clone()),
                    (None, false) => Err(err(EvalKind::Internal, e)),
                }
            }
            Val::Map(m) => m
                .get(&Key::String(field.to_owned()))
                .cloned()
                .ok_or_else(|| err(EvalKind::NoSuchKey, e)),
            _ => Err(err(EvalKind::Internal, e)),
        }
    }

    fn index(target: &Val, index: &Val, e: &SpannedExpr) -> Res {
        match (target, index) {
            (Val::List(items), Val::Int(i)) => usize::try_from(*i)
                .ok()
                .and_then(|i| items.get(i))
                .cloned()
                .ok_or_else(|| err(EvalKind::Index, e)),
            (Val::Map(m), k) => Key::of(k)
                .and_then(|k| m.get(&k))
                .cloned()
                .ok_or_else(|| err(EvalKind::NoSuchKey, e)),
            _ => Err(err(EvalKind::Internal, e)),
        }
    }

    fn construct(
        &mut self,
        type_name: &SpannedExpr,
        fields: &[cel_core::StructField],
        e: &SpannedExpr,
    ) -> Res {
        let ty = dotted(type_name).ok_or_else(|| err(EvalKind::Internal, e))?;
        let mut out = BTreeMap::new();
        for f in fields {
            match self.eval(&f.value)? {
                Val::Optional(None) => {}
                Val::Optional(Some(v))
                    if matches!(self.schema.field(&ty, &f.name), Some(Ty::Optional(_))) =>
                {
                    out.insert(f.name.clone(), *v);
                }
                v => {
                    out.insert(f.name.clone(), v);
                }
            }
        }
        Ok(Val::Record(RecordVal { ty, fields: out }))
    }

    /// A macro, as expanded: errors in the accumulator are kept as values so that a later element can
    /// still decide the result (FS-EXPR-22).
    fn comprehension(&mut self, c: &cel_core::ComprehensionData, e: &SpannedExpr) -> Res {
        let items: Vec<Val> = match self.eval(&c.iter_range)? {
            Val::List(items) => items,
            Val::Map(m) => m.keys().map(Key::to_val).collect(),
            _ => return Err(err(EvalKind::Internal, e)),
        };
        let mut accu = self.eval(&c.accu_init);
        for item in items {
            self.frames.push((c.iter_var.clone(), Ok(item)));
            self.frames.push((c.accu_var.clone(), accu.clone()));
            let go_on = !matches!(self.eval(&c.loop_condition), Ok(Val::Bool(false)));
            if go_on {
                accu = self.eval(&c.loop_step);
            }
            self.frames.pop();
            self.frames.pop();
            if !go_on {
                break;
            }
        }
        self.bound(&c.accu_var, accu, &c.result)
    }

    fn call(&mut self, target: &SpannedExpr, args: &[SpannedExpr], e: &SpannedExpr) -> Res {
        match &target.node {
            Expr::Ident(name) => {
                let [arg] = args else {
                    return Err(err(EvalKind::Internal, e));
                };
                let v = self.eval(arg)?;
                global(name, v, e)
            }
            Expr::Member {
                expr: receiver,
                field: name,
                ..
            } => {
                let namespace = match &receiver.node {
                    Expr::Ident(ns)
                        if (ns == "math" || ns == "optional")
                            && self.lookup(ns, receiver).is_err() =>
                    {
                        Some(ns.as_str())
                    }
                    _ => None,
                };
                let values = args
                    .iter()
                    .map(|a| self.eval(a))
                    .collect::<Result<Vec<_>, _>>();
                if let Some(ns) = namespace {
                    return namespaced(ns, name, values?, e);
                }
                let recv = self.eval(receiver)?;
                Self::method(&recv, name, args, &values?, e)
            }
            _ => Err(err(EvalKind::Internal, e)),
        }
    }

    fn method(
        recv: &Val,
        name: &str,
        args: &[SpannedExpr],
        values: &[Val],
        e: &SpannedExpr,
    ) -> Res {
        let arg = |i: usize| values.get(i).ok_or_else(|| err(EvalKind::Internal, e));
        let at = |i: usize| args.get(i).unwrap_or(e);
        match (name, recv) {
            ("size", _) => global("size", recv.clone(), e),
            ("hasValue", Val::Optional(o)) => Ok(Val::Bool(o.is_some())),
            ("value", Val::Optional(o)) => o
                .as_deref()
                .cloned()
                .ok_or_else(|| err(EvalKind::NoValue, e)),
            ("orValue", Val::Optional(o)) => {
                Ok(o.as_deref().cloned().map_or_else(|| arg(0).cloned(), Ok)?)
            }
            ("or", Val::Optional(o)) => Ok(if o.is_some() {
                recv.clone()
            } else {
                arg(0)?.clone()
            }),
            ("join", Val::List(items)) => {
                let sep = values
                    .first()
                    .map(|v| as_str(v, at(0)))
                    .transpose()?
                    .unwrap_or("");
                let parts = items
                    .iter()
                    .map(|i| as_str(i, e))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Val::String(parts.join(sep)))
            }
            (getter, Val::Timestamp(t)) => {
                let zone = as_str(arg(0)?, at(0))?;
                time::calendar(*t, zone, getter)
                    .map(Val::Int)
                    .ok_or_else(|| err(EvalKind::Internal, e))
            }
            (getter, Val::Duration(d)) => time::span_part(*d, getter)
                .map(Val::Int)
                .ok_or_else(|| err(EvalKind::Internal, e)),
            (_, Val::String(s)) => string_method(s, name, values, args, e),
            _ => Err(err(EvalKind::Internal, e)),
        }
    }
}

fn dotted(e: &SpannedExpr) -> Option<String> {
    match &e.node {
        Expr::Ident(n) => Some(n.clone()),
        Expr::Member { expr, field, .. } => dotted(expr).map(|p| format!("{p}.{field}")),
        _ => None,
    }
}

#[expect(
    clippy::many_single_char_names,
    reason = "the operands of one operator"
)]
fn arithmetic(op: BinaryOp, l: Val, r: Val, e: &SpannedExpr) -> Res {
    let overflow = || err(EvalKind::Overflow, e);
    let range = |n: i128, ok: fn(i128) -> bool| {
        if ok(n) {
            Ok(n)
        } else {
            Err(err(EvalKind::Range, e))
        }
    };
    match (op, l, r) {
        (BinaryOp::Add, Val::Int(a), Val::Int(b)) => {
            a.checked_add(b).map(Val::Int).ok_or_else(overflow)
        }
        (BinaryOp::Sub, Val::Int(a), Val::Int(b)) => {
            a.checked_sub(b).map(Val::Int).ok_or_else(overflow)
        }
        (BinaryOp::Mul, Val::Int(a), Val::Int(b)) => {
            a.checked_mul(b).map(Val::Int).ok_or_else(overflow)
        }
        (BinaryOp::Div | BinaryOp::Mod, Val::Int(_), Val::Int(0)) => {
            Err(err(EvalKind::DivisionByZero, e))
        }
        (BinaryOp::Div, Val::Int(a), Val::Int(b)) => {
            a.checked_div(b).map(Val::Int).ok_or_else(overflow)
        }
        (BinaryOp::Mod, Val::Int(a), Val::Int(b)) => {
            a.checked_rem(b).map(Val::Int).ok_or_else(overflow)
        }
        (BinaryOp::Add, Val::Double(a), Val::Double(b)) => Ok(Val::Double(a + b)),
        (BinaryOp::Sub, Val::Double(a), Val::Double(b)) => Ok(Val::Double(a - b)),
        (BinaryOp::Mul, Val::Double(a), Val::Double(b)) => Ok(Val::Double(a * b)),
        (BinaryOp::Div, Val::Double(a), Val::Double(b)) => Ok(Val::Double(a / b)),
        (BinaryOp::Add, Val::String(a), Val::String(b)) => Ok(Val::String(a + &b)),
        (BinaryOp::Add, Val::Bytes(mut a), Val::Bytes(b)) => {
            a.extend(b);
            Ok(Val::Bytes(a))
        }
        (BinaryOp::Add, Val::List(mut a), Val::List(b)) => {
            a.extend(b);
            Ok(Val::List(a))
        }
        (BinaryOp::Add, Val::Timestamp(t), Val::Duration(d))
        | (BinaryOp::Add, Val::Duration(d), Val::Timestamp(t)) => {
            range(t + d, time::instant_in_range).map(Val::Timestamp)
        }
        (BinaryOp::Sub, Val::Timestamp(t), Val::Duration(d)) => {
            range(t - d, time::instant_in_range).map(Val::Timestamp)
        }
        (BinaryOp::Add, Val::Duration(a), Val::Duration(b)) => {
            range(a + b, time::span_in_range).map(Val::Duration)
        }
        (BinaryOp::Sub, Val::Duration(a), Val::Duration(b))
        | (BinaryOp::Sub, Val::Timestamp(a), Val::Timestamp(b)) => {
            range(a - b, time::span_in_range).map(Val::Duration)
        }
        _ => Err(err(EvalKind::Internal, e)),
    }
}

/// The spelling of a `double` (FS-EXPR-12): the shortest decimal that reads back as it, in the number
/// layout of RFC 8785; `-0` is `0`.
pub(crate) fn double_text(d: f64) -> Option<String> {
    if !d.is_finite() {
        return None;
    }
    serde_jcs::to_string(&(if d == 0.0 { 0.0 } else { d })).ok()
}

fn global(name: &str, v: Val, e: &SpannedExpr) -> Res {
    let fail = |kind| Err(err(kind, e));
    match (name, v) {
        ("size", Val::String(s)) => Ok(Val::Int(
            i64::try_from(s.chars().count()).unwrap_or(i64::MAX),
        )),
        ("size", Val::Bytes(b)) => Ok(Val::Int(i64::try_from(b.len()).unwrap_or(i64::MAX))),
        ("size", Val::List(l)) => Ok(Val::Int(i64::try_from(l.len()).unwrap_or(i64::MAX))),
        ("size", Val::Map(m)) => Ok(Val::Int(i64::try_from(m.len()).unwrap_or(i64::MAX))),
        ("int", v @ Val::Int(_))
        | ("double", v @ Val::Double(_))
        | ("string", v @ Val::String(_))
        | ("bytes", v @ Val::Bytes(_))
        | ("bool", v @ Val::Bool(_))
        | ("timestamp", v @ Val::Timestamp(_))
        | ("duration", v @ Val::Duration(_)) => Ok(v),
        ("int", Val::Double(d)) => {
            #[expect(clippy::cast_precision_loss, reason = "a bound, compared as a double")]
            let fits = d.is_finite() && d > i64::MIN as f64 - 1.0 && d < i64::MAX as f64;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "truncation toward zero is the rule"
            )]
            let out = if fits {
                Ok(Val::Int(d.trunc() as i64))
            } else {
                fail(EvalKind::Conversion)
            };
            out
        }
        ("int", Val::String(s)) => s
            .parse()
            .map(Val::Int)
            .or_else(|_| fail(EvalKind::Conversion)),
        ("int", Val::Timestamp(t)) => Ok(Val::Int(time::unix_seconds(t))),
        #[expect(
            clippy::cast_precision_loss,
            reason = "int to double rounds, as cel-spec says"
        )]
        ("double", Val::Int(i)) => Ok(Val::Double(i as f64)),
        ("double", Val::String(s)) => s
            .parse()
            .map(Val::Double)
            .or_else(|_| fail(EvalKind::Conversion)),
        ("string", Val::Int(i)) => Ok(Val::String(i.to_string())),
        ("string", Val::Double(d)) => double_text(d)
            .map(Val::String)
            .map_or_else(|| fail(EvalKind::Unrepresentable), Ok),
        ("string", Val::Bool(b)) => Ok(Val::String(b.to_string())),
        ("string", Val::Bytes(b)) => String::from_utf8(b)
            .map(Val::String)
            .or_else(|_| fail(EvalKind::Conversion)),
        ("string", Val::Timestamp(t)) => time::write_instant(t)
            .map(Val::String)
            .or_else(|w| fail(time_kind(w))),
        ("string", Val::Duration(d)) => time::write_span(d)
            .map(Val::String)
            .or_else(|w| fail(time_kind(w))),
        ("bytes", Val::String(s)) => Ok(Val::Bytes(s.into_bytes())),
        ("bool", Val::String(s)) => match s.as_str() {
            "1" | "t" | "T" | "true" | "True" | "TRUE" => Ok(Val::Bool(true)),
            "0" | "f" | "F" | "false" | "False" | "FALSE" => Ok(Val::Bool(false)),
            _ => fail(EvalKind::Conversion),
        },
        ("timestamp", Val::String(s)) => time::parse_rfc3339(&s)
            .map(Val::Timestamp)
            .map_or_else(|| fail(EvalKind::Conversion), Ok),
        ("duration", Val::String(s)) => time::parse_units(&s)
            .map(Val::Duration)
            .map_or_else(|| fail(EvalKind::Conversion), Ok),
        _ => fail(EvalKind::Internal),
    }
}

const fn time_kind(w: time::WriteError) -> EvalKind {
    match w {
        time::WriteError::Precision => EvalKind::Precision,
        time::WriteError::Range => EvalKind::Range,
    }
}

fn namespaced(ns: &str, name: &str, values: Vec<Val>, e: &SpannedExpr) -> Res {
    let mut values = values.into_iter();
    let first = values.next();
    match (ns, name, first) {
        ("optional", "none", None) => Ok(Val::Optional(None)),
        ("optional", "of", Some(v)) => Ok(Val::Optional(Some(Box::new(v)))),
        ("math", "abs", Some(Val::Int(i))) => i
            .checked_abs()
            .map(Val::Int)
            .ok_or_else(|| err(EvalKind::Overflow, e)),
        ("math", "abs", Some(Val::Double(d))) => Ok(Val::Double(d.abs())),
        ("math", "ceil", Some(Val::Double(d))) => Ok(Val::Double(d.ceil())),
        ("math", "floor", Some(Val::Double(d))) => Ok(Val::Double(d.floor())),
        ("math", "round", Some(Val::Double(d))) => Ok(Val::Double(d.round())),
        ("math", "trunc", Some(Val::Double(d))) => Ok(Val::Double(d.trunc())),
        ("math", "sign", Some(Val::Int(i))) => Ok(Val::Int(i.signum())),
        ("math", "sign", Some(Val::Double(d))) => Ok(Val::Double(if d.is_nan() || d == 0.0 {
            d
        } else {
            d.signum()
        })),
        _ => Err(err(EvalKind::Internal, e)),
    }
}

/// The string functions; every position counts Unicode scalar values (FS-EXPR-24).
fn string_method(
    s: &str,
    name: &str,
    values: &[Val],
    args: &[SpannedExpr],
    e: &SpannedExpr,
) -> Res {
    let text = |i: usize| {
        values
            .get(i)
            .map_or_else(|| Err(err(EvalKind::Internal, e)), |v| as_str(v, e))
    };
    let int = |i: usize| values.get(i).map(|v| as_int(v, e)).transpose();
    let at = |i: usize| args.get(i).unwrap_or(e);
    let cs = chars(s);
    match name {
        "contains" => Ok(Val::Bool(s.contains(text(0)?))),
        "startsWith" => Ok(Val::Bool(s.starts_with(text(0)?))),
        "endsWith" => Ok(Val::Bool(s.ends_with(text(0)?))),
        "matches" => {
            let pattern =
                regex::Regex::new(text(0)?).map_err(|_| err(EvalKind::Internal, at(0)))?;
            Ok(Val::Bool(pattern.is_match(s)))
        }
        "charAt" => {
            let i = position(int(0)?.unwrap_or(0), cs.len(), e)?;
            Ok(Val::String(
                cs.get(i).map_or_else(String::new, char::to_string),
            ))
        }
        "indexOf" => {
            let needle = chars(text(0)?);
            let from = position(int(1)?.unwrap_or(0), cs.len(), e)?;
            Ok(Val::Int(
                find(&cs, &needle, from).map_or(-1, |i| i64::try_from(i).unwrap_or(-1)),
            ))
        }
        "lastIndexOf" => {
            let needle = chars(text(0)?);
            let len = i64::try_from(cs.len()).unwrap_or(i64::MAX);
            let upto = position(int(1)?.unwrap_or(len), cs.len(), e)?;
            Ok(Val::Int(
                rfind(&cs, &needle, upto).map_or(-1, |i| i64::try_from(i).unwrap_or(-1)),
            ))
        }
        "substring" => {
            let start = position(int(0)?.unwrap_or(0), cs.len(), e)?;
            let end = match int(1)? {
                Some(end) => position(end, cs.len(), e)?,
                None => cs.len(),
            };
            if start > end {
                return Err(err(EvalKind::Index, e));
            }
            Ok(Val::String(cs[start..end].iter().collect()))
        }
        "replace" => {
            let (old, new) = (text(0)?, text(1)?);
            Ok(Val::String(match int(2)? {
                Some(n) if n >= 0 => s.replacen(old, new, usize::try_from(n).unwrap_or(usize::MAX)),
                _ => s.replace(old, new),
            }))
        }
        "split" => {
            let sep = text(0)?;
            let limit = int(1)?.unwrap_or(-1);
            let parts: Vec<String> = match limit {
                0 => Vec::new(),
                n if n < 0 && sep.is_empty() => cs.iter().map(char::to_string).collect(),
                n if n < 0 => s.split(sep).map(str::to_owned).collect(),
                n if sep.is_empty() => {
                    let n = usize::try_from(n).unwrap_or(usize::MAX);
                    let mut out: Vec<String> = cs
                        .iter()
                        .take(n.saturating_sub(1))
                        .map(char::to_string)
                        .collect();
                    let rest: String = cs.iter().skip(n.saturating_sub(1)).collect();
                    if !rest.is_empty() {
                        out.push(rest);
                    }
                    out
                }
                n => s
                    .splitn(usize::try_from(n).unwrap_or(usize::MAX), sep)
                    .map(str::to_owned)
                    .collect(),
            };
            Ok(Val::List(parts.into_iter().map(Val::String).collect()))
        }
        "trim" => Ok(Val::String(s.trim().to_owned())),
        "lowerAscii" => Ok(Val::String(s.to_ascii_lowercase())),
        "upperAscii" => Ok(Val::String(s.to_ascii_uppercase())),
        _ => Err(err(EvalKind::Internal, e)),
    }
}
