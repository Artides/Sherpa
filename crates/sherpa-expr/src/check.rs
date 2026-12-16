//! Checking one expression against its place (FS-EXPR-15…38): the profile, the types, the expected type.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;

use cel_core::ext::{math_extension, optionals_extension, string_extension};
use cel_core::parser::MacroCalls;
use cel_core::{Ast, BinaryOp, CelType, CheckErrorKind, Env, Expr, SpannedExpr};

use crate::schema::{Records, Schema, Scope};
use crate::ty::Ty;
use crate::types::Primitive;

/// The longest expression, in bytes (FS-EXPR-38).
pub const MAX_BYTES: usize = 4096;
/// The deepest nesting (FS-EXPR-38).
pub const MAX_DEPTH: usize = 32;

/// What a place expects an expression to give (FS-EXPR-28…34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expected {
    /// Exactly this type, with the allowances of FS-EXPR-34.
    Is(Ty),
    /// Any `list<T>` (a list node's `items.in`).
    AnyList,
    /// A text node's value: any type but a record, list, map, optional or `unit`.
    Text,
    /// A list node's key: `string`, `int` or an enum.
    Key,
    /// Any value of an IR type: a place that only evaluates, such as a conformance test or a
    /// person's trial expression.
    Any,
}

/// A located problem in one expression. `span` is a byte range of the expression's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprError {
    /// The rule ID (`expr/…`).
    pub rule: &'static str,
    /// The smallest offending sub-expression.
    pub span: Range<usize>,
    /// Named values for the message.
    pub params: Vec<(&'static str, String)>,
    /// A well-typed expression whose type is not the one its place expects (FS-EXPR-34).
    pub wrong_type: bool,
}

impl ExprError {
    fn new(rule: &'static str, span: Range<usize>) -> Self {
        Self {
            rule,
            span,
            params: Vec::new(),
            wrong_type: false,
        }
    }

    const fn place(mut self) -> Self {
        self.wrong_type = true;
        self
    }

    fn with(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.params.push((key, value.into()));
        self
    }
}

/// A checked expression: its IR type and its compiled form.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The type the expression gives.
    pub ty: Ty,
    /// The checked tree, ready to run.
    pub ast: Ast,
    /// Whether the value's kind is known only when it is evaluated: an expression of the recipe
    /// place that reads a `json` value (FS-PACK-32). `ty` is then what the place expects.
    pub dynamic: bool,
}

/// The expression environment of one file: the profile's functions and the file's records. Built once per
/// file and reused for each of its expressions.
#[derive(Clone)]
pub struct ExprEnv {
    env: Env,
    schema: Arc<Schema>,
    /// The recipe place (FS-PACK-32): `json` values, `expr/map-order` lifted, kind mismatches
    /// reported as `expr/eval-type`.
    recipe: bool,
}

impl std::fmt::Debug for ExprEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExprEnv")
            .field("schema", &self.schema)
            .finish_non_exhaustive()
    }
}

impl ExprEnv {
    /// The environment of a file whose records and enums are `schema`.
    #[must_use]
    pub fn new(schema: Schema) -> Self {
        let env = Env::with_standard_library()
            .with_extension(string_extension())
            .with_extension(math_extension())
            .with_extension(optionals_extension())
            .with_proto_registry(Arc::new(Records(schema.clone())));
        Self {
            env,
            schema: Arc::new(schema),
            recipe: false,
        }
    }

    /// The environment of the recipe place of a pack's steps (FS-PACK-32, [03-expressions.md]):
    /// the profile with a `json` type, whose variables a scope declares with
    /// [`Scope::with_json`], and without the refusal of `expr/map-order`.
    #[must_use]
    pub fn recipe(schema: Schema) -> Self {
        Self {
            recipe: true,
            ..Self::new(schema)
        }
    }

    /// The schema.
    #[must_use]
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Evaluates a checked expression with the values of its scope's variables (FS-EXPR-39).
    ///
    /// # Errors
    ///
    /// The evaluation error, with its kind and the span of the sub-expression that produced it.
    pub fn eval(
        &self,
        checked: &Checked,
        vars: impl IntoIterator<Item = (String, crate::value::Val)>,
    ) -> Result<crate::value::Val, crate::eval::EvalError> {
        let out = crate::eval::Evaluator::new(&self.schema, vars).eval(checked.ast.expr());
        match out {
            // A `json` value of another kind than its use: the value's fault, not the engine's.
            Err(mut e) if self.recipe && e.kind == crate::eval::EvalKind::Internal => {
                e.kind = crate::eval::EvalKind::Type;
                Err(e)
            }
            other => other,
        }
    }

