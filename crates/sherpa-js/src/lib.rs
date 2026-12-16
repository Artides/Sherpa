//! The JavaScript semantics the engine keeps because they change behaviour (S7-R1, 0197): how a number is spelled
//! (`Number.prototype.toString`, which `JSON.stringify` uses), canonical JSON with JavaScript's key order, the `sha256:` hashes
//! of it (OD-31: identical across the engines), and lengths in UTF-16 code units.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write;

/// A number as JavaScript spells it (`String(x)`, ECMAScript Number::toString): the shortest digits that read back as the same
/// number, in decimal notation from 1e-7 up to 1e21, otherwise as `d.ddde±n`. `-0` is `0`. Not finite: `NaN`, `Infinity`.
pub fn js_number(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if x == 0.0 {
        return "0".into();
    }
    if x < 0.0 {
        return format!("-{}", js_number(-x));
    }
    let (digits, n) = shortest(x);
    let k = digits.len() as i32;
    let mut out = String::new();
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(&digits);
    } else {
        let e = n - 1;
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        let _ = write!(out, "e{}{}", if e >= 0 { '+' } else { '-' }, e.abs());
    }
    out
}

/// The shortest decimal digits of a positive finite number, without leading or trailing zeros, and `n` such that the number
/// is `0.digits × 10^n`.
fn shortest(x: f64) -> (String, i32) {
    let mut buffer = ryu::Buffer::new();
    let text = buffer.format_finite(x);
    let (mantissa, exponent) = match text.split_once('e') {
        Some((m, e)) => (m, e.parse::<i32>().unwrap_or(0)),
        None => (text, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut digits: String = format!("{whole}{fraction}");
    let mut n = whole.len() as i32 + exponent;
    while digits.starts_with('0') && digits.len() > 1 {
        digits.remove(0);
        n -= 1;
    }
    while digits.ends_with('0') && digits.len() > 1 {
        digits.pop();
    }
    (digits, n)
}

/// A number as `JSON.parse(JSON.stringify(x))` gives it to serde: an integer when it is one (and safe), `null` when it is
/// not finite, `-0` as `0`.
pub fn json_number(x: f64) -> Value {
    if !x.is_finite() {
        return Value::Null;
    }
    if x == x.trunc() && x.abs() <= 9_007_199_254_740_991.0 {
        return Value::from(x as i64);
    }
    serde_json::Number::from_f64(x)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

/// Whether a key is an array index to JavaScript (`0` … `4294967294`, no leading zero): such keys come first in an object's
/// own keys, in numeric order, whatever order they were set in.
pub fn is_index(key: &str) -> bool {
    if key.is_empty()
        || key.len() > 10
        || !key.bytes().all(|b| b.is_ascii_digit())
        || (key.len() > 1 && key.starts_with('0'))
    {
        return false;
    }
    key.parse::<u64>().is_ok_and(|v| v <= 4_294_967_294)
}

/// Orders two keys by UTF-16 code units, as JavaScript's default `sort()` does.
pub fn compare_utf16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The keys of an object in the order `JSON.stringify` writes them after `canonicalJson` sorted them: index-like keys first, in
/// numeric order, then the others by UTF-16 code units.
fn canonical_keys(map: &serde_json::Map<String, Value>) -> Vec<&String> {
    // BUG-01 (diff/bugs.md, 0194): the oracle builds the sorted copy by assignment, and `out["__proto__"] = v` sets the
    // prototype instead of a key, so a `__proto__` key is dropped, at any depth. Reproduced until the cutover.
    let mut keys: Vec<&String> = map.keys().filter(|k| k.as_str() != "__proto__").collect();
    keys.sort_by(|a, b| match (is_index(a), is_index(b)) {
        (true, true) => a
            .parse::<u64>()
            .unwrap_or(0)
            .cmp(&b.parse::<u64>().unwrap_or(0)),
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        (false, false) => compare_utf16(a, b),
    });
    keys
}

/// `canonicalJson` (src/core/util.ts): JSON with every object's keys in sorted order, spelled as JavaScript spells it.
pub fn canonical_json(value: &Value) -> String {
    let mut out = String::new();
    write_canonical(&mut out, value);
    out
}

fn write_canonical(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            // JSON.stringify writes a number that is not finite as null.
            if x.is_finite() {
                out.push_str(&js_number(x));
            } else {
                out.push_str("null");
            }
        }
        Value::String(s) => out.push_str(&serde_json::to_string(s).unwrap_or_default()),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(out, item);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (i, key) in canonical_keys(map).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).unwrap_or_default());
                out.push(':');
                write_canonical(out, &map[key]);
            }
            out.push('}');
        }
    }
}

