//! JavaScript's numeric conversions and comparisons that cel-js relies on: `Number(string)`, `BigInt(string)`, `a < b`
//! across BigInt and Number, `new Date(x)`'s clipping, and the white space `String.prototype.trim` removes.

use crate::value::Value;
use std::cmp::Ordering;

/// The white space and line terminators of ECMAScript (`trim`): not U+0085, but U+FEFF.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn radix(s: &str, r: u32) -> Option<f64> {
    if s.is_empty() || !s.chars().all(|c| c.is_digit(r)) {
        return None;
    }
    let mut v = 0f64;
    for c in s.chars() {
        v = v * r as f64 + c.to_digit(r).unwrap() as f64;
    }
    Some(v)
}

/// `Number(s)` of a string.
pub fn string_to_number(s: &str) -> f64 {
    let t = js_trim(s);
    if t.is_empty() {
        return 0.0;
    }
    for (p, r) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = t.strip_prefix(p) {
            return radix(rest, r).unwrap_or(f64::NAN);
        }
    }
    let (sign, body) = match t.as_bytes()[0] {
        b'+' => (1.0, &t[1..]),
        b'-' => (-1.0, &t[1..]),
        _ => (1.0, t),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    // StrUnsignedDecimalLiteral: digits, an optional fraction, an optional exponent; at least one digit before the exponent.
    let b = body.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize| {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - s
    };
    let mut n = digits(&mut i);
    if i < b.len() && b[i] == b'.' {
        i += 1;
        n += digits(&mut i);
    }
    if n == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return f64::NAN;
        }
    }
    if i != b.len() {
        return f64::NAN;
    }
    let text = if body.starts_with('.') {
        format!("0{body}")
    } else {
        body.to_string()
    };
    let text = text.replace(".e", ".0e").replace(".E", ".0E");
    let text = if text.ends_with('.') {
        format!("{text}0")
    } else {
        text
    };
    sign * text.parse::<f64>().unwrap_or(f64::NAN)
}

/// `BigInt(s)` of a string; `None` where JavaScript throws (and where the value is beyond what the port holds).
pub fn string_to_bigint(s: &str) -> Option<i128> {
    let t = js_trim(s);
    if t.is_empty() {
        return Some(0);
    }
    for (p, r) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(rest) = t.strip_prefix(p) {
            if rest.is_empty() || !rest.chars().all(|c| c.is_digit(r)) {
                return None;
            }
            return i128::from_str_radix(rest, r).ok();
        }
    }
    let body = t
        .strip_prefix('+')
        .or_else(|| t.strip_prefix('-'))
        .unwrap_or(t);
    if body.is_empty() || !body.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    t.strip_prefix('+').unwrap_or(t).parse::<i128>().ok()
}

/// `BigInt(x)` of a Number: an integer, or `None` (a RangeError).
pub fn number_to_bigint(x: f64) -> Option<i128> {
    if !x.is_finite() || x.trunc() != x || x.abs() >= 1.7e38 {
        return None;
    }
    Some(x as i128)
}

/// A number as JavaScript's relational comparison sees it, after `valueOf`.
#[derive(Clone, Copy)]
pub enum Num {
    Big(i128),
    F(f64),
}

pub fn numeric(v: &Value) -> Option<Num> {
    Some(match v {
        Value::Int(i) | Value::Uint(i) => Num::Big(*i),
        Value::Double(d) => Num::F(*d),
        Value::Bool(b) => Num::F(if *b { 1.0 } else { 0.0 }),
        Value::Timestamp(t) => Num::F(*t),
        Value::Duration(d) => Num::F(d.seconds as f64 * 1000.0 + d.nanos / 1_000_000.0),
        Value::Null => Num::F(0.0),
        _ => return None,
    })
}

fn cmp_big_f(i: i128, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    let fl = f.floor();
    if fl < -1.7e38 {
        return Some(Ordering::Greater);
    }
    if fl > 1.7e38 {
        return Some(Ordering::Less);
    }
    let fi = fl as i128;
    Some(match i.cmp(&fi) {
        Ordering::Equal if f != fl => Ordering::Less,
        o => o,
    })
}

pub fn cmp_num(a: Num, b: Num) -> Option<Ordering> {
    match (a, b) {
        (Num::Big(x), Num::Big(y)) => Some(x.cmp(&y)),
        (Num::F(x), Num::F(y)) => x.partial_cmp(&y),
        (Num::Big(x), Num::F(y)) => cmp_big_f(x, y),
        (Num::F(x), Num::Big(y)) => cmp_big_f(y, x).map(Ordering::reverse),
    }
}

/// `a < b` as JavaScript decides it; `None` is undefined (a NaN).
pub fn js_compare(a: &Value, b: &Value) -> Option<Ordering> {
    if let (Value::Str(x), Value::Str(y)) = (a, b) {
        return Some(sherpa_js::compare_utf16(x, y));
    }
    cmp_num(numeric(a)?, numeric(b)?)
}

/// `new Date(x)`'s time value.
pub fn time_clip(x: f64) -> f64 {
    if !x.is_finite() || x.abs() > 8.64e15 {
        return f64::NAN;
    }
    x.trunc() + 0.0
}