    /// Checks `source` in `scope` against `expected`.
    ///
    /// # Errors
    ///
    /// Every problem found, each located in `source`.
    pub fn check(
        &self,
        source: &str,
        scope: &Scope,
        expected: &Expected,
    ) -> Result<Checked, Vec<ExprError>> {
        let whole = 0..source.len();
        if source.len() > MAX_BYTES || depth(source) > MAX_DEPTH {
            return Err(vec![ExprError::new("expr/too-complex", whole)]);
        }
        let mut env = self.env.clone();
        for (name, ty) in &scope.vars {
            env.add_variable(name.clone(), ty.to_cel());
        }
        for name in &scope.dynamic {
            env.add_variable(name.clone(), CelType::Dyn);
        }
        let parsed = env.parse(source);
        if let Some(first) = parsed.errors.first() {
            return Err(vec![
                ExprError::new("expr/syntax", first.span.clone())
                    .with("reason", first.message.clone()),
            ]);
        }
        let Some(expr) = parsed.ast else {
            return Err(vec![ExprError::new("expr/syntax", whole)]);
        };
        let result = env.check(&expr);
        let mut walk = Walk {
            schema: &self.schema,
            scope,
            macros: &parsed.macro_calls,
            types: &result.type_map,
            bound: Vec::new(),
            errors: Vec::new(),
            recipe: self.recipe,
        };
        walk.walk(
            &expr,
            Ctx {
                whole: true,
                order_free: false,
                unit: matches!(expected, Expected::Is(Ty::Unit)),
            },
        );
        let mut errors = walk.errors;
        // What the library reports inside a construct the profile refuses follows from it.
        let refused: Vec<Range<usize>> = errors
            .iter()
            .filter(|e| e.rule == "expr/not-in-profile")
            .map(|e| e.span.clone())
            .collect();
        errors.extend(
            result
                .errors
                .iter()
                .filter(|e| {
                    !refused
                        .iter()
                        .any(|r| r.start <= e.span.start && e.span.end <= r.end)
                })
                .map(|e| from_check_error(&e.kind, e.span.clone())),
        );
        if errors.is_empty() {
            let walk = Walk {
                schema: &self.schema,
                scope,
                macros: &parsed.macro_calls,
                types: &result.type_map,
                bound: Vec::new(),
                errors: Vec::new(),
                recipe: self.recipe,
            };
            let dynamic = self.recipe && walk.cel(&expr).is_some_and(has_dyn);
            match expected_type(&walk, &expr, expected) {
                Ok(ty) => {
                    return Ok(Checked {
                        ty,
                        ast: Ast::new_checked(expr, source, result),
                        dynamic,
                    });
                }
                Err(e) => errors.push(e),
            }
        }
        errors.sort_by_key(|e| (e.span.start, e.span.end, e.rule));
        errors.dedup();
        Err(errors)
    }
}

fn from_check_error(kind: &CheckErrorKind, span: Range<usize>) -> ExprError {
    match kind {
        CheckErrorKind::UndeclaredReference { name, .. } => {
            ExprError::new("expr/undeclared", span).with("name", name)
        }
        CheckErrorKind::NoMatchingOverload { function, .. } => {
            ExprError::new("expr/no-overload", span).with("function", function)
        }
        CheckErrorKind::UndefinedField { field, .. } => {
            ExprError::new("expr/unknown-field", span).with("field", field)
        }
        CheckErrorKind::NotAType { expr } => {
            ExprError::new("expr/undeclared", span).with("name", expr)
        }
        other => ExprError::new("expr/type-mismatch", span).with("reason", other.to_string()),
    }
}

/// The deepest nesting of `source`: brackets outside string literals, the way a recursive parser
/// descends (FS-EXPR-38). Operator chains count by their parse depth.
fn depth(source: &str) -> usize {
    let mut max = 0;
    let mut level = 0usize;
    let mut chars = source.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(' | '[' | '{') => {
                level += 1;
                max = max.max(level);
            }
            (None, ')' | ']' | '}') => level = level.saturating_sub(1),
            _ => {}
        }
    }
    let ast = cel_core::parser::parse_with_options(
        source,
        cel_core::parser::ParseOptions::without_macros(),
    )
    .ast
    .map_or(0, |e| tree_depth(&e));
    max.max(ast)
}

/// The literals an expression writes: what the candidate values of `04-semantics.md` (FS-SEM-23) take
/// as bounds. Literals inside strings are not literals.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Literals {
    /// The integer literals, by magnitude, in the order written.
    pub ints: Vec<u64>,
    /// The string arguments of `timestamp(…)` calls, in the order written.
    pub instants: Vec<String>,
    /// The string arguments of `duration(…)` calls, in the order written.
    pub durations: Vec<String>,
}

