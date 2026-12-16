//! Spike: CEL by the specification (plan §3.7), with `cel-core` and with `cel`.
//! What the engine needs: a checker that knows IR record types, deterministic maps, spec semantics.

use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use cel_core::{
    CelType, CompileError, Env, MapActivation, MessageValue, ProtoRegistry, ProtoTypeResolver,
    ResolvedProtoType, StructFieldValue, Value,
};

fn eval(env: &Env, src: &str) -> Result<Value, String> {
    let ast = env.compile(src).map_err(|e| format!("{e:?}"))?;
    let program = env.program(&ast).map_err(|e| format!("{e:?}"))?;
    Ok(program.eval(&MapActivation::new()))
}

fn std_env() -> Env {
    Env::with_standard_library()
}

#[test]
fn strings_count_code_points() {
    let v = eval(&std_env(), "size('😀abc')").unwrap();
    println!("size('😀abc') = {v:?}");
    assert!(matches!(v, Value::Int(4)));
}

#[test]
fn int_overflow_is_an_error() {
    let v = eval(&std_env(), "9223372036854775807 + 1").unwrap();
    println!("overflow = {v:?}");
    assert!(matches!(v, Value::Error(_)));
}

#[test]
fn mixed_numeric_equality() {
    let r = eval(&std_env(), "1 == 1.0");
    println!("1 == 1.0 -> {r:?}");
    let r = eval(&std_env(), "dyn(1) == 1.0");
    println!("dyn(1) == 1.0 -> {r:?}");
    let r = eval(&std_env(), "1 < 1.5");
    println!("1 < 1.5 -> {r:?}");
}

#[test]
fn map_iteration_is_deterministic() {
    let v = eval(&std_env(), "{'b': 1, 'a': 2, 'c': 3}.map(k, k)").unwrap();
    println!("map keys = {v:?}");
    let again = eval(&std_env(), "{'c': 3, 'a': 2, 'b': 1}.map(k, k)").unwrap();
    assert_eq!(format!("{v:?}"), format!("{again:?}"));
}

#[test]
fn matches_is_re2() {
    let ok = eval(&std_env(), "'abc'.matches('^a.c$')").unwrap();
    println!("matches = {ok:?}");
    let look = eval(&std_env(), "'abc'.matches('a(?=b)')");
    println!("lookahead = {look:?}");
}

#[test]
fn time() {
    let v = eval(
        &std_env(),
        "timestamp('2026-01-01T00:00:00Z') + duration('1h') == timestamp('2026-01-01T01:00:00Z')",
    )
    .unwrap();
    println!("time = {v:?}");
    assert!(matches!(v, Value::Bool(true)));
}

#[test]
fn errors_have_spans() {
    let env = std_env().with_variable("x", CelType::Int);
    match env.compile("x + 'a'") {
        Err(CompileError::Check(errors)) => {
            for e in &errors {
                println!("check error: {e:?}");
            }
        }
        other => panic!("expected a check error, got {other:?}"),
    }
    match env.compile("x +") {
        Err(e) => println!("parse error: {e:?}"),
        Ok(_) => panic!("expected a parse error"),
    }
}

// ---- IR record types through the resolver ----

/// A record type of the IR, as the engine would declare it to CEL.
#[derive(Debug)]
struct Records {
    types: BTreeMap<String, BTreeMap<String, CelType>>,
}

#[derive(Debug, Clone)]
struct Record {
    type_name: String,
    fields: BTreeMap<String, Value>,
}

impl MessageValue for Record {
    fn type_name(&self) -> &str {
        &self.type_name
    }
    fn eq_message(&self, other: &dyn MessageValue) -> bool {
        other
            .as_any()
            .downcast_ref::<Record>()
            .is_some_and(|o| o.type_name == self.type_name && format!("{:?}", o.fields) == format!("{:?}", self.fields))
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn clone_boxed(&self) -> Box<dyn MessageValue> {
        Box::new(self.clone())
    }
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.type_name)
    }
}

