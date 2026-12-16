//! The writer reads back as the same data (0198); the property suite is `cargo xtask probe yaml.stringify`.

use serde_json::json;
use sherpa_yaml::document::SourceDocument;
use sherpa_yaml::write::stringify;

#[test]
fn values_read_back_the_same() {
    let value = json!({
        "a": [1, [2, 3], {"b": "x y", "c": "line\none\n"}],
        "0": null, "k:": "-x", "e": {}, "f": [[{"g": true}]], "t": "true", "n": "  lead\ntail", "u": "\u{0}\u{7f}é",
    });
    let text = stringify(&value);
    let back = SourceDocument::parse(&text).unwrap();
    assert!(back.syntax.is_empty(), "{text}");
    assert_eq!(back.data.to_json(), value, "{text}");
}

#[test]
fn text_of_several_lines_is_a_literal_block() {
    let text = stringify(&json!({"d": "one\ntwo\n"}));
    assert_eq!(text, "d: |\n  one\n  two\n");
}
