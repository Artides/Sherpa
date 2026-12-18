//! The rule IDs of spec 15's diagnostics and refusals.

use sherpa_base::RuleId;

/// An ID that names no diagram (FS-UML-19); exit 2.
pub const DIAGRAM_UNKNOWN: RuleId = RuleId::new("diagram/unknown");
/// A position for a node ID the diagram does not have (FS-UML-30); exit 2.
pub const DIAGRAM_UNKNOWN_NODE: RuleId = RuleId::new("diagram/unknown-node");
/// A version the file never had (FS-UML-20); exit 2.
pub const IR_VERSION_UNKNOWN: RuleId = RuleId::new("ir/version-unknown");
/// A brief entry no element cites, on its node of the trace diagram (FS-UML-17).
pub const TRACE_UNCITED_ENTRY: RuleId = RuleId::new("trace/uncited-entry");
/// A top-level element that cites no brief entry, on its node of the trace diagram (FS-UML-17).
pub const TRACE_UNCITED_ELEMENT: RuleId = RuleId::new("trace/uncited-element");
/// A required port with no module on a target, on that target's deployment node (FS-UML-14).
pub const PORT_NO_IMPLEMENTATION: RuleId = RuleId::new("port/no-implementation");
/// A Markdown view record whose bytes differ from its file's view (FS-UML-28, reported by `check`).
pub const VIEW_STALE: RuleId = RuleId::new("view/stale");
/// A Markdown view record with no IR file (FS-UML-28, reported by `check`).
pub const VIEW_ORPHAN: RuleId = RuleId::new("view/orphan");
