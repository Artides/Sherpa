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
}
