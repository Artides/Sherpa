//! Where the IR phase stands (08 FS-FLOW-07, FS-FLOW-10; 06): a pure read of the flow record,
//! the brief and its links, the verdict records and the IR files. Exactly one party acts next.
//!
//! In order: a question of the flow itself; a question of the last clarify link still waiting
//! (the flow waits on `flow.answer`, step `clarify`, FS-WRITE-06); a link answered and not merged
//! (`merge`, FS-WRITE-07); a merge with no harmonise verdict on the brief as it is (`harmonise`,
//! FS-WRITE-08); a reviser's question on an IR file (FS-WRITE-26); the pre-flight while writing
//! has not started (FS-WRITE-03); then each kind in kind order, and after a feature or composition
//! kind the scenario writer on each of its files (FS-WRITE-12, FS-WRITE-28); then Verify
//! ([`super::verify::status`]).

use std::path::Path;

use sherpa_brief::Link;
use sherpa_brief::model::LinkKind;
use sherpa_ir::Kind;

use super::{clarify, questions};
use crate::gate::Gate;
use crate::gate::records::{self, Clean};
use crate::interview::status::{Act, Next, Phase, Status, Waiting, wait};
use crate::interview::view::View;
use crate::interview::{InterviewError, Settings};

/// The kinds in the order they are written and frozen (FS-WRITE-12).
pub const KIND_ORDER: [Kind; 4] = [Kind::Domain, Kind::Port, Kind::Feature, Kind::Composition];

/// The last clarify link of the flow, if any.
#[must_use]
pub fn last_clarify(view: &View) -> Option<&Link> {
    view.flow_links()
        .filter(|l| l.kind == LinkKind::Clarify)
        .last()
}

fn base() -> Status {
    Status {
        phase: Phase::Ir,
        interview: None,
        next: None,
        waiting: None,
        topic_map: Vec::new(),
        attempt: 0,
        state: None,
        behind: Vec::new(),
    }
}

/// The status of a confirmed flow's IR phase.
///
/// # Errors
///
/// [`InterviewError::Record`] when the brief or a record does not read.
#[expect(
    clippy::too_many_lines,
    reason = "the IR phase's waits and steps in their one order"
)]
pub fn of(root: &Path, view: &View, settings: &Settings) -> Result<Status, InterviewError> {
    let mut st = base();
    let record = &view.record;
    if let Some(q) = record.open_questions().next() {
        st.waiting = Some(Waiting {
            acts: vec![Act::Answer],
            link: view.open().map(|l| l.id.clone()),
            question: None,
            questions: Vec::new(),
            reviser_question: None,
            flow_question: Some(q.id),
            finding: None,
            packet: None,
            banner: None,
            list: Vec::new(),
            why: q.question.clone(),
        });
        return Ok(st);
    }
    if let Some(link) = last_clarify(view) {
        let open = clarify::unanswered(link);
        if let Some(first) = open.first() {
            let mut w = wait(
                link,
                vec![Act::Answer],
                "Answer the questions about the brief, in order.",
            );
            w.question = Some(*first);
            w.questions = open;
            st.waiting = Some(w);
            return Ok(st);
        }
        let loaded = sherpa_brief::load::load(
            root,
            &record.brief,
            &sherpa_brief::check::Context::default(),
        );
        let Some(brief) = loaded.brief else {
            return Err(InterviewError::Record(Box::new(
                loaded.diagnostics.into_iter().next().unwrap_or_else(|| {
                    sherpa_base::Diagnostic::error(sherpa_brief::load::UNREADABLE)
                }),
            )));
        };
        if !clarify::merged(&brief, link) {
            st.next = Some(Next::Merge {
                link: link.id.clone(),
            });
            return Ok(st);
        }
        let hash = brief.hash()?;
        let verdict = records::read_verdict(root, Gate::G1, &brief.id, &hash)
            .map_err(InterviewError::Gate)?
            .and_then(|v| v.harmonise);
        match verdict {
            None => {
                st.next = Some(Next::Harmonise {
                    link: link.id.clone(),
                });
                return Ok(st);
            }
            Some(Clean::NotClean) => {
                // Every finding of a pass that is not clean is a question of the link (FS-WRITE-08),
                // and the brief a merge wrote passed the reference checks; a pass that found
                // something and asked nothing leaves no step to run.
                return Ok(st);
            }
            Some(Clean::Clean) => {}
        }
    }
    if let Some((_, q)) = questions::open_for(root, record).into_iter().next() {
        st.waiting = Some(Waiting {
            acts: vec![Act::Answer],
            link: None,
            question: None,
            questions: Vec::new(),
            reviser_question: Some(q.id),
            flow_question: None,
            finding: None,
            packet: None,
            banner: None,
            list: Vec::new(),
            why: q.question,
        });
        return Ok(st);
    }
    let writing = &record.writing;
    if !writing.started() {
        st.next = Some(Next::Clarify);
        return Ok(st);
    }
    for kind in KIND_ORDER {
        let Some(done) = writing.done(kind) else {
            st.next = Some(Next::Write { kind });
            return Ok(st);
        };
        if matches!(kind, Kind::Feature | Kind::Composition) {
            let mut files = done.files.clone();
            files.sort();
            if let Some(ir) = files.into_iter().find(|f| !writing.scenarios.contains(f)) {
                st.next = Some(Next::Scenarios { ir });
                return Ok(st);
            }
        }
    }
    super::verify::status(root, view, settings, &mut st)?;
    Ok(st)
}
