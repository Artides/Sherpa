//! The handlers of `functions.js` and `overloads.js`, with JavaScript's semantics where cel-js leaves them to JavaScript.

use crate::error::CelErr;
use crate::eval::Ev;
use crate::jsnum::{
    self, js_compare, js_trim, number_to_bigint, string_to_bigint, string_to_number, time_clip,
};
use crate::registry::FnH;
use crate::value::{Duration, Obj, Value, num_text, property_key, u16s};
use base64::Engine;
use chrono::{Datelike, TimeZone, Timelike};
use std::cmp::Ordering;
use std::rc::Rc;

type R = Result<Value, CelErr>;

const MAX_INT: i128 = i64::MAX as i128;
const MIN_INT: i128 = i64::MIN as i128;
const MAX_UINT: i128 = u64::MAX as i128;
const BILLION: f64 = 1_000_000_000.0;

fn err(code: &'static str, msg: impl Into<String>) -> CelErr {
    CelErr::coded(code, msg)
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Null => false,
        Value::Int(i) => *i != 0,
        Value::Double(d) => *d != 0.0 && !d.is_nan(),
        Value::Str(s) => !s.is_empty(),
        _ => true,
    }
}

/// `a === b`.
pub fn strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Double(x), Value::Double(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Type(x), Value::Type(y)) => x == y,
        (Value::Namespace(x), Value::Namespace(y)) => x == y,
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y),
        (Value::Map(x), Value::Map(y)) => Rc::ptr_eq(x, y),
        (Value::Message(x), Value::Message(y)) => Rc::ptr_eq(x, y),
        (Value::Bytes(x, _), Value::Bytes(y, _)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// `a == b` between a BigInt and a Number (or two BigInts).
pub fn loose_eq_num(a: &Value, b: &Value) -> bool {
    match (jsnum::numeric(a), jsnum::numeric(b)) {
        (Some(x), Some(y))
            if matches!(a, Value::Int(_) | Value::Uint(_) | Value::Double(_))
                && matches!(b, Value::Int(_) | Value::Uint(_) | Value::Double(_)) =>
        {
            jsnum::cmp_num(x, y) == Some(Ordering::Equal)
        }
        _ => strict_eq(a, b),
    }
}

/// `isEqual` of overloads.js.
pub fn is_equal(ev: &Ev, a: &Value, b: &Value) -> R {
    if strict_eq(a, b) {
        return Ok(Value::Bool(true));
    }
    let object = |v: &Value| {
        !matches!(
            v,
            Value::Str(_) | Value::Bool(_) | Value::Int(_) | Value::Double(_)
        )
    };
    Ok(Value::Bool(match a {
        Value::Str(_) | Value::Bool(_) => false,
        Value::Int(_) => matches!(b, Value::Double(_)) && loose_eq_num(a, b),
        Value::Double(_) => matches!(b, Value::Int(_)) && loose_eq_num(a, b),
        _ => {
            if !object(b) {
                return Ok(Value::Bool(false));
            }
            let (lt, rt) = (ev.debug_type(a)?, ev.debug_type(b)?);
            if lt != rt {
                return Ok(Value::Bool(false));
            }
            match ev.reg.find_binary("==", &lt, &rt)? {
                None => false,
                Some(found) => truthy(&ev.apply_found(&found, a, b)?),
            }
        }
    }))
}

pub fn identity(_: &Ev, a: &[Value]) -> R {
    Ok(a[0].clone())
}
pub fn never(_: &Ev, _: &[Value]) -> R {
    Err(CelErr::js("a macro is not called"))
}

fn s(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        _ => "",
    }
}
fn int(v: &Value) -> i128 {
    match v {
        Value::Int(i) | Value::Uint(i) => *i,
        _ => 0,
    }
}
fn bytes(v: &Value) -> &[u8] {
    match v {
        Value::Bytes(b, _) => b,
        _ => &[],
    }
}
fn s_val(x: impl AsRef<str>) -> Value {
    Value::str(x.as_ref())
}

pub fn bool_of_string(_: &Ev, a: &[Value]) -> R {
    match s(&a[0]) {
        "1" | "t" | "true" | "TRUE" | "True" => Ok(Value::Bool(true)),
        "0" | "f" | "false" | "FALSE" | "False" => Ok(Value::Bool(false)),
        v => Err(err(
            "bool_conversion_error",
            format!("bool() conversion error: invalid string value \"{v}\""),
        )),
    }
}

