//! A domain file (FS-IR-25…28).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::common::{Condition, Field, Fielded, Meta};
use super::machine::Machine;

/// The body of a domain file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DomainBody {
    /// Its types.
    #[schemars(length(min = 1))]
    pub types: Vec<TypeDef>,
    /// Lifecycles of its entities.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lifecycles: Vec<Lifecycle>,
    /// Its errors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<Fielded>,
    /// Its events.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Fielded>,
}

/// A type: entity, value or enum (FS-IR-26).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum TypeDef {
    /// A record with an identity.
    Entity(Entity),
    /// A record compared by its fields only.
    Value(Record),
    /// A closed set of values.
    Enum(EnumType),
}

impl TypeDef {
    /// The element keys of the type.
    #[must_use]
    pub const fn meta(&self) -> &Meta {
        match self {
            Self::Entity(e) => &e.meta,
            Self::Value(v) => &v.meta,
            Self::Enum(e) => &e.meta,
        }
    }

    /// The fields of a record type; none for an enum.
    #[must_use]
    pub fn fields(&self) -> &[Field] {
        match self {
            Self::Entity(e) => &e.fields,
            Self::Value(v) => &v.fields,
            Self::Enum(_) => &[],
        }
    }

    /// The invariants of a record type.
    #[must_use]
    pub fn invariants(&self) -> &[Condition] {
        match self {
            Self::Entity(e) => &e.invariants,
            Self::Value(v) => &v.invariants,
            Self::Enum(_) => &[],
        }
    }
}

/// An entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Entity {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The field a store finds it by.
    pub identity: String,
    /// Its fields.
    #[schemars(length(min = 1))]
    pub fields: Vec<Field>,
    /// What every value keeps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<Condition>,
}

/// A value type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its fields.
    #[schemars(length(min = 1))]
    pub fields: Vec<Field>,
    /// What every value keeps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<Condition>,
}

/// An enum type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnumType {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its values.
    #[schemars(length(min = 1))]
    pub values: Vec<Meta>,
}

/// A lifecycle: a machine over one enum field of its subject (FS-IR-27).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Lifecycle {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The type and its enum field the machine runs on.
    pub subject: Subject,
    /// The machine.
    #[serde(flatten)]
    pub machine: Machine,
}

/// A lifecycle's subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    /// A type of the file.
    #[serde(rename = "type")]
    pub ty: String,
    /// One of its enum fields.
    pub field: String,
}
