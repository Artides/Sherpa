//! The brief, its chain of links, the decision log and the conventions
//! (`docs/rewrite/spec/05-interview-brief.md`): typed records with generated schemas, loading with
//! every check of FS-BRIEF-08 as a read, canonical writing, the merge program, the brief diff, the
//! topic map, the shallow-question rule, the meter's link counts, the proposal checks and the
//! question and answer texts. Nothing here calls a model.

pub mod check;
pub mod diff;
pub mod id;
pub mod interview;
pub mod load;
pub mod merge;
pub mod model;
pub mod proposal;
pub mod question;
pub mod schema;
pub mod topic;
pub mod write;

pub use id::{ConventionId, EntryId, LinkId, ProposalId, Section};
pub use model::{Brief, Link, Turn, TurnBody};
pub use topic::{OptionKind, Phase, Settled, Topic};
