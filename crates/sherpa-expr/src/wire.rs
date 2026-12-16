//! The one JSON form of every value (FS-EXPR-09…13).

use std::collections::BTreeMap;

use serde_json::{Map, Number, Value as Json};

use crate::eval::{EvalKind, double_text};
use crate::schema::Schema;
use crate::time;
use crate::ty::Ty;
use crate::types::Primitive;
use crate::value::{Key, RecordVal, Val};

/// The largest `int` that can be written (FS-EXPR-12).
const MAX_SAFE: i64 = (1 << 53) - 1;

/// Why a value cannot cross the wire, at the JSON Pointer of the offending part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireError {
    /// `expr/wire-form` when reading; `expr/eval-precision`, `expr/eval-unrepresentable` or
    /// `expr/eval-range` when writing.
    pub rule: &'static str,
    /// Where, inside the value.
    pub pointer: String,
}

fn at(pointer: &str, segment: impl std::fmt::Display) -> String {
    let s = segment.to_string().replace('~', "~0").replace('/', "~1");
    format!("{pointer}/{s}")
}

fn write_error(kind: EvalKind, pointer: &str) -> WireError {
    WireError {
        rule: kind.rule(),
        pointer: pointer.to_owned(),
    }
}

fn form(pointer: &str) -> WireError {
    WireError {
        rule: "expr/wire-form",
        pointer: pointer.to_owned(),
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(B64[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let b = text.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (q, quad) in b.chunks(4).enumerate() {
        let last = q == b.len() / 4 - 1;
        let pad = quad.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for (i, &c) in quad.iter().enumerate() {
            let v = if i >= 4 - pad {
                0
            } else {
                u32::try_from(B64.iter().position(|&x| x == c)?).ok()?
            };
            n |= v << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..4 - pad]);
        // Canonical padding: the bits after the last byte are zero.
        if pad > 0 && n & ((1 << (8 * pad)) - 1) != 0 {
            return None;
        }
    }
    Some(out)
}

/// Writes `value` of type `ty` in its wire form.
///
/// # Errors
///
/// [`WireError`] for a value that cannot be written (FS-EXPR-10…12), or that is not of `ty`.
pub fn to_wire(value: &Val, ty: &Ty, schema: &Schema) -> Result<Json, WireError> {
    write(value, ty, schema, "")
}

fn write(value: &Val, ty: &Ty, schema: &Schema, pointer: &str) -> Result<Json, WireError> {
    Ok(match (value, ty) {
        (Val::Unit, Ty::Unit) | (Val::Optional(None), Ty::Optional(_)) => Json::Null,
        (Val::Optional(Some(v)), Ty::Optional(inner)) => write(v, inner, schema, pointer)?,
        (Val::Bool(b), _) => Json::Bool(*b),
        (Val::Int(i), _) => {
            if i.unsigned_abs() > MAX_SAFE.unsigned_abs() {
                return Err(write_error(EvalKind::Unrepresentable, pointer));
            }
            Json::Number(Number::from(*i))
        }
        (Val::Double(d), _) => {
            double_text(*d).ok_or_else(|| write_error(EvalKind::Unrepresentable, pointer))?;
            let d = if *d == 0.0 { 0.0 } else { *d };
            Json::Number(
                Number::from_f64(d)
                    .ok_or_else(|| write_error(EvalKind::Unrepresentable, pointer))?,
            )
        }
        (Val::String(s), _) => Json::String(s.clone()),
        (Val::Bytes(b), _) => Json::String(base64(b)),
        (Val::Timestamp(t), _) => {
            Json::String(time::write_instant(*t).map_err(|e| write_error(time_kind(e), pointer))?)
        }
        (Val::Duration(d), _) => {
            Json::String(time::write_span(*d).map_err(|e| write_error(time_kind(e), pointer))?)
        }
        (Val::List(items), Ty::List(item)) => Json::Array(
            items
                .iter()
                .enumerate()
                .map(|(i, v)| write(v, item, schema, &at(pointer, i)))
                .collect::<Result<_, _>>()?,
        ),
        (Val::Map(m), Ty::Map(_, v)) => {
            let mut out = Map::new();
            for (k, val) in m {
                let key = match k {
                    Key::String(s) => s.clone(),
                    Key::Int(i) => i.to_string(),
                    Key::Bool(b) => b.to_string(),
                };
                let json = write(val, v, schema, &at(pointer, &key))?;
                out.insert(key, json);
            }
            Json::Object(out)
        }
        (Val::Record(r), Ty::Record(name)) => {
            let record = schema.records.get(name).ok_or_else(|| form(pointer))?;
            let mut out = Map::new();
            for (field, fty) in &record.fields {
                let Some(v) = r.fields.get(field) else {
                    continue;
                };
                let inner = match fty {
                    Ty::Optional(inner) => inner,
                    other => other,
                };
                out.insert(field.clone(), write(v, inner, schema, &at(pointer, field))?);
            }
            Json::Object(out)
        }
        _ => return Err(form(pointer)),
    })
}

const fn time_kind(e: time::WriteError) -> EvalKind {
    match e {
        time::WriteError::Precision => EvalKind::Precision,
        time::WriteError::Range => EvalKind::Range,
    }
}

/// Reads a value of type `ty` from its wire form, checking it completely (FS-EXPR-13).
///
/// # Errors
///
/// `expr/wire-form` at the first offending part, in document order.
pub fn from_wire(json: &Json, ty: &Ty, schema: &Schema) -> Result<Val, WireError> {
    read(json, ty, schema, "")
}

fn read(json: &Json, ty: &Ty, schema: &Schema, pointer: &str) -> Result<Val, WireError> {
    let bad = || form(pointer);
    Ok(match ty {
        Ty::Unit => json.is_null().then_some(Val::Unit).ok_or_else(bad)?,
        Ty::Optional(inner) => {
            if json.is_null() {
                Val::Optional(None)
            } else {
                Val::Optional(Some(Box::new(read(json, inner, schema, pointer)?)))
            }
        }
        Ty::Primitive(p) => primitive(json, *p).ok_or_else(bad)?,
        Ty::Enum(name) => {
            let s = json.as_str().ok_or_else(bad)?;
            let values = schema.enums.get(name).ok_or_else(bad)?;
            values
                .iter()
                .any(|v| v == s)
                .then(|| Val::String(s.to_owned()))
                .ok_or_else(bad)?
        }
        Ty::List(item) => Val::List(
            json.as_array()
                .ok_or_else(bad)?
                .iter()
                .enumerate()
                .map(|(i, v)| read(v, item, schema, &at(pointer, i)))
                .collect::<Result<_, _>>()?,
        ),
        Ty::Map(k, v) => {
            let mut out = BTreeMap::new();
            for (key, val) in json.as_object().ok_or_else(bad)? {
                let here = at(pointer, key);
                let key = match &**k {
                    Ty::Enum(_) => match read(&Json::String(key.clone()), k, schema, &here)? {
                        Val::String(s) => Key::String(s),
                        _ => return Err(form(&here)),
                    },
                    Ty::Primitive(Primitive::String) => Key::String(key.clone()),
                    _ => return Err(form(&here)),
                };
                out.insert(key, read(val, v, schema, &here)?);
            }
            Val::Map(out)
        }
        Ty::Record(name) => {
            let record = schema.records.get(name).ok_or_else(bad)?;
            let object = json.as_object().ok_or_else(bad)?;
            let mut fields = BTreeMap::new();
            for (member, val) in object {
                let here = at(pointer, member);
                let fty = record.field(member).ok_or_else(|| form(&here))?;
                let inner = match fty {
                    Ty::Optional(inner) => inner,
                    other => other,
                };
                fields.insert(member.clone(), read(val, inner, schema, &here)?);
            }
            if record
                .fields
                .iter()
                .any(|(f, t)| !matches!(t, Ty::Optional(_)) && !fields.contains_key(f))
            {
                return Err(bad());
            }
            Val::Record(RecordVal {
                ty: name.clone(),
                fields,
            })
        }
    })
}

fn primitive(json: &Json, p: Primitive) -> Option<Val> {
    Some(match p {
        Primitive::String => Val::String(json.as_str()?.to_owned()),
        Primitive::Bool => Val::Bool(json.as_bool()?),
        Primitive::Int => {
            let i = json.as_i64()?;
            (i.unsigned_abs() <= MAX_SAFE.unsigned_abs()).then_some(Val::Int(i))?
        }
        Primitive::Double => Val::Double(json.as_f64()?),
        Primitive::Bytes => Val::Bytes(unbase64(json.as_str()?)?),
        Primitive::Timestamp => Val::Timestamp(time::read_instant(json.as_str()?)?),
        Primitive::Duration => Val::Duration(time::read_span(json.as_str()?)?),
    })
}
