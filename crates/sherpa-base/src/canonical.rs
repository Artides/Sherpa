//! Canonical JSON per RFC 8785 (JCS): the only byte form that is ever hashed.

use serde::Serialize;

/// Why a value has no canonical form.
#[derive(Debug, thiserror::Error)]
pub enum CanonicalError {
    /// The value cannot be written as I-JSON: an integer outside ±2^53, a non-finite float,
    /// or a map with non-string keys.
    #[error("the value has no canonical JSON form: {0}")]
    NotIJson(String),
}

/// The RFC 8785 bytes of `value`: keys sorted by UTF-16 code units, shortest round-trip numbers,
/// minimal string escapes, no whitespace.
///
/// # Errors
///
/// [`CanonicalError::NotIJson`] when the value cannot be represented exactly in I-JSON. Such values
/// must be written as strings by the type that owns them.
pub fn to_canonical_bytes<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, CanonicalError> {
    serde_jcs::to_vec(value).map_err(|e| CanonicalError::NotIJson(e.to_string()))
}

/// The text of a committed JSON file: the RFC 8785 form of `value` laid out with two-space indentation,
/// one member or element per line, `": "` after a key, and a final newline. Tokens (keys, strings,
/// numbers) are exactly those of the canonical bytes, so parsing the text gives the canonical value.
///
/// # Errors
///
/// [`CanonicalError::NotIJson`] as for [`to_canonical_bytes`].
pub fn to_canonical_file<T: Serialize + ?Sized>(value: &T) -> Result<String, CanonicalError> {
    let bytes = to_canonical_bytes(value)?;
    let compact = String::from_utf8(bytes).map_err(|e| CanonicalError::NotIJson(e.to_string()))?;
    let mut out = String::with_capacity(compact.len() * 2);
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = compact.chars().peekable();
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth));
    };
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '{' | '[' => {
                out.push(c);
                if chars.peek().is_some_and(|n| *n == '}' || *n == ']') {
                    if let Some(close) = chars.next() {
                        out.push(close);
                    }
                } else {
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                newline(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(',');
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            other => out.push(other),
        }
    }
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// RFC 8785 §3.2.2 and appendix B.
    // spec: FS-REC-13
    #[test]
    fn rfc_8785_example() {
        let input = r#"{"numbers":[333333333.33333329,1E30,4.50,2e-3,0.000000000000000000000000001],"string":"\u20ac$\u000F\u000aA'\u0042\u0022\u005c\\\"\/","literals":[null,true,false]}"#;
        let expected = r#"{"literals":[null,true,false],"numbers":[333333333.3333333,1e+30,4.5,0.002,1e-27],"string":"€$\u000f\nA'B\"\\\\\"/"}"#;
        let value: serde_json::Value = serde_json::from_str(input).unwrap();
        assert_eq!(
            String::from_utf8(to_canonical_bytes(&value).unwrap()).unwrap(),
            expected
        );
    }

    /// RFC 8785 §3.2.3: properties sort by their UTF-16 code units, not by scalar value.
    // spec: FS-REC-13
    #[test]
    fn keys_sort_by_utf16_code_units() {
        let value = json!({"\u{20ac}": "Euro Sign", "\r": "Carriage Return", "\u{fb33}": "Hebrew Letter Dalet With Dagesh", "1": "One", "\u{1f600}": "Emoji: Grinning Face", "\u{80}": "Control", "\u{f6}": "Latin Small Letter O With Diaeresis"});
        let out = String::from_utf8(to_canonical_bytes(&value).unwrap()).unwrap();
        let order: Vec<&str> = [
            "\r",
            "1",
            "\u{80}",
            "\u{f6}",
            "\u{20ac}",
            "\u{1f600}",
            "\u{fb33}",
        ]
        .to_vec();
        let positions: Vec<usize> = order
            .iter()
            .map(|k| out.find(&serde_json::to_string(k).unwrap()).unwrap())
            .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{out}");
    }

    // spec: FS-REC-14
    #[test]
    fn unsafe_integers_are_refused() {
        assert!(to_canonical_bytes(&json!(9_007_199_254_740_993_u64)).is_err());
        assert!(to_canonical_bytes(&json!(9_007_199_254_740_992_u64)).is_ok());
    }

    // spec: FS-REC-13
    #[test]
    fn key_order_of_the_input_does_not_matter() {
        let a = json!({"b": 1, "a": [true, {"y": 2, "x": 1}]});
        let b = json!({"a": [true, {"x": 1, "y": 2}], "b": 1});
        assert_eq!(
            to_canonical_bytes(&a).unwrap(),
            to_canonical_bytes(&b).unwrap()
        );
    }

    // spec: FS-REC-08
    #[test]
    fn fs_rec_08_json_layout_is_fixed() {
        let value =
            json!({"b": [1, 2.5, 1e30, {}, []], "a": {"z": "x,y:{}\\\"", "y": null}, "c": true});
        let text = to_canonical_file(&value).unwrap();
        let expected = "{\n  \"a\": {\n    \"y\": null,\n    \"z\": \"x,y:{}\\\\\\\"\"\n  },\n  \"b\": [\n    1,\n    2.5,\n    1e+30,\n    {},\n    []\n  ],\n  \"c\": true\n}\n";
        assert_eq!(text, expected);
        let back: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back, value);
        assert_eq!(to_canonical_file(&json!([])).unwrap(), "[]\n");
    }
}
