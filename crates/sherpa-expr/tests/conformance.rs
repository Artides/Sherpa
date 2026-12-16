//! FS-EXPR-40: the cel-conformance suites (pinned in `tests/cel-conformance/README.md`) run over the
//! profile. A test the profile covers must give cel-spec's result; a test the profile leaves out must
//! be listed in `exclusions.txt` with the rule of `03-expressions.md` that leaves it out, and only
//! then. `SHERPA_BLESS=1` rewrites the list from the run.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

#[path = "conformance/textproto.rs"]
mod textproto;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sherpa_expr::{EvalKind, Expected, ExprEnv, Key, Primitive, Schema, Scope, Ty, Val};
use textproto::{Field, Msg};

/// What one test gave.
#[derive(Debug, Clone, PartialEq)]
enum Outcome {
    /// It gave cel-spec's result.
    Pass,
    /// It did not.
    Fail(String),
    /// The profile leaves it out: the rule, and what showed it.
    Excluded(&'static str, String),
}

#[derive(Debug, Clone)]
struct Case {
    key: String,
    outcome: Outcome,
}

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cel-conformance")
}

/// Why a value or a type is outside the profile.
type Out = (&'static str, String);

fn out<T>(rule: &'static str, why: impl Into<String>) -> Result<T, Out> {
    Err((rule, why.into()))
}

fn int(word: &str) -> Option<i64> {
    match word.strip_prefix("0x") {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => word.parse().ok(),
    }
}

fn word(f: &Field) -> Option<&str> {
    match f {
        Field::Word(w) => Some(w),
        _ => None,
    }
}

fn ty_of(t: &Msg) -> Result<Ty, Out> {
    if let Some(p) = t.get("primitive").and_then(word) {
        return Ok(match p {
            "INT64" => Ty::INT,
            "DOUBLE" => Ty::DOUBLE,
            "STRING" => Ty::STRING,
            "BOOL" => Ty::BOOL,
            "BYTES" => Ty::Primitive(Primitive::Bytes),
            other => return out("FS-EXPR-16", format!("type {other}")),
        });
    }
    if let Some(w) = t.get("well_known").and_then(word) {
        return Ok(match w {
            "TIMESTAMP" => Ty::Primitive(Primitive::Timestamp),
            "DURATION" => Ty::Primitive(Primitive::Duration),
            other => return out("FS-EXPR-15", format!("type {other}")),
        });
    }
    if let Some(m) = t.text("message_type") {
        return Ok(match m.as_str() {
            "google.protobuf.Timestamp" => Ty::Primitive(Primitive::Timestamp),
            "google.protobuf.Duration" => Ty::Primitive(Primitive::Duration),
            other => return out("FS-EXPR-07", format!("message type {other}")),
        });
    }
    if let Some(l) = t.msg("list_type") {
        return Ok(Ty::list(ty_of(
            l.msg("elem_type").unwrap_or(&Msg::default()),
        )?));
    }
    if let Some(m) = t.msg("map_type") {
        let key = ty_of(m.msg("key_type").unwrap_or(&Msg::default()))?;
        if key != Ty::STRING {
            return out("FS-EXPR-04", format!("map key {key}"));
        }
        let value = ty_of(m.msg("value_type").unwrap_or(&Msg::default()))?;
        return Ok(Ty::Map(Box::new(key), Box::new(value)));
    }
    let kind = t.0.first().map_or("an empty type", |(k, _)| k.as_str());
    out("FS-EXPR-15", format!("type {kind}"))
}

/// The nanoseconds of a `google.protobuf.Timestamp` or `Duration` message.
fn nanos(m: &Msg) -> i128 {
    let seconds = m.get("seconds").and_then(word).and_then(int).unwrap_or(0);
    let nanos = m.get("nanos").and_then(word).and_then(int).unwrap_or(0);
    i128::from(seconds) * 1_000_000_000 + i128::from(nanos)
}

fn val_of(v: &Msg) -> Result<Val, Out> {
    let Some((name, field)) = v.0.first() else {
        return out("FS-EXPR-15", "an empty value");
    };
    Ok(match (name.as_str(), field) {
        ("int64_value", Field::Word(w)) => Val::Int(int(w).unwrap()),
        ("double_value", Field::Word(w)) => Val::Double(match w.as_str() {
            "inf" | "infinity" => f64::INFINITY,
            "-inf" | "-infinity" => f64::NEG_INFINITY,
            "nan" => f64::NAN,
            other => other.trim_end_matches(['f', 'F']).parse().unwrap(),
        }),
        ("string_value", Field::Bytes(b)) => match String::from_utf8(b.clone()) {
            Ok(s) => Val::String(s),
            Err(_) => return out("FS-EXPR-24", "a string that is not UTF-8"),
        },
        ("bytes_value", Field::Bytes(b)) => Val::Bytes(b.clone()),
        ("bool_value", Field::Word(w)) => Val::Bool(w == "true"),
        ("list_value", Field::Msg(l)) => Val::List(
            l.all("values")
                .map(|f| match f {
                    Field::Msg(m) => val_of(m),
                    _ => out("FS-EXPR-15", "a list item"),
                })
                .collect::<Result<_, _>>()?,
        ),
        ("map_value", Field::Msg(m)) => {
            let mut map = BTreeMap::new();
            for entry in m.all("entries") {
                let Field::Msg(e) = entry else { continue };
                let key = match val_of(e.msg("key").unwrap())? {
                    Val::String(s) => Key::String(s),
                    other => return out("FS-EXPR-04", format!("map key {other:?}")),
                };
                map.insert(key, val_of(e.msg("value").unwrap())?);
            }
            Val::Map(map)
        }
        ("object_value", Field::Msg(o)) => match o.0.first() {
            Some((url, Field::Msg(inner))) if url.ends_with("/google.protobuf.Timestamp]") => {
                Val::Timestamp(nanos(inner))
            }
            Some((url, Field::Msg(inner))) if url.ends_with("/google.protobuf.Duration]") => {
                Val::Duration(nanos(inner))
            }
            Some((url, _)) => return out("FS-EXPR-07", format!("message {url}")),
            None => return out("FS-EXPR-07", "an empty message"),
        },
        ("uint64_value", _) => return out("FS-EXPR-16", "a uint value"),
        ("null_value", _) => return out("FS-EXPR-16", "a null value"),
        ("type_value", _) => return out("FS-EXPR-15", "a type value"),
        ("enum_value", _) => return out("FS-EXPR-07", "a protobuf enum value"),
        (other, _) => return out("FS-EXPR-15", format!("value {other}")),
    })
}

/// The IR type of a bound value, for a variable the test declares no type for.
fn ty_of_val(v: &Val) -> Result<Ty, Out> {
    Ok(match v {
        Val::Int(_) => Ty::INT,
        Val::Double(_) => Ty::DOUBLE,
        Val::String(_) => Ty::STRING,
        Val::Bool(_) => Ty::BOOL,
        Val::Bytes(_) => Ty::Primitive(Primitive::Bytes),
        Val::Timestamp(_) => Ty::Primitive(Primitive::Timestamp),
        Val::Duration(_) => Ty::Primitive(Primitive::Duration),
        Val::List(items) => match items.first() {
            Some(first) => Ty::list(ty_of_val(first)?),
            None => return out("FS-EXPR-07", "an untyped empty list"),
        },
        Val::Map(map) => match map.values().next() {
            Some(first) => Ty::Map(Box::new(Ty::STRING), Box::new(ty_of_val(first)?)),
            None => return out("FS-EXPR-07", "an untyped empty map"),
        },
        other => return out("FS-EXPR-07", format!("value {other:?}")),
    })
}

/// The rule that makes a refusal a profile exclusion; `None` when a refusal is a fault.
fn rule_of(e: &sherpa_expr::ExprError) -> Option<&'static str> {
    let param = |k: &str| {
        e.params
            .iter()
            .find(|(n, _)| *n == k)
            .map_or("", |(_, v)| v.as_str())
    };
    Some(match e.rule {
        "expr/not-in-profile" if matches!(param("what"), "unsigned literal" | "null") => {
            "FS-EXPR-16"
        }
        "expr/not-in-profile" => "FS-EXPR-15",
        "expr/duplicate-key" => "FS-EXPR-16",
        "expr/no-overload" if param("function").contains("optional") => "FS-EXPR-23",
        "expr/no-overload"
            if matches!(
                param("function"),
                "int" | "double" | "string" | "bytes" | "bool" | "timestamp" | "duration"
            ) =>
        {
            "FS-EXPR-21"
        }
        "expr/no-overload" if param("function") == "ordering" => "FS-EXPR-19",
        "expr/no-overload" => "FS-EXPR-18",
        "expr/has-always-true" | "expr/shadowed-name" => "FS-EXPR-22",
        "expr/regex" => "FS-EXPR-24",
        "expr/zone" => "FS-EXPR-25",
        "expr/map-order" => "FS-EXPR-26",
        // An untyped or mixed literal (`[]`, `[1, "a"]`): every item and field has an IR type.
        "expr/type-mismatch" if param("found") == "dyn" => "FS-EXPR-07",
        "expr/type-mismatch" => "FS-EXPR-34",
        "expr/type-map-key" => "FS-EXPR-04",
        "expr/too-complex" => "FS-EXPR-38",
        _ => return None,
    })
}

