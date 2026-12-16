//! YAML in and out. Reading keeps the position of every node, so a later check can point at the exact
//! text; writing is deterministic, so the same data always gives the same bytes.
//!
//! sherpa reads a strict subset of YAML 1.2: one document, a mapping at the top, string keys, no
//! duplicate keys, no anchors, aliases or tags. Anything outside it is a located diagnostic, not a guess.

mod lines;
mod node;
mod read;
mod write;

pub use lines::LineIndex;
pub use node::{Key, Node, Value};
pub use read::{Source, read};
pub use write::{WriteError, to_yaml};
