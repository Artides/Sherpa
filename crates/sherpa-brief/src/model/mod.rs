//! The typed records of the interview: the brief, its links, the decision log and the conventions.
//! Keys are declared in canonical order (FS-REC-05); optional keys with no value are not written.

mod brief;
mod link;
mod log;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use brief::{
    ArchitectureEntry, Brief, ChainItem, Criterion, DeliveryForm, Domain, EntryView, Gate,
    Measured, OpenQuestion, Operator, Owner, ProposalRef, Statement, Term, Withdrawn,
};
pub use link::{
    Accept, Amendment, Answer, By, Change, Flag, Link, LinkKind, Point, Question, Readback, Ready,
    Review, Said, Then, Turn, TurnBody, TurnKind, file_name,
};
pub use log::{AppendError, Convention, Conventions, Decision, DecisionLog, DecisionSource, Side};

/// The format of every record of this crate, written `sherpa: "1.0"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub enum Format {
    /// Format 1.0.
    #[default]
    #[serde(rename = "1.0")]
    V1,
}

macro_rules! record_marker {
    ($name:ident, $text:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema,
        )]
        pub enum $name {
            #[doc = $doc]
            #[default]
            #[serde(rename = $text)]
            Marker,
        }
    };
}

record_marker!(BriefRecord, "brief", "The record kind `brief`.");
record_marker!(LinkRecord, "link", "The record kind `link`.");
record_marker!(DecisionsRecord, "decisions", "The record kind `decisions`.");
record_marker!(
    ConventionsRecord,
    "conventions",
    "The record kind `conventions`."
);