impl ProtoTypeResolver for Records {
    fn get_field_type(&self, message: &str, field: &str) -> Option<CelType> {
        self.types.get(message)?.get(field).cloned()
    }
    fn has_message(&self, message: &str) -> bool {
        self.types.contains_key(message)
    }
    fn is_extension(&self, _: &str, _: &str) -> bool {
        false
    }
    fn get_enum_value(&self, _: &str, _: &str) -> Option<i32> {
        None
    }
    fn resolve_qualified(&self, parts: &[&str], _: &str) -> Option<ResolvedProtoType> {
        let name = parts.join(".");
        self.types.contains_key(&name).then(|| ResolvedProtoType::Message {
            cel_type: CelType::Message(name.clone().into()),
            name,
        })
    }
    fn resolve_message_name(&self, name: &str, _: &str) -> Option<String> {
        self.types.contains_key(name).then(|| name.to_owned())
    }
    fn message_field_names(&self, message: &str) -> Option<Vec<String>> {
        Some(self.types.get(message)?.keys().cloned().collect())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl ProtoRegistry for Records {
    fn construct_message(&self, type_name: &str, fields: &[StructFieldValue], _: bool) -> Value {
        Value::Message(Box::new(Record {
            type_name: type_name.to_owned(),
            fields: fields.iter().map(|f| (f.name.clone(), f.value.clone())).collect(),
        }))
    }
    fn message_field_access(&self, msg: &dyn MessageValue, field: &str, _: bool, _: bool) -> Value {
        msg.as_any()
            .downcast_ref::<Record>()
            .and_then(|r| r.fields.get(field).cloned())
            .unwrap_or(Value::Null)
    }
    fn message_has_field(&self, msg: &dyn MessageValue, field: &str) -> Value {
        Value::Bool(msg.as_any().downcast_ref::<Record>().is_some_and(|r| r.fields.contains_key(field)))
    }
    fn get_extension_value(&self, _: &dyn MessageValue, _: &str, _: bool, _: bool) -> Option<Value> {
        None
    }
    fn has_extension(&self, _: &dyn MessageValue, _: &str) -> Option<bool> {
        None
    }
}

fn record_env() -> Env {
    let mut note = BTreeMap::new();
    note.insert("title".to_owned(), CelType::String);
    note.insert("pinned".to_owned(), CelType::Bool);
    note.insert("tags".to_owned(), CelType::list(CelType::String));
    let mut types = BTreeMap::new();
    types.insert("lend.Loan".to_owned(), note);
    Env::with_standard_library()
        .with_proto_registry(Arc::new(Records { types }))
        .with_variable("loan", CelType::Message("lend.Loan".into()))
}

#[test]
fn record_fields_are_type_checked() {
    let env = record_env();
    let ast = env.compile("loan.title.size() > 0 && !loan.pinned").unwrap();
    println!("result type = {:?}", ast.result_type());
    let bad = env.compile("loan.nope");
    println!("unknown field -> {bad:?}");
    assert!(bad.is_err());
    let wrong = env.compile("loan.title + 1");
    println!("wrong type -> {wrong:?}");
    assert!(wrong.is_err());
}

#[test]
fn record_values_evaluate() {
    let env = record_env();
    let ast = env.compile("loan.title.size() > 0 && 'x' in loan.tags").unwrap();
    let program = env.program(&ast).unwrap();
    let mut act = MapActivation::new();
    act.insert(
        "loan",
        Value::Message(Box::new(Record {
            type_name: "lend.Loan".into(),
            fields: [
                ("title".to_owned(), Value::from("Drill")),
                ("pinned".to_owned(), Value::Bool(false)),
                ("tags".to_owned(), Value::from(vec![Value::from("x")])),
            ]
            .into_iter()
            .collect(),
        })),
    );
    let v = program.eval(&act);
    println!("record eval = {v:?}");
    assert!(matches!(v, Value::Bool(true)));
    let built = env.compile("lend.Loan{title: 'Saw', pinned: true}.title");
    println!("construct -> {:?}", built.as_ref().map(|a| a.result_type().cloned()));
    if let Ok(a) = built {
        println!("construct eval = {:?}", env.program(&a).unwrap().eval(&MapActivation::new()));
    }
}

// ---- the `cel` crate, for comparison ----

#[test]
fn cel_crate_maps() {
    let p = cel::Program::compile("{'b': 1, 'a': 2, 'c': 3}.map(k, k)").unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..20 {
        seen.insert(format!("{:?}", p.execute(&cel::Context::default()).unwrap()));
    }
    println!("cel crate map orders over 20 runs: {seen:?}");
    let s = cel::Program::compile("size('😀abc')").unwrap();
    println!("cel crate size = {:?}", s.execute(&cel::Context::default()));
}
