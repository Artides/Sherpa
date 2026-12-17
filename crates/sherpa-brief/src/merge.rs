//! The merge: the program that brings a writer's entries into the brief (FS-BRIEF-28, FS-BRIEF-29,
//! FS-BRIEF-05). It replaces entries by ID in place, numbers new ones after every ID their section
//! ever had, moves withdrawn ones to `withdrawn`, sets `added` and `link`, updates the chain, and
//! leaves every other entry as it was. A merge that breaks a rule is refused naming the entry, and
//! the brief is unchanged.

use std::collections::BTreeSet;

use sherpa_base::{Diagnostic, RuleId};

use crate::check::{self, Context};
use crate::id::{EntryId, LinkId, Section};
use crate::model::{
    ArchitectureEntry, Brief, ChainItem, Link, LinkKind, Measured, OpenQuestion, Statement, Term,
    TurnBody, TurnKind, Withdrawn,
};

/// An entry cites no turn of the merged link (FS-BRIEF-28).
pub const NO_NEW_TURN: RuleId = RuleId::new("merge/no-new-turn");
/// An entry of an earlier phase or flow changed or withdrawn while no turn names it (FS-BRIEF-29).
pub const UNNAMED: RuleId = RuleId::new("merge/unnamed");
/// A withdrawal of an entry an earlier flow added (FS-BRIEF-29).
pub const EARLIER_FLOW: RuleId = RuleId::new("merge/withdraw-earlier-flow");
/// A changed or withdrawn ID the brief does not hold, or a term changed that it does not hold.
pub const UNKNOWN: RuleId = RuleId::new("merge/unknown-entry");
/// One ID changed or withdrawn twice in one merge.
pub const DUPLICATE: RuleId = RuleId::new("merge/duplicate");
/// A merge that changes nothing where that is not accepted (FS-BRIEF-28).
pub const EMPTY: RuleId = RuleId::new("merge/empty");
/// The merged link is not among the given links.
pub const NO_LINK: RuleId = RuleId::new("merge/link-missing");

/// An entry of a numbered section, owned: what a writer returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A result.
    Result(Statement),
    /// A guardrail.
    Guardrail(Measured),
    /// An out-of-scope statement.
    OutOfScope(Statement),
    /// A non-functional entry.
    NonFunctional(Measured),
    /// An architecture entry.
    Architecture(ArchitectureEntry),
    /// An open question.
    OpenQuestion(OpenQuestion),
}

impl Entry {
    /// The section it belongs to.
    #[must_use]
    pub const fn section(&self) -> Section {
        match self {
            Self::Result(_) => Section::Results,
            Self::Guardrail(_) => Section::Guardrails,
            Self::OutOfScope(_) => Section::OutOfScope,
            Self::NonFunctional(_) => Section::NonFunctional,
            Self::Architecture(_) => Section::Architecture,
            Self::OpenQuestion(_) => Section::OpenQuestions,
        }
    }

    /// Its ID as returned.
    #[must_use]
    pub const fn id(&self) -> EntryId {
        match self {
            Self::Result(e) | Self::OutOfScope(e) => e.id,
            Self::Guardrail(e) | Self::NonFunctional(e) => e.id,
            Self::Architecture(e) => e.id,
            Self::OpenQuestion(e) => e.id,
        }
    }

    /// The turns it cites.
    #[must_use]
    pub fn turns(&self) -> &[u32] {
        match self {
            Self::Result(e) | Self::OutOfScope(e) => &e.turns,
            Self::Guardrail(e) | Self::NonFunctional(e) => &e.turns,
            Self::Architecture(e) => &e.turns,
            Self::OpenQuestion(e) => &e.turns,
        }
    }

    /// The same entry with its ID, `added` and `link` set.
    #[must_use]
    fn stamped(mut self, id: EntryId, added: &LinkId, link: &LinkId) -> Self {
        macro_rules! stamp {
            ($e:expr) => {{
                $e.id = id;
                $e.added = added.clone();
                $e.link = link.clone();
            }};
        }
        match &mut self {
            Self::Result(e) | Self::OutOfScope(e) => stamp!(e),
            Self::Guardrail(e) | Self::NonFunctional(e) => stamp!(e),
            Self::Architecture(e) => stamp!(e),
            Self::OpenQuestion(e) => stamp!(e),
        }
        self
    }
}

/// A withdrawal a writer returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawal {
    /// The entry withdrawn.
    pub id: EntryId,
    /// The turns that withdraw it.
    pub turns: Vec<u32>,
}

