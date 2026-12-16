//! Loading single IR files (FS-IR-01…09).

#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::path::Path;

use sherpa_ir::load::load;
use sherpa_ir::{IrFile, Kind};

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/lend/.sherpa/ir")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn rules(text: &str) -> Vec<(String, String)> {
    load(text, "f.yaml")
        .diagnostics
        .iter()
        .map(|d| (d.rule.to_string(), d.pointer.clone().unwrap_or_default()))
        .collect()
}

#[test]
fn lend_domain_loads() {
    let loaded = load(&fixture("lend.domain.yaml"), ".sherpa/ir/lend.domain.yaml");
    assert_eq!(loaded.diagnostics, vec![]);
    let file = loaded.file.unwrap();
    assert_eq!(file.kind(), Kind::Domain);
    assert_eq!(file.header().id, "lend.domain");
}

// spec: FS-IR-01
#[test]
fn fs_ir_01_header_keys_are_required() {
    let text = fixture("lend.domain.yaml")
        .replace("risk:\n  level: low\n  reasons:\n    - domain-only\n", "");
    let loaded = load(&text, "f.yaml");
    assert!(loaded.file.is_none());
    let d = &loaded.diagnostics[0];
    assert_eq!(d.rule.as_str(), "schema/required");
    assert_eq!(d.pointer.as_deref(), Some(""));
    assert_eq!(d.params.get("property").map(String::as_str), Some("risk"));
}

// spec: FS-IR-01
#[test]
fn fs_ir_01_old_format_is_refused() {
    let text = fixture("lend.domain.yaml").replace("sherpa: \"1.0\"", "sherpa: \"0.2\"");
    assert_eq!(rules(&text), [("ir/format".into(), "/sherpa".into())]);
}

// spec: FS-IR-03
#[test]
fn fs_ir_03_duplicate_key_is_located() {
    let text = fixture("lend.domain.yaml").replace("      identity: id\n      fields:\n        - id: id\n          title: Loan ID", "      identity: id\n      identity: id\n      fields:\n        - id: id\n          title: Loan ID");
    let loaded = load(&text, "f.yaml");
    assert!(loaded.file.is_none());
    let d = &loaded.diagnostics[0];
    assert_eq!(d.rule.as_str(), "ir/yaml/duplicate-key");
    let line = text
        .lines()
        .position(|l| l == "      identity: id")
        .unwrap()
        + 2;
    assert_eq!(d.span.unwrap().start.line, line);
}

// spec: FS-IR-03
#[test]
fn fs_ir_03_anchor_is_refused() {
    let text = fixture("lend.domain.yaml").replace(
        "      identity: id\n      fields:\n        - id: id\n          title: Loan ID",
        "      identity: &f id\n      fields:\n        - id: *f\n          title: Loan ID",
    );
    let loaded = load(&text, "f.yaml");
    assert!(loaded.file.is_none());
    assert!(
        loaded
            .diagnostics
            .iter()
            .all(|d| d.rule.as_str() == "ir/yaml/anchor")
    );
}

// spec: FS-IR-08
#[test]
fn fs_ir_08_unknown_key_is_refused() {
    let text = fixture("lend.domain.yaml").replace(
        "          title: Thing\n",
        "          title: Thing\n          notes: extra\n",
    );
    assert_eq!(
        rules(&text),
        [(
            "schema/additionalProperties".into(),
            "/types/0/entity/fields/1/notes".into()
        )]
    );
}

// spec: FS-IR-11
#[test]
fn fs_ir_11_description_is_one_line() {
    let text = fixture("lend.domain.yaml").replace(
        "        description: The thing came back.\n        terminal: true",
        "        description: \"The thing\\ncame back.\"\n        terminal: true",
    );
    assert_eq!(
        rules(&text),
        [(
            "schema/pattern".into(),
            "/lifecycles/0/states/2/description".into()
        )]
    );
}

// spec: FS-IR-19
#[test]
fn fs_ir_19_from_is_a_list() {
    let text = fixture("lend.domain.yaml").replace(
        "        from:\n          - lent\n        event: reachDue",
        "        from: lent\n        event: reachDue",
    );
    assert_eq!(
        rules(&text),
        [(
            "schema/type".into(),
            "/lifecycles/0/transitions/0/from".into()
        )]
    );
}

// spec: FS-IR-25
#[test]
fn fs_ir_25_domain_needs_a_type() {
    let text = fixture("lend.domain.yaml");
    let start = text.find("types:\n").unwrap();
    let end = text.find("lifecycles:\n").unwrap();
    let text = format!("{}types: []\n{}", &text[..start], &text[end..]);
    assert!(rules(&text).contains(&("schema/minItems".into(), "/types".into())));
}

// spec: FS-IR-26, FS-IR-04
#[test]
fn fs_ir_26_type_variant_is_tagged() {
    let text = fixture("lend.domain.yaml").replace(
        "  - entity:\n      id: Loan\n",
        "  - kind: entity\n    entity:\n      id: Loan\n",
    );
    let found = rules(&text);
    assert_ne!(found, []);
    assert!(
        found.iter().all(|(_, p)| p.starts_with("/types/0")),
        "{found:?}"
    );
}

// spec: FS-IR-04
#[test]
fn fs_ir_04_tagged_variant_errors_are_refined() {
    // A field in the Loan entity without a type: the entity branch alone is reported, not `oneOf`.
    let text = fixture("lend.domain.yaml").replace(
        "          description: What was lent, in the user's words.\n          type: string\n",
        "          description: What was lent, in the user's words.\n",
    );
    assert_eq!(
        rules(&text),
        [("schema/required".into(), "/types/0/entity/fields/1".into())]
    );
}

// spec: FS-IR-09
#[test]
fn fs_ir_09_emission_round_trips() {
    let text = fixture("lend.domain.yaml");
    let file = load(&text, "f.yaml").file.unwrap();
    let emitted = sherpa_text::to_yaml(&file.to_json().unwrap()).unwrap();
    assert_eq!(
        emitted, text,
        "the fixture is the canonical emission of its data"
    );
    let again = load(&emitted, "f.yaml").file.unwrap();
    assert_eq!(again, file);
    assert!(matches!(again, IrFile::Domain(_)));
}