pub fn size_string(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Int(s(&a[0]).chars().count() as i128))
}
pub fn size_bytes(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Int(bytes(&a[0]).len() as i128))
}
pub fn size_list(_: &Ev, a: &[Value]) -> R {
    match &a[0] {
        Value::List(l) => Ok(Value::Int(l.len() as i128)),
        _ => Err(CelErr::js("not a list")),
    }
}
pub fn size_map(_: &Ev, a: &[Value]) -> R {
    match &a[0] {
        Value::Map(m) => Ok(Value::Int(m.entries.len() as i128)),
        _ => Err(CelErr::js("not a map")),
    }
}
pub fn bytes_of_string(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Bytes(Rc::new(s(&a[0]).as_bytes().to_vec()), true))
}
pub fn double_of_int(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Double(int(&a[0]) as f64))
}
pub fn double_of_string(_: &Ev, a: &[Value]) -> R {
    let v = s(&a[0]);
    let e = || {
        err(
            "double_conversion_error",
            "double() type error: cannot convert to double",
        )
    };
    if v.is_empty() || v != js_trim(v) {
        return Err(e());
    }
    match v.to_lowercase().as_str() {
        "inf" | "+inf" | "infinity" | "+infinity" => Ok(Value::Double(f64::INFINITY)),
        "-inf" | "-infinity" => Ok(Value::Double(f64::NEG_INFINITY)),
        "nan" => Ok(Value::Double(f64::NAN)),
        _ => {
            let p = string_to_number(v);
            if p.is_nan() {
                Err(e())
            } else {
                Ok(Value::Double(p))
            }
        }
    }
}
pub fn int_of_double(_: &Ev, a: &[Value]) -> R {
    let Value::Double(d) = a[0] else {
        return Err(CelErr::js("not a number"));
    };
    if d.is_finite() {
        return number_to_bigint(d.trunc())
            .map(Value::Int)
            .ok_or_else(|| CelErr::engine("gap(0201): an integer beyond the port's range"));
    }
    Err(err(
        "numeric_overflow",
        "int() type error: integer overflow",
    ))
}
pub fn int_of_string(_: &Ev, a: &[Value]) -> R {
    let v = s(&a[0]);
    let e = || {
        err(
            "int_conversion_error",
            "int() type error: cannot convert to int",
        )
    };
    if v != js_trim(v) || v.encode_utf16().count() > 20 || v.contains("0x") {
        return Err(e());
    }
    match string_to_bigint(v) {
        Some(n) if (MIN_INT..=MAX_INT).contains(&n) => Ok(Value::Int(n)),
        _ => Err(e()),
    }
}
pub fn uint_of_int(_: &Ev, a: &[Value]) -> R {
    let v = int(&a[0]);
    if (0..=MAX_UINT).contains(&v) {
        return Ok(Value::Uint(v));
    }
    Err(err(
        "uint_conversion_error",
        "uint() type error: cannot convert to uint",
    ))
}
pub fn uint_of_double(_: &Ev, a: &[Value]) -> R {
    let Value::Double(d) = a[0] else {
        return Err(CelErr::js("not a number"));
    };
    match number_to_bigint(d.trunc()) {
        Some(v) if (0..=MAX_UINT).contains(&v) => Ok(Value::Uint(v)),
        _ => Err(err(
            "numeric_overflow",
            "uint() type error: unsigned integer overflow",
        )),
    }
}
pub fn uint_of_string(_: &Ev, a: &[Value]) -> R {
    let v = s(&a[0]);
    let e = || {
        err(
            "uint_conversion_error",
            "uint() type error: cannot convert to uint",
        )
    };
    if v != js_trim(v) || v.encode_utf16().count() > 20 || v.contains("0x") {
        return Err(e());
    }
    match string_to_bigint(v) {
        Some(n) if (0..=MAX_UINT).contains(&n) => Ok(Value::Uint(n)),
        _ => Err(e()),
    }
}
pub fn string_of(_: &Ev, a: &[Value]) -> R {
    Ok(s_val(match &a[0] {
        Value::Bool(b) => b.to_string(),
        v => num_text(v),
    }))
}
pub fn string_of_bytes(_: &Ev, a: &[Value]) -> R {
    Ok(s_val(String::from_utf8_lossy(bytes(&a[0]))))
}
pub fn string_of_double(_: &Ev, a: &[Value]) -> R {
    let Value::Double(d) = a[0] else {
        return Err(CelErr::js("not a number"));
    };
    Ok(s_val(if d == f64::INFINITY {
        "+Inf".into()
    } else if d == f64::NEG_INFINITY {
        "-Inf".into()
    } else {
        sherpa_js::js_number(d)
    }))
}
pub fn starts_with(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Bool(s(&a[0]).starts_with(s(&a[1]))))
}
pub fn ends_with(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Bool(s(&a[0]).ends_with(s(&a[1]))))
}
pub fn contains(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Bool(s(&a[0]).contains(s(&a[1]))))
}
pub fn lower(_: &Ev, a: &[Value]) -> R {
    Ok(s_val(s(&a[0]).to_lowercase()))
}
pub fn upper(_: &Ev, a: &[Value]) -> R {
    Ok(s_val(s(&a[0]).to_uppercase()))
}
pub fn trim(_: &Ev, a: &[Value]) -> R {
    Ok(s_val(js_trim(s(&a[0]))))
}

fn index_of_u16(hay: &[u16], needle: &[u16], from: usize) -> i128 {
    if needle.is_empty() {
        return from.min(hay.len()) as i128;
    }
    if needle.len() > hay.len() {
        return -1;
    }
    (from..=hay.len() - needle.len())
        .find(|&i| &hay[i..i + needle.len()] == needle)
        .map(|i| i as i128)
        .unwrap_or(-1)
}
fn last_index_of_u16(hay: &[u16], needle: &[u16], from: usize) -> i128 {
    if needle.len() > hay.len() {
        return -1;
    }
    let start = from.min(hay.len() - needle.len());
    (0..=start)
        .rev()
        .find(|&i| &hay[i..i + needle.len()] == needle)
        .map(|i| i as i128)
        .unwrap_or(-1)
}

