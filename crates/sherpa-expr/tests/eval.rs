//! Evaluation and wire forms (03-expressions.md, FS-EXPR-08…14, FS-EXPR-18…27, FS-EXPR-39).
#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;

use serde_json::json;
use sherpa_expr::{
    EvalKind, Expected, ExprEnv, Key, Primitive, Record, RecordVal, Schema, Scope, Ty, Val,
    from_wire, to_wire,
};

fn loan() -> Ty {
    Ty::Record("Loan".into())
}

fn schema() -> Schema {
    let mut schema = Schema::default();
    schema.records.insert(
        "Loan".into(),
        Record {
            fields: vec![
                ("id".into(), Ty::STRING),
                ("title".into(), Ty::STRING),
                ("status".into(), Ty::Enum("LoanStatus".into())),
                (
                    "returnedAt".into(),
                    Ty::optional(Ty::Primitive(Primitive::Timestamp)),
                ),
            ],
        },
    );
    schema
        .enums
        .insert("LoanStatus".into(), vec!["lent".into(), "returned".into()]);
    schema
}

fn tags(n: usize) -> Val {
    Val::List((0..n).map(|i| Val::String(format!("t{i}"))).collect())
}

fn scope() -> Scope {
    Scope::new()
        .with("tags", Ty::list(Ty::STRING))
        .with("zero", Ty::INT)
        .with("title", Ty::STRING)
        .with("loan", loan())
}

fn vars() -> Vec<(String, Val)> {
    let loan = RecordVal {
        ty: "Loan".into(),
        fields: [
            ("id".into(), Val::String("l1".into())),
            ("title".into(), Val::String("Drill".into())),
            ("status".into(), Val::String("lent".into())),
        ]
        .into(),
    };
    vec![
        ("tags".into(), tags(2)),
        ("zero".into(), Val::Int(0)),
        ("title".into(), Val::String("héllo wörld".into())),
        ("loan".into(), Val::Record(loan)),
    ]
}

/// Checks `source` against `ty`, then evaluates it.
fn run(source: &str, ty: Ty) -> Result<Val, (EvalKind, String)> {
    let env = ExprEnv::new(schema());
    let checked = env
        .check(source, &scope(), &Expected::Is(ty))
        .unwrap_or_else(|e| panic!("{source}: {e:#?}"));
    env.eval(&checked, vars())
        .map_err(|e| (e.kind, source[e.span].to_owned()))
}

#[track_caller]
fn value(source: &str, ty: Ty) -> Val {
    run(source, ty).unwrap_or_else(|e| panic!("{source}: {e:?}"))
}

#[track_caller]
fn fails(source: &str, ty: Ty, kind: EvalKind, at: &str) {
    assert_eq!(run(source, ty), Err((kind, at.to_owned())), "{source}");
}

fn b(source: &str) -> bool {
    match value(source, Ty::BOOL) {
        Val::Bool(b) => b,
        other => panic!("{other:?}"),
    }
}

// spec: FS-EXPR-08
#[test]
fn fs_expr_08_records_compare_by_fields() {
    assert!(b(
        r#"loan == Loan{id: "l1", title: "Drill", status: "lent"}"#
    ));
    assert!(!b(
        r#"loan == Loan{id: "l1", title: "Saw", status: "lent"}"#
    ));
}

// spec: FS-EXPR-08
#[test]
fn fs_expr_08_mixed_numbers_compare_by_value() {
    assert!(b("1 == 1.0"));
    assert!(!b("1 == 1.5"));
    assert!(!b("(0.0 / 0.0) == (0.0 / 0.0)"));
}

