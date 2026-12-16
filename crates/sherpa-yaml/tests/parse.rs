//! Spot checks of the YAML port; its parity with the TypeScript engine is proven by `cargo xtask probe yaml.parse` (0198).

use serde_json::json;
use sherpa_yaml::document::SourceDocument;

fn parse(text: &str) -> (serde_json::Value, Vec<serde_json::Value>) {
    let d = SourceDocument::parse(text).expect("parses");
    (d.data.to_json(), d.diagnostics())
}

#[test]
fn reads_the_core_schema() {
    let (data, diagnostics) = parse("a: 1\nb: [x, {c: .inf}]\nd: |\n  text\ne: 0x1F\nf: ~\n");
    assert_eq!(
        data,
        json!({"a": 1, "b": ["x", {"c": null}], "d": "text\n", "e": 31, "f": null})
    );
    assert!(diagnostics.is_empty());
}

#[test]
fn a_duplicate_key_is_an_error_where_the_key_is() {
    let (data, diagnostics) = parse("a: 1\na: 2\n");
    assert_eq!(data, json!({}));
    assert_eq!(diagnostics[0]["ruleId"], "yaml/duplicate-key");
    assert_eq!(
        diagnostics[0]["range"]["start"],
        json!({"line": 1, "character": 0})
    );
}

#[test]
fn an_alias_before_its_anchor_is_refused() {
    let err = SourceDocument::parse("x: *b\ny: &b 1\n").err().unwrap();
    assert_eq!(
        err,
        "Unresolved alias (the anchor must be set before the alias): b"
    );
}

#[test]
fn index_keys_come_first_as_in_javascript() {
    let (data, _) = parse("b: 1\n2: x\na: 2\n1: y\n");
    assert_eq!(
        serde_json::to_string(&data).unwrap(),
        r#"{"1":"y","2":"x","b":1,"a":2}"#
    );
}

#[test]
fn a_collection_key_is_written_as_flow_yaml() {
    let (data, _) = parse("? [a, {b: 1}]\n: v\n");
    assert_eq!(data, json!({"[ a, { b: 1 } ]": "v"}));
}

#[test]
fn a_second_document_is_reported() {
    let (_, diagnostics) = parse("a: 1\n---\nb: 2\n");
    assert_eq!(
        diagnostics.last().unwrap()["ruleId"],
        "yaml/multiple-documents"
    );
}

/// Moved from `test/validate.test.ts` (S7-R1): the YAML parts of "a finding". The schema parts move with `sherpa-schema` (R2).
#[test]
fn yaml_that_does_not_parse_and_a_key_written_twice_are_reported() {
    let bad = sherpa_yaml::document::SourceDocument::parse("kind: domain\n  id: [").unwrap();
    let found = bad.diagnostics();
    assert!(!found.is_empty());
    assert!(
        found
            .iter()
            .all(|f| f["ruleId"].as_str().unwrap().starts_with("yaml/"))
    );
    let twice =
        sherpa_yaml::document::SourceDocument::parse("kind: domain\nkind: feature\n").unwrap();
    assert_eq!(twice.diagnostics()[0]["ruleId"], "yaml/duplicate-key");
}