/// Equal as cel-spec's results are compared: NaN equals NaN here, so a NaN result can be checked.
fn same(a: &Val, b: &Val) -> bool {
    match (a, b) {
        // Exact equality, as cel-spec compares results; NaN matches NaN.
        (Val::Double(x), Val::Double(y)) => {
            x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan())
        }
        (Val::List(x), Val::List(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        (Val::Map(x), Val::Map(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((ka, va), (kb, vb))| ka == kb && same(va, vb))
        }
        _ => a == b,
    }
}

enum Want {
    Value(Val),
    Error,
    CheckOnly,
}

fn run_test(env: &ExprEnv, test: &Msg) -> Outcome {
    match try_test(env, test) {
        Ok(outcome) => outcome,
        Err((rule, why)) => Outcome::Excluded(rule, why),
    }
}

fn try_test(env: &ExprEnv, test: &Msg) -> Result<Outcome, Out> {
    let expr = test.text("expr").unwrap_or_default();
    let container = test.text("container").filter(|c| !c.is_empty());
    // The suites' protobuf messages are no IR types; the profile has records only.
    if [
        "TestAllTypes",
        "NestedTestAllTypes",
        "TestRequired",
        "cel.expr.conformance",
    ]
    .iter()
    .any(|m| expr.contains(m))
    {
        return out("FS-EXPR-07", "a protobuf message of the suites");
    }
    if test.get("unknown").is_some() || test.get("any_unknowns").is_some() {
        return out("FS-EXPR-15", "unknown values");
    }
    let mut scope = Scope::new();
    let mut declared = BTreeSet::new();
    for decl in test.all("type_env") {
        let Field::Msg(decl) = decl else { continue };
        let name = decl.text("name").unwrap_or_default();
        if name.contains('.') {
            // An IR scope holds plain names only.
            return out("FS-EXPR-27", format!("qualified variable {name}"));
        }
        if decl.get("function").is_some() {
            return out("FS-EXPR-15", format!("declared function {name}"));
        }
        let ty = ty_of(
            decl.msg("ident")
                .and_then(|i| i.msg("type"))
                .unwrap_or(&Msg::default()),
        )?;
        declared.insert(name.clone());
        scope = scope.with(name, ty);
    }
    let mut vars = Vec::new();
    for binding in test.all("bindings") {
        let Field::Msg(b) = binding else { continue };
        let name = b.text("key").unwrap_or_default();
        if name.contains('.') {
            return out("FS-EXPR-27", format!("qualified variable {name}"));
        }
        let value = b
            .msg("value")
            .and_then(|v| v.msg("value"))
            .map_or_else(|| out("FS-EXPR-15", "an unbound value"), val_of)?;
        if !declared.contains(&name) {
            scope = scope.with(name.clone(), ty_of_val(&value)?);
        }
        vars.push((name, value));
    }
    let want = if test.flag("check_only") {
        Want::CheckOnly
    } else if let Some(v) = test.msg("value") {
        Want::Value(val_of(v)?)
    } else if let Some(t) = test.msg("typed_result") {
        match t.msg("result") {
            Some(v) => Want::Value(val_of(v)?),
            None => Want::CheckOnly,
        }
    } else if test.get("eval_error").is_some() || test.get("any_eval_errors").is_some() {
        Want::Error
    } else {
        Want::Value(Val::Bool(true))
    };
    let checked = match env.check(&expr, &scope, &Expected::Any) {
        Ok(c) => c,
        Err(errors) => {
            if matches!(want, Want::Error) {
                return Ok(Outcome::Pass);
            }
            let first = &errors[0];
            let shown = format!("{} at {:?} {:?}", first.rule, first.span, first.params);
            return match rule_of(first) {
                Some(rule) => Ok(Outcome::Excluded(rule, shown)),
                // The test runs an expression no checker accepts; the profile checks every one.
                None if test.flag("disable_check") => Ok(Outcome::Excluded("FS-EXPR-33", shown)),
                // A name only the test's container resolves; an IR scope has no containers.
                None if container.is_some() && first.rule == "expr/undeclared" => Ok(
                    Outcome::Excluded("FS-EXPR-27", format!("container {container:?}: {shown}")),
                ),
                None => Ok(Outcome::Fail(format!("refused: {shown}"))),
            };
        }
    };
    if matches!(want, Want::CheckOnly) {
        return Ok(Outcome::Pass);
    }
    Ok(match (env.eval(&checked, vars), want) {
        (Err(_), Want::Error) | (_, Want::CheckOnly) => Outcome::Pass,
        (Ok(v), Want::Error) => Outcome::Fail(format!("gave {v:?}, expected an error")),
        (Ok(v), Want::Value(w)) if same(&v, &w) => Outcome::Pass,
        (Ok(v), Want::Value(w)) => Outcome::Fail(format!("gave {v:?}, expected {w:?}")),
        (Err(e), Want::Value(_)) if e.kind == EvalKind::Precision => {
            Outcome::Excluded("FS-EXPR-10", format!("{} at {:?}", e.kind.rule(), e.span))
        }
        (Err(e), Want::Value(w)) => {
            Outcome::Fail(format!("{} at {:?}, expected {w:?}", e.kind.rule(), e.span))
        }
    })
}

fn run_all() -> &'static [Case] {
    static CASES: OnceLock<Vec<Case>> = OnceLock::new();
    CASES.get_or_init(|| {
        let env = ExprEnv::new(Schema::default());
        let mut files: Vec<_> = std::fs::read_dir(data().join("testdata"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "textproto"))
            .collect();
        files.sort();
        let mut cases = Vec::new();
        for path in files {
            let source = std::fs::read_to_string(&path).unwrap();
            let file =
                textproto::parse(&source).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let file_name = file.text("name").unwrap_or_default();
            for section in file.all("section") {
                let Field::Msg(section) = section else {
                    continue;
                };
                let section_name = section.text("name").unwrap_or_default();
                for test in section.all("test") {
                    let Field::Msg(test) = test else { continue };
                    let key = format!(
                        "{file_name}/{section_name}/{}",
                        test.text("name").unwrap_or_default()
                    );
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        run_test(&env, test)
                    }))
                    .unwrap_or_else(|_| Outcome::Fail("the engine panicked".into()));
                    cases.push(Case { key, outcome });
                }
            }
        }
        cases
    })
}

