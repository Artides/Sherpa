//! The brief diff (FS-BRIEF-41): each entry of two briefs as added, changed, withdrawn or
//! unchanged, and the flag on a changed entry of an earlier flow that frozen IR cites. A read.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sherpa_ir::model::header::Status;
use sherpa_ir::project::Snapshot;
use sherpa_ir::trace::Matrix;

use crate::id::{EntryId, LinkId, Section};
use crate::model::Brief;

/// What happened to an entry between two briefs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Only in the later brief.
    Added,
    /// In both, different.
    Changed,
    /// Withdrawn in the later brief.
    Withdrawn,
    /// In both, equal.
    Unchanged,
}

/// The flag on a changed entry that frozen IR depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Flag {
    /// A changed `A-n`.
    #[serde(rename = "changes approved architecture")]
    ChangesApprovedArchitecture,
    /// Any other changed statement.
    #[serde(rename = "changes approved behaviour")]
    ChangesApprovedBehaviour,
}

/// One entry of the diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryDiff {
    /// The entry ID, or the term for a term.
    pub id: String,
    /// What happened.
    pub state: State,
    /// The text before, for a changed or withdrawn entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old: Option<String>,
    /// The text after, for an added or changed entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
    /// The turns it cites in the later brief (for a withdrawn one, the turns that withdrew it).
    pub turns: Vec<u32>,
    /// The link that last set it (for a withdrawn one, the link that withdrew it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkId>,
    /// Set when frozen IR cites the changed entry of an earlier flow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<Flag>,
}

/// What the diff needs beyond the two briefs, so it stays a pure function.
#[derive(Debug, Clone, Default)]
pub struct Frozen {
    /// The statements cited by frozen IR elements (see [`frozen_citations`]).
    pub cited: BTreeSet<EntryId>,
    /// The links of the flow being diffed: an entry added by any other link is of an earlier flow.
    pub flow_links: BTreeSet<LinkId>,
}

/// The diff from `from` to `to` (FS-BRIEF-41): terms first, then the entries of `to` in the
/// brief's order, then those withdrawn since `from`.
#[must_use]
pub fn diff(from: &Brief, to: &Brief, frozen: &Frozen) -> Vec<EntryDiff> {
    let mut out = Vec::new();
    let old_terms: BTreeMap<&str, &crate::model::Term> = from
        .domain
        .terms
        .iter()
        .map(|t| (t.term.as_str(), t))
        .collect();
    for term in &to.domain.terms {
        let before = old_terms.get(term.term.as_str());
        let state = match before {
            None => State::Added,
            Some(old) if *old == term => State::Unchanged,
            Some(_) => State::Changed,
        };
        out.push(EntryDiff {
            id: term.term.clone(),
            state,
            old: before
                .filter(|_| state == State::Changed)
                .map(|t| t.definition.clone()),
            new: (state != State::Unchanged).then(|| term.definition.clone()),
            turns: term.turns.clone(),
            link: None,
            flag: None,
        });
    }
    for entry in to.entries() {
        let id = entry.id();
        let before = from.entry(id);
        let state = match &before {
            None => State::Added,
            Some(old) if old.to_json() == entry.to_json() => State::Unchanged,
            Some(_) => State::Changed,
        };
        let flag = (state == State::Changed
            && frozen.cited.contains(&id)
            && !frozen.flow_links.contains(entry.added()))
        .then_some(if id.section == Section::Architecture {
            Flag::ChangesApprovedArchitecture
        } else {
            Flag::ChangesApprovedBehaviour
        });
        out.push(EntryDiff {
            id: id.to_string(),
            state,
            old: before
                .filter(|_| state == State::Changed)
                .map(|b| b.text().to_owned()),
            new: (state != State::Unchanged).then(|| entry.text().to_owned()),
            turns: entry.turns().to_vec(),
            link: Some(entry.link().clone()),
            flag,
        });
    }
    for old in from.entries() {
        if to.entry(old.id()).is_some() {
            continue;
        }
        let record = to.withdrawn.iter().find(|w| w.id == old.id());
        out.push(EntryDiff {
            id: old.id().to_string(),
            state: State::Withdrawn,
            old: Some(old.text().to_owned()),
            new: None,
            turns: record.map_or_default(|w| w.turns.clone()),
            link: record.map(|w| w.link.clone()),
            flag: None,
        });
    }
    out
}

/// The statements of the brief cited by frozen working IR files, through the trace matrix
/// ([02-ir.md] FS-IR-85): the input of [`Frozen::cited`].
#[must_use]
pub fn frozen_citations(snapshot: &Snapshot, matrix: &Matrix) -> BTreeSet<EntryId> {
    let frozen: BTreeSet<&str> = snapshot
        .working
        .iter()
        .filter(|(_, e)| e.ir.header().status == Status::Frozen)
        .map(|(id, _)| id.as_str())
        .collect();
    matrix
        .elements
        .iter()
        .filter(|c| frozen.contains(c.element.ir.as_str()))
        .flat_map(|c| c.brief.iter())
        .filter_map(|b| b.parse().ok())
        .collect()
}