impl Literals {
    /// Adds the literals of `other`.
    pub fn extend(&mut self, other: Self) {
        self.ints.extend(other.ints);
        self.instants.extend(other.instants);
        self.durations.extend(other.durations);
    }
}

impl Checked {
    /// The literals this expression writes.
    #[must_use]
    pub fn literals(&self) -> Literals {
        let mut out = Literals::default();
        collect_literals(self.ast.expr(), &mut out);
        out
    }
}

fn collect_literals(e: &SpannedExpr, out: &mut Literals) {
    match &e.node {
        Expr::Int(i) => out.ints.push(i.unsigned_abs()),
        Expr::UInt(u) => out.ints.push(*u),
        Expr::Call { expr, args } => {
            if let (Expr::Ident(name), [arg]) = (&expr.node, args.as_slice())
                && let Expr::String(text) = &arg.node
            {
                match name.as_str() {
                    "timestamp" => out.instants.push(text.clone()),
                    "duration" => out.durations.push(text.clone()),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    for child in children(e) {
        collect_literals(child, out);
    }
}

fn tree_depth(e: &SpannedExpr) -> usize {
    1 + children(e).iter().map(|c| tree_depth(c)).max().unwrap_or(0)
}

fn children(e: &SpannedExpr) -> Vec<&SpannedExpr> {
    match &e.node {
        Expr::List(items) => items.iter().map(|i| &i.expr).collect(),
        Expr::Map(entries) => entries.iter().flat_map(|m| [&m.key, &m.value]).collect(),
        Expr::Unary { expr, .. }
        | Expr::Member { expr, .. }
        | Expr::MemberTestOnly { expr, .. } => vec![expr],
        Expr::Binary { left, right, .. } => vec![left, right],
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => vec![cond, then_expr, else_expr],
        Expr::Index { expr, index, .. } => vec![expr, index],
        Expr::Call { expr, args } => std::iter::once(&**expr).chain(args).collect(),
        Expr::Struct { fields, .. } => fields.iter().map(|f| &f.value).collect(),
        Expr::Comprehension(c) => vec![
            &c.iter_range,
            &c.accu_init,
            &c.loop_condition,
            &c.loop_step,
            &c.result,
        ],
        Expr::Bind { init, body, .. } => vec![init, body],
        _ => Vec::new(),
    }
}

/// Where an expression sits, for the rules that depend on it.
#[derive(Debug, Clone, Copy)]
struct Ctx {
    /// The whole expression of the place.
    whole: bool,
    /// A place where a list's order cannot be seen (FS-EXPR-26).
    order_free: bool,
    /// The place expects `unit`.
    unit: bool,
}

impl Ctx {
    const INNER: Self = Self {
        whole: false,
        order_free: false,
        unit: false,
    };
    const ORDER_FREE: Self = Self {
        whole: false,
        order_free: true,
        unit: false,
    };
}

/// Names that are types to CEL, never values of the profile (FS-EXPR-15).
const TYPE_NAMES: [&str; 13] = [
    "dyn",
    "type",
    "uint",
    "null_type",
    "list",
    "map",
    "bool",
    "int",
    "double",
    "string",
    "bytes",
    "google",
    "optional_type",
];

/// Functions callable as `f(x, …)` (FS-EXPR-20, FS-EXPR-21).
const GLOBAL: [&str; 8] = [
    "size",
    "int",
    "double",
    "string",
    "bytes",
    "bool",
    "timestamp",
    "duration",
];
/// Functions callable as `x.f(…)` (FS-EXPR-20, FS-EXPR-23, FS-EXPR-25).
const RECEIVER: [&str; 29] = [
    "size",
    "contains",
    "startsWith",
    "endsWith",
    "matches",
    "charAt",
    "indexOf",
    "lastIndexOf",
    "substring",
    "replace",
    "split",
    "trim",
    "lowerAscii",
    "upperAscii",
    "join",
    "hasValue",
    "value",
    "orValue",
    "or",
    "getFullYear",
    "getMonth",
    "getDate",
    "getDayOfMonth",
    "getDayOfWeek",
    "getDayOfYear",
    "getHours",
    "getMinutes",
    "getSeconds",
    "getMilliseconds",
];
/// Namespaced functions `ns.f(…)`.
const NAMESPACED: [(&str, &str); 8] = [
    ("math", "abs"),
    ("math", "ceil"),
    ("math", "floor"),
    ("math", "round"),
    ("math", "trunc"),
    ("math", "sign"),
    ("optional", "of"),
    ("optional", "none"),
];
/// The macros of the profile (FS-EXPR-22).
const MACROS: [&str; 6] = ["all", "exists", "exists_one", "map", "filter", "has"];
/// Timestamp getters that need a zone (FS-EXPR-25).
const ZONED: [&str; 10] = [
    "getFullYear",
    "getMonth",
    "getDate",
    "getDayOfMonth",
    "getDayOfWeek",
    "getDayOfYear",
    "getHours",
    "getMinutes",
    "getSeconds",
    "getMilliseconds",
];

struct Walk<'a> {
    schema: &'a Schema,
    scope: &'a Scope,
    macros: &'a MacroCalls,
    types: &'a HashMap<i64, CelType>,
    /// Macro variables in scope, innermost last.
    bound: Vec<(String, Option<Ty>)>,
    errors: Vec<ExprError>,
    /// The recipe place.
    recipe: bool,
}

/// The namespaces of CEL's libraries and extensions. A call `ns.f(…)` whose `ns` is one of them and
/// not a name in scope is the function `ns.f`, as CEL resolves it; only `math` and `optional`
/// functions are in the profile (FS-EXPR-15, FS-EXPR-20).
const LIBRARY_NAMESPACES: [&str; 14] = [
    "base64", "cel", "cidr", "encoders", "ip", "lists", "math", "net", "optional", "proto",
    "regex", "sets", "strings", "time",
];

impl Walk<'_> {
    fn error(&mut self, rule: &'static str, span: &Range<usize>) -> &mut ExprError {
        self.errors.push(ExprError::new(rule, span.clone()));
        let last = self.errors.len() - 1;
        &mut self.errors[last]
    }

    fn cel(&self, e: &SpannedExpr) -> Option<&CelType> {
        self.types.get(&e.id)
    }

    /// The IR type of `e`, where the walk can know it: variables, record fields, items and unwrapped
    /// optionals keep their IR type (an enum stays an enum); otherwise the CEL type's IR type.
    fn ir(&self, e: &SpannedExpr) -> Option<Ty> {
        let known = match &e.node {
            Expr::Ident(name) => self
                .bound
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map_or_else(|| self.scope.get(name).cloned(), |(_, t)| t.clone()),
            Expr::Member { expr, field, .. } => match self.ir(expr) {
                Some(Ty::Record(r)) => self.schema.field(&r, field).cloned(),
                _ => None,
            },
            Expr::Index { expr, .. } => match self.ir(expr) {
                Some(Ty::List(item)) => Some(*item),
                Some(Ty::Map(_, value)) => Some(*value),
                _ => None,
            },
            Expr::Call { expr, .. } => match &expr.node {
                Expr::Member {
                    expr: receiver,
                    field,
                    ..
                } if field == "value" || field == "orValue" => match self.ir(receiver) {
                    Some(Ty::Optional(inner)) => Some(*inner),
                    _ => None,
                },
                _ => None,
            },
            Expr::Ternary { then_expr, .. } => self.ir(then_expr),
            _ => None,
        };
        known.or_else(|| self.cel(e).and_then(Ty::from_cel))
    }

    fn is_optional(&self, e: &SpannedExpr) -> bool {
        matches!(self.ir(e), Some(Ty::Optional(_)))
            || matches!(self.cel(e), Some(CelType::Optional(_)))
    }

    fn taken(&self, name: &str) -> bool {
        self.scope.taken(name) || self.bound.iter().any(|(n, _)| n == name)
    }

    fn walk(&mut self, e: &SpannedExpr, ctx: Ctx) {
        match &e.node {
            Expr::Null if !(ctx.whole && ctx.unit) => {
                self.error("expr/not-in-profile", &e.span)
                    .params
                    .push(("what", "null".into()));
            }
            Expr::UInt(_) => {
                self.error("expr/not-in-profile", &e.span)
                    .params
                    .push(("what", "unsigned literal".into()));
            }
            Expr::RootIdent(_) | Expr::Bind { .. } => {
                self.error("expr/not-in-profile", &e.span)
                    .params
                    .push(("what", "syntax".into()));
            }
            Expr::Ident(name) if TYPE_NAMES.contains(&name.as_str()) && !self.taken(name) => {
                self.error("expr/not-in-profile", &e.span)
                    .params
                    .push(("what", name.clone()));
            }
            Expr::List(items) => {
                for item in items {
                    if item.optional {
                        self.error("expr/not-in-profile", &item.expr.span)
                            .params
                            .push(("what", "[?…]".into()));
                    }
                    self.walk(&item.expr, Ctx::INNER);
                }
            }
            Expr::Map(entries) => self.map_literal(entries),
            Expr::Unary { expr, .. } => self.walk(expr, Ctx::INNER),
            Expr::Binary { op, left, right } => self.binary(*op, left, right),
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.walk(cond, Ctx::INNER);
                self.walk(then_expr, Ctx::INNER);
                self.walk(else_expr, Ctx::INNER);
            }
            Expr::Member { expr, optional, .. } | Expr::Index { expr, optional, .. } => {
                if *optional {
                    self.error("expr/not-in-profile", &e.span)
                        .params
                        .push(("what", "optional selection".into()));
                } else if self.is_optional(expr) {
                    // FS-EXPR-23: an optional is read only through its functions.
                    self.error("expr/no-overload", &e.span)
                        .params
                        .push(("function", "selection of an optional".into()));
                }
                self.walk(expr, Ctx::INNER);
                if let Expr::Index { index, .. } = &e.node {
                    self.walk(index, Ctx::INNER);
                }
            }
            Expr::Call { expr, args } => self.call(e, expr, args, ctx),
            Expr::Struct { type_name, fields } => self.construction(e, type_name, fields),
            Expr::Comprehension(_) => self.comprehension(e, ctx),
            Expr::MemberTestOnly { expr, field } => {
                if self.is_optional(expr) {
                    self.error("expr/no-overload", &e.span)
                        .params
                        .push(("function", "has on an optional".into()));
                }
                self.has(e, expr, field);
            }
            _ => {}
        }
    }

    /// FS-EXPR-16: no optional entries, no two equal constant keys.
    fn map_literal(&mut self, entries: &[cel_core::MapEntry]) {
        let mut keys = BTreeSet::new();
        for entry in entries {
            if entry.optional {
                self.error("expr/not-in-profile", &entry.key.span)
                    .params
                    .push(("what", "{?key: …}".into()));
            }
            let constant = match &entry.key.node {
                Expr::String(s) => Some(format!("s:{s}")),
                Expr::Int(i) => Some(format!("i:{i}")),
                Expr::Bool(b) => Some(format!("b:{b}")),
                _ => None,
            };
            if let Some(k) = constant
                && !keys.insert(k)
            {
                self.error("expr/duplicate-key", &entry.key.span);
            }
            self.walk(&entry.key, Ctx::INNER);
            self.walk(&entry.value, Ctx::INNER);
        }
    }

    fn enum_values(&self, e: &SpannedExpr) -> Option<(String, &[String])> {
        match self.ir(e)? {
            Ty::Enum(name) => self.schema.enums.get(&name).map(|v| (name, v.as_slice())),
            _ => None,
        }
    }

    /// A string literal that must name a value of the enum `name` (FS-EXPR-35).
    fn enum_literal(&mut self, literal: &SpannedExpr, name: &str, values: &[String]) {
        if let Expr::String(s) = &literal.node
            && !values.iter().any(|v| v == s)
        {
            let e = self.error("expr/enum-value", &literal.span);
            e.params.push(("enum", name.to_owned()));
            e.params.push(("value", s.clone()));
        }
    }

    fn binary(&mut self, op: BinaryOp, left: &SpannedExpr, right: &SpannedExpr) {
        match op {
            // FS-EXPR-19: enums, records, lists, maps and optionals are not ordered.
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                for side in [left, right] {
                    if matches!(self.ir(side), Some(Ty::Enum(_))) {
                        self.error("expr/no-overload", &side.span)
                            .params
                            .push(("function", "ordering".into()));
                    }
                }
            }
            // FS-EXPR-35, FS-EXPR-08.
            BinaryOp::Eq | BinaryOp::Ne => {
                for (a, b) in [(left, right), (right, left)] {
                    if let Some((name, values)) = self.enum_values(a) {
                        let values = values.to_vec();
                        self.enum_literal(b, &name, &values);
                    }
                }
                if let (Some(a), Some(b)) = (self.cel(left), self.cel(right))
                    && !comparable(a, b)
                {
                    let span = left.span.start..right.span.end;
                    self.error("expr/no-overload", &span)
                        .params
                        .push(("function", "==".into()));
                }
            }
            BinaryOp::In => {
                if let Some((name, values)) = self.enum_values(left)
                    && let Expr::List(items) = &right.node
                {
                    let values = values.to_vec();
                    for item in items {
                        self.enum_literal(&item.expr, &name, &values);
                    }
                }
                self.walk(left, Ctx::INNER);
                self.walk(right, Ctx::ORDER_FREE);
                return;
            }
            _ => {}
        }
        self.walk(left, Ctx::INNER);
        self.walk(right, Ctx::INNER);
    }

    fn call(&mut self, whole: &SpannedExpr, target: &SpannedExpr, args: &[SpannedExpr], ctx: Ctx) {
        let _ = ctx;
        match &target.node {
            Expr::Ident(name) => {
                if !GLOBAL.contains(&name.as_str()) {
                    self.error("expr/not-in-profile", &whole.span)
                        .params
                        .push(("what", name.clone()));
                }
                self.conversion(whole, name, args);
                let order_free = name == "size";
                for a in args {
                    self.walk(
                        a,
                        if order_free {
                            Ctx::ORDER_FREE
                        } else {
                            Ctx::INNER
                        },
                    );
                }
            }
            Expr::Member {
                expr: receiver,
                field: name,
                ..
            } => {
                let namespace = match &receiver.node {
                    Expr::Ident(ns) if !self.taken(ns) => Some(ns.as_str()),
                    _ => None,
                };
                if let Some(ns) = namespace
                    && LIBRARY_NAMESPACES.contains(&ns)
                {
                    if !NAMESPACED.contains(&(ns, name.as_str())) {
                        self.error("expr/not-in-profile", &whole.span)
                            .params
                            .push(("what", format!("{ns}.{name}")));
                    }
                } else {
                    if !RECEIVER.contains(&name.as_str()) {
                        self.error("expr/not-in-profile", &whole.span)
                            .params
                            .push(("what", name.clone()));
                    }
                    self.walk(
                        receiver,
                        if name == "size" {
                            Ctx::ORDER_FREE
                        } else {
                            Ctx::INNER
                        },
                    );
                    self.receiver_rules(whole, receiver, name, args);
                }
                for a in args {
                    self.walk(a, Ctx::INNER);
                }
            }
            _ => {
                self.error("expr/not-in-profile", &whole.span)
                    .params
                    .push(("what", "call".into()));
            }
        }
    }

    /// FS-EXPR-21: a conversion takes only the argument types its table lists.
    fn conversion(&mut self, whole: &SpannedExpr, name: &str, args: &[SpannedExpr]) {
        use Primitive as P;
        let accepted: &[P] = match name {
            "int" => &[P::Int, P::Double, P::String, P::Timestamp],
            "double" => &[P::Int, P::Double, P::String],
            "string" => &[
                P::String,
                P::Int,
                P::Double,
                P::Bool,
                P::Bytes,
                P::Timestamp,
                P::Duration,
            ],
            "bytes" => &[P::String, P::Bytes],
            "bool" => &[P::Bool, P::String],
            "timestamp" => &[P::String, P::Timestamp],
            "duration" => &[P::String, P::Duration],
            _ => return,
        };
        let [arg] = args else { return };
        let found = match self.ir(arg) {
            Some(Ty::Primitive(p)) => Some(p),
            Some(Ty::Enum(_)) => Some(P::String),
            Some(_) => None,
            None => return,
        };
        if !found.is_some_and(|p| accepted.contains(&p)) {
            self.error("expr/no-overload", &whole.span)
                .params
                .push(("function", name.to_owned()));
        }
    }

    /// FS-EXPR-24 patterns; FS-EXPR-25 zones.
    fn receiver_rules(
        &mut self,
        whole: &SpannedExpr,
        receiver: &SpannedExpr,
        name: &str,
        args: &[SpannedExpr],
    ) {
        if name == "matches" {
            match args.first().map(|a| (&a.node, &a.span)) {
                Some((Expr::String(pattern), span)) => {
                    if let Err(e) = regex::Regex::new(pattern) {
                        self.error("expr/regex", span)
                            .params
                            .push(("reason", e.to_string()));
                    }
                }
                Some((_, span)) => {
                    self.error("expr/regex", span)
                        .params
                        .push(("reason", "not a literal".into()));
                }
                None => {}
            }
        }
        if ZONED.contains(&name) && matches!(self.cel(receiver), Some(CelType::Timestamp)) {
            let zone = match args {
                [only] => match &only.node {
                    Expr::String(z) => Some(z.as_str()),
                    _ => None,
                },
                _ => None,
            };
            if !zone.is_some_and(valid_zone) {
                self.error("expr/zone", &whole.span);
            }
        }
    }

    /// FS-EXPR-17: a known record, every non-optional field once, no unknown field.
    fn construction(
        &mut self,
        whole: &SpannedExpr,
        type_name: &SpannedExpr,
        fields: &[cel_core::StructField],
    ) {
        let name = dotted(type_name);
        let mut given = BTreeSet::new();
        for f in fields {
            if f.optional {
                self.error("expr/not-in-profile", &f.value.span)
                    .params
                    .push(("what", "{?field: …}".into()));
            }
            if !given.insert(f.name.as_str()) {
                self.error("expr/duplicate-key", &f.value.span)
                    .params
                    .push(("field", f.name.clone()));
            }
            self.walk(&f.value, Ctx::INNER);
        }
        let Some(record) = name.as_deref().and_then(|n| self.schema.records.get(n)) else {
            let shown = name.unwrap_or_default();
            if shown.starts_with("google.protobuf.") {
                self.error("expr/not-in-profile", &type_name.span)
                    .params
                    .push(("what", shown));
            } else {
                // FS-EXPR-17: only a record type of the file is constructed.
                self.error("expr/undeclared", &type_name.span)
                    .params
                    .push(("name", shown));
            }
            return;
        };
        // FS-EXPR-35: a literal given to an enum field names one of its values.
        for f in fields {
            if let Some(Ty::Enum(e)) = record.field(&f.name)
                && let Some(values) = self.schema.enums.get(e)
            {
                let (e, values) = (e.clone(), values.clone());
                self.enum_literal(&f.value, &e, &values);
            }
        }
        let missing: Vec<String> = record
            .fields
            .iter()
            .filter(|(n, ty)| !matches!(ty, Ty::Optional(_)) && !given.contains(n.as_str()))
            .map(|(n, _)| n.clone())
            .collect();
        for field in missing {
            self.error("expr/missing-field", &whole.span)
                .params
                .push(("field", field));
        }
    }

    /// FS-EXPR-22: `has` on an optional record field or a map key.
    fn has(&mut self, whole: &SpannedExpr, operand: &SpannedExpr, field: &str) {
        if let Some(Ty::Record(r)) = self.ir(operand)
            && let Some(ty) = self.schema.field(&r, field)
            && !matches!(ty, Ty::Optional(_))
        {
            self.error("expr/has-always-true", &whole.span)
                .params
                .push(("field", field.to_owned()));
        }
        self.walk(operand, Ctx::INNER);
    }

    /// FS-EXPR-22, FS-EXPR-26, FS-EXPR-36: macros, through the call they were written as.
    fn comprehension(&mut self, e: &SpannedExpr, ctx: Ctx) {
        let Some(call) = self.macros.get(&e.id) else {
            self.error("expr/not-in-profile", &e.span)
                .params
                .push(("what", "comprehension".into()));
            return;
        };
        let Expr::Call { expr: target, args } = &call.node else {
            return;
        };
        let (receiver, name) = match &target.node {
            Expr::Member { expr, field, .. } => (Some(&**expr), field.as_str()),
            Expr::Ident(name) => (None, name.as_str()),
            _ => return,
        };
        if !MACROS.contains(&name) {
            self.error("expr/not-in-profile", &e.span)
                .params
                .push(("what", name.to_owned()));
            return;
        }
        // FS-EXPR-22: the one-variable forms only; `map` may take a filter.
        let arity_ok = match name {
            "map" => matches!(args.len(), 2 | 3),
            "has" => true,
            _ => args.len() == 2,
        };
        if !arity_ok {
            self.error("expr/not-in-profile", &e.span)
                .params
                .push(("what", format!("{name} with {} arguments", args.len())));
            return;
        }
        let Some(receiver) = receiver else { return };
        let ranges_over_map = matches!(self.cel(receiver), Some(CelType::Map(..)));
        if matches!(name, "map" | "filter") && ranges_over_map && !ctx.order_free && !self.recipe {
            self.error("expr/map-order", &e.span)
                .params
                .push(("macro", name.to_owned()));
        }
        let decides = matches!(name, "all" | "exists" | "exists_one");
        self.walk(receiver, if decides { Ctx::ORDER_FREE } else { Ctx::INNER });
        let Some((var, body)) = args.split_first() else {
            return;
        };
        let Expr::Ident(var) = &var.node else { return };
        if self.taken(var) {
            self.error("expr/shadowed-name", &e.span)
                .params
                .push(("name", var.clone()));
        }
        let item = self.ir(receiver).and_then(|t| t.iterated().cloned());
        self.bound.push((var.clone(), item));
        for b in body {
            self.walk(b, Ctx::INNER);
        }
        self.bound.pop();
    }
}

