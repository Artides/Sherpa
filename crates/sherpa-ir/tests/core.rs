//! test/core.test.ts, moved (S7-R2): CEL in the core, the linker, the reference interpreter, the strings catalog, the wire
//! forms of timestamps, durations and bytes, and regular expressions (0059).

mod support;

use serde_json::{Map, Value, json};
use sherpa_cel::{Cel, CheckResult};
use std::rc::Rc;

fn example() -> Rc<sherpa_ir::workspace::Workspace> {
    sherpa_ir::load(&support::repo().join("examples/notes")).unwrap()
}

fn scope(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn checked(r: CheckResult) -> Result<String, String> {
    match r {
        CheckResult::Ok(t) => Ok(t),
        CheckResult::Err(e) => Err(e),
    }
}

/// The CEL of the domain file, with the workspace it resolves types in (the resolver holds it weakly).
fn domain_cel() -> (Rc<sherpa_ir::workspace::Workspace>, Cel) {
    let ws = example();
    let domain = ws.file("notes.domain").unwrap();
    let cel = Cel::new(ws.resolver(&domain));
    (ws, cel)
}

const NOTE: fn() -> Value = || json!({"id": "n1", "title": "Milk", "body": "", "status": "saved"});

// ts: "core.test.ts > CEL in the core > type-checks an expression against the declared types"
#[test]
fn type_checks_an_expression_against_the_declared_types() {
    let (_ws, cel) = domain_cel();
    let s = scope(&[("note", "Note"), ("limit", "int")]);
    assert_eq!(
        checked(cel.check("size(note.title) <= limit", &s)),
        Ok("bool".into())
    );
    for bad in [
        "note.title + 1",
        "note.titel",
        "nobody.title",
        "size(note.title) <=",
    ] {
        assert!(checked(cel.check(bad, &s)).is_err(), "{bad}");
    }
}

// ts: "core.test.ts > CEL in the core > says when an expression has another type than the one expected"
#[test]
fn says_when_an_expression_has_another_type_than_the_one_expected() {
    let (_ws, cel) = domain_cel();
    let s = scope(&[("note", "Note"), ("limit", "int")]);
    assert_eq!(cel.expects("size(note.title)", &s, "int"), None);
    assert!(
        cel.expects("size(note.title)", &s, "bool")
            .unwrap()
            .contains("int")
    );
}

// ts: "core.test.ts > CEL in the core > evaluates on JSON values and gives JSON back"
#[test]
fn evaluates_on_json_values_and_gives_json_back() {
    let (_ws, cel) = domain_cel();
    let s = scope(&[("note", "Note"), ("limit", "int")]);
    assert_eq!(
        cel.evaluate(
            "size(note.title) <= limit",
            &s,
            &obj(json!({"note": NOTE(), "limit": 120}))
        ),
        Ok(json!(true))
    );
    assert_eq!(
        cel.evaluate(
            "size(note.title) + limit",
            &s,
            &obj(json!({"note": NOTE(), "limit": 2}))
        ),
        Ok(json!(6))
    );
    let mut blank = NOTE();
    blank["title"] = json!("   ");
    assert_eq!(
        cel.evaluate(
            r#"note.title.matches("\\S")"#,
            &s,
            &obj(json!({"note": blank, "limit": 1}))
        ),
        Ok(json!(false))
    );
    assert_eq!(
        cel.evaluate(
            r#"note.status == "saved" ? [note.id] : []"#,
            &s,
            &obj(json!({"note": NOTE(), "limit": 1}))
        ),
        Ok(json!(["n1"]))
    );
}

// ts: "core.test.ts > CEL in the core > checks that a value has the shape of its type"
#[test]
fn checks_that_a_value_has_the_shape_of_its_type() {
    let (_ws, cel) = domain_cel();
    assert_eq!(cel.conforms(&NOTE(), "Note"), None);
    let mut lost = NOTE();
    lost["status"] = json!("lost");
    assert!(cel.conforms(&lost, "Note").unwrap().contains("status"));
    let short = cel
        .conforms(&json!({"id": "n1", "title": "Milk"}), "Note")
        .unwrap();
    assert!(
        short.contains("body") || short.contains("status"),
        "{short}"
    );
    assert_eq!(cel.conforms(&json!([NOTE()]), "list<Note>"), None);
    assert!(cel.conforms(&json!("x"), "int").is_some());
}

// ts: "core.test.ts > the linker > takes a snapshot of what a dependent relies on: the signature without the prose"
#[test]
fn takes_a_snapshot_of_what_a_dependent_relies_on_the_signature_without_the_prose() {
    let uses = ["Note".to_string(), "NoteLifecycle".to_string()];
    let ws = example();
    let before = sherpa_ir::link::snapshot_of(&ws.file("notes.domain").unwrap(), &uses);
    assert_eq!(before["version"], "0.1.0");
    let text = sherpa_js::stringify(&before);
    assert!(!text.contains("A short text the user keeps"));
    assert!(text.contains("size(note.title) <= 120"));
    let copy = support::sample_copy(true, false);
    let hash_now = || {
        sherpa_ir::link::snapshot_of(
            &sherpa_ir::load(copy.root())
                .unwrap()
                .file("notes.domain")
                .unwrap(),
            &uses,
        )["hash"]
            .clone()
    };
    support::edit(copy.root(), support::DOMAIN, |d| {
        d["types"][1]["description"] = json!("A text.")
    });
    assert_eq!(hash_now(), before["hash"]);
    support::edit(copy.root(), support::DOMAIN, |d| {
        d["types"][1]["fields"][2]["type"] = json!("int")
    });
    assert_ne!(hash_now(), before["hash"]);
}

// ts: "core.test.ts > the linker > hashes the content of a file, whatever its freeze record says"
#[test]
fn hashes_the_content_of_a_file_whatever_its_freeze_record_says() {
    let ws = example();
    let data = ws.file("notes.domain").unwrap().data().clone();
    let mut frozen = data.clone();
    frozen["status"] = json!("frozen");
    frozen["frozen"] = json!({"hash": "x"});
    assert_eq!(
        sherpa_ir::link::ir_hash(&frozen),
        sherpa_ir::link::ir_hash(&data)
    );
    let mut other = data.clone();
    other["title"] = json!("Other");
    assert_ne!(
        sherpa_ir::link::ir_hash(&other),
        sherpa_ir::link::ir_hash(&data)
    );
}

fn scenario(id: &str) -> Value {
    let ws = example();
    let feature = ws.file("notes.feature").unwrap();
    feature.data()["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap()
        .clone()
}

fn run(s: &Value) -> Value {
    let ws = example();
    let feature = ws.file("notes.feature").unwrap();
    sherpa_ir::interp::Interpreter::new(&ws, &feature)
        .run(s)
        .unwrap()
}

// ts: "core.test.ts > the reference interpreter > passes every scenario of the sample"
#[test]
fn passes_every_scenario_of_the_sample() {
    let ws = example();
    let feature = ws.file("notes.feature").unwrap();
    let got: Vec<(Value, Value)> = sherpa_ir::interp::run_scenarios(&ws, &feature)
        .unwrap()
        .iter()
        .map(|r| (r["id"].clone(), r["ok"].clone()))
        .collect();
    let want: Vec<(Value, Value)> = feature.data()["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].clone(), json!(true)))
        .collect();
    assert_eq!(got, want);
}

// ts: "core.test.ts > the reference interpreter > records the screen, the state, the view-state and the port calls after each step"
#[test]
fn records_the_screen_the_state_the_view_state_and_the_port_calls_after_each_step() {
    let result = run(&scenario("loadFailsThenRetry"));
    let records = result["records"].as_array().unwrap();
    let seen: Vec<Value> = records
        .iter()
        .map(|r| json!([r["action"]["kind"], r["screen"], r["state"]]))
        .collect();
    assert_eq!(
        seen,
        [
            json!(["start", "NoteList", "failed"]),
            json!(["expect", "NoteList", "failed"]),
            json!(["send", "NoteList", "loaded"]),
            json!(["expect", "NoteList", "loaded"])
        ]
    );
    assert_eq!(
        records[0]["calls"],
        json!([{"operation": "store.list", "args": {}, "fails": "Unavailable"}])
    );
    assert!(
        records[0]["visible"]
            .as_array()
            .unwrap()
            .contains(&json!("retry"))
    );
    assert_eq!(records[2]["viewState"]["notes"], json!([]));
}

// ts: "core.test.ts > the reference interpreter > fails a scenario whose expectation does not hold, and says where"
#[test]
fn fails_a_scenario_whose_expectation_does_not_hold_and_says_where() {
    let mut wrong = scenario("emptyListSaysSo");
    wrong["steps"][0]["expect"]["hidden"] = json!(["emptyList"]);
    let result = run(&wrong);
    assert_eq!(result["ok"], json!(false));
    assert_eq!(result["failure"]["step"], json!(0));
    assert!(
        result["failure"]["message"]
            .as_str()
            .unwrap()
            .contains("emptyList")
    );
}

// ts: "core.test.ts > the reference interpreter > fails a scenario that scripts a port answer nobody asks for, or lacks one that is asked for"
#[test]
fn fails_a_scenario_that_scripts_a_port_answer_nobody_asks_for_or_lacks_one_that_is_asked_for() {
    let mut extra = scenario("emptyListSaysSo");
    extra["ports"]
        .as_array_mut()
        .unwrap()
        .push(json!({"operation": "store.list", "returns": "[]"}));
    assert_eq!(run(&extra)["ok"], json!(false));
    let mut missing = scenario("emptyListSaysSo");
    missing["ports"] = json!([]);
    assert_eq!(run(&missing)["ok"], json!(false));
}

// ts: "core.test.ts > the reference interpreter > refuses a note that breaks an invariant of the domain, through the use case"
#[test]
fn refuses_a_note_that_breaks_an_invariant_of_the_domain_through_the_use_case() {
    let result = run(&scenario("blankTitleIsRejected"));
    assert_eq!(result["ok"], json!(true));
    let records = result["records"].as_array().unwrap();
    assert_eq!(records.last().unwrap()["screen"], "NoteEdit");
    let operations: Vec<&Value> = records
        .iter()
        .flat_map(|r| {
            r["calls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| &c["operation"])
        })
        .collect();
    assert!(!operations.contains(&&json!("store.save")));
}

// ts: "core.test.ts > the strings catalog > reads a CSV with quotes, commas and line breaks inside a cell"
#[test]
fn reads_a_csv_with_quotes_commas_and_line_breaks_inside_a_cell() {
    assert_eq!(
        sherpa_ir::scopes::parse_csv("key,en\na,\"Hello, \"\"you\"\"\"\nb,\"two\nlines\"\n"),
        [
            vec!["key", "en"],
            vec!["a", "Hello, \"you\""],
            vec!["b", "two\nlines"]
        ]
    );
}

// ts: "core.test.ts > the strings catalog > reads a catalog by language and refuses one without a key column"
#[test]
fn reads_a_catalog_by_language_and_refuses_one_without_a_key_column() {
    assert!(sherpa_ir::scopes::parse_catalog("key,en,it\nsave,Save,Salva\n").is_ok());
    assert!(sherpa_ir::scopes::parse_catalog("name,en\nsave,Save\n").is_err());
    assert_eq!(
        sherpa_ir::scopes::placeholders("Hello {name}, you have {count} notes"),
        ["count", "name"]
    );
}

fn wire_scope() -> Vec<(String, String)> {
    scope(&[
        ("at", "timestamp"),
        ("until", "timestamp"),
        ("ttl", "duration"),
        ("key", "bytes"),
        ("marks", "list<timestamp>"),
        ("spans", "map<string, duration>"),
    ])
}

fn wire_values() -> Map<String, Value> {
    obj(
        json!({"at": "2026-01-02T03:04:05.250Z", "until": "2026-01-02T03:04:10Z", "ttl": "90s", "key": "AQID", "marks": ["2026-01-02T03:04:05Z"], "spans": {"short": "0.25s"}}),
    )
}

// ts: "core.test.ts > timestamps, durations and bytes > go into an expression from their wire form and come out in it"
#[test]
fn go_into_an_expression_from_their_wire_form_and_come_out_in_it() {
    let cel = Cel::default();
    let (s, v) = (wire_scope(), wire_values());
    let e = |x: &str| cel.evaluate(x, &s, &v).unwrap();
    assert_eq!(e("at < until"), json!(true));
    assert_eq!(e("until - at"), json!("4.75s"));
    assert_eq!(e("at + ttl"), json!("2026-01-02T03:05:35.250Z"));
    assert_eq!(
        e(r#"until + duration("1h")"#),
        json!("2026-01-02T04:04:10Z")
    );
    assert_eq!(
        e(r#"ttl >= duration("1m30s") && ttl - duration("2m") == duration("-30s")"#),
        json!(true)
    );
    assert_eq!(e(r#"ttl - duration("2m")"#), json!("-30s"));
    assert_eq!(e("size(key)"), json!(3));
    assert_eq!(e("key"), json!("AQID"));
    assert_eq!(e("marks[0] < at && spans.short < ttl"), json!(true));
    assert!(checked(cel.check("at + ttl", &s)).is_ok());
    assert!(checked(cel.check("at + key", &s)).is_err());
}

// ts: "core.test.ts > timestamps, durations and bytes > a value that is not in the wire form is refused with the reason"
#[test]
fn a_value_that_is_not_in_the_wire_form_is_refused_with_the_reason() {
    let cel = Cel::default();
    let has = |v: Value, t: &str, part: &str| {
        let m = cel.conforms(&v, t).unwrap_or_default();
        assert!(m.contains(part), "{v} as {t}: {m:?} lacks {part}");
    };
    assert_eq!(
        cel.conforms(&json!("2026-01-02T03:04:05Z"), "timestamp"),
        None
    );
    has(
        json!("2026-01-02 03:04:05"),
        "timestamp",
        "is not a timestamp as it is written on the wire",
    );
    has(
        json!("2026-01-02T03:04:05+01:00"),
        "timestamp",
        "is not a timestamp",
    );
    has(
        json!("2026-13-41T03:04:05Z"),
        "timestamp",
        "is not a date that exists",
    );
    assert_eq!(cel.conforms(&json!("0.25s"), "duration"), None);
    has(
        json!("1h"),
        "duration",
        "is not a duration as it is written on the wire (90s)",
    );
    assert_eq!(cel.conforms(&json!("AQID"), "bytes"), None);
    has(json!("not base64!"), "bytes", "is not a bytes");
    has(
        json!(["2026-01-02T03:04:05Z", 5]),
        "list<timestamp>",
        "[1] is not a timestamp",
    );
}

// ts: "core.test.ts > regular expressions (0059) > read \\s as Unicode White_Space, as ICU on iOS and \\p{IsWhite_Space} on Android do"
#[test]
fn read_s_as_unicode_white_space() {
    let cel = Cel::default();
    let s = scope(&[("t", "string")]);
    let blank = |t: &str| {
        cel.evaluate(r"!t.matches('\\S')", &s, &obj(json!({"t": t})))
            .unwrap()
    };
    for space in [
        "\t", "\u{b}", "\u{85}", "\u{a0}", "\u{2003}", "\u{2028}", "\u{3000}",
    ] {
        assert_eq!(blank(space), json!(true), "{space:?}");
    }
    for other in ["\u{200b}", "\u{feff}", "a"] {
        assert_eq!(blank(other), json!(false), "{other:?}");
    }
}

// ts: "core.test.ts > regular expressions (0059) > leave a .matches( inside a string literal alone, and name matches in an error"
#[test]
fn leave_a_matches_inside_a_string_literal_alone_and_name_matches_in_an_error() {
    let cel = Cel::default();
    let s = scope(&[("t", "string")]);
    assert_eq!(
        cel.evaluate("t == '.matches(x)'", &s, &obj(json!({"t": ".matches(x)"}))),
        Ok(json!(true))
    );
    let err = checked(cel.check("t.matches(1)", &s)).unwrap_err();
    assert!(!err.contains("matchesUnicode"), "{err}");
}
