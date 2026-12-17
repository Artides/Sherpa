//! The checks of a brief and of a link (FS-BRIEF-04…08). Each is a program over typed values and
//! a read; a diagnostic carries the JSON Pointer of what it is about, and the loader locates it.

use std::collections::{BTreeMap, BTreeSet};

use sherpa_base::{Diagnostic, RuleId};

use crate::id::{EntryId, Section};
use crate::model::{Brief, Link, LinkKind, Turn, TurnBody};
use crate::topic::{Phase, Topic};
use crate::write::{LINK_KIND, LINK_NUMBERING, link_path};

/// The brief's ID is not its file's name.
pub const BRIEF_ID: RuleId = RuleId::new("brief/id");
/// A chain item names no link file.
pub const LINK_MISSING: RuleId = RuleId::new("brief/link-missing");
/// A link's turns up to the chain item's `last` do not have the chain item's hash.
pub const LINK_CHANGED: RuleId = RuleId::new("brief/link-changed");
/// A cited number is no turn of the chain (FS-BRIEF-04).
pub const TURN: RuleId = RuleId::new("brief/turn");
/// An entry cites no turn of the person (FS-BRIEF-04).
pub const UNTRACED: RuleId = RuleId::new("brief/untraced-turns");
/// Two entries of one ID, an ID of another section, or a withdrawn ID in use (FS-BRIEF-05).
pub const IDS: RuleId = RuleId::new("brief/ids");
/// An `about` names no statement.
pub const ABOUT: RuleId = RuleId::new("brief/about");
/// A topic outside its list.
pub const TOPIC: RuleId = RuleId::new("brief/topic");
/// A `port` entry with no owner, or an owner on another entry (FS-BRIEF-06).
pub const OWNER: RuleId = RuleId::new("brief/owner");
/// A delivery entry that does not name every target, a second one, or forms elsewhere (FS-BRIEF-06).
pub const DELIVERY: RuleId = RuleId::new("brief/delivery");
/// A readied architecture leaves a topic with neither an entry nor an open question (FS-BRIEF-06).
pub const TOPIC_MISSING: RuleId = RuleId::new("brief/topic-missing");

/// What the checks need from the project.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// The project's targets, for `brief/delivery`; `None` skips the target check.
    pub targets: Option<BTreeSet<String>>,
}

/// The checks of a link alone: turns consecutive from `from` (`link/numbering`), and each turn's
/// kind one its writer may write (`link/kind`).
#[must_use]
pub fn link(link: &Link) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut expected = link.from;
    for (i, turn) in link.turns.iter().enumerate() {
        if turn.n != expected {
            out.push(
                Diagnostic::error(LINK_NUMBERING)
                    .pointer(format!("/turns/{i}/n"))
                    .with("turn", turn.n.to_string())
                    .with("expected", expected.to_string()),
            );
        }
        expected = turn.n.saturating_add(1);
        if !turn.by.may_write(turn.kind()) {
            out.push(
                Diagnostic::error(LINK_KIND)
                    .pointer(format!("/turns/{i}/kind"))
                    .with("turn", turn.n.to_string()),
            );
        }
    }
    out
}

/// The turns of the chain the brief was written from: of each chain item's link, turns `from…last`.
#[must_use]
pub fn chain_turns<'a>(brief: &Brief, links: &'a [Link]) -> BTreeMap<u32, &'a Turn> {
    let mut out = BTreeMap::new();
    for item in &brief.chain {
        if let Some(link) = links.iter().find(|l| l.id == item.link) {
            for turn in link.turns.iter().filter(|t| t.n <= item.last) {
                out.insert(turn.n, turn);
            }
        }
    }
    out
}

/// The JSON Pointer of each numbered entry of the brief.
#[must_use]
pub fn pointers(brief: &Brief) -> Vec<(EntryId, String)> {
    let mut out = Vec::new();
    let mut push = |section: Section, ids: Vec<EntryId>| {
        for (i, id) in ids.into_iter().enumerate() {
            out.push((id, format!("/{}/{i}", section.key())));
        }
    };
    push(
        Section::Results,
        brief.results.iter().map(|e| e.id).collect(),
    );
    push(
        Section::Guardrails,
        brief.guardrails.iter().map(|e| e.id).collect(),
    );
    push(
        Section::OutOfScope,
        brief.out_of_scope.iter().map(|e| e.id).collect(),
    );
    push(
        Section::NonFunctional,
        brief.non_functional.iter().map(|e| e.id).collect(),
    );
    push(
        Section::Architecture,
        brief.architecture.iter().map(|e| e.id).collect(),
    );
    push(
        Section::OpenQuestions,
        brief.open_questions.iter().map(|e| e.id).collect(),
    );
    out
}