/// What the delta brief writer returns for one link (FS-BRIEF-28).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Delta {
    /// New entries (the writer's ID `new`): numbered by the merge, in this order.
    pub new: Vec<Entry>,
    /// Changed entries, each whole with its ID.
    pub changed: Vec<Entry>,
    /// Terms added or changed, keyed by their term.
    pub terms: Vec<Term>,
    /// Entries withdrawn.
    pub withdraw: Vec<Withdrawal>,
}

impl Delta {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.new.is_empty()
            && self.changed.is_empty()
            && self.terms.is_empty()
            && self.withdraw.is_empty()
    }
}

/// Merges `delta`, written from link `merged`, into `brief`. `links` holds the links of the chain
/// and the merged one. The result has passed every check of FS-BRIEF-08 that does not need its
/// text; `context` is passed to them.
///
/// # Errors
///
/// The diagnostics that refuse the merge, each naming its entry (`entry`).
pub fn merge(
    brief: &Brief,
    links: &[Link],
    merged: &LinkId,
    delta: &Delta,
    context: &Context,
) -> Result<Brief, Vec<Diagnostic>> {
    let Some(link) = links.iter().find(|l| &l.id == merged) else {
        return Err(vec![
            Diagnostic::error(NO_LINK).with("link", merged.to_string()),
        ]);
    };
    let mut refusals = Vec::new();
    let rules = Rules { links, link };
    if delta.is_empty() && !rules.empty_accepted() {
        refusals.push(Diagnostic::error(EMPTY).with("link", merged.to_string()));
    }
    let mut touched = BTreeSet::new();
    for entry in &delta.new {
        rules.cites_new_turn(
            &format!("new {}", entry.section().key()),
            entry.turns(),
            &mut refusals,
        );
    }
    for term in &delta.terms {
        rules.cites_new_turn(&term.term, &term.turns, &mut refusals);
    }
    for entry in &delta.changed {
        let id = entry.id();
        if !touched.insert(id) {
            refusals.push(named(DUPLICATE, id));
            continue;
        }
        rules.cites_new_turn(&id.to_string(), entry.turns(), &mut refusals);
        match brief.entry(id) {
            Some(old) if entry.section() == id.section => {
                if old.added() != merged && !rules.named(id) {
                    refusals.push(named(UNNAMED, id));
                }
            }
            _ => refusals.push(named(UNKNOWN, id)),
        }
    }
    for w in &delta.withdraw {
        if !touched.insert(w.id) {
            refusals.push(named(DUPLICATE, w.id));
            continue;
        }
        rules.cites_new_turn(&w.id.to_string(), &w.turns, &mut refusals);
        let Some(old) = brief.entry(w.id) else {
            refusals.push(named(UNKNOWN, w.id));
            continue;
        };
        if rules.flow_of(old.added()) != Some(&link.flow) {
            refusals.push(named(EARLIER_FLOW, w.id));
        } else if old.added() != merged && !rules.named(w.id) {
            refusals.push(named(UNNAMED, w.id));
        }
    }
    if !refusals.is_empty() {
        return Err(refusals);
    }
    let mut next = brief.clone();
    for entry in &delta.changed {
        replace(&mut next, entry, merged);
    }
    for w in &delta.withdraw {
        withdraw(&mut next, w, merged);
    }
    for entry in &delta.new {
        let id = EntryId::new(entry.section(), next.next_number(entry.section()));
        insert(&mut next, entry.clone().stamped(id, merged, merged));
    }
    for term in &delta.terms {
        match next.domain.terms.iter_mut().find(|t| t.term == term.term) {
            Some(old) => *old = term.clone(),
            None => next.domain.terms.push(term.clone()),
        }
    }
    update_chain(&mut next, link)
        .map_err(|e| vec![Diagnostic::error(check::LINK_CHANGED).with("reason", e.to_string())])?;
    let missing: Vec<usize> = next
        .chain
        .iter()
        .enumerate()
        .filter(|(_, c)| !links.iter().any(|l| l.id == c.link))
        .map(|(i, _)| i)
        .collect();
    let found = check::brief(&next, links, &missing, context);
    if found.is_empty() {
        Ok(next)
    } else {
        Err(found)
    }
}

fn named(rule: RuleId, id: EntryId) -> Diagnostic {
    Diagnostic::error(rule).with("entry", id.to_string())
}

struct Rules<'a> {
    links: &'a [Link],
    link: &'a Link,
}

