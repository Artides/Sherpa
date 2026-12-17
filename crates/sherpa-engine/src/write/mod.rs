//! Writing the IR (`docs/rewrite/spec/06-ir-writing.md`) as the machine steps of a flow's `ir`
//! phase, after the brief confirmation.
//!
//! The steps, each run by one `flow next` and each resumable: the pre-flight clarification and
//! its program filter ([`clarify`], [`ask`]); the merge of a clarify link's answers and the
//! harmonise pass that follows every merge, with the confirmation carried along verified links
//! ([`clarify`]); the writer's turn of one kind, its typed answers emitted canonically and
//! recorded, checked, repaired within a bound that ends in a question ([`kinds`], [`record`],
//! [`strings`], [`sources`]); the scenario writer on each feature and composition
//! ([`scenarios`]). The reviser ([`revise`], [`questions`]), the slices judges read ([`slice`])
//! and the trace export ([`trace`]) serve the gates that follow (07); Verify runs them on the
//! drafts up to the green light ([`verify`]). Where the IR phase stands is
//! a pure read ([`status`]). What every writer call reads, and the contexts refused before a call,
//! is [`context`].

pub mod ask;
pub mod clarify;
pub mod context;
pub mod kinds;
pub mod questions;
pub mod record;
pub mod revise;
pub mod scenarios;
pub mod slice;
pub mod sources;
pub mod status;
pub mod strings;
pub mod trace;
pub mod verify;

use sherpa_base::{Diagnostic, RecordId, RuleId};
use sherpa_brief::Brief;

use crate::flow::FlowRecord;
use crate::interview::{Env, InterviewError, Next};

/// A writing step on a brief hash the flow did not confirm (FS-WRITE-01, exit 5).
pub const BRIEF_UNCONFIRMED: RuleId = RuleId::new("write/brief-unconfirmed");
/// A writer context that holds what a writer never reads (FS-WRITE-02, exit 5).
pub const CONTEXT_REFUSED: RuleId = RuleId::new("write/context-refused");
/// A context holding a path or a body of a person's code (09 FS-GEN-38, exit 5).
pub const PERSON_CONTEXT: RuleId = RuleId::new("gen/person-context");
/// A creation flow whose writing ended with no file at all (FS-WRITE-12, exit 1).
pub const EMPTY: RuleId = RuleId::new("write/empty");
/// A step that would ask about the brief after the green light (FS-WRITE-11, exit 5).
pub const AFTER_GREEN_LIGHT: RuleId = RuleId::new("write/after-green-light");

/// The phase name the IR phase's calls are metered under.
pub(crate) const PHASE: &str = "ir";

/// Runs the IR phase's machine step `step` on flow `id` (FS-FLOW-09).
///
/// # Errors
///
/// [`InterviewError`] from the step: `write/brief-unconfirmed` (exit 5) when the brief's current
/// hash is not confirmed in the flow, a refused context (exit 5), a stopped call, a record that
/// does not read or cannot be written. A step that ends in a wait for a person returns normally.
pub fn run(env: &Env<'_>, id: &RecordId, step: &Next) -> Result<(), InterviewError> {
    match step {
        Next::Clarify => clarify::preflight(env, id),
        Next::Merge { link } => clarify::merge(env, id, link),
        Next::Harmonise { link } => clarify::harmonise(env, id, link),
        Next::Write { kind } => kinds::run(env, id, *kind),
        Next::Scenarios { ir } => scenarios::run(env, id, ir),
        Next::Verify { .. } | Next::Revise { .. } | Next::Evaluate => verify::run(env, id, step),
        _ => Ok(()),
    }
}

/// Completes what a stopped step of the IR phase left (FS-WRITE-09, FS-WRITE-32): an operation
/// appended whose file was not written is applied and the file written; a clean harmonise pass
/// whose carried item was not written gets it. Every IR step starts here.
///
/// # Errors
///
/// [`InterviewError`] when a record does not read or cannot be written.
pub fn settle(env: &Env<'_>, record: &FlowRecord) -> Result<(), InterviewError> {
    if record.confirmed.is_none() {
        if record.has_links() {
            return Ok(());
        }
        record::finish_dangling(env.root)?;
        return Ok(());
    }
    record::finish_dangling(env.root)?;
    clarify::carry(env, &record.id)?;
    Ok(())
}

/// The brief of the flow as it is on disk, when it reads without error.
pub(crate) fn current_brief(env: &Env<'_>, record: &FlowRecord) -> Result<Brief, InterviewError> {
    let loaded = sherpa_brief::load::load(env.root, &record.brief, env.context);
    match (loaded.brief, loaded.diagnostics.into_iter().next()) {
        (Some(b), None) => Ok(b),
        (_, Some(d)) => Err(InterviewError::Record(Box::new(d))),
        (None, None) => Err(InterviewError::Record(Box::new(
            Diagnostic::error(sherpa_brief::load::UNREADABLE).with("brief", record.brief.clone()),
        ))),
    }
}

/// The refusal of a step on a brief hash the flow did not confirm (FS-WRITE-01).
pub(crate) fn unconfirmed(brief: &Brief) -> InterviewError {
    let hash = brief
        .hash()
        .map_or_else(|_| String::new(), |h| h.to_string());
    InterviewError::refused(
        Diagnostic::error(BRIEF_UNCONFIRMED)
            .with("brief", brief.id.clone())
            .with("hash", hash),
    )
}

/// Whether the flow may still ask about its brief (FS-WRITE-11): clarify links open only between
/// the brief confirmation and the green light. The green light is M8's; until a flow record holds
/// it, this is the confirmation alone.
#[must_use]
pub fn may_clarify(record: &FlowRecord, green_light: bool) -> bool {
    record.confirmed.is_some() && !green_light
}

/// Refuses a clarification after the green light (FS-WRITE-11, `write/after-green-light`).
///
/// # Errors
///
/// [`InterviewError::Refused`] when the green light was given.
pub fn check_may_clarify(record: &FlowRecord, green_light: bool) -> Result<(), InterviewError> {
    if may_clarify(record, green_light) {
        Ok(())
    } else {
        Err(InterviewError::refused(
            Diagnostic::error(AFTER_GREEN_LIGHT).with("flow", record.id.to_string()),
        ))
    }
}