/// Every check of FS-BRIEF-08 on a brief but `schema/…`, `brief/id` and `record/not-canonical`,
/// which need its text. `links` are the chain's links that read, and `missing` the indexes of the
/// chain items whose link file is absent. Diagnostics about the brief carry a pointer and no file;
/// those about a link carry the link's path.
#[must_use]
pub fn brief(
    brief: &Brief,
    links: &[Link],
    missing: &[usize],
    context: &Context,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    chain(brief, links, missing, &mut out);
    let turns = chain_turns(brief, links);
    let unknown = unread(brief, links);
    traces(brief, &turns, &unknown, &mut out);
    ids(brief, &mut out);
    about(brief, &mut out);
    architecture(brief, links, context, &mut out);
    out
}

fn chain(brief: &Brief, links: &[Link], missing: &[usize], out: &mut Vec<Diagnostic>) {
    let mut previous_last = 0;
    for (i, item) in brief.chain.iter().enumerate() {
        let at = format!("/chain/{i}");
        let expected = u32::try_from(i + 1).unwrap_or(u32::MAX);
        if item.link.brief != brief.id || item.link.n != expected {
            out.push(
                Diagnostic::error(LINK_NUMBERING)
                    .pointer(format!("{at}/link"))
                    .with("link", item.link.to_string())
                    .with("expected", format!("{}.{expected}", brief.id)),
            );
        }
        if missing.contains(&i) {
            out.push(
                Diagnostic::error(LINK_MISSING)
                    .pointer(at)
                    .with("link", item.link.to_string()),
            );
            continue;
        }
        let Some(link) = links.iter().find(|l| l.id == item.link) else {
            continue;
        };
        if link.from != previous_last + 1 {
            out.push(
                Diagnostic::error(LINK_NUMBERING)
                    .at(link_path(&link.id, link.kind), None)
                    .pointer("/from")
                    .with("from", link.from.to_string())
                    .with("expected", (previous_last + 1).to_string()),
            );
        }
        previous_last = link.last();
        let same = item.last <= link.last() && link.hash_through(item.last).ok() == Some(item.hash);
        if !same {
            out.push(
                Diagnostic::error(LINK_CHANGED)
                    .pointer(format!("{at}/hash"))
                    .with("link", item.link.to_string()),
            );
        }
    }
}

/// The turn numbers of chain items whose link did not read: nothing is said about citations of
/// them, since the link's own diagnostic already stops the brief.
fn unread(brief: &Brief, links: &[Link]) -> Vec<std::ops::RangeInclusive<u32>> {
    let mut out = Vec::new();
    let mut previous = 0;
    for item in &brief.chain {
        if !links.iter().any(|l| l.id == item.link) {
            out.push(previous + 1..=item.last);
        }
        previous = item.last;
    }
    out
}

fn traces(
    brief: &Brief,
    turns: &BTreeMap<u32, &Turn>,
    unknown: &[std::ops::RangeInclusive<u32>],
    out: &mut Vec<Diagnostic>,
) {
    let unread = |n: &u32| unknown.iter().any(|r| r.contains(n));
    let mut cite = |pointer: String, entry: String, cited: &[u32]| {
        if cited.iter().any(unread) {
            return;
        }
        for n in cited {
            if !turns.contains_key(n) {
                out.push(
                    Diagnostic::error(TURN)
                        .pointer(pointer.clone())
                        .with("entry", entry.clone())
                        .with("turn", n.to_string()),
                );
            }
        }
        let traced = cited
            .iter()
            .any(|n| turns.get(n).is_some_and(|t| t.is_citable_person_turn()));
        if !traced {
            out.push(
                Diagnostic::error(UNTRACED)
                    .pointer(pointer)
                    .with("entry", entry),
            );
        }
    };
    for (i, term) in brief.domain.terms.iter().enumerate() {
        cite(format!("/domain/terms/{i}"), term.term.clone(), &term.turns);
    }
    let pointers = pointers(brief);
    for (entry, (id, pointer)) in brief.entries().iter().zip(pointers) {
        cite(pointer, id.to_string(), entry.turns());
    }
    for (i, w) in brief.withdrawn.iter().enumerate() {
        for n in &w.turns {
            if !turns.contains_key(n) && !unread(n) {
                out.push(
                    Diagnostic::error(TURN)
                        .pointer(format!("/withdrawn/{i}"))
                        .with("entry", w.id.to_string())
                        .with("turn", n.to_string()),
                );
            }
        }
    }
}