/// `sha256:` and the hex digest of the bytes (`sha256` in src/core/util.ts; a string is hashed as UTF-8).
pub fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(71);
    out.push_str("sha256:");
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// `hashOf`: the hash of a value's canonical JSON (OD-31).
pub fn hash_of(value: &Value) -> String {
    sha256(canonical_json(value).as_bytes())
}

/// A text's length as JavaScript counts it, in UTF-16 code units.
pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `tokensOf` (src/core/model/runner.ts): the UTF-16 length of the texts, divided by four, rounded up.
pub fn tokens_estimate(texts: &[&str]) -> u64 {
    let total: usize = texts.iter().map(|t| utf16_len(t)).sum();
    total.div_ceil(4) as u64
}

/// An object's entries in JavaScript's order: index-like keys ascending, then the others as inserted.
pub fn js_entries(o: &serde_json::Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut index: Vec<(u64, (&String, &Value))> = o
        .iter()
        .filter(|(k, _)| is_index(k))
        .map(|e| (e.0.parse().unwrap_or(0), e))
        .collect();
    index.sort_by_key(|(i, _)| *i);
    let mut out: Vec<(&String, &Value)> = index.into_iter().map(|(_, e)| e).collect();
    out.extend(o.iter().filter(|(k, _)| !is_index(k)));
    out
}

/// `JSON.stringify` of a string.
pub fn stringify_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `JSON.stringify(v, null, 2)`.
pub fn stringify_pretty(v: &Value) -> String {
    fn go(v: &Value, indent: &str, out: &mut String) {
        let inner = format!("{indent}  ");
        match v {
            Value::Array(a) if !a.is_empty() => {
                out.push_str("[\n");
                for (i, x) in a.iter().enumerate() {
                    out.push_str(&inner);
                    go(x, &inner, out);
                    out.push_str(if i + 1 < a.len() { ",\n" } else { "\n" });
                }
                out.push_str(indent);
                out.push(']');
            }
            Value::Object(o) if !o.is_empty() => {
                let entries = js_entries(o);
                out.push_str("{\n");
                for (i, (k, x)) in entries.iter().enumerate() {
                    out.push_str(&inner);
                    out.push_str(&stringify_str(k));
                    out.push_str(": ");
                    go(x, &inner, out);
                    out.push_str(if i + 1 < entries.len() { ",\n" } else { "\n" });
                }
                out.push_str(indent);
                out.push('}');
            }
            other => out.push_str(&stringify(other)),
        }
    }
    let mut out = String::new();
    go(v, "", &mut out);
    out
}

/// `JSON.stringify` of a value: JavaScript's numbers and key order, no spaces.
pub fn stringify(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() {
                js_number(x)
            } else {
                "null".into()
            }
        }
        Value::String(s) => stringify_str(s),
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(stringify).collect::<Vec<_>>().join(",")
        ),
        Value::Object(o) => format!(
            "{{{}}}",
            js_entries(o)
                .into_iter()
                .map(|(k, x)| format!("{}:{}", stringify_str(k), stringify(x)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_are_spelled_as_javascript_spells_them() {
        for (x, s) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-1.5, "-1.5"),
            (0.1, "0.1"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (1.5e-7, "1.5e-7"),
            (0.000001, "0.000001"),
            (0.1 + 0.2, "0.30000000000000004"),
            (9007199254740993.0, "9007199254740992"),
            (5e-324, "5e-324"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (2.5e25, "2.5e+25"),
        ] {
            assert_eq!(js_number(x), s, "{x:e}");
        }
    }

    #[test]
    fn canonical_json_puts_index_like_keys_first_and_sorts_the_rest_by_utf16() {
        let v = json!({"b": 1, "10": 2, "a": [1.0, -0.0, 1e21], "2": null, "01": true, "\u{1F600}": 1, "\u{FF61}": 2});
        assert_eq!(
            canonical_json(&v),
            "{\"2\":null,\"10\":2,\"01\":true,\"a\":[1,0,1e+21],\"b\":1,\"\u{1F600}\":1,\"\u{FF61}\":2}"
        );
    }

    #[test]
    fn a_proto_key_is_dropped_as_the_oracle_drops_it() {
        assert_eq!(
            canonical_json(&json!({"__proto__": {"a": 1}, "b": [{"__proto__": 1}]})),
            "{\"b\":[{}]}"
        );
    }

    #[test]
    fn hashes_and_lengths() {
        assert_eq!(
            sha256(b"abc"),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(utf16_len("a\u{1F600}"), 3);
        assert_eq!(tokens_estimate(&["abcde", "\u{1F600}"]), 2);
    }
}