pub fn index_of(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Int(index_of_u16(
        &u16s(s(&a[0])),
        &u16s(s(&a[1])),
        0,
    )))
}
pub fn index_of_from(_: &Ev, a: &[Value]) -> R {
    if s(&a[1]).is_empty() {
        return Ok(a[2].clone());
    }
    let hay = u16s(s(&a[0]));
    let from = int(&a[2]);
    if from < 0 || from >= hay.len() as i128 {
        return Err(err(
            "index_out_of_range",
            "string.indexOf(search, fromIndex): fromIndex out of range",
        ));
    }
    Ok(Value::Int(index_of_u16(
        &hay,
        &u16s(s(&a[1])),
        from as usize,
    )))
}
pub fn last_index_of(_: &Ev, a: &[Value]) -> R {
    let hay = u16s(s(&a[0]));
    let len = hay.len();
    Ok(Value::Int(last_index_of_u16(&hay, &u16s(s(&a[1])), len)))
}
pub fn last_index_of_from(_: &Ev, a: &[Value]) -> R {
    if s(&a[1]).is_empty() {
        return Ok(a[2].clone());
    }
    let hay = u16s(s(&a[0]));
    let from = int(&a[2]);
    if from < 0 || from >= hay.len() as i128 {
        return Err(err(
            "index_out_of_range",
            "string.lastIndexOf(search, fromIndex): fromIndex out of range",
        ));
    }
    Ok(Value::Int(last_index_of_u16(
        &hay,
        &u16s(s(&a[1])),
        from as usize,
    )))
}
pub fn substring1(_: &Ev, a: &[Value]) -> R {
    let hay = u16s(s(&a[0]));
    let start = int(&a[1]);
    if start < 0 || start > hay.len() as i128 {
        return Err(err(
            "index_out_of_range",
            "string.substring(start, end): start index out of range",
        ));
    }
    Ok(s_val(whole_utf16(&hay[start as usize..])?))
}
pub fn substring2(_: &Ev, a: &[Value]) -> R {
    let hay = u16s(s(&a[0]));
    let start = int(&a[1]);
    if start < 0 || start > hay.len() as i128 {
        return Err(err(
            "index_out_of_range",
            "string.substring(start, end): start index out of range",
        ));
    }
    let end = int(&a[2]);
    if end < start || end > hay.len() as i128 {
        return Err(err(
            "index_out_of_range",
            "string.substring(start, end): end index out of range",
        ));
    }
    Ok(s_val(whole_utf16(&hay[start as usize..end as usize])?))
}
pub fn matches_js(_: &Ev, a: &[Value]) -> R {
    let pattern = s(&a[1]);
    match crate::regexp::compile(pattern, false) {
        Some(re) => Ok(Value::Bool(re.is_match(s(&a[0])).unwrap_or(false))),
        None => Err(err(
            "invalid_regular_expression",
            format!("Invalid regular expression: {pattern}"),
        )),
    }
}
pub fn matches_unicode(_: &Ev, a: &[Value]) -> R {
    let pattern = s(&a[1]);
    match crate::regexp::compile(pattern, true) {
        Some(re) => Ok(Value::Bool(re.is_match(s(&a[0])).unwrap_or(false))),
        None => Err(CelErr::engine(format!(
            "the regular expression {pattern} is not valid"
        ))),
    }
}

fn js_split(text: &str, sep: &str) -> Result<Vec<String>, CelErr> {
    if sep.is_empty() {
        return u16s(text).iter().map(|c| whole_utf16(&[*c])).collect();
    }
    Ok(text.split(sep).map(String::from).collect())
}

/// A string cut at UTF-16 units: one that cuts a character in two holds a lone surrogate, which Rust's strings cannot
/// (0201).
fn whole_utf16(units: &[u16]) -> Result<String, CelErr> {
    String::from_utf16(units)
        .map_err(|_| CelErr::engine("gap(0201): a string with a lone surrogate"))
}

/// `new Date(text)`: the ISO form; a text V8 reads with its own older rules is a known gap (0201).
pub fn js_date(text: &str) -> Result<f64, CelErr> {
    if let Some(t) = sherpa_store::clock::parse_iso_with(text, local_offset_ms) {
        return Ok(t as f64);
    }
    let b = text.as_bytes();
    let digits = b
        .iter()
        .skip(usize::from(matches!(b.first(), Some(b'+' | b'-'))))
        .take_while(|c| c.is_ascii_digit())
        .count();
    if digits >= 4 && text.contains('T') {
        return Ok(f64::NAN);
    }
    Err(CelErr::engine(
        "gap(0201): a date V8 reads by its older rules",
    ))
}
pub fn split1(_: &Ev, a: &[Value]) -> R {
    Ok(Value::list(
        js_split(s(&a[0]), s(&a[1]))?
            .into_iter()
            .map(s_val)
            .collect(),
    ))
}
pub fn split2(_: &Ev, a: &[Value]) -> R {
    let sep = s(&a[1]);
    let l = int(&a[2]);
    if l == 0 {
        return Ok(Value::list(Vec::new()));
    }
    let parts = js_split(s(&a[0]), sep)?;
    if l < 0 || parts.len() as i128 <= l {
        return Ok(Value::list(parts.into_iter().map(s_val).collect()));
    }
    let l = l as usize;
    let mut limited: Vec<Value> = parts[..l - 1].iter().map(s_val).collect();
    limited.push(s_val(parts[l - 1..].join(sep)));
    Ok(Value::list(limited))
}
fn join(a: &[Value], sep: &str, what: &str) -> R {
    let Value::List(items) = &a[0] else {
        return Err(CelErr::js("not a list"));
    };
    let mut out = Vec::new();
    for i in items.iter() {
        match i {
            Value::Str(t) => out.push(t.to_string()),
            _ => {
                return Err(err(
                    "invalid_list_element_type",
                    format!("{what}: list must contain only strings"),
                ));
            }
        }
    }
    Ok(s_val(out.join(sep)))
}
pub fn join0(_: &Ev, a: &[Value]) -> R {
    join(a, "", "string.join()")
}
pub fn join1(_: &Ev, a: &[Value]) -> R {
    join(a, s(&a[1]), "string.join(separator)")
}

