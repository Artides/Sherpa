//! The records and enums an expression can name, as one file names them, and the variables of a place.

use std::any::Any;
use std::collections::BTreeMap;

use cel_core::{
    CelType, MessageValue, ProtoRegistry, ProtoTypeResolver, ResolvedProtoType, StructFieldValue,
    Value,
};

use crate::ty::Ty;

/// A record type: its fields in declaration order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// `(field, type)`, in the order the type declares them. An optional field has an `optional` type.
    pub fields: Vec<(String, Ty)>,
}

impl Record {
    /// The type of `field`.
    #[must_use]
    pub fn field(&self, field: &str) -> Option<&Ty> {
        self.fields
            .iter()
            .find(|(name, _)| name == field)
            .map(|(_, ty)| ty)
    }
}

/// Every record and enum one file's expressions can name, by the name the file uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Schema {
    /// Records by name.
    pub records: BTreeMap<String, Record>,
    /// Enums by name: their value IDs.
    pub enums: BTreeMap<String, Vec<String>>,
}

impl Schema {
    /// The type of `field` of the record `record`.
    #[must_use]
    pub fn field(&self, record: &str, field: &str) -> Option<&Ty> {
        self.records.get(record)?.field(field)
    }
}

/// The variables of a place, in the order the place declares them (FS-EXPR-28…32).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    /// `(name, type)`.
    pub vars: Vec<(String, Ty)>,
    /// Names no variable may take: the aliases of the file's requirements (FS-EXPR-36).
    pub reserved: Vec<String>,
    /// Variables of the recipe place's `json` type: CEL `dyn`, whose kind is checked when an
    /// expression is evaluated (FS-PACK-32). No IR place has one.
    pub dynamic: Vec<String>,
}

impl Scope {
    /// An empty scope.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// This scope with `name` of type `ty` added.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, ty: Ty) -> Self {
        self.vars.push((name.into(), ty));
        self
    }

    /// This scope with `name` of the recipe place's `json` type added.
    #[must_use]
    pub fn with_json(mut self, name: impl Into<String>) -> Self {
        self.dynamic.push(name.into());
        self
    }

    /// The type of `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Ty> {
        self.vars.iter().find(|(n, _)| n == name).map(|(_, ty)| ty)
    }

    /// Whether `name` is taken: a variable or a reserved alias.
    #[must_use]
    pub fn taken(&self, name: &str) -> bool {
        self.get(name).is_some() || self.reserved.iter().any(|r| r == name)
    }
}

/// A record value: the fields given, by name.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordValue {
    /// The record type, as the file names it.
    pub type_name: String,
    /// The present fields. An absent optional field has no entry.
    pub fields: BTreeMap<String, Value>,
}

impl MessageValue for RecordValue {
    fn type_name(&self) -> &str {
        &self.type_name
    }

    fn eq_message(&self, other: &dyn MessageValue) -> bool {
        other
            .as_any()
            .downcast_ref::<Self>()
            .is_some_and(|o| o == self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn clone_boxed(&self) -> Box<dyn MessageValue> {
        Box::new(self.clone())
    }
}

impl std::fmt::Display for RecordValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.type_name)
    }
}

/// The schema as `cel-core` sees records: names, field types, construction and selection.
#[derive(Debug)]
pub(crate) struct Records(pub Schema);

impl ProtoTypeResolver for Records {
    fn get_field_type(&self, message: &str, field: &str) -> Option<CelType> {
        self.0.field(message, field).map(Ty::to_cel)
    }

    fn has_message(&self, message: &str) -> bool {
        self.0.records.contains_key(message)
    }

    fn is_extension(&self, _: &str, _: &str) -> bool {
        false
    }

    fn get_enum_value(&self, _: &str, _: &str) -> Option<i32> {
        None
    }

    fn resolve_qualified(&self, parts: &[&str], _: &str) -> Option<ResolvedProtoType> {
        let name = parts.join(".");
        self.0
            .records
            .contains_key(&name)
            .then(|| ResolvedProtoType::Message {
                cel_type: CelType::Message(name.as_str().into()),
                name,
            })
    }

    fn resolve_message_name(&self, name: &str, _: &str) -> Option<String> {
        self.0.records.contains_key(name).then(|| name.to_owned())
    }

    fn message_field_names(&self, message: &str) -> Option<Vec<String>> {
        Some(
            self.0
                .records
                .get(message)?
                .fields
                .iter()
                .map(|(n, _)| n.clone())
                .collect(),
        )
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl ProtoRegistry for Records {
    fn construct_message(&self, type_name: &str, fields: &[StructFieldValue], _: bool) -> Value {
        Value::Message(Box::new(RecordValue {
            type_name: type_name.to_owned(),
            fields: fields
                .iter()
                .filter_map(|f| match &f.value {
                    // An optional field given `optional.none()` is absent.
                    Value::Optional(o) if !o.is_present() => None,
                    Value::Optional(o) => o.as_value().map(|v| (f.name.clone(), v.clone())),
                    v => Some((f.name.clone(), v.clone())),
                })
                .collect(),
        }))
    }

    fn message_field_access(&self, msg: &dyn MessageValue, field: &str, _: bool, _: bool) -> Value {
        let Some(record) = msg.as_any().downcast_ref::<RecordValue>() else {
            return Value::Null;
        };
        let optional = self
            .0
            .field(&record.type_name, field)
            .is_some_and(|t| matches!(t, Ty::Optional(_)));
        match (record.fields.get(field), optional) {
            (Some(v), true) => Value::optional_some(v.clone()),
            (None, true) => Value::optional_none(),
            (Some(v), false) => v.clone(),
            (None, false) => Value::Null,
        }
    }

    fn message_has_field(&self, msg: &dyn MessageValue, field: &str) -> Value {
        Value::Bool(
            msg.as_any()
                .downcast_ref::<RecordValue>()
                .is_some_and(|r| r.fields.contains_key(field)),
        )
    }

    fn get_extension_value(
        &self,
        _: &dyn MessageValue,
        _: &str,
        _: bool,
        _: bool,
    ) -> Option<Value> {
        None
    }

    fn has_extension(&self, _: &dyn MessageValue, _: &str) -> Option<bool> {
        None
    }
}
