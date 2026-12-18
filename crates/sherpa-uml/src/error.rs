//! Why a diagram read is refused.

use sherpa_base::RuleId;
use thiserror::Error;

use crate::rules;

/// A refused read: each is a usage error (exit 2) under its rule.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum UmlError {
    /// The ID names no diagram (FS-UML-19).
    #[error("no diagram {0}")]
    UnknownDiagram(String),
    /// The subject names no loaded IR file or brief (FS-UML-19, FS-UML-25, FS-UML-26).
    #[error("no subject {0}")]
    UnknownSubject(String),
    /// The file never had this version (FS-UML-20).
    #[error("{ir} has no version {version}")]
    VersionUnknown {
        /// The IR ID.
        ir: String,
        /// The version asked for.
        version: String,
    },
    /// Positions name nodes the diagram does not have (FS-UML-30).
    #[error("{diagram} has no node {nodes:?}")]
    UnknownNode {
        /// The diagram.
        diagram: String,
        /// The node IDs it does not have, sorted.
        nodes: Vec<String>,
    },
}

impl UmlError {
    /// The rule a client reads.
    #[must_use]
    pub const fn rule(&self) -> RuleId {
        match self {
            Self::UnknownDiagram(_) | Self::UnknownSubject(_) => rules::DIAGRAM_UNKNOWN,
            Self::VersionUnknown { .. } => rules::IR_VERSION_UNKNOWN,
            Self::UnknownNode { .. } => rules::DIAGRAM_UNKNOWN_NODE,
        }
    }

    /// The exit code: every refusal here is a usage error.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        2
    }
}