pub fn from_json(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => Value::Double(n.as_f64().unwrap_or(f64::NAN)),
        serde_json::Value::String(t) => s_val(t),
        serde_json::Value::Array(a) => Value::list(a.iter().map(from_json).collect()),
        serde_json::Value::Object(o) => {
            let mut m = Obj::default();
            for (k, x) in o {
                m.set(k.clone(), from_json(x));
            }
            Value::Map(Rc::new(m))
        }
    }
}
pub fn bytes_json(_: &Ev, a: &[Value]) -> R {
    let text = String::from_utf8_lossy(bytes(&a[0]));
    serde_json::from_str::<serde_json::Value>(&text)
        .map(|v| from_json(&v))
        .map_err(|_| CelErr::js("the text is not valid JSON"))
}
pub fn bytes_hex(_: &Ev, a: &[Value]) -> R {
    Ok(s_val(
        bytes(&a[0])
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    ))
}
pub fn bytes_base64(_: &Ev, a: &[Value]) -> R {
    Ok(s_val(
        base64::engine::general_purpose::STANDARD.encode(bytes(&a[0])),
    ))
}
pub fn bytes_at(_: &Ev, a: &[Value]) -> R {
    let b = bytes(&a[0]);
    let i = int(&a[1]);
    if i < 0 || i >= b.len() as i128 {
        return Err(err("index_out_of_range", "Bytes index out of range"));
    }
    Ok(Value::Int(b[i as usize] as i128))
}

// Timestamps and durations.

fn ts(v: &Value) -> f64 {
    match v {
        Value::Timestamp(t) => *t,
        _ => f64::NAN,
    }
}
fn dur(v: &Value) -> Duration {
    match v {
        Value::Duration(d) => d.clone(),
        _ => Duration {
            seconds: 0,
            nanos: 0.0,
        },
    }
}

pub fn timestamp_of_string(_: &Ev, a: &[Value]) -> R {
    let v = s(&a[0]);
    let e = || {
        err(
            "invalid_timestamp",
            "timestamp() requires a string in ISO 8601 format",
        )
    };
    let n = v.encode_utf16().count();
    if !(20..=30).contains(&n) {
        return Err(e());
    }
    let t = js_date(v)?;
    if (-62_135_596_800_000.0..=253_402_300_799_999.0).contains(&t) {
        return Ok(Value::Timestamp(t));
    }
    Err(e())
}
pub fn timestamp_of_int(_: &Ev, a: &[Value]) -> R {
    let i = int(&a[0]) as f64 * 1000.0;
    if (-62_135_596_800_000.0..=253_402_300_799_999.0).contains(&i) {
        return Ok(Value::Timestamp(time_clip(i)));
    }
    Err(err(
        "invalid_timestamp",
        "timestamp() requires a valid integer unix timestamp",
    ))
}

/// The machine's offset from UTC at a UTC instant, in milliseconds.
pub fn local_offset_ms(utc_ms: i64) -> i64 {
    match chrono::Local.timestamp_millis_opt(utc_ms) {
        chrono::LocalResult::Single(d) | chrono::LocalResult::Ambiguous(d, _) => {
            d.offset().local_minus_utc() as i64 * 1000
        }
        chrono::LocalResult::None => 0,
    }
}

/// A local wall time read back as JavaScript's `new Date(y, m, d, h, mi, s)` does (a time that does not exist moves forward).
fn local_ms(y: i32, m0: i64, d: i64, h: i64, mi: i64, sec: i64) -> f64 {
    let days = civil_days(y as i64, m0 + 1, d);
    let local = days as f64 * 86_400_000.0 + ((h * 60 + mi) * 60 + sec) as f64 * 1000.0;
    let guess = local as i64;
    let off = local_offset_ms(guess - local_offset_ms(guess));
    local - off as f64
}

fn civil_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn utc(t: f64) -> Option<chrono::DateTime<chrono::Utc>> {
    if t.is_nan() {
        return None;
    }
    chrono::Utc.timestamp_millis_opt(t as i64).single()
}

fn big(n: f64) -> R {
    number_to_bigint(n)
        .map(Value::Int)
        .ok_or_else(|| CelErr::js("Cannot convert NaN to a BigInt"))
}

