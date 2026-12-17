//! What no judge read (FS-GATE-50): per IR, whether it is a composition (no verifier, probe or
//! blind-scenario judge reads one) and its elements with no origin. The green-light packet of
//! 08-flows takes it, so its hash covers it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sherpa_ir::Kind;
use sherpa_ir::project::Snapshot;

/// What no judge read of one IR.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unread {
    /// The IR is a composition: no feature judge reads it.
    pub composition: bool,
    /// Its elements with no origin, by path.
    pub originless: Vec<String>,
}

/// What no judge read in `snapshot`'s working files, by IR ID, with the brief's entry IDs
/// `brief` (FS-GATE-50). Only IRs with something unread are listed.
#[must_use]
pub fn unread(snapshot: &Snapshot, brief: &BTreeSet<String>) -> BTreeMap<String, Unread> {
    let matrix = sherpa_ir::trace::matrix(snapshot, brief);
    let mut out: BTreeMap<String, Unread> = BTreeMap::new();
    for (id, e) in &snapshot.working {
        if e.ir.kind() == Kind::Composition {
            out.entry(id.clone()).or_default().composition = true;
        }
    }
    for element in &matrix.uncited_elements {
        out.entry(element.ir.clone())
            .or_default()
            .originless
            .push(element.path.clone());
    }
    out
}
