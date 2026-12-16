//! test/validate.test.ts, moved (S7-R2): the schemas on the sample IRs, the refusals, and where a finding points; and the
//! pure half of test/freeze.test.ts > versions (the freezes move with the gates, R4).

mod support;

use serde_json::{Value, json};
use sherpa_ir::js::{Diagnostic, Source};
use std::cell::RefCell;
use std::rc::Rc;

fn ajv() -> Rc<RefCell<sherpa_schema::Ajv>> {
    Rc::new(RefCell::new(
        sherpa_schema::Ajv::new(sherpa_ir::engine_root().join("schemas")).unwrap(),
    ))
}

fn sample(kind: &str) -> String {
    let name = match kind {
        "domain" => "notes.domain",
        "feature" => "notes.feature",
        "port" => "note-store.port",
        _ => "app.composition",
    };
    std::fs::read_to_string(
        support::repo()
            .join("examples/notes/.sherpa/ir")
            .join(format!("{name}.yaml")),
    )
    .unwrap()
}

/// `validateIrText`.
fn validate_text(text: &str, file: &str) -> Vec<Diagnostic> {
    sherpa_ir::workspace::validate_ir(&ajv(), &Source::new(file, text).unwrap()).unwrap()
}

/// `broken`: the sample IR of a kind, changed, checked again.
fn broken(kind: &str, change: impl FnOnce(&mut Value)) -> Vec<Diagnostic> {
    let mut doc = sherpa_yaml::document::SourceDocument::parse(&sample(kind))
        .unwrap()
        .value;
    change(&mut doc);
    validate_text(
        &sherpa_yaml::write::stringify(&doc),
        &format!("{kind}.yaml"),
    )
}

fn some(found: &[Diagnostic], f: impl Fn(&Diagnostic) -> bool) -> bool {
    found.iter().any(f)
}

// ts: "validate.test.ts > the sample IRs > <kind> is valid" (each)
#[test]
fn the_sample_irs_are_valid() {
    for kind in ["domain", "feature", "port", "composition"] {
        let found = validate_text(&sample(kind), &format!("{kind}.yaml"));
        assert!(
            found.is_empty(),
            "{kind}: {:?}",
            found.iter().map(|d| &d.message).collect::<Vec<_>>()
        );
    }
}

// ts: "validate.test.ts > the schema refuses > a kind it does not know"
#[test]
fn a_kind_it_does_not_know() {
    let found = broken("domain", |d| d["kind"] = json!("screen"));
    assert_eq!(
        found.iter().map(|f| f.rule.as_str()).collect::<Vec<_>>(),
        ["schema/kind"]
    );
}