/// `tzDate(d, tz)`: `new Date(d.toLocaleString("en-US", {timeZone}))`, the wall time in the zone read back as this machine's
/// local time (so a wall time that does not exist here moves on, and the milliseconds are lost). Its fields, as the local
/// getters give them: (year, month0, day, hours, minutes, seconds, weekday), and the instant.
type Wall = (i32, u32, u32, u32, u32, u32, u32);

fn zoned_instant(t: f64, zone: &str) -> Result<Option<(Wall, f64)>, CelErr> {
    let Some(d) = utc(t) else { return Ok(None) };
    let wall = match offset_zone(zone) {
        Some(off) => d.naive_utc() + chrono::Duration::seconds(off as i64),
        None => {
            let tz: chrono_tz::Tz = chrono_tz::TZ_VARIANTS
                .iter()
                .copied()
                .find(|t| t.name().eq_ignore_ascii_case(zone))
                .ok_or_else(|| CelErr::js(format!("Invalid time zone specified: {zone}")))?;
            d.with_timezone(&tz).naive_local()
        }
    };
    // `en-US` writes a year below 1000 without its zeros, and `new Date` then reads it by its older rules.
    if !(1000..=9999).contains(&wall.year()) {
        return Err(CelErr::engine(
            "gap(0201): a date V8 reads by its older rules",
        ));
    }
    let back = local_ms(
        wall.year(),
        wall.month0() as i64,
        wall.day() as i64,
        wall.hour() as i64,
        wall.minute() as i64,
        wall.second() as i64,
    );
    let Some(l) = local_fields(back) else {
        return Ok(None);
    };
    Ok(Some((
        (
            l.year(),
            l.month0(),
            l.day(),
            l.hour(),
            l.minute(),
            l.second(),
            l.weekday().num_days_from_sunday(),
        ),
        back,
    )))
}

fn zoned(t: f64, zone: &str) -> Result<Option<Wall>, CelErr> {
    Ok(zoned_instant(t, zone)?.map(|(w, _)| w))
}

/// `±HH:MM`, `±HHMM`, `±HH`: an offset time zone, in seconds.
fn offset_zone(z: &str) -> Option<i32> {
    let (sign, rest) = match z.as_bytes().first()? {
        b'+' => (1, &z[1..]),
        b'-' => (-1, &z[1..]),
        _ => return None,
    };
    let digits: String = rest.chars().filter(|c| *c != ':').collect();
    if !digits.bytes().all(|b| b.is_ascii_digit())
        || !(digits.len() == 2 || digits.len() == 4)
        || (rest.contains(':') && rest.len() != 5)
    {
        return None;
    }
    let h: i32 = digits[..2].parse().ok()?;
    let m: i32 = if digits.len() == 4 {
        digits[2..].parse().ok()?
    } else {
        0
    };
    if h > 23 || m > 59 {
        return None;
    }
    Some(sign * (h * 3600 + m * 60))
}

macro_rules! getter {
    ($plain:ident, $zoned:ident, $utc:expr, $wall:expr) => {
        pub fn $plain(_: &Ev, a: &[Value]) -> R {
            let f: fn(chrono::DateTime<chrono::Utc>) -> f64 = $utc;
            match utc(ts(&a[0])) {
                Some(d) => big(f(d)),
                None => big(f64::NAN),
            }
        }
        pub fn $zoned(_: &Ev, a: &[Value]) -> R {
            let f: fn(Wall) -> f64 = $wall;
            match zoned(ts(&a[0]), s(&a[1]))? {
                Some(w) => big(f(w)),
                None => big(f64::NAN),
            }
        }
    };
}

getter!(ts_date, ts_date_z, |d| d.day() as f64, |w| w.2 as f64);
getter!(ts_dom, ts_dom_z, |d| d.day() as f64 - 1.0, |w| w.2 as f64
    - 1.0);
getter!(
    ts_dow,
    ts_dow_z,
    |d| d.weekday().num_days_from_sunday() as f64,
    |w| w.6 as f64
);
getter!(ts_year, ts_year_z, |d| d.year() as f64, |w| w.0 as f64);
getter!(ts_hours, ts_hours_z, |d| d.hour() as f64, |w| w.3 as f64);
getter!(ts_minutes, ts_minutes_z, |d| d.minute() as f64, |w| w.4
    as f64);
getter!(ts_month, ts_month_z, |d| d.month0() as f64, |w| w.1 as f64);
getter!(ts_seconds, ts_seconds_z, |d| d.second() as f64, |w| w.5
    as f64);

pub fn ts_millis(_: &Ev, a: &[Value]) -> R {
    let t = ts(&a[0]);
    if t.is_nan() {
        return big(f64::NAN);
    }
    big(t.rem_euclid(1000.0))
}

/// `getDayOfYear`: the days since 31 December of the year before, counted in local time (so a change to summer time
/// shortens one), less one.
pub fn ts_doy(_: &Ev, a: &[Value]) -> R {
    let Some(d) = utc(ts(&a[0])) else {
        return big(f64::NAN);
    };
    let wd = local_ms(d.year(), d.month0() as i64, d.day() as i64, 0, 0, 0);
    let start = local_ms(d.year(), 0, 0, 0, 0, 0);
    big(((wd - start) / 86_400_000.0).floor() - 1.0)
}
pub fn ts_doy_z(ev: &Ev, a: &[Value]) -> R {
    // `tz ? tzDate(d, tz) : …`: an empty zone is no zone.
    if s(&a[1]).is_empty() {
        return ts_doy(ev, a);
    }
    let Some((w, back)) = zoned_instant(ts(&a[0]), s(&a[1]))? else {
        return big(f64::NAN);
    };
    let start = local_ms(w.0, 0, 0, 0, 0, 0);
    big(((back - start) / 86_400_000.0).floor() - 1.0)
}

