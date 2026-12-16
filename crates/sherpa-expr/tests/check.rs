//! Checking expressions against their place (03-expressions.md, FS-EXPR-07…38).
#![expect(
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use sherpa_expr::{Expected, ExprEnv, Primitive, Record, Schema, Scope, Ty};

fn loan() -> Ty {
    Ty::Record("Loan".into())
}

fn env() -> ExprEnv {
    let mut schema = Schema::default();
    schema.records.insert(
        "Loan".into(),
        Record {
            fields: vec![
                ("id".into(), Ty::STRING),
                ("title".into(), Ty::STRING),
                ("status".into(), Ty::Enum("LoanStatus".into())),
                ("dueAt".into(), Ty::Primitive(Primitive::Timestamp)),
                (
                    "returnedAt".into(),
                    Ty::optional(Ty::Primitive(Primitive::Timestamp)),
                ),
                ("tags".into(), Ty::list(Ty::STRING)),
            ],
        },
    );
    schema.enums.insert(
        "LoanStatus".into(),
        vec!["lent".into(), "due".into(), "returned".into()],
    );
    schema
        .enums
        .insert("state".into(), vec!["loading".into(), "loaded".into()]);
    ExprEnv::new(schema)
}

fn scope() -> Scope {
    Scope::new()
        .with("loan", loan())
        .with("loans", Ty::list(loan()))
        .with("title", Ty::STRING)
        .with("tags", Ty::list(Ty::STRING))
        .with("count", Ty::INT)
        .with("counts", Ty::Map(Box::new(Ty::STRING), Box::new(Ty::INT)))
        .with("state", Ty::Enum("state".into()))
}

fn ok(source: &str, expected: &Expected) -> Ty {
    match env().check(source, &scope(), expected) {
        Ok(c) => c.ty,
        Err(e) => panic!("{source}: {e:#?}"),
    }
}

/// The rules reported, and the source text each one points at.
fn errors(source: &str, expected: &Expected) -> Vec<(&'static str, String)> {
    match env().check(source, &scope(), expected) {
        Ok(c) => panic!("{source} checked as {}", c.ty),
        Err(e) => e
            .into_iter()
            .map(|e| (e.rule, source[e.span].to_owned()))
            .collect(),
    }
}

#[track_caller]
fn refused(source: &str, expected: &Expected, rule: &str, at: &str) {
    let found = errors(source, expected);
    assert!(
        found.iter().any(|(r, s)| *r == rule && s == at),
        "{source}: expected {rule} at {at:?}, found {found:?}"
    );
}

fn bool_() -> Expected {
    Expected::Is(Ty::BOOL)
}

// spec: FS-EXPR-07
#[test]
fn fs_expr_07_field_of_list_item_is_typed() {
    refused(
        r#"loans.all(l, l.titel != "")"#,
        &bool_(),
        "expr/unknown-field",
        "l.titel",
    );
}