fn ids(brief: &Brief, out: &mut Vec<Diagnostic>) {
    let withdrawn: BTreeSet<EntryId> = brief.withdrawn.iter().map(|w| w.id).collect();
    let mut seen = BTreeSet::new();
    for (id, pointer) in pointers(brief) {
        let section = Section::ALL
            .into_iter()
            .find(|s| pointer.starts_with(&format!("/{}/", s.key())));
        let reason = if section != Some(id.section) {
            Some("section")
        } else if !seen.insert(id) {
            Some("duplicate")
        } else if withdrawn.contains(&id) {
            Some("withdrawn")
        } else {
            None
        };
        if let Some(reason) = reason {
            out.push(
                Diagnostic::error(IDS)
                    .pointer(format!("{pointer}/id"))
                    .with("entry", id.to_string())
                    .with("reason", reason),
            );
        }
    }
    let mut terms = BTreeSet::new();
    for (i, term) in brief.domain.terms.iter().enumerate() {
        if !terms.insert(term.term.as_str()) {
            out.push(
                Diagnostic::error(IDS)
                    .pointer(format!("/domain/terms/{i}/term"))
                    .with("entry", term.term.clone())
                    .with("reason", "duplicate"),
            );
        }
    }
    let mut gone = BTreeSet::new();
    for (i, w) in brief.withdrawn.iter().enumerate() {
        if !gone.insert(w.id) {
            out.push(
                Diagnostic::error(IDS)
                    .pointer(format!("/withdrawn/{i}/id"))
                    .with("entry", w.id.to_string())
                    .with("reason", "duplicate"),
            );
        }
    }
}

fn about(brief: &Brief, out: &mut Vec<Diagnostic>) {
    let statements: BTreeSet<EntryId> = brief.statement_ids().into_iter().collect();
    for (i, q) in brief.open_questions.iter().enumerate() {
        for (j, id) in q.about.iter().enumerate() {
            if !statements.contains(id) {
                out.push(
                    Diagnostic::error(ABOUT)
                        .pointer(format!("/openQuestions/{i}/about/{j}"))
                        .with("entry", q.id.to_string())
                        .with("about", id.to_string()),
                );
            }
        }
    }
}

fn architecture(brief: &Brief, links: &[Link], context: &Context, out: &mut Vec<Diagnostic>) {
    let mut deliveries = 0;
    for (i, entry) in brief.architecture.iter().enumerate() {
        let at = format!("/architecture/{i}");
        let id = entry.id.to_string();
        if entry.topic.phase() != Phase::Architecture {
            out.push(
                Diagnostic::error(TOPIC)
                    .pointer(format!("{at}/topic"))
                    .with("entry", id.clone())
                    .with("topic", entry.topic.name()),
            );
        }
        if (entry.topic == Topic::Port) != entry.owner.is_some() {
            out.push(
                Diagnostic::error(OWNER)
                    .pointer(at.clone())
                    .with("entry", id.clone()),
            );
        }
        if entry.topic == Topic::Delivery {
            deliveries += 1;
            if deliveries > 1 {
                out.push(
                    Diagnostic::error(DELIVERY)
                        .pointer(at.clone())
                        .with("entry", id.clone())
                        .with("reason", "second"),
                );
            }
            if let Some(targets) = &context.targets {
                for target in targets.iter().filter(|t| !entry.forms.contains_key(*t)) {
                    out.push(
                        Diagnostic::error(DELIVERY)
                            .pointer(format!("{at}/forms"))
                            .with("entry", id.clone())
                            .with("target", target.clone()),
                    );
                }
                for target in entry.forms.keys().filter(|t| !targets.contains(*t)) {
                    out.push(
                        Diagnostic::error(DELIVERY)
                            .pointer(format!("{at}/forms/{target}"))
                            .with("entry", id.clone())
                            .with("target", target.clone())
                            .with("reason", "not a target"),
                    );
                }
            }
        } else if !entry.forms.is_empty() {
            out.push(
                Diagnostic::error(DELIVERY)
                    .pointer(format!("{at}/forms"))
                    .with("entry", id)
                    .with("reason", "not a delivery entry"),
            );
        }
    }
    // Whether a link is ready is read from its ready turn, never stored in the brief: marking it
    // there would change the very hash the ready confirms.
    let ready_architecture = links.iter().any(|l| {
        l.kind == LinkKind::Architecture
            && l.turns.iter().any(|t| matches!(t.body, TurnBody::Ready(_)))
    });
    if ready_architecture {
        for topic in Phase::Architecture.required() {
            let settled = brief.architecture.iter().any(|a| a.topic == topic)
                || brief.open_questions.iter().any(|q| q.topic == Some(topic));
            if !settled {
                out.push(
                    Diagnostic::error(TOPIC_MISSING)
                        .pointer("/architecture")
                        .with("topic", topic.name()),
                );
            }
        }
    }
}
