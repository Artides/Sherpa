//! The values of the profile (FS-EXPR-07, FS-EXPR-08, FS-EXPR-19).

use std::cmp::Ordering;
use std::collections::BTreeMap;

/// A value of an expression. Enum values are their ID as a [`Val::String`] (FS-EXPR-07).
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    /// `null`, the one value of `unit`.
    Unit,
    /// A `bool`.
    Bool(bool),
    /// An `int`: 64 bits.
    Int(i64),
    /// A `double`: IEEE 754.
    Double(f64),
    /// A `string`.
    String(String),
    /// `bytes`.
    Bytes(Vec<u8>),
    /// A `timestamp`: nanoseconds since 1970-01-01T00:00:00Z.
    Timestamp(i128),
    /// A `duration`: nanoseconds.
    Duration(i128),
    /// A `list<T>`.
    List(Vec<Self>),
    /// A `map<K, V>`, its keys in ascending order (FS-EXPR-26).
    Map(BTreeMap<Key, Self>),
    /// An entity or value.
    Record(RecordVal),
    /// An `optional<T>`.
    Optional(Option<Box<Self>>),
}

/// A record: its type (as the file names it) and its present fields. An optional field that is
/// absent has no entry; a present one holds its value, not an optional.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordVal {
    /// The type.
    pub ty: String,
    /// The present fields.
    pub fields: BTreeMap<String, Val>,
}

/// A map key. Keys of one map have one type, so the derived order is the order within a type: strings
/// by Unicode scalar value (their UTF-8 bytes), integers by value, `false` before `true`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    /// A `bool` key.
    Bool(bool),
    /// An `int` key.
    Int(i64),
    /// A `string` or enum key.
    String(String),
}

impl Key {
    /// The key of a value, when the value can be one.
    #[must_use]
    pub fn of(v: &Val) -> Option<Self> {
        match v {
            Val::Bool(b) => Some(Self::Bool(*b)),
            Val::Int(i) => Some(Self::Int(*i)),
            Val::String(s) => Some(Self::String(s.clone())),
            _ => None,
        }
    }

    /// The key as a value.
    #[must_use]
    pub fn to_val(&self) -> Val {
        match self {
            Self::Bool(b) => Val::Bool(*b),
            Self::Int(i) => Val::Int(*i),
            Self::String(s) => Val::String(s.clone()),
        }
    }
}

/// Whether an `int` and a `double` are the same number (FS-EXPR-08).
fn int_is_double(i: i64, d: f64) -> bool {
    // i64 → f64 can round; compare in the integers when the double is whole and in range.
    #[expect(clippy::cast_precision_loss, reason = "a bound, compared as a double")]
    let in_range = d >= i64::MIN as f64 && d < i64::MAX as f64;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "whole and in range, checked above"
    )]
    let whole = d.fract() == 0.0 && in_range && d as i64 == i;
    whole
}

/// `==` (FS-EXPR-08): structural; `int` and `double` by numeric value; `NaN` is not equal to itself.
#[must_use]
#[expect(
    clippy::many_single_char_names,
    reason = "the operands of one operator"
)]
pub fn equals(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Int(i), Val::Double(d)) | (Val::Double(d), Val::Int(i)) => int_is_double(*i, *d),
        #[expect(clippy::float_cmp, reason = "cel-spec equality is IEEE equality")]
        (Val::Double(x), Val::Double(y)) => x == y,
        (Val::List(x), Val::List(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| equals(p, q))
        }
        (Val::Map(x), Val::Map(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| equals(v, w)))
        }
        (Val::Record(x), Val::Record(y)) => {
            x.ty == y.ty
                && x.fields.len() == y.fields.len()
                && x.fields
                    .iter()
                    .all(|(k, v)| y.fields.get(k).is_some_and(|w| equals(v, w)))
        }
        (Val::Optional(x), Val::Optional(y)) => match (x, y) {
            (Some(p), Some(q)) => equals(p, q),
            (None, None) => true,
            _ => false,
        },
        _ => a == b,
    }
}

/// `< <= > >=` (FS-EXPR-19): within one ordered type; `None` when the two are not ordered (`NaN`
/// included).
#[must_use]
pub fn compare(a: &Val, b: &Val) -> Option<Ordering> {
    match (a, b) {
        (Val::Int(x), Val::Int(y)) => Some(x.cmp(y)),
        (Val::Double(x), Val::Double(y)) => x.partial_cmp(y),
        (Val::String(x), Val::String(y)) => Some(x.cmp(y)),
        (Val::Bytes(x), Val::Bytes(y)) => Some(x.cmp(y)),
        (Val::Bool(x), Val::Bool(y)) => Some(x.cmp(y)),
        (Val::Timestamp(x), Val::Timestamp(y)) | (Val::Duration(x), Val::Duration(y)) => {
            Some(x.cmp(y))
        }
        _ => None,
    }
}