// spec: FS-EXPR-07
#[test]
fn fs_expr_07_enum_reads_as_string() {
    assert_eq!(
        ok(r#"loan.status + "!""#, &Expected::Is(Ty::STRING)),
        Ty::STRING
    );
}

// spec: FS-EXPR-08
#[test]
fn fs_expr_08_string_and_int_do_not_compare() {
    refused(r#""1" == 1"#, &bool_(), "expr/no-overload", r#""1" == 1"#);
}

// spec: FS-EXPR-08
#[test]
fn fs_expr_08_mixed_numbers_check() {
    ok("1 == 1.0", &bool_());
}

// spec: FS-EXPR-15
#[test]
fn fs_expr_15_unlisted_function_is_refused() {
    refused(
        r#""%s".format([title])"#,
        &Expected::Is(Ty::STRING),
        "expr/not-in-profile",
        r#""%s".format([title])"#,
    );
}

// spec: FS-EXPR-15
#[test]
fn fs_expr_15_optional_selection_is_refused() {
    let found = errors(
        "loan.?returnedAt",
        &Expected::Is(Ty::optional(Ty::Primitive(Primitive::Timestamp))),
    );
    assert!(
        found
            .iter()
            .any(|(r, _)| *r == "expr/not-in-profile" || *r == "expr/syntax"),
        "{found:?}"
    );
}

// spec: FS-EXPR-15
#[test]
fn fs_expr_15_listed_functions_are_accepted() {
    let calls: [(&str, Ty); 30] = [
        ("size(title)", Ty::INT),
        ("title.size()", Ty::INT),
        (r#"title.contains("a")"#, Ty::BOOL),
        (r#"title.startsWith("a")"#, Ty::BOOL),
        (r#"title.endsWith("a")"#, Ty::BOOL),
        (r#"title.matches("^a+$")"#, Ty::BOOL),
        ("title.charAt(0)", Ty::STRING),
        (r#"title.indexOf("a")"#, Ty::INT),
        (r#"title.lastIndexOf("a")"#, Ty::INT),
        ("title.substring(1, 2)", Ty::STRING),
        (r#"title.replace("a", "b")"#, Ty::STRING),
        (r#"title.split(",")"#, Ty::list(Ty::STRING)),
        ("title.trim()", Ty::STRING),
        ("title.lowerAscii()", Ty::STRING),
        ("title.upperAscii()", Ty::STRING),
        (r#"tags.join(",")"#, Ty::STRING),
        ("int(1.5)", Ty::INT),
        ("double(count)", Ty::DOUBLE),
        ("string(count)", Ty::STRING),
        (r#"bytes("a") == b"a""#, Ty::BOOL),
        (r#"bool("true")"#, Ty::BOOL),
        (
            r#"timestamp("2026-01-02T03:04:05Z") < loan.dueAt"#,
            Ty::BOOL,
        ),
        (r#"duration("90s") < duration("2m")"#, Ty::BOOL),
        ("math.abs(-1)", Ty::INT),
        ("math.floor(1.5)", Ty::DOUBLE),
        ("loan.returnedAt.hasValue()", Ty::BOOL),
        (
            r#"loan.returnedAt.orValue(timestamp("1970-01-01T00:00:00Z")) < loan.dueAt"#,
            Ty::BOOL,
        ),
        (r#"loan.dueAt.getHours("UTC")"#, Ty::INT),
        ("optional.of(title).value()", Ty::STRING),
        (
            "tags.filter(t, t != \"\").map(t, t.size()).exists(n, n > 2)",
            Ty::BOOL,
        ),
    ];
    for (source, ty) in calls {
        assert_eq!(ok(source, &Expected::Is(ty.clone())), ty, "{source}");
    }
}

// spec: FS-EXPR-16
#[test]
fn fs_expr_16_unsigned_literal_is_refused() {
    refused("size(tags) > 0u", &bool_(), "expr/not-in-profile", "0u");
}

// spec: FS-EXPR-16
#[test]
fn fs_expr_16_null_only_for_unit() {
    refused(
        "loan.title == null",
        &bool_(),
        "expr/not-in-profile",
        "null",
    );
    assert_eq!(ok("null", &Expected::Is(Ty::Unit)), Ty::Unit);
}

// spec: FS-EXPR-16
#[test]
fn fs_expr_16_duplicate_constant_key() {
    refused(
        r#"{"a": 1, "a": 2}["a"] == 1"#,
        &bool_(),
        "expr/duplicate-key",
        r#""a""#,
    );
}

// spec: FS-EXPR-17
#[test]
fn fs_expr_17_missing_field_is_refused() {
    let source = r#"Loan{id: "", title: title}"#;
    let found = errors(source, &Expected::Is(loan()));
    let missing: Vec<_> = found
        .iter()
        .filter(|(r, _)| *r == "expr/missing-field")
        .collect();
    // status, dueAt and tags are required; returnedAt is optional.
    assert_eq!(missing.len(), 3, "{found:?}");
}

// spec: FS-EXPR-17
#[test]
fn fs_expr_17_map_literal_is_not_a_record() {
    refused(
        r#"{"id": "", "title": "x"}"#,
        &Expected::Is(loan()),
        "expr/type-mismatch",
        r#"{"id": "", "title": "x"}"#,
    );
}

// spec: FS-EXPR-17
#[test]
fn fs_expr_17_optional_field_may_be_left_out() {
    let source = r#"Loan{id: "", title: "x", status: "lent", dueAt: timestamp("2026-01-02T03:04:05Z"), tags: []}"#;
    assert_eq!(ok(source, &Expected::Is(loan())), loan());
}

// spec: FS-EXPR-18
#[test]
fn fs_expr_18_mixed_arithmetic_is_refused() {
    refused(
        "count * 1.5 > 1.0",
        &bool_(),
        "expr/no-overload",
        "count * 1.5",
    );
}

// spec: FS-EXPR-19
#[test]
fn fs_expr_19_cross_type_ordering_is_refused() {
    refused("1 < 1.5", &bool_(), "expr/no-overload", "1 < 1.5");
}

// spec: FS-EXPR-19
#[test]
fn fs_expr_19_enums_are_not_ordered() {
    refused(
        r#"loan.status < "lent""#,
        &bool_(),
        "expr/no-overload",
        "loan.status",
    );
}

// spec: FS-EXPR-22
#[test]
fn fs_expr_22_has_on_required_field_is_refused() {
    refused(
        "has(loan.title)",
        &bool_(),
        "expr/has-always-true",
        "has(loan.title)",
    );
    ok("has(loan.returnedAt)", &bool_());
}

// spec: FS-EXPR-22
#[test]
fn fs_expr_22_bind_is_refused() {
    let found = errors("cel.bind(x, 1, x + 1) == 2", &bool_());
    assert!(
        found.iter().any(|(r, _)| *r == "expr/not-in-profile"),
        "{found:?}"
    );
}

// spec: FS-EXPR-23
#[test]
fn fs_expr_23_direct_use_is_refused() {
    let found = errors("loan.returnedAt < loan.dueAt", &bool_());
    assert!(
        found.iter().any(|(r, _)| *r == "expr/no-overload"),
        "{found:?}"
    );
}

// spec: FS-EXPR-24
#[test]
fn fs_expr_24_lookahead_is_refused() {
    refused(
        r#"title.matches("a(?=b)")"#,
        &bool_(),
        "expr/regex",
        r#""a(?=b)""#,
    );
}

// spec: FS-EXPR-24
#[test]
fn fs_expr_24_computed_pattern_is_refused() {
    refused("title.matches(title)", &bool_(), "expr/regex", "title");
}

// spec: FS-EXPR-25
#[test]
fn fs_expr_25_getter_needs_a_zone() {
    refused(
        "loan.dueAt.getHours() > 1",
        &bool_(),
        "expr/zone",
        "loan.dueAt.getHours()",
    );
    refused(
        r#"loan.dueAt.getHours("Europe/Rome") > 1"#,
        &bool_(),
        "expr/zone",
        r#"loan.dueAt.getHours("Europe/Rome")"#,
    );
    ok(r#"loan.dueAt.getHours("+01:00") > 1"#, &bool_());
}

// spec: FS-EXPR-26
#[test]
fn fs_expr_26_map_to_list_is_refused() {
    refused(
        "counts.map(k, k)",
        &Expected::Is(Ty::list(Ty::STRING)),
        "expr/map-order",
        "counts.map(k, k)",
    );
}

// spec: FS-EXPR-26
#[test]
fn fs_expr_26_order_insensitive_use_is_accepted() {
    ok("counts.filter(k, counts[k] > 0).size() > 1", &bool_());
    ok("counts.all(k, counts[k] > 0)", &bool_());
}

// spec: FS-EXPR-28
#[test]
fn fs_expr_28_invariant_sees_its_subject() {
    let only_loan = Scope::new().with("loan", loan());
    assert!(
        env()
            .check("size(loan.title) <= 120", &only_loan, &bool_())
            .is_ok()
    );
    let found = env()
        .check("size(titel) <= 120", &only_loan, &bool_())
        .unwrap_err();
    assert!(
        found.iter().any(|e| e.rule == "expr/undeclared"),
        "{found:?}"
    );
}

// spec: FS-EXPR-30
#[test]
fn fs_expr_30_state_is_an_enum() {
    refused(
        r#"state == "loadng""#,
        &bool_(),
        "expr/enum-value",
        r#""loadng""#,
    );
    ok(r#"state == "loaded""#, &bool_());
}

// spec: FS-EXPR-34
#[test]
fn fs_expr_34_int_for_double_is_refused() {
    refused("1", &Expected::Is(Ty::DOUBLE), "expr/type-mismatch", "1");
}

// spec: FS-EXPR-34
#[test]
fn fs_expr_34_empty_list_fits_any_list() {
    ok("[]", &Expected::Is(Ty::list(loan())));
    ok("optional.none()", &Expected::Is(Ty::optional(Ty::STRING)));
}

// spec: FS-EXPR-34
#[test]
fn fs_expr_34_guard_must_be_bool() {
    let found = env().check("size(title)", &scope(), &bool_()).unwrap_err();
    let e = found
        .iter()
        .find(|e| e.rule == "expr/type-mismatch")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert!(
        e.params.contains(&("expected", "bool".into()))
            && e.params.contains(&("found", "int".into())),
        "{e:?}"
    );
}

// spec: FS-EXPR-34
#[test]
fn fs_expr_34_enum_literal_fits_the_enum() {
    ok(r#""lent""#, &Expected::Is(Ty::Enum("LoanStatus".into())));
    refused(
        r#""lnt""#,
        &Expected::Is(Ty::Enum("LoanStatus".into())),
        "expr/enum-value",
        r#""lnt""#,
    );
    ok("loan.status", &Expected::Is(Ty::STRING));
}

// spec: FS-EXPR-35
#[test]
fn fs_expr_35_misspelt_enum_value() {
    refused(
        r#"loan.status == "lnt""#,
        &bool_(),
        "expr/enum-value",
        r#""lnt""#,
    );
    refused(
        r#"loan.status in ["lent", "dew"]"#,
        &bool_(),
        "expr/enum-value",
        r#""dew""#,
    );
    let built = r#"Loan{id: "", title: "x", status: "lnt", dueAt: timestamp("2026-01-02T03:04:05Z"), tags: []}"#;
    refused(built, &Expected::Is(loan()), "expr/enum-value", r#""lnt""#);
}

// spec: FS-EXPR-36
#[test]
fn fs_expr_36_macro_may_not_hide_field() {
    refused(
        r#"loans.exists(loan, loan.title != "")"#,
        &bool_(),
        "expr/shadowed-name",
        r#"loans.exists(loan, loan.title != "")"#,
    );
}

// spec: FS-EXPR-36
#[test]
fn fs_expr_36_macro_may_not_hide_alias() {
    let mut s = scope();
    s.reserved.push("domain".into());
    let found = env()
        .check(r#"loans.exists(domain, domain.title != "")"#, &s, &bool_())
        .unwrap_err();
    assert!(
        found.iter().any(|e| e.rule == "expr/shadowed-name"),
        "{found:?}"
    );
}

// spec: FS-EXPR-37
#[test]
fn fs_expr_37_span_of_unknown_field() {
    refused(
        "size(loan.titel) > 0",
        &bool_(),
        "expr/unknown-field",
        "loan.titel",
    );
}

// spec: FS-EXPR-38
#[test]
fn fs_expr_38_deep_nesting_is_refused() {
    let source = format!("{}1{} == 1", "(".repeat(40), ")".repeat(40));
    refused(&source, &bool_(), "expr/too-complex", &source);
}

// spec: FS-EXPR-38
#[test]
fn fs_expr_38_long_expression_is_refused() {
    let source = format!("\"{}\" == title", "a".repeat(5000));
    refused(&source, &bool_(), "expr/too-complex", &source);
}

// spec: FS-EXPR-15
#[test]
fn fs_expr_15_library_namespaces_are_refused() {
    // CEL resolves `sets.contains(…)` as the function `sets.contains`, not a method of a variable.
    let found = errors("sets.contains(tags, [title])", &bool_());
    assert_eq!(
        found,
        vec![(
            "expr/not-in-profile",
            "sets.contains(tags, [title])".to_owned()
        )]
    );
    refused(
        r#"base64.encode(b"a") == "YQ==""#,
        &bool_(),
        "expr/not-in-profile",
        r#"base64.encode(b"a")"#,
    );
}

// spec: FS-EXPR-15
#[test]
fn fs_expr_15_messages_are_refused() {
    refused(
        "google.protobuf.Int64Value{value: 1}",
        &Expected::Is(Ty::INT),
        "expr/not-in-profile",
        "google.protobuf.Int64Value",
    );
}

// spec: FS-EXPR-17
#[test]
fn fs_expr_17_only_records_are_constructed() {
    refused(
        r#"Lone{id: "", title: ""}"#,
        &Expected::Is(loan()),
        "expr/undeclared",
        "Lone",
    );
}

// spec: FS-EXPR-21
#[test]
fn fs_expr_21_unlisted_conversion_is_refused() {
    refused(
        "timestamp(count)",
        &Expected::Is(Ty::Primitive(Primitive::Timestamp)),
        "expr/no-overload",
        "timestamp(count)",
    );
    ok("int(loan.dueAt) > 0", &bool_());
}

// spec: FS-EXPR-22
#[test]
fn fs_expr_22_two_variable_forms_are_refused() {
    refused(
        "tags.exists(i, t, i > 0 && t == title)",
        &bool_(),
        "expr/not-in-profile",
        "tags.exists(i, t, i > 0 && t == title)",
    );
    ok(
        "tags.map(t, t != title, t)",
        &Expected::Is(Ty::list(Ty::STRING)),
    );
}

// spec: FS-EXPR-23
#[test]
fn fs_expr_23_selection_of_an_optional_is_refused() {
    refused(
        r#"optional.of({"a": 1}).a == optional.of(1)"#,
        &bool_(),
        "expr/no-overload",
        r#"optional.of({"a": 1}).a"#,
    );
    refused(
        r#"has(optional.of({"a": 1}).a)"#,
        &bool_(),
        "expr/no-overload",
        r#"has(optional.of({"a": 1}).a)"#,
    );
}
