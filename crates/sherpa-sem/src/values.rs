//! Values crossing files and values shown as text.

use serde_json::Value as Json;
use sherpa_expr::{Key, RecordVal, Schema, Ty, Val, WireError, to_wire};

/// `value` with every record named as the file whose schema is `schema` names its type `to`. A record
/// keeps its fields; only the names of record types change between files (`domain.Loan` in a feature
/// is `Loan` in its domain).
#[must_use]
pub fn retype(value: &Val, to: &Ty, schema: &Schema) -> Val {
    match (value, to) {
        (Val::Record(r), Ty::Record(name)) => Val::Record(RecordVal {
            ty: name.clone(),
            fields: r
                .fields
                .iter()
                .map(|(k, v)| {
                    let field = schema
                        .field(name, k)
                        .map_or_else(|| v.clone(), |t| retype(v, strip_optional(t), schema));
                    (k.clone(), field)
                })
                .collect(),
        }),
        (Val::List(items), Ty::List(item)) => {
            Val::List(items.iter().map(|v| retype(v, item, schema)).collect())
        }
        (Val::Map(entries), Ty::Map(_, v)) => Val::Map(
            entries
                .iter()
                .map(|(k, x)| (k.clone(), retype(x, v, schema)))
                .collect(),
        ),
        (Val::Optional(Some(inner)), Ty::Optional(t)) => {
            Val::Optional(Some(Box::new(retype(inner, t, schema))))
        }
        _ => value.clone(),
    }
}

/// The type a present optional field holds.
fn strip_optional(ty: &Ty) -> &Ty {
    match ty {
        Ty::Optional(inner) => inner,
        other => other,
    }
}

/// A value shown as text (FS-SEM-21): a string or an enum value as it is; any other value in its wire
/// form (a JSON string's content, or the JSON text).
///
/// # Errors
///
/// When the value cannot be written (FS-EXPR-39).
pub fn text(value: &Val, ty: &Ty, schema: &Schema) -> Result<String, WireError> {
    if let Val::String(s) = value {
        return Ok(s.clone());
    }
    Ok(match to_wire(value, ty, schema)? {
        Json::String(s) => s,
        other => other.to_string(),
    })
}

/// The text of a list item's key (FS-SEM-21): a string or enum ID as it is, an `int` in its wire form.
#[must_use]
pub fn key_text(value: &Val) -> String {
    match Key::of(value) {
        Some(Key::String(s)) => s,
        Some(Key::Int(i)) => i.to_string(),
        Some(Key::Bool(b)) => b.to_string(),
        None => String::new(),
    }
}
