//! The typed IR, format 1.0 (`docs/rewrite/spec/02-ir.md`). These types are the source of truth: the
//! JSON Schemas are generated from them (FS-IR-08) and an IR file is their canonical emission (FS-IR-09).

pub mod common;
pub mod composition;
pub mod domain;
pub mod feature;
pub mod header;
pub mod machine;
pub mod port;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use common::{Args, Condition, Field, Fielded, Meta, Origin};
pub use composition::CompositionBody;
pub use domain::DomainBody;
pub use feature::FeatureBody;
pub use header::{Header, Kind, Status};
pub use port::PortBody;

/// An IR file of one kind: its header, then its body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Doc<B> {
    /// The header.
    #[serde(flatten)]
    pub header: Header,
    /// The body.
    #[serde(flatten)]
    pub body: B,
}

/// An IR file of any kind.
#[derive(Debug, Clone, PartialEq)]
pub enum IrFile {
    /// A domain file.
    Domain(Doc<DomainBody>),
    /// A port file.
    Port(Doc<PortBody>),
    /// A feature file.
    Feature(Doc<FeatureBody>),
    /// A composition file.
    Composition(Doc<CompositionBody>),
}

impl IrFile {
    /// The header.
    #[must_use]
    pub const fn header(&self) -> &Header {
        match self {
            Self::Domain(d) => &d.header,
            Self::Port(d) => &d.header,
            Self::Feature(d) => &d.header,
            Self::Composition(d) => &d.header,
        }
    }

    /// The header, to change.
    pub const fn header_mut(&mut self) -> &mut Header {
        match self {
            Self::Domain(d) => &mut d.header,
            Self::Port(d) => &mut d.header,
            Self::Feature(d) => &mut d.header,
            Self::Composition(d) => &mut d.header,
        }
    }

    /// The kind.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.header().kind
    }

    /// The file's data as JSON, in canonical key order.
    ///
    /// # Errors
    ///
    /// Only if serialization fails, which a well-formed model never does.
    pub fn to_json(&self) -> serde_json::Result<serde_json::Value> {
        match self {
            Self::Domain(d) => serde_json::to_value(d),
            Self::Port(d) => serde_json::to_value(d),
            Self::Feature(d) => serde_json::to_value(d),
            Self::Composition(d) => serde_json::to_value(d),
        }
    }

    /// The file of `kind` from schema-valid JSON data.
    ///
    /// # Errors
    ///
    /// The deserializer's error; for data that passed its kind's schema this does not happen (FS-IR-07).
    pub fn from_json(kind: Kind, value: serde_json::Value) -> serde_json::Result<Self> {
        Ok(match kind {
            Kind::Domain => Self::Domain(serde_json::from_value(value)?),
            Kind::Port => Self::Port(serde_json::from_value(value)?),
            Kind::Feature => Self::Feature(serde_json::from_value(value)?),
            Kind::Composition => Self::Composition(serde_json::from_value(value)?),
        })
    }
}