// ts: "validate.test.ts > the schema refuses > an element without a title"
// ts: "validate.test.ts > the schema refuses > a description of more than one line"
// ts: "validate.test.ts > the schema refuses > a top-level element without an origin"
// ts: "validate.test.ts > the schema refuses > an inference without premises"
// ts: "validate.test.ts > the schema refuses > an origin without a reference"
// ts: "validate.test.ts > the schema refuses > a property the schema does not know"
// ts: "validate.test.ts > the schema refuses > an action that sends no event"
// ts: "validate.test.ts > the schema refuses > a step that does two things"
// ts: "validate.test.ts > the schema refuses > a feature error without an outcome for the user"
// ts: "validate.test.ts > the schema refuses > a non-functional requirement without a measurable criterion"
// ts: "validate.test.ts > the schema refuses > a port without an owner"
// ts: "validate.test.ts > the schema refuses > a port without an approval request"
// ts: "validate.test.ts > the schema refuses > a ladder entry that does not say why the higher rungs failed"
// ts: "validate.test.ts > the schema refuses > a composition with no entry"
// ts: "validate.test.ts > the schema refuses > an enum with fields"
#[test]
fn the_schema_refuses() {
    type Change = fn(&mut Value);
    let has_rule = |rule: &'static str| move |f: &Diagnostic| f.rule == rule;
    type Wanted = Box<dyn Fn(&Diagnostic) -> bool>;
    let cases: Vec<(&str, &str, Change, Wanted)> = vec![
        (
            "an element without a title",
            "domain",
            |d| {
                d["stateMachines"][0]["states"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("title");
            },
            Box::new(|f| f.rule == "schema/required" && f.message.contains("\"title\"")),
        ),
        (
            "a description of more than one line",
            "domain",
            |d| d["types"][1]["description"] = json!("one\ntwo"),
            Box::new(has_rule("schema/pattern")),
        ),
        (
            "a top-level element without an origin",
            "feature",
            |d| {
                d["useCases"][0].as_object_mut().unwrap().remove("origin");
            },
            Box::new(|f| f.message.contains("\"origin\"")),
        ),
        (
            "an inference without premises",
            "port",
            |d| d["stateMachine"]["origin"] = json!({"type": "inference"}),
            Box::new(|f| f.message.contains("\"premises\"")),
        ),
        (
            "an origin without a reference",
            "domain",
            |d| d["types"][0]["origin"] = json!({"type": "decision"}),
            Box::new(|f| f.message.contains("\"ref\"")),
        ),
        (
            "a property the schema does not know",
            "feature",
            |d| d["screens"][0]["layout"] = json!({"padding": 16}),
            Box::new(|f| {
                f.rule == "schema/unevaluatedProperties" && f.message.contains("\"layout\"")
            }),
        ),
        (
            "an action that sends no event",
            "feature",
            |d| {
                d["screens"][0]["view"]["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .last_mut()
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .remove("send");
            },
            Box::new(|f| f.message.contains("\"send\"")),
        ),
        (
            "a step that does two things",
            "feature",
            |d| d["useCases"][0]["steps"][0]["return"] = json!("stored"),
            Box::new(has_rule("schema/oneOf")),
        ),
        (
            "a feature error without an outcome for the user",
            "feature",
            |d| {
                d["errors"][0].as_object_mut().unwrap().remove("outcome");
            },
            Box::new(|f| f.message.contains("\"outcome\"")),
        ),
        (
            "a non-functional requirement without a measurable criterion",
            "feature",
            |d| {
                d["nonFunctional"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("criterion");
            },
            Box::new(|f| f.message.contains("\"criterion\"")),
        ),
        (
            "a port without an owner",
            "port",
            |d| {
                d.as_object_mut().unwrap().remove("owner");
            },
            Box::new(|f| f.message.contains("\"owner\"")),
        ),
        (
            "a port without an approval request",
            "port",
            |d| {
                d.as_object_mut().unwrap().remove("approval");
            },
            Box::new(|f| f.message.contains("\"approval\"")),
        ),
        (
            "a ladder entry that does not say why the higher rungs failed",
            "port",
            |d| d["ladder"][0]["rejected"] = json!([]),
            Box::new(has_rule("schema/minItems")),
        ),
        (
            "a composition with no entry",
            "composition",
            |d| {
                d.as_object_mut().unwrap().remove("entry");
            },
            Box::new(|f| f.message.contains("\"entry\"")),
        ),
        (
            "an enum with fields",
            "domain",
            |d| {
                d["types"][0]["fields"] =
                    json!([{"id": "x", "type": "string", "title": "X", "description": "x"}])
            },
            Box::new(|_| true),
        ),
    ];
    for (name, kind, change, wanted) in cases {
        let found = broken(kind, change);
        assert!(
            some(&found, wanted),
            "the schema refuses {name}: {:?}",
            found
                .iter()
                .map(|d| (&d.rule, &d.message))
                .collect::<Vec<_>>()
        );
    }
}

// ts: "validate.test.ts > a finding > carries the place of the fault"
#[test]
fn carries_the_place_of_the_fault() {
    let text = sample("domain").replacen("kind: entity", "kind: aggregate", 1);
    let found = validate_text(&text, "notes.domain.yaml");
    let line = text
        .split('\n')
        .position(|l| l.contains("kind: aggregate"))
        .unwrap();
    let hit = found.iter().find(|f| f.rule == "schema/enum").unwrap();
    assert_eq!(hit.range["start"]["line"], json!(line));
    assert_eq!(hit.severity, "error");
    assert_eq!(hit.file, "notes.domain.yaml");
}

// ts: "validate.test.ts > a finding > reports YAML that does not parse"
#[test]
fn reports_yaml_that_does_not_parse() {
    let found = validate_text("kind: domain\n  id: [", "bad.yaml");
    assert!(!found.is_empty());
    assert!(found.iter().all(|f| f.rule.starts_with("yaml/")));
}

// ts: "validate.test.ts > a finding > reports a key written twice"
#[test]
fn reports_a_key_written_twice() {
    let found = validate_text("kind: domain\nkind: feature\n", "twice.yaml");
    assert_eq!(found[0].rule, "yaml/duplicate-key");
}

// ts: "freeze.test.ts > versions > orders and bumps semantic versions, and reads ranges"
#[test]
fn orders_and_bumps_semantic_versions_and_reads_ranges() {
    use sherpa_ir::version::{bumped, level_between};
    assert_eq!(
        [
            bumped("0.1.0", "patch"),
            bumped("0.1.3", "minor"),
            bumped("0.4.2", "major")
        ],
        ["0.1.1", "0.2.0", "1.0.0"]
    );
    assert_eq!(
        [
            level_between("0.1.0", "0.1.1"),
            level_between("0.1.0", "0.2.0"),
            level_between("0.9.0", "1.0.0")
        ],
        ["patch", "minor", "major"]
    );
    assert!(sherpa_ir::js::compare_versions("0.10.0", "0.9.0") > 0.0);
    let s = sherpa_ir::js::satisfies;
    assert_eq!(
        [
            s("0.1.4", "^0.1.0"),
            s("0.2.0", "^0.1.0"),
            s("1.4.0", "^1.2.0"),
            s("2.0.0", "^1.2.0"),
            s("0.1.0", "0.1.0")
        ],
        [true, false, true, false, true]
    );
}
