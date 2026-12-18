//! The implementer (FS-GEN-27, FS-GEN-31 to FS-GEN-33): the role that writes model units, seen by
//! generation through a trait so that the model layer (`docs/rewrite/spec/11-models.md`) and the
//! scripted stand-ins of tests plug in alike; and the repair session's tools, which the engine
//! enforces.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, RuleId};

use super::check::{Checked, Failure};
use super::lock::Provenance;

/// What a first-writing call holds (FS-GEN-27). It never holds a test, a test-data file, a file
/// of `native/`, a person unit's bytes or an IR file outside the slice.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    /// The unit's ID.
    pub unit: String,
    /// Its path under the target's root.
    pub path: String,
    /// Its slice (FS-GEN-10).
    pub slice: Value,
    /// Its stub's body.
    pub stub: String,
    /// The pack's guides for the unit (FS-PACK-25), in the manifest's order, as `(file, text)`.
    pub guides: Vec<(String, String)>,
    /// The program units of its IR and of the IR files it requires, and the stubs of the other
    /// model units of its IR, by path.
    pub context: BTreeMap<String, String>,
    /// Its previous body, when it is written again (FS-GEN-34).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    /// The pack's code rules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<String>,
    /// A cold run's call (FS-GEN-39): it neither reads nor writes the call cache. Not part of
    /// what the call holds.
    #[serde(skip)]
    pub cold: bool,
}

/// An answer to a first-writing call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The unit's body, without a header line.
    Body(String),
    /// The slice does not say enough to write the unit (`gen/spec-gap`).
    SpecGap {
        /// The element.
        element: String,
        /// The implementer's words.
        words: String,
    },
}

/// A first-writing answer, with who gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The answer.
    pub answer: Answer,
    /// Who answered.
    pub provenance: Provenance,
}

/// Why the implementer gave no answer.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ImplementError {
    /// A person cancelled (exit 4).
    #[error("cancelled")]
    Cancelled,
    /// The model layer stopped the call: refused, unavailable, or an unusable answer.
    #[error("the implementer stopped: {}", .0.rule)]
    Stopped(Box<Diagnostic>),
}

/// The brief of a repair session.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Brief {
    /// The IR.
    pub ir: String,
    /// The failure to repair.
    pub failure: Failure,
    /// The model units the session may write, by path.
    pub writable: Vec<String>,
    /// The session's attempt, from 1, counted over both tiers.
    pub attempt: u32,
    /// A cold run's session (FS-GEN-39): its calls neither read nor write the call cache.
    #[serde(skip)]
    pub cold: bool,
}

/// A tool call the engine refused in a repair session (`gen/repair/refused`); it counts as
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("refused: {reason}")]
pub struct Refused {
    /// Why.
    pub reason: String,
}

/// The tools of a repair session (FS-GEN-31): the only ways a session reaches the project.
pub trait Tools {
    /// The text of a file of the target's tree; a person unit reads as its stub.
    ///
    /// # Errors
    ///
    /// [`Refused`] for a path outside the tree.
    fn read(&mut self, path: &str) -> Result<String, Refused>;
    /// Writes the body of a model unit of the IR that is not a person unit.
    ///
    /// # Errors
    ///
    /// [`Refused`] for any other path.
    fn write(&mut self, path: &str, body: &str) -> Result<(), Refused>;
    /// Runs the check: one attempt.
    ///
    /// # Errors
    ///
    /// [`Refused`] when the session has no attempt or turn left.
    fn check(&mut self) -> Result<Checked, Refused>;
    /// Reports a spec gap: the session ends.
    fn spec_gap(&mut self, element: &str, words: &str);
    /// Reports a test defect: the session ends.
    fn test_defect(&mut self, test: &str, words: &str);
}

/// The implementer role, at one tier.
pub trait Implementer {
    /// Writes one unit for the first time, or again from its previous body: one call, no tools.
    ///
    /// # Errors
    ///
    /// [`ImplementError`] when no answer came.
    fn write(&self, request: &Request) -> Result<Reply, ImplementError>;

    /// Runs one repair session with `tools`, and says who ran it.
    ///
    /// # Errors
    ///
    /// [`ImplementError`] when the session stopped without an end.
    fn repair(&self, brief: &Brief, tools: &mut dyn Tools) -> Result<Provenance, ImplementError>;
}

/// How a repair session ended, as the engine saw it.
#[derive(Debug, Clone, PartialEq)]
pub enum Ended {
    /// The last check passed.
    Passed,
    /// The last check failed.
    Failed(Failure),
    /// A tool failed (`gen/tool`), or a person cancelled.
    Stopped(Checked),
    /// A spec gap was reported.
    SpecGap {
        /// The element.
        element: String,
        /// The words.
        words: String,
    },
    /// A test defect was reported.
    TestDefect {
        /// The test.
        test: String,
        /// The words.
        words: String,
    },
}

/// The provenance of an answer no model gave (a body from the cache keeps its own).
#[must_use]
pub fn engine_provenance() -> Provenance {
    Provenance {
        model: String::new(),
        provider: String::new(),
        effort: String::new(),
        call: Hash::of_bytes(b""),
        repairs: 0,
    }
}

/// A spec gap as a diagnostic.
#[must_use]
pub fn spec_gap(ir: &str, element: &str, words: &str) -> Diagnostic {
    Diagnostic::error(RuleId::new("gen/spec-gap"))
        .with("ir", ir)
        .with("element", element)
        .with("words", words)
}
