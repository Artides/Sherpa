//! Resolved IR types, as an expression sees them (FS-EXPR-07).

use std::fmt;
use std::sync::Arc;

use cel_core::CelType;

use crate::types::Primitive;

/// An IR type whose names are resolved: a record or an enum is named as the checked file names it
/// (`Loan`, `domain.Loan`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ty {
    /// A primitive.
    Primitive(Primitive),
    /// No value.
    Unit,
    /// `list<T>`.
    List(Box<Ty>),
    /// `map<K, V>`.
    Map(Box<Ty>, Box<Ty>),
    /// `optional<T>`.
    Optional(Box<Ty>),
    /// An entity or value type.
    Record(String),
    /// An enum: its values are read as strings.
    Enum(String),
}

impl Ty {
    /// `string`.
    pub const STRING: Self = Self::Primitive(Primitive::String);
    /// `int`.
    pub const INT: Self = Self::Primitive(Primitive::Int);
    /// `bool`.
    pub const BOOL: Self = Self::Primitive(Primitive::Bool);
    /// `double`.
    pub const DOUBLE: Self = Self::Primitive(Primitive::Double);

    /// `list<item>`.
    #[must_use]
    pub fn list(item: Self) -> Self {
        Self::List(Box::new(item))
    }

    /// `optional<inner>`.
    #[must_use]
    pub fn optional(inner: Self) -> Self {
        Self::Optional(Box::new(inner))
    }

    /// The one CEL type of this IR type (FS-EXPR-07): an enum is a `string` to CEL.
    #[must_use]
    pub fn to_cel(&self) -> CelType {
        match self {
            Self::Primitive(p) => match p {
                Primitive::String => CelType::String,
                Primitive::Int => CelType::Int,
                Primitive::Double => CelType::Double,
                Primitive::Bool => CelType::Bool,
                Primitive::Bytes => CelType::Bytes,
                Primitive::Timestamp => CelType::Timestamp,
                Primitive::Duration => CelType::Duration,
            },
            Self::Unit => CelType::Null,
            Self::List(item) => CelType::List(Arc::new(item.to_cel())),
            Self::Map(k, v) => CelType::Map(Arc::new(k.to_cel()), Arc::new(v.to_cel())),
            Self::Optional(inner) => CelType::optional(inner.to_cel()),
            Self::Record(name) => CelType::Message(name.as_str().into()),
            Self::Enum(_) => CelType::String,
        }
    }

    /// The IR type of a CEL type, where it has one; `None` for `dyn`, `type` and other CEL-only types.
    /// A CEL `string` gives `string`: enum-ness is known only from where a value comes from.
    #[must_use]
    pub fn from_cel(cel: &CelType) -> Option<Self> {
        if let Some(inner) = cel.optional_inner() {
            return Self::from_cel(inner).map(Self::optional);
        }
        Some(match cel {
            CelType::Bool => Self::BOOL,
            CelType::Int => Self::INT,
            CelType::Double => Self::DOUBLE,
            CelType::String => Self::STRING,
            CelType::Bytes => Self::Primitive(Primitive::Bytes),
            CelType::Timestamp => Self::Primitive(Primitive::Timestamp),
            CelType::Duration => Self::Primitive(Primitive::Duration),
            CelType::Null => Self::Unit,
            CelType::List(item) => Self::list(Self::from_cel(item)?),
            CelType::Map(k, v) => {
                Self::Map(Box::new(Self::from_cel(k)?), Box::new(Self::from_cel(v)?))
            }
            CelType::Message(name) => Self::Record(name.to_string()),
            _ => return None,
        })
    }

    /// The item type of a list, or the key type of a map: what a comprehension's variable ranges over.
    #[must_use]
    pub fn iterated(&self) -> Option<&Self> {
        match self {
            Self::List(item) => Some(item),
            Self::Map(key, _) => Some(key),
            _ => None,
        }
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Primitive(p) => f.write_str(p.name()),
            Self::Unit => f.write_str("unit"),
            Self::List(item) => write!(f, "list<{item}>"),
            Self::Map(k, v) => write!(f, "map<{k}, {v}>"),
            Self::Optional(inner) => write!(f, "optional<{inner}>"),
            Self::Record(name) | Self::Enum(name) => f.write_str(name),
        }
    }
}