// spec: FS-EXPR-09
#[test]
fn fs_expr_09_wire_forms_round_trip() {
    let schema = schema();
    let samples: Vec<(Val, Ty)> = vec![
        (Val::String("ü".into()), Ty::STRING),
        (Val::Int(-42), Ty::INT),
        (Val::Double(1.5), Ty::DOUBLE),
        (Val::Bool(true), Ty::BOOL),
        (
            Val::Bytes(vec![0, 1, 254, 255]),
            Ty::Primitive(Primitive::Bytes),
        ),
        (
            Val::Timestamp(1_767_323_045_250_000_000),
            Ty::Primitive(Primitive::Timestamp),
        ),
        (
            Val::Duration(-3_500_000_000),
            Ty::Primitive(Primitive::Duration),
        ),
        (Val::List(vec![Val::Int(1), Val::Int(2)]), Ty::list(Ty::INT)),
        (
            Val::Map([(Key::String("a".into()), Val::Int(1))].into()),
            Ty::Map(Box::new(Ty::STRING), Box::new(Ty::INT)),
        ),
        (vars().remove(3).1, loan()),
        (Val::String("lent".into()), Ty::Enum("LoanStatus".into())),
        (Val::Optional(None), Ty::optional(Ty::INT)),
        (
            Val::Optional(Some(Box::new(Val::Int(3)))),
            Ty::optional(Ty::INT),
        ),
        (Val::Unit, Ty::Unit),
    ];
    for (v, ty) in samples {
        let wire = to_wire(&v, &ty, &schema).unwrap();
        assert_eq!(from_wire(&wire, &ty, &schema).unwrap(), v, "{ty}: {wire}");
    }
}

// spec: FS-EXPR-09
#[test]
fn fs_expr_09_map_entries_are_sorted() {
    let v = value(
        r#"{"b": 1, "a": 2, "é": 3}"#,
        Ty::Map(Box::new(Ty::STRING), Box::new(Ty::INT)),
    );
    let wire = to_wire(
        &v,
        &Ty::Map(Box::new(Ty::STRING), Box::new(Ty::INT)),
        &schema(),
    )
    .unwrap();
    assert_eq!(
        wire.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["a", "b", "é"]
    );
}

// spec: FS-EXPR-09
#[test]
fn fs_expr_09_absent_optional_member() {
    let wire = to_wire(&vars().remove(3).1, &loan(), &schema()).unwrap();
    assert_eq!(
        wire,
        json!({"id": "l1", "title": "Drill", "status": "lent"})
    );
    let keys: Vec<_> = wire.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        ["id", "title", "status"],
        "members in declaration order"
    );
}