/// The exclusion list: `file/section/test` to the rule it names.
fn read_exclusions(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let mut parts = l.split('\t');
            Some((parts.next()?.to_owned(), parts.next()?.to_owned()))
        })
        .collect()
}

fn write_exclusions(cases: &[Case]) -> String {
    let mut out = String::from(
        "# Tests of the cel-conformance suites the CEL profile leaves out (FS-EXPR-40).\n\
         # file/section/test<TAB>rule<TAB>refusal. Written by cargo xtask cel-conformance --bless.\n",
    );
    for case in cases {
        if let Outcome::Excluded(rule, why) = &case.outcome {
            let why = why.replace(['\t', '\n'], " ");
            let _ = writeln!(out, "{}\t{rule}\t{why}", case.key);
        }
    }
    out
}

/// The rule IDs of `03-expressions.md`.
fn expr_rules() -> BTreeSet<String> {
    let spec =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/rewrite/spec/03-expressions.md");
    std::fs::read_to_string(spec)
        .unwrap()
        .lines()
        .filter_map(|l| l.strip_prefix("#### "))
        .filter_map(|l| l.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

/// Every problem of a run against an exclusion list.
fn verdict(cases: &[Case], exclusions: &BTreeMap<String, String>) -> Vec<String> {
    let rules = expr_rules();
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for case in cases {
        seen.insert(case.key.as_str());
        let listed = exclusions.get(&case.key);
        match (&case.outcome, listed) {
            (Outcome::Excluded(rule, _), Some(named)) if named != rule => {
                problems.push(format!(
                    "{}: listed under {named}, left out by {rule}",
                    case.key
                ));
            }
            (Outcome::Pass, None) | (Outcome::Excluded(..), Some(_)) => {}
            (Outcome::Pass, Some(_)) => {
                problems.push(format!("{}: listed, but the profile covers it", case.key));
            }
            (Outcome::Fail(why), _) => problems.push(format!("{}: {why}", case.key)),
            (Outcome::Excluded(rule, why), None) => {
                problems.push(format!(
                    "{}: left out by {rule} ({why}) but not listed",
                    case.key
                ));
            }
        }
        if let Some(named) = listed
            && !rules.contains(named)
        {
            problems.push(format!(
                "{}: {named} is not a rule of 03-expressions.md",
                case.key
            ));
        }
    }
    for key in exclusions.keys() {
        if !seen.contains(key.as_str()) {
            problems.push(format!("{key}: listed, but no such test"));
        }
    }
    problems
}

// spec: FS-EXPR-40
#[test]
fn fs_expr_40_conformance_subset_passes() {
    let cases = run_all();
    let file = data().join("exclusions.txt");
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::write(&file, write_exclusions(cases)).unwrap();
    }
    let exclusions = read_exclusions(&std::fs::read_to_string(&file).unwrap_or_default());
    let problems = verdict(cases, &exclusions);
    let passed = cases.iter().filter(|c| c.outcome == Outcome::Pass).count();
    assert!(
        problems.is_empty(),
        "{} of {} tests passed, {} problems:\n{}",
        passed,
        cases.len(),
        problems.len(),
        problems.join("\n")
    );
    assert!(passed > 0);
}

// spec: FS-EXPR-40
#[test]
fn fs_expr_40_exclusion_list_is_minimal() {
    let cases = run_all();
    let covered = cases.iter().find(|c| c.outcome == Outcome::Pass).unwrap();
    let mut exclusions: BTreeMap<String, String> = cases
        .iter()
        .filter_map(|c| match &c.outcome {
            Outcome::Excluded(rule, _) => Some((c.key.clone(), (*rule).to_owned())),
            _ => None,
        })
        .collect();
    exclusions.insert(covered.key.clone(), "FS-EXPR-15".into());
    let problems = verdict(cases, &exclusions);
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with(&covered.key) && p.contains("covers it")),
        "{problems:?}"
    );
}