pub const TS_GETTERS: &[(&str, FnH, FnH)] = &[
    ("getDate", ts_date, ts_date_z),
    ("getDayOfMonth", ts_dom, ts_dom_z),
    ("getDayOfWeek", ts_dow, ts_dow_z),
    ("getDayOfYear", ts_doy, ts_doy_z),
    ("getFullYear", ts_year, ts_year_z),
    ("getHours", ts_hours, ts_hours_z),
    ("getMilliseconds", ts_millis, ts_millis),
    ("getMinutes", ts_minutes, ts_minutes_z),
    ("getMonth", ts_month, ts_month_z),
    ("getSeconds", ts_seconds, ts_seconds_z),
];

/// `parseDuration`: Go's duration syntax, as cel-js reads it.
pub fn parse_duration(text: &str) -> Result<Duration, CelErr> {
    let bad = |rest: &str| {
        err(
            "invalid_duration",
            format!("Invalid duration string: {rest}"),
        )
    };
    if text.is_empty() {
        return Err(err("invalid_duration", "Invalid duration string: ''"));
    }
    let negative = text.starts_with('-');
    let mut rest = if text.starts_with('-') || text.starts_with('+') {
        &text[1..]
    } else {
        text
    };
    let mut ns: i128 = 0;
    loop {
        let num_len = {
            let b = rest.as_bytes();
            let mut i = 0;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i < b.len() && b[i] == b'.' {
                i += 1;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            i
        };
        let after = &rest[num_len..];
        let unit = ["ns", "us", "µs", "ms", "s", "m", "h"]
            .into_iter()
            .find(|u| after.starts_with(u));
        let Some(unit) = unit else {
            return Err(bad(rest));
        };
        let number = &rest[..num_len];
        let unit_ns: i128 = match unit {
            "h" => 3_600_000_000_000,
            "m" => 60_000_000_000,
            "s" => 1_000_000_000,
            "ms" => 1_000_000,
            "us" | "µs" => 1_000,
            _ => 1,
        };
        let (int_part, frac) = number.split_once('.').unwrap_or((number, ""));
        let int_val: i128 = if int_part.is_empty() {
            0
        } else {
            int_part
                .parse::<i128>()
                .map_err(|_| CelErr::js("beyond the port's integers"))?
        };
        let frac_ns = if frac.is_empty() {
            0
        } else {
            let mut f: String = frac.chars().take(13).collect();
            while f.len() < 13 {
                f.push('0');
            }
            f.parse::<i128>().unwrap_or(0) * unit_ns / 10_000_000_000_000
        };
        ns = int_val
            .checked_mul(unit_ns)
            .and_then(|v| v.checked_add(frac_ns))
            .and_then(|v| v.checked_add(ns))
            .ok_or_else(|| CelErr::js("beyond the port's integers"))?;
        rest = &after[unit.len()..];
        if rest.is_empty() {
            break;
        }
    }
    let seconds = if ns >= 1_000_000_000 {
        ns / 1_000_000_000
    } else {
        0
    };
    let nanos = (ns % 1_000_000_000) as f64;
    Ok(if negative {
        Duration {
            seconds: -seconds,
            nanos: -nanos,
        }
    } else {
        Duration { seconds, nanos }
    })
}

pub fn duration_of_string(_: &Ev, a: &[Value]) -> R {
    parse_duration(s(&a[0])).map(Value::Duration)
}

/// `Duration.fromMilliseconds`.
pub fn dur_from_ms(ms: f64) -> Duration {
    let total = (ms * 1_000_000.0).trunc();
    let total = if total.is_finite() { total as i128 } else { 0 };
    Duration {
        seconds: total / 1_000_000_000,
        nanos: (total % 1_000_000_000) as f64,
    }
}

fn local_fields(t: f64) -> Option<chrono::DateTime<chrono::Local>> {
    if t.is_nan() {
        return None;
    }
    chrono::Local.timestamp_millis_opt(t as i64).single()
}

/// A duration getter called on a timestamp (the static type of `duration + timestamp` is a duration): `Date`'s own method.
fn date_method(v: &Value, f: fn(chrono::DateTime<chrono::Local>) -> f64) -> Option<R> {
    if let Value::Timestamp(t) = v {
        return Some(Ok(Value::Double(
            local_fields(*t).map(f).unwrap_or(f64::NAN),
        )));
    }
    None
}

pub fn dur_hours(_: &Ev, a: &[Value]) -> R {
    date_method(&a[0], |d| d.hour() as f64)
        .unwrap_or_else(|| Ok(Value::Int(dur(&a[0]).seconds / 3600)))
}
pub fn dur_minutes(_: &Ev, a: &[Value]) -> R {
    date_method(&a[0], |d| d.minute() as f64)
        .unwrap_or_else(|| Ok(Value::Int(dur(&a[0]).seconds / 60)))
}
pub fn dur_seconds(_: &Ev, a: &[Value]) -> R {
    date_method(&a[0], |d| d.second() as f64).unwrap_or_else(|| Ok(Value::Int(dur(&a[0]).seconds)))
}
pub fn dur_millis(_: &Ev, a: &[Value]) -> R {
    date_method(&a[0], |d| d.timestamp_subsec_millis() as f64).unwrap_or_else(|| {
        let d = dur(&a[0]);
        Ok(Value::Int(
            d.seconds * 1000 + (d.nanos / 1_000_000.0).floor() as i128,
        ))
    })
}

pub fn opt_has_value(_: &Ev, a: &[Value]) -> R {
    match &a[0] {
        Value::Optional(o) => Ok(Value::Bool(o.is_some())),
        _ => Err(CelErr::js("not an optional")),
    }
}
pub fn opt_value(_: &Ev, a: &[Value]) -> R {
    match &a[0] {
        Value::Optional(Some(v)) => Ok((**v).clone()),
        Value::Optional(None) => Err(err(
            "optional_value_missing",
            "Optional value is not present",
        )),
        _ => Err(CelErr::js("not an optional")),
    }
}
pub fn opt_none(_: &Ev, _: &[Value]) -> R {
    Ok(Value::Optional(None))
}
pub fn opt_of(_: &Ev, a: &[Value]) -> R {
    Ok(Value::Optional(Some(Box::new(a[1].clone()))))
}

// Operators.

pub fn not(a: &Value) -> R {
    Ok(Value::Bool(!truthy(a)))
}
pub fn neg_int(a: &Value) -> R {
    Ok(Value::Int(-int(a)))
}
pub fn neg_double(a: &Value) -> R {
    match a {
        Value::Double(d) => Ok(Value::Double(-d)),
        _ => Err(CelErr::js("not a number")),
    }
}

pub fn loose_eq(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(loose_eq_num(a, b)))
}
pub fn strict_eq_h(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(strict_eq(a, b)))
}

