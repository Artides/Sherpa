//! The checks behind `diagram.layout` and `diagram.positions` (FS-UML-29, FS-UML-30). Positions are
//! the client's; this module only compares their node IDs with a diagram's, and never reads them for
//! any computation.

use std::collections::BTreeSet;

use crate::error::UmlError;
use crate::model::Diagram;

/// The node IDs of `diagram`.
fn node_ids(diagram: &Diagram) -> BTreeSet<&str> {
    diagram.nodes.iter().map(|n| n.id.as_str()).collect()
}

/// The given node IDs the diagram does not have, sorted and once each.
#[must_use]
pub fn unknown_nodes<'a>(
    diagram: &Diagram,
    nodes: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let known = node_ids(diagram);
    nodes
        .into_iter()
        .filter(|n| !known.contains(n))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// Refuses positions for node IDs the diagram does not have (`diagram/unknown-node`, FS-UML-30).
///
/// # Errors
///
/// [`UmlError::UnknownNode`] naming every such node ID.
pub fn check_positions<'a>(
    diagram: &Diagram,
    nodes: impl IntoIterator<Item = &'a str>,
) -> Result<(), UmlError> {
    let unknown = unknown_nodes(diagram, nodes);
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(UmlError::UnknownNode {
            diagram: diagram.id.clone(),
            nodes: unknown,
        })
    }
}

/// The kept node IDs the diagram no longer has (`orphans`, FS-UML-29): the same set as
/// [`unknown_nodes`], read for positions already kept.
#[must_use]
pub fn orphans<'a>(diagram: &Diagram, kept: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    unknown_nodes(diagram, kept)
}