impl Rules<'_> {
    /// Every returned entry cites at least one turn of the merged link (FS-BRIEF-28).
    fn cites_new_turn(&self, entry: &str, turns: &[u32], out: &mut Vec<Diagnostic>) {
        if !turns.iter().any(|n| self.link.turn(*n).is_some()) {
            out.push(Diagnostic::error(NO_NEW_TURN).with("entry", entry.to_owned()));
        }
    }

    /// Whether a turn of the merged link names `id` in its `about` (FS-BRIEF-29).
    fn named(&self, id: EntryId) -> bool {
        self.link
            .turns
            .iter()
            .any(|t| t.about_entries().contains(&id))
    }

    /// The flow of a link of the chain.
    fn flow_of(&self, link: &LinkId) -> Option<&sherpa_base::RecordId> {
        self.links.iter().find(|l| &l.id == link).map(|l| &l.flow)
    }

    /// An empty merge is accepted for clarify and amendment links, and for a review whose new turns
    /// only confirmed: every turn of the person since the previous review answers a read-back.
    fn empty_accepted(&self) -> bool {
        if matches!(self.link.kind, LinkKind::Clarify | LinkKind::Amendment) {
            return true;
        }
        let turns = &self.link.turns;
        let reviews: Vec<usize> = turns
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind() == TurnKind::Review)
            .map(|(i, _)| i)
            .collect();
        let end = reviews.last().copied().unwrap_or(turns.len());
        let start = reviews
            .len()
            .checked_sub(2)
            .and_then(|i| reviews.get(i))
            .map_or(0, |i| i + 1);
        let window = turns.get(start..end).unwrap_or_default();
        window.iter().enumerate().all(|(i, t)| {
            !t.is_citable_person_turn()
                || (t.kind() == TurnKind::Answer
                    && i.checked_sub(1)
                        .and_then(|p| window.get(p))
                        .is_some_and(|q| matches!(q.body, TurnBody::Readback(_))))
        })
    }
}

fn replace(brief: &mut Brief, entry: &Entry, link: &LinkId) {
    let id = entry.id();
    let Some(added) = brief.entry(id).map(|e| e.added().clone()) else {
        return;
    };
    let stamped = entry.clone().stamped(id, &added, link);
    macro_rules! put {
        ($section:expr, $value:expr) => {
            if let Some(slot) = $section.iter_mut().find(|e| e.id == id) {
                *slot = $value;
            }
        };
    }
    match stamped {
        Entry::Result(e) => put!(brief.results, e),
        Entry::Guardrail(e) => put!(brief.guardrails, e),
        Entry::OutOfScope(e) => put!(brief.out_of_scope, e),
        Entry::NonFunctional(e) => put!(brief.non_functional, e),
        Entry::Architecture(e) => put!(brief.architecture, e),
        Entry::OpenQuestion(e) => put!(brief.open_questions, e),
    }
}

fn insert(brief: &mut Brief, entry: Entry) {
    match entry {
        Entry::Result(e) => brief.results.push(e),
        Entry::Guardrail(e) => brief.guardrails.push(e),
        Entry::OutOfScope(e) => brief.out_of_scope.push(e),
        Entry::NonFunctional(e) => brief.non_functional.push(e),
        Entry::Architecture(e) => brief.architecture.push(e),
        Entry::OpenQuestion(e) => brief.open_questions.push(e),
    }
}

fn withdraw(brief: &mut Brief, w: &Withdrawal, link: &LinkId) {
    let Some(statement) = brief.entry(w.id).map(|e| e.text().to_owned()) else {
        return;
    };
    let id = w.id;
    match id.section {
        Section::Results => brief.results.retain(|e| e.id != id),
        Section::Guardrails => brief.guardrails.retain(|e| e.id != id),
        Section::OutOfScope => brief.out_of_scope.retain(|e| e.id != id),
        Section::NonFunctional => brief.non_functional.retain(|e| e.id != id),
        Section::Architecture => brief.architecture.retain(|e| e.id != id),
        Section::OpenQuestions => brief.open_questions.retain(|e| e.id != id),
    }
    brief.withdrawn.push(Withdrawn {
        id,
        statement,
        turns: w.turns.clone(),
        link: link.clone(),
    });
}

/// Sets the chain item of `link` to its last turn and that hash, adding the item when the brief
/// was not yet written from the link.
///
/// # Errors
///
/// [`sherpa_base::CanonicalError`] when a turn has no canonical form.
pub fn update_chain(brief: &mut Brief, link: &Link) -> Result<(), sherpa_base::CanonicalError> {
    let last = link.last();
    let hash = link.hash_through(last)?;
    match brief.chain.iter_mut().find(|c| c.link == link.id) {
        Some(item) => {
            item.last = last;
            item.hash = hash;
        }
        None => brief.chain.push(ChainItem {
            link: link.id.clone(),
            kind: link.kind,
            last,
            hash,
            ready: false,
        }),
    }
    Ok(())
}