fn ts_wire(source: &str) -> String {
    let v = value(source, Ty::Primitive(Primitive::Timestamp));
    to_wire(&v, &Ty::Primitive(Primitive::Timestamp), &schema())
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

// spec: FS-EXPR-10
#[test]
fn fs_expr_10_whole_second_has_no_fraction() {
    assert_eq!(
        ts_wire(r#"timestamp("2026-01-02T03:04:05.000Z")"#),
        "2026-01-02T03:04:05Z"
    );
}

// spec: FS-EXPR-10
#[test]
fn fs_expr_10_fraction_has_three_digits() {
    assert_eq!(
        ts_wire(r#"timestamp("2026-01-02T03:04:05.25Z")"#),
        "2026-01-02T03:04:05.250Z"
    );
    assert_eq!(
        ts_wire(r#"timestamp("2026-01-02T04:04:05+01:00")"#),
        "2026-01-02T03:04:05Z"
    );
}

// spec: FS-EXPR-10
#[test]
fn fs_expr_10_offsets_are_refused_on_read() {
    let t = Ty::Primitive(Primitive::Timestamp);
    let e = from_wire(&json!("2026-01-02T04:04:05+01:00"), &t, &schema()).unwrap_err();
    assert_eq!((e.rule, e.pointer.as_str()), ("expr/wire-form", ""));
    assert!(from_wire(&json!("2026-01-02T03:04:05.25Z"), &t, &schema()).is_err());
}

// spec: FS-EXPR-10
#[test]
fn fs_expr_10_sub_millisecond_is_not_rounded() {
    let t = Ty::Primitive(Primitive::Timestamp);
    let v = value(
        r#"timestamp("2026-01-02T03:04:05Z") + duration("1us")"#,
        t.clone(),
    );
    assert_eq!(
        to_wire(&v, &t, &schema()).unwrap_err().rule,
        "expr/eval-precision"
    );
}

// spec: FS-EXPR-11
#[test]
fn fs_expr_11_duration_spelling() {
    let d = Ty::Primitive(Primitive::Duration);
    for (nanos, text) in [
        (90_000_000_000_i128, "90s"),
        (0, "0s"),
        (-1_000_000_000, "-1s"),
        (250_000_000, "0.25s"),
        (-3_500_000_000, "-3.5s"),
        (1_000_000, "0.001s"),
    ] {
        assert_eq!(
            to_wire(&Val::Duration(nanos), &d, &schema()).unwrap(),
            json!(text)
        );
        assert_eq!(
            from_wire(&json!(text), &d, &schema()).unwrap(),
            Val::Duration(nanos)
        );
    }
    assert_eq!(
        value(r#"duration("1h30m")"#, d),
        Val::Duration(5_400_000_000_000)
    );
}

// spec: FS-EXPR-11
#[test]
fn fs_expr_11_cel_units_are_not_wire_form() {
    let d = Ty::Primitive(Primitive::Duration);
    for bad in ["1h30m", "1.50s", "01s", "-0s", "1.2345s"] {
        assert_eq!(
            from_wire(&json!(bad), &d, &schema()).unwrap_err().rule,
            "expr/wire-form",
            "{bad}"
        );
    }
}

// spec: FS-EXPR-12
#[test]
fn fs_expr_12_large_int_evaluates_but_is_not_written() {
    let v = value("9007199254740992 + 1", Ty::INT);
    assert_eq!(v, Val::Int(9_007_199_254_740_993));
    assert_eq!(
        to_wire(&v, &Ty::INT, &schema()).unwrap_err().rule,
        "expr/eval-unrepresentable"
    );
}

// spec: FS-EXPR-12
#[test]
fn fs_expr_12_infinite_double_is_not_written() {
    let v = value("1.0 / 0.0", Ty::DOUBLE);
    assert_eq!(
        to_wire(&v, &Ty::DOUBLE, &schema()).unwrap_err().rule,
        "expr/eval-unrepresentable"
    );
    assert_eq!(value("string(-0.0)", Ty::STRING), Val::String("0".into()));
    assert_eq!(
        value("string(1e21)", Ty::STRING),
        Val::String("1e+21".into())
    );
}

// spec: FS-EXPR-13
#[test]
fn fs_expr_13_unknown_member_is_located() {
    let wire = json!({"id": "l1", "title": "Drill", "status": "lent", "colour": "red"});
    let e = from_wire(&wire, &loan(), &schema()).unwrap_err();
    assert_eq!((e.rule, e.pointer.as_str()), ("expr/wire-form", "/colour"));
}

// spec: FS-EXPR-13
#[test]
fn fs_expr_13_bad_enum_value() {
    let e = from_wire(&json!("lnt"), &Ty::Enum("LoanStatus".into()), &schema()).unwrap_err();
    assert_eq!((e.rule, e.pointer.as_str()), ("expr/wire-form", ""));
    let missing =
        from_wire(&json!({"id": "l1", "title": "Drill"}), &loan(), &schema()).unwrap_err();
    assert_eq!(missing.rule, "expr/wire-form");
}

// spec: FS-EXPR-14
#[test]
fn fs_expr_14_constants_of_every_type() {
    let cases: Vec<(&str, Ty, Val)> = vec![
        (r#""text""#, Ty::STRING, Val::String("text".into())),
        ("'text'", Ty::STRING, Val::String("text".into())),
        ("-7", Ty::INT, Val::Int(-7)),
        ("1.5", Ty::DOUBLE, Val::Double(1.5)),
        ("true", Ty::BOOL, Val::Bool(true)),
        (
            r#"b"\x01\x02""#,
            Ty::Primitive(Primitive::Bytes),
            Val::Bytes(vec![1, 2]),
        ),
        (
            r#"duration("90s")"#,
            Ty::Primitive(Primitive::Duration),
            Val::Duration(90_000_000_000),
        ),
        (
            "[1, 2]",
            Ty::list(Ty::INT),
            Val::List(vec![Val::Int(1), Val::Int(2)]),
        ),
        (
            r#"{"k": 1}"#,
            Ty::Map(Box::new(Ty::STRING), Box::new(Ty::INT)),
            Val::Map(BTreeMap::from([(Key::String("k".into()), Val::Int(1))])),
        ),
        (
            r#"Loan{id: "l1", title: "Drill", status: "lent"}"#,
            loan(),
            vars().remove(3).1,
        ),
        (
            r#""lent""#,
            Ty::Enum("LoanStatus".into()),
            Val::String("lent".into()),
        ),
        (
            "optional.of(1)",
            Ty::optional(Ty::INT),
            Val::Optional(Some(Box::new(Val::Int(1)))),
        ),
        (
            "optional.none()",
            Ty::optional(Ty::INT),
            Val::Optional(None),
        ),
        ("null", Ty::Unit, Val::Unit),
    ];
    for (source, ty, expected) in cases {
        assert_eq!(value(source, ty), expected, "{source}");
    }
}

// spec: FS-EXPR-18
#[test]
fn fs_expr_18_overflow_is_an_error() {
    fails(
        "9223372036854775807 + 1 > 0",
        Ty::BOOL,
        EvalKind::Overflow,
        "9223372036854775807 + 1",
    );
    fails(
        "-9223372036854775808 / -1 > 0",
        Ty::BOOL,
        EvalKind::Overflow,
        "-9223372036854775808 / -1",
    );
    assert_eq!(value("-7 / 2", Ty::INT), Val::Int(-3));
    assert_eq!(value("-7 % 2", Ty::INT), Val::Int(-1));
}

// spec: FS-EXPR-20, FS-EXPR-24
#[test]
fn fs_expr_24_positions_count_scalar_values() {
    assert_eq!(value("size(title)", Ty::INT), Val::Int(11));
    assert_eq!(
        value("title.charAt(1)", Ty::STRING),
        Val::String("é".into())
    );
    assert_eq!(value(r#"title.indexOf("w")"#, Ty::INT), Val::Int(6));
    assert_eq!(
        value("title.substring(6, 11)", Ty::STRING),
        Val::String("wörld".into())
    );
    assert_eq!(value(r#"title.lastIndexOf("l")"#, Ty::INT), Val::Int(9));
    fails(
        "title.substring(3, 99)",
        Ty::STRING,
        EvalKind::Index,
        "title.substring(3, 99)",
    );
    assert!(b(r#""a b".matches("a\\sb")"#));
    assert!(b(r#"title.matches("w.rld")"#));
}

// spec: FS-EXPR-21
#[test]
fn fs_expr_21_conversions() {
    assert_eq!(value("int(-2.9)", Ty::INT), Val::Int(-2));
    fails(
        r#"int("x") > 0"#,
        Ty::BOOL,
        EvalKind::Conversion,
        r#"int("x")"#,
    );
    fails(
        "int(1e300) > 0",
        Ty::BOOL,
        EvalKind::Conversion,
        "int(1e300)",
    );
    fails(
        r#"timestamp("yesterday") < timestamp("2026-01-01T00:00:00Z")"#,
        Ty::BOOL,
        EvalKind::Conversion,
        r#"timestamp("yesterday")"#,
    );
    assert_eq!(
        value(r#"string(duration("250ms"))"#, Ty::STRING),
        Val::String("0.25s".into())
    );
}

// spec: FS-EXPR-23
#[test]
fn fs_expr_23_value_of_none_is_an_error() {
    fails(
        "loan.returnedAt.value() < timestamp(\"2026-01-01T00:00:00Z\")",
        Ty::BOOL,
        EvalKind::NoValue,
        "loan.returnedAt.value()",
    );
    assert!(!b("loan.returnedAt.hasValue()"));
}

// spec: FS-EXPR-25
#[test]
fn fs_expr_25_getters_at_a_zone() {
    let at = r#"timestamp("2026-01-31T23:30:00Z")"#;
    assert_eq!(
        value(&format!(r#"{at}.getDate("UTC")"#), Ty::INT),
        Val::Int(31)
    );
    assert_eq!(
        value(&format!(r#"{at}.getMonth("+01:00")"#), Ty::INT),
        Val::Int(1)
    );
    assert_eq!(
        value(&format!(r#"{at}.getDayOfWeek("UTC")"#), Ty::INT),
        Val::Int(6)
    );
    assert_eq!(value(r#"duration("90m").getHours()"#, Ty::INT), Val::Int(1));
}

// spec: FS-EXPR-26
#[test]
fn fs_expr_26_map_keys_iterate_in_order() {
    assert!(b(r#"{"b": 1, "a": 2}.exists(k, k == "a")"#));
    assert_eq!(
        value(r#"size({"b": 1, "a": 2}.filter(k, k != "a"))"#, Ty::INT),
        Val::Int(1)
    );
}

// spec: FS-EXPR-27
#[test]
fn fs_expr_27_evaluation_is_repeatable() {
    for source in [
        "tags.map(t, t + \"!\").join(\",\") + title",
        "tags[9] == \"x\" || zero == 0",
    ] {
        let ty = if source.contains("||") {
            Ty::BOOL
        } else {
            Ty::STRING
        };
        assert_eq!(run(source, ty.clone()), run(source, ty), "{source}");
    }
}

// spec: FS-EXPR-39
#[test]
fn fs_expr_39_error_kind_and_span() {
    fails("tags[3]", Ty::STRING, EvalKind::Index, "tags[3]");
}

// spec: FS-EXPR-39
#[test]
fn fs_expr_39_absorbed_error() {
    assert!(!b(r#"size(tags) > 5 && tags[5] == "x""#));
    assert!(!b(r#"tags[5] == "x" && size(tags) > 5"#));
    // One element decides `false`; the other's error is absorbed (FS-EXPR-22).
    assert!(!b(r#"tags.all(t, t == "t0" && tags[5] == t)"#));
    // No element decides: the error stays.
    fails(
        r#"tags.all(t, tags[5] == t || t == "t1")"#,
        Ty::BOOL,
        EvalKind::Index,
        "tags[5]",
    );
}

// spec: FS-EXPR-39
#[test]
fn fs_expr_39_leftmost_error_wins() {
    fails(
        r#"(1 / zero == 1) || (tags[9] == "x")"#,
        Ty::BOOL,
        EvalKind::DivisionByZero,
        "1 / zero",
    );
}

// spec: FS-EXPR-25
#[test]
fn fs_expr_25_duration_getters() {
    // cel-spec: hours, minutes and seconds count the whole span; milliseconds are those of its
    // last second.
    assert!(b(r#"duration("123.321s").getMilliseconds() == 321"#));
    assert!(b(r#"duration("123.321s").getSeconds() == 123"#));
    assert!(b(r#"duration("2h30m").getMinutes() == 150"#));
}

// spec: FS-EXPR-25
#[test]
fn fs_expr_25_the_whole_range() {
    assert!(b(
        r#"timestamp("9999-12-31T23:59:59Z") - timestamp("0001-01-01T00:00:00Z") == duration("315537897599s")"#
    ));
    assert!(b(
        r#"timestamp("9999-12-31T23:59:59.999Z").getFullYear("UTC") == 9999"#
    ));
    assert!(b(r#"int(timestamp("2009-02-13T23:31:30Z")) == 1234567890"#));
}