/// `a.b.C` from a dotted name expression.
fn dotted(e: &SpannedExpr) -> Option<String> {
    match &e.node {
        Expr::Ident(n) => Some(n.clone()),
        Expr::Member { expr, field, .. } => dotted(expr).map(|p| format!("{p}.{field}")),
        _ => None,
    }
}

/// `"UTC"` or a fixed offset `±HH:MM` (FS-EXPR-25).
fn valid_zone(zone: &str) -> bool {
    if zone == "UTC" {
        return true;
    }
    let b = zone.as_bytes();
    b.len() == 6
        && matches!(b[0], b'+' | b'-')
        && b[1].is_ascii_digit()
        && b[2].is_ascii_digit()
        && b[3] == b':'
        && b[4].is_ascii_digit()
        && b[5].is_ascii_digit()
        && (b[1] - b'0') * 10 + (b[2] - b'0') <= 23
        && (b[4] - b'0') * 10 + (b[5] - b'0') <= 59
}

fn has_dyn(t: &CelType) -> bool {
    match t {
        CelType::Dyn => true,
        CelType::List(i) => has_dyn(i),
        CelType::Map(k, v) => has_dyn(k) || has_dyn(v),
        other => other.optional_inner().is_some_and(has_dyn),
    }
}

/// Whether `==` applies to two values of these types (FS-EXPR-08).
fn comparable(a: &CelType, b: &CelType) -> bool {
    a == b
        || matches!(
            (a, b),
            (CelType::Int, CelType::Double) | (CelType::Double, CelType::Int)
        )
        || has_dyn(a)
        || has_dyn(b)
}