fn verify(v: Option<i128>) -> R {
    match v {
        Some(v) if (MIN_INT..=MAX_INT).contains(&v) => Ok(Value::Int(v)),
        Some(v) => Err(err("numeric_overflow", format!("integer overflow: {v}"))),
        None => Err(err("numeric_overflow", "integer overflow")),
    }
}
pub fn int_mul(_: &Ev, a: &Value, b: &Value) -> R {
    verify(int(a).checked_mul(int(b)))
}
pub fn int_add(_: &Ev, a: &Value, b: &Value) -> R {
    verify(int(a).checked_add(int(b)))
}
pub fn int_sub(_: &Ev, a: &Value, b: &Value) -> R {
    verify(int(a).checked_sub(int(b)))
}
pub fn int_div(_: &Ev, a: &Value, b: &Value) -> R {
    if int(b) == 0 {
        return Err(err("division_by_zero", "division by zero"));
    }
    Ok(Value::Int(int(a) / int(b)))
}
pub fn int_mod(_: &Ev, a: &Value, b: &Value) -> R {
    if int(b) == 0 {
        return Err(err("modulo_by_zero", "modulo by zero"));
    }
    Ok(Value::Int(int(a) % int(b)))
}
fn dbl(v: &Value) -> f64 {
    match v {
        Value::Double(d) => *d,
        _ => f64::NAN,
    }
}
pub fn dbl_mul(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Double(dbl(a) * dbl(b)))
}
pub fn dbl_add(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Double(dbl(a) + dbl(b)))
}
pub fn dbl_sub(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Double(dbl(a) - dbl(b)))
}
pub fn dbl_div(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Double(dbl(a) / dbl(b)))
}
pub fn str_add(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(s_val(format!("{}{}", s(a), s(b))))
}
pub fn list_add(_: &Ev, a: &Value, b: &Value) -> R {
    match (a, b) {
        (Value::List(x), Value::List(y)) => {
            Ok(Value::list(x.iter().chain(y.iter()).cloned().collect()))
        }
        _ => Err(CelErr::js("not a list")),
    }
}
pub fn bytes_add(_: &Ev, a: &Value, b: &Value) -> R {
    if bytes(a).is_empty() {
        return Ok(b.clone());
    }
    if bytes(b).is_empty() {
        return Ok(a.clone());
    }
    Ok(Value::Bytes(Rc::new([bytes(a), bytes(b)].concat()), false))
}
/// A duration operand: where the static type says duration but the value is a timestamp (`duration + timestamp` is typed a
/// duration and gives a `Date`), JavaScript finds no `Duration` method and throws.
fn dur_of(v: &Value) -> Result<Duration, CelErr> {
    match v {
        Value::Duration(d) => Ok(d.clone()),
        _ => Err(CelErr::js("a Date has no Duration method")),
    }
}
pub fn dur_add(_: &Ev, a: &Value, b: &Value) -> R {
    let (x, y) = (dur_of(a)?, dur_of(b)?);
    let nanos = x.nanos + y.nanos;
    Ok(Value::Duration(Duration {
        seconds: x.seconds + y.seconds + (nanos / BILLION).floor() as i128,
        nanos: nanos % BILLION,
    }))
}
pub fn dur_sub(_: &Ev, a: &Value, b: &Value) -> R {
    let (x, y) = (dur_of(a)?, dur_of(b)?);
    let nanos = x.nanos - y.nanos;
    Ok(Value::Duration(Duration {
        seconds: x.seconds - y.seconds + (nanos / BILLION).floor() as i128,
        nanos: (nanos + BILLION) % BILLION,
    }))
}
pub fn dur_eq(_: &Ev, a: &Value, b: &Value) -> R {
    // `a.seconds === b.seconds && a.nanos === b.nanos`: a `Date` has neither, so two of them are equal.
    let parts = |v: &Value| match v {
        Value::Duration(d) => Some((d.seconds, d.nanos)),
        _ => None,
    };
    Ok(Value::Bool(match (parts(a), parts(b)) {
        (Some((s1, n1)), Some((s2, n2))) => s1 == s2 && n1 == n2,
        (None, None) => true,
        _ => false,
    }))
}
pub fn ts_eq(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(ts(a) == ts(b)))
}
pub fn ts_sub_ts(_: &Ev, a: &Value, b: &Value) -> R {
    let ms = ts(a) - ts(b);
    // `BigInt(Math.trunc(NaN))` throws.
    if !ms.is_finite() {
        return Err(CelErr::js("Cannot convert NaN to a BigInt"));
    }
    Ok(Value::Duration(dur_from_ms(ms)))
}
fn extend(t: f64, d: &Duration, sign: f64) -> Value {
    Value::Timestamp(time_clip(
        t + sign * (d.seconds as f64 * 1000.0) + sign * (d.nanos / 1_000_000.0).floor(),
    ))
}
pub fn ts_sub_dur(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(extend(ts(a), &dur_of(b)?, -1.0))
}
pub fn ts_add_dur(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(extend(ts(a), &dur_of(b)?, 1.0))
}
pub fn dur_add_ts(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(extend(ts(b), &dur_of(a)?, 1.0))
}
pub fn list_in(ev: &Ev, a: &Value, b: &Value) -> R {
    let Value::List(items) = b else {
        return Err(CelErr::js("not a list"));
    };
    for v in items.iter() {
        if truthy(&is_equal(ev, a, v)?) {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}
pub fn map_in(_: &Ev, a: &Value, b: &Value) -> R {
    let Some(key) = property_key(a) else {
        return Ok(Value::Bool(false));
    };
    Ok(Value::Bool(match b {
        Value::Map(m) => m.has(&key),
        Value::Message(m) => m.get(&key).is_some(),
        _ => false,
    }))
}
pub fn bytes_eq(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(bytes(a) == bytes(b)))
}
pub fn list_eq(ev: &Ev, a: &Value, b: &Value) -> R {
    if strict_eq(a, b) {
        return Ok(Value::Bool(true));
    }
    let (Value::List(x), Value::List(y)) = (a, b) else {
        return Ok(Value::Bool(false));
    };
    if x.len() != y.len() {
        return Ok(Value::Bool(false));
    }
    for (p, q) in x.iter().zip(y.iter()) {
        if !truthy(&is_equal(ev, p, q)?) {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}
pub fn map_eq(ev: &Ev, a: &Value, b: &Value) -> R {
    if strict_eq(a, b) {
        return Ok(Value::Bool(true));
    }
    let (Value::Map(x), Value::Map(y)) = (a, b) else {
        return Ok(Value::Bool(false));
    };
    if x.entries.len() != y.entries.len() {
        return Ok(Value::Bool(false));
    }
    for (k, v) in &x.entries {
        match y.get(k) {
            Some(w) if truthy(&is_equal(ev, v, w)?) => {}
            _ => return Ok(Value::Bool(false)),
        }
    }
    Ok(Value::Bool(true))
}
fn uint(v: Option<i128>) -> R {
    match v {
        Some(v) if (0..=MAX_UINT).contains(&v) => Ok(Value::Uint(v)),
        _ => Err(err("numeric_overflow", "Unsigned integer overflow")),
    }
}
pub fn uint_add(_: &Ev, a: &Value, b: &Value) -> R {
    uint(int(a).checked_add(int(b)))
}
pub fn uint_sub(_: &Ev, a: &Value, b: &Value) -> R {
    uint(int(a).checked_sub(int(b)))
}
pub fn uint_mul(_: &Ev, a: &Value, b: &Value) -> R {
    uint(int(a).checked_mul(int(b)))
}
pub fn uint_div(_: &Ev, a: &Value, b: &Value) -> R {
    if int(b) == 0 {
        return Err(err("division_by_zero", "division by zero"));
    }
    uint(Some(int(a) / int(b)))
}
pub fn uint_mod(_: &Ev, a: &Value, b: &Value) -> R {
    if int(b) == 0 {
        return Err(err("modulo_by_zero", "modulo by zero"));
    }
    uint(Some(int(a) % int(b)))
}
pub fn lt(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(js_compare(a, b) == Some(Ordering::Less)))
}
pub fn le(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(matches!(
        js_compare(a, b),
        Some(Ordering::Less | Ordering::Equal)
    )))
}
pub fn gt(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(js_compare(a, b) == Some(Ordering::Greater)))
}
pub fn ge(_: &Ev, a: &Value, b: &Value) -> R {
    Ok(Value::Bool(matches!(
        js_compare(a, b),
        Some(Ordering::Greater | Ordering::Equal)
    )))
}