/// The literal forms FS-EXPR-34 accepts for any type of their kind.
fn is_empty_list(e: &SpannedExpr) -> bool {
    matches!(&e.node, Expr::List(items) if items.is_empty())
}

fn is_empty_map(e: &SpannedExpr) -> bool {
    matches!(&e.node, Expr::Map(entries) if entries.is_empty())
}

fn is_none(e: &SpannedExpr) -> bool {
    matches!(&e.node, Expr::Call { expr, args } if args.is_empty()
        && matches!(&expr.node, Expr::Member { expr: ns, field, .. }
            if field == "none" && matches!(&ns.node, Expr::Ident(n) if n == "optional")))
}

/// The string literals an expression is made of, when it is a literal or a conditional of literals.
fn literals(e: &SpannedExpr) -> Option<Vec<&SpannedExpr>> {
    match &e.node {
        Expr::String(_) => Some(vec![e]),
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            let mut all = literals(then_expr)?;
            all.extend(literals(else_expr)?);
            Some(all)
        }
        _ => None,
    }
}

/// FS-EXPR-34: the type found must be the expected one, with its allowances.
fn expected_type(walk: &Walk<'_>, e: &SpannedExpr, expected: &Expected) -> Result<Ty, ExprError> {
    let found = walk.ir(e);
    if walk.recipe && walk.cel(e).is_some_and(has_dyn) {
        // A `json` value: its kind is checked when it is evaluated (FS-PACK-32).
        return Ok(match (expected, found) {
            (Expected::Is(want), _) => want.clone(),
            (_, Some(t)) => t,
            (_, None) => Ty::Unit,
        });
    }
    let shown = found
        .as_ref()
        .map_or_else(|| "dyn".to_owned(), ToString::to_string);
    let mismatch = |want: &str| {
        ExprError::new("expr/type-mismatch", e.span.clone())
            .with("expected", want)
            .with("found", shown.clone())
            .place()
    };
    match expected {
        Expected::Is(want) => {
            if found.as_ref() == Some(want) {
                return Ok(want.clone());
            }
            let fits = match want {
                Ty::Enum(name) => match literals(e) {
                    Some(lits) => {
                        let values = walk.schema.enums.get(name).map_or(&[][..], Vec::as_slice);
                        if let Some(bad) = lits
                            .iter()
                            .find(|l| !matches!(&l.node, Expr::String(s) if values.contains(s)))
                        {
                            return Err(ExprError::new("expr/enum-value", bad.span.clone())
                                .with("enum", name.clone()));
                        }
                        true
                    }
                    None => false,
                },
                Ty::Primitive(Primitive::String) => matches!(found, Some(Ty::Enum(_))),
                Ty::List(_) => is_empty_list(e),
                Ty::Map(..) => is_empty_map(e),
                Ty::Optional(_) => is_none(e),
                _ => false,
            };
            if fits {
                Ok(want.clone())
            } else {
                Err(mismatch(&want.to_string()))
            }
        }
        Expected::AnyList => match found {
            Some(list @ Ty::List(_)) => Ok(list),
            _ => Err(mismatch("list")),
        },
        Expected::Text => match found {
            Some(t @ (Ty::Primitive(_) | Ty::Enum(_))) => Ok(t),
            _ => Err(mismatch("a value that can be shown")),
        },
        Expected::Key => match found {
            Some(t @ (Ty::Primitive(Primitive::String | Primitive::Int) | Ty::Enum(_))) => Ok(t),
            _ => Err(mismatch("string, int or enum")),
        },
        Expected::Any => found.ok_or_else(|| mismatch("a value of an IR type")),
    }
}
