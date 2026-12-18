//! The clarification of the IR phase (FS-WRITE-03…11): the pre-flight call and its asks, the
//! clarify link the flow waits on, the merge of its answers, the harmonise pass after every
//! merge, and the confirmation carried along verified clarify links.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use sherpa_base::{Diagnostic, Hash, RecordId};
use sherpa_brief::model::{By, Format, LinkKind, LinkRecord};
use sherpa_brief::{Brief, EntryId, Link, LinkId, TurnBody};
use sherpa_model::{Block, Context, Message, Role, Speaker};

use super::ask::{self, Ask, Filtered};
use super::{PHASE, context, current_brief, unconfirmed};
use crate::flow::{self, Carried, FlowRecord, Subject};
use crate::gate::g1::{G1, HarmoniseInputs};
use crate::gate::packet::packets_dir;
use crate::gate::records;
use crate::interview::view::View;
use crate::interview::{Env, InterviewError, ask_about, prompt, review};

/// The answer a person gives when they do not know (05 FS-BRIEF-14).
pub const DONT_KNOW: &str = "I don't know.";

/// The questions of a clarify link still waiting for an answer, in order: each developer answer
/// answers the earliest question before it that has none (FS-WRITE-06).
#[must_use]
pub fn unanswered(link: &Link) -> Vec<u32> {
    let mut open = std::collections::VecDeque::new();
    for t in &link.turns {
        match &t.body {
            TurnBody::Question(_) => open.push_back(t.n),
            TurnBody::Answer(_) if t.by == By::Developer => {
                open.pop_front();
            }
            _ => {}
        }
    }
    open.into_iter().collect()
}

/// The pairs (question turn, answer turn) of a clarify link, in order.
#[must_use]
pub fn answered_pairs(link: &Link) -> Vec<(u32, u32)> {
    let mut open = std::collections::VecDeque::new();
    let mut out = Vec::new();
    for t in &link.turns {
        match &t.body {
            TurnBody::Question(_) => open.push_back(t.n),
            TurnBody::Answer(_) if t.by == By::Developer => {
                if let Some(q) = open.pop_front() {
                    out.push((q, t.n));
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether the brief's chain covers every answer of `link` (FS-WRITE-07).
#[must_use]
pub fn merged(brief: &Brief, link: &Link) -> bool {
    let through = review::through(link);
    brief
        .chain
        .iter()
        .any(|c| c.link == link.id && c.last >= through)
}

/// The brief the flow readied: the one its confirmation's packet shows.
///
/// # Errors
///
/// [`InterviewError::Record`] when the packet does not read.
pub fn readied(
    root: &std::path::Path,
    record: &FlowRecord,
) -> Result<Option<Brief>, InterviewError> {
    let Some(confirmed) = &record.confirmed else {
        return Ok(None);
    };
    let path = format!(
        "{}/{}.json",
        packets_dir(&record.id),
        confirmed.packet.short(64)
    );
    let unreadable = |reason: String| {
        InterviewError::Record(Box::new(
            Diagnostic::error(sherpa_brief::load::UNREADABLE)
                .at(path.clone(), None)
                .with("reason", reason),
        ))
    };
    let text = std::fs::read_to_string(root.join(&path)).map_err(|e| unreadable(e.to_string()))?;
    let value: Value = serde_json::from_str(&text).map_err(|e| unreadable(e.to_string()))?;
    let brief = value
        .get("brief")
        .cloned()
        .ok_or_else(|| unreadable("no brief".into()))?;
    serde_json::from_value(brief)
        .map(Some)
        .map_err(|e| unreadable(e.to_string()))
}

/// The hashes the flow's confirmation covers (FS-WRITE-09): the hash readied, then the `to` of
/// every carried item whose `from` is covered and which is verified against the brief as it is.
#[must_use]
pub fn confirmed_hashes(
    root: &std::path::Path,
    record: &FlowRecord,
    brief: &Brief,
) -> BTreeSet<Hash> {
    let mut out = BTreeSet::new();
    if !record.has_links() {
        // A flow on frozen files has no link of its own: the brief counts as confirmed at the
        // hashes a done flow with links confirmed it (08 FS-FLOW-18, FS-FLOW-26).
        for done in crate::flow::all(root) {
            if done.state == crate::flow::State::Done
                && done.has_links()
                && done.brief == record.brief
            {
                out.extend(confirmed_hashes(root, &done, brief));
            }
        }
        return out;
    }
    let Some(confirmed) = &record.confirmed else {
        return out;
    };
    out.insert(confirmed.brief);
    if confirmed.carried.is_empty() {
        return out;
    }
    // Every entry that differs from the brief readied must be named by a carried item: an
    // entry changed outside a clarify link breaks the chain (FS-WRITE-09).
    let named: BTreeSet<String> = confirmed
        .carried
        .iter()
        .flat_map(|c| c.changed.iter().map(ToString::to_string))
        .collect();
    let Ok(Some(start)) = readied(root, record) else {
        return out;
    };
    if !changed_since(&start, brief).is_subset(&named) {
        return out;
    }
    for c in &confirmed.carried {
        if out.contains(&c.from) && verified(root, record, brief, c) {
            out.insert(c.to);
        }
    }
    out
}

/// The entries that differ between `from` and `to`: added, changed or withdrawn.
fn changed_since(from: &Brief, to: &Brief) -> BTreeSet<String> {
    sherpa_brief::diff::diff(from, to, &sherpa_brief::diff::Frozen::default())
        .into_iter()
        .filter(|d| d.state != sherpa_brief::diff::State::Unchanged)
        .map(|d| d.id)
        .collect()
}

/// Whether the brief's current hash is confirmed in the flow (FS-WRITE-01, FS-WRITE-09).
///
/// # Errors
///
/// [`InterviewError::Canonical`] when the brief has no canonical form.
pub fn is_confirmed(
    root: &std::path::Path,
    record: &FlowRecord,
    brief: &Brief,
) -> Result<bool, InterviewError> {
    Ok(confirmed_hashes(root, record, brief).contains(&brief.hash()?))
}

/// Whether a carried item is verified (FS-WRITE-09): its link is a clarify link of the flow in the
/// brief's chain; every entry it names cites a turn of that link; G1's harmonise verdict for its
/// `to` is clean. Committed records only.
fn verified(root: &std::path::Path, record: &FlowRecord, brief: &Brief, c: &Carried) -> bool {
    let Some(item) = brief.chain.iter().find(|i| i.link == c.link) else {
        return false;
    };
    let Ok(files) = sherpa_brief::load::link_files(root, &brief.id) else {
        return false;
    };
    let Some(kind) = files.get(&c.link) else {
        return false;
    };
    if *kind != LinkKind::Clarify {
        return false;
    }
    let path = sherpa_brief::write::link_path(&c.link, *kind);
    let Some(link) = std::fs::read_to_string(root.join(&path))
        .ok()
        .and_then(|t| sherpa_brief::load::read_link(&t, &path).value)
    else {
        return false;
    };
    if link.flow != record.id {
        return false;
    }
    let turns = link.from..=item.last;
    let cites = c.changed.iter().all(|id| {
        brief
            .entry(*id)
            .is_some_and(|e| e.turns().iter().any(|t| turns.contains(t)))
            || brief.withdrawn.iter().any(|w| w.id == *id)
    });
    cites && records::harmonise_clean(root, &brief.id, &c.to)
}

/// Refuses a writing step on a brief hash the flow did not confirm (FS-WRITE-01).
///
/// # Errors
///
/// `write/brief-unconfirmed` (exit 5).
pub fn require_confirmed(env: &Env<'_>, record: &FlowRecord) -> Result<Brief, InterviewError> {
    let brief = current_brief(env, record)?;
    if is_confirmed(env.root, record, &brief)? {
        Ok(brief)
    } else {
        Err(unconfirmed(&brief))
    }
}

/// The flow's clarify links.
fn clarify_links(view: &View) -> Vec<&Link> {
    view.flow_links()
        .filter(|l| l.kind == LinkKind::Clarify)
        .collect()
}

/// What the pre-flight call gave on a brief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preflight {
    /// An answer passed the filter: the asks kept and dropped, with the label of the call.
    Asks {
        /// The label of the call whose answer passed.
        label: String,
        /// The asks kept and dropped.
        filtered: Filtered,
    },
    /// Every attempt up to the bound was refused, for these reasons.
    Bound {
        /// The bound.
        bound: u32,
        /// The last reasons.
        reasons: Vec<String>,
    },
}

/// The pre-flight call (FS-WRITE-03) on `brief` and its program filter (FS-WRITE-05), with the
/// asks already answered in the flow, from attempt `start` to the bound `limits.writerAttempts`.
/// The flow's step and G0's clarify cases (12 FS-EVAL-08) both run it.
///
/// # Errors
///
/// A refused context, a stopped call, a brief with no canonical form.
pub fn preflight_call(
    env: &Env<'_>,
    brief: &Brief,
    answered: &[(BTreeSet<String>, BTreeSet<String>, String)],
    start: u32,
) -> Result<Preflight, InterviewError> {
    let hash = brief.hash()?;
    let base = format!("ir.write.clarify:{}:{}", brief.id, hash.short(8));
    let bound = env.settings.writer_attempts;
    let mut blocks = context::author_blocks(env.root, brief, &BTreeSet::new(), &BTreeSet::new())?;
    blocks.push(Block::Text {
        text: "Before any IR file is written: return the questions whose answers lead to different observable behaviour, or none.".into(),
    });
    context::refuse(&blocks)?;
    let mut reasons = Vec::new();
    for k in start..start + bound {
        let mut messages = blocks.clone();
        if !reasons.is_empty() {
            messages.push(Block::Text {
                text: prompt::reasons_text(&reasons),
            });
        }
        let label = if k == 1 {
            base.clone()
        } else {
            format!("{base}:{k}")
        };
        let call = sherpa_model::Ask {
            label: prompt::label(&label)?,
            role: Role::IrWriter,
            system: system("ir-writer-clarify.md"),
            messages: vec![Message {
                speaker: Speaker::User,
                blocks: messages,
            }],
            tools: Vec::new(),
            schema: Some(ask::preflight_schema()),
        };
        let output = match env.runner.call(&call, &ir_context()) {
            Ok(a) => a.answer.output.unwrap_or(Value::Null),
            Err(stop) if stop.kind.is_attempt_failure() => {
                reasons = vec![stop.diagnostic.rule.to_string()];
                continue;
            }
            Err(stop) => return Err(stop.into()),
        };
        let asks: Vec<Ask> = match output
            .get("ask")
            .cloned()
            .map_or_else(|| Ok(Vec::new()), serde_json::from_value)
        {
            Ok(a) => a,
            Err(e) => {
                reasons = vec![e.to_string()];
                continue;
            }
        };
        match ask::filter(asks, brief, answered) {
            Ok(filtered) => return Ok(Preflight::Asks { label, filtered }),
            Err(found) => reasons = found.iter().map(prompt::reason).collect(),
        }
    }
    Ok(Preflight::Bound { bound, reasons })
}

/// The pre-flight call (FS-WRITE-03) on the brief's current hash, filtered (FS-WRITE-05): asks open
/// a clarify link (FS-WRITE-06); none lets writing start.
///
/// # Errors
///
/// `write/brief-unconfirmed`, a refused context, a stopped call, a write error.
pub fn preflight(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    super::check_may_clarify(&record, false)?;
    let brief = require_confirmed(env, &record)?;
    let hash = brief.hash()?;
    let view = View::load(env.root, &record)?;
    let step_name = format!("ir.write.clarify:{}", brief.id);
    let start =
        crate::interview::rounds_answered(&record, &step_name) * env.settings.writer_attempts + 1;
    let answered = ask::answered_asks(&clarify_links(&view));
    let called = preflight_call(env, &brief, &answered, start)?;
    // 08 FS-FLOW-16, 05 FS-BRIEF-38: the IR writer's first call is made; no amendment from now.
    if !record.ir_started {
        record.ir_started = true;
        crate::flow::write(env.root, &record)?;
    }
    match called {
        Preflight::Asks { label, filtered } => {
            open(env, &record, &view, &brief, hash, &label, &filtered)
        }
        Preflight::Bound { bound, reasons } => ask_about(
            env,
            &record,
            Subject::Ir(format!("{} pre-flight", brief.id)),
            &step_name,
            "writerAttempts",
            bound,
            &reasons,
        ),
    }
}

/// The system parts of an IR writer's prompt `name`: the prompt and the IR semantics.
pub(crate) fn system(name: &str) -> Vec<sherpa_model::SystemPart> {
    let mut parts = prompt::system(name);
    parts.extend(prompt::system("ir-semantics.md").into_iter().take(1));
    parts
}

/// The call context of the IR phase.
pub(crate) fn ir_context() -> Context {
    Context {
        gate: None,
        phase: Some(PHASE.into()),
        cold: false,
    }
}

/// Logs the dropped asks; opens a clarify link with the kept ones, or records that writing may
/// start on `hash` when none is kept.
fn open(
    env: &Env<'_>,
    record: &FlowRecord,
    view: &View,
    brief: &Brief,
    hash: Hash,
    label: &str,
    filtered: &Filtered,
) -> Result<(), InterviewError> {
    for d in &filtered.dropped {
        let mut fields = Map::new();
        fields.insert("label".into(), json!(label));
        fields.insert("ask".into(), ask::describe(&d.ask));
        fields.insert("repeats".into(), json!(d.repeats));
        env.runner.log().append("ask-dropped", fields)?;
    }
    if filtered.kept.is_empty() {
        let mut record = env.record(&record.id)?;
        if !record.writing.cleared.contains(&hash) {
            record.writing.cleared.push(hash);
        }
        flow::write(env.root, &record)?;
        return Ok(());
    }
    open_link(env, record, view, brief, &filtered.kept, By::IrWriter)?;
    Ok(())
}

/// Appends `asks` to the flow's open clarify link, or opens the next link of the chain with them
/// (FS-WRITE-06, FS-WRITE-10). Returns the link.
///
/// # Errors
///
/// A write error.
pub fn open_link(
    env: &Env<'_>,
    record: &FlowRecord,
    view: &View,
    brief: &Brief,
    asks: &[Ask],
    by: By,
) -> Result<LinkId, InterviewError> {
    let reuse = clarify_links(view)
        .last()
        .filter(|l| !merged(brief, l) || !unanswered(l).is_empty())
        .filter(|l| view.links.last().is_some_and(|last| last.id == l.id))
        .map(|l| (*l).clone());
    let mut link = reuse.unwrap_or_else(|| {
        let last = view.links.last();
        let n = last.map_or(1, |l| l.id.n + 1);
        let from = last.map_or(1, |l| l.last() + 1);
        Link {
            sherpa: Format::V1,
            record: LinkRecord::Marker,
            id: LinkId::new(&brief.id, n),
            brief: brief.id.clone(),
            kind: LinkKind::Clarify,
            flow: record.id,
            from,
            turns: Vec::new(),
        }
    });
    for a in asks {
        let n = if link.turns.is_empty() {
            link.from
        } else {
            link.last() + 1
        };
        link.turns.push(a.to_turn(n, by));
    }
    sherpa_brief::write::write_link(env.root, &link)?;
    env.fail("clarify.link")?;
    Ok(link.id)
}

/// The merge of the clarify link's answers (FS-WRITE-07), by the delta writer and the merge
/// program; an answer "I don't know." changes no entry its question names and becomes an open
/// question citing the ask and the answer.
///
/// # Errors
///
/// A stopped call, a record that does not read, a write error. Reaching the writer's bound is not
/// an error: the flow then waits on a question to a person.
pub fn merge(env: &Env<'_>, id: &RecordId, link_id: &LinkId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let view = View::load(env.root, &record)?;
    let Some(link) = view.links.iter().find(|l| &l.id == link_id).cloned() else {
        return Ok(());
    };
    let brief = current_brief(env, &record)?;
    if merged(&brief, &link) {
        return Ok(());
    }
    let unknown = unknown_answers(&link);
    let check = |before: &Brief, after: &Brief| unknown_kept(before, after, &unknown);
    let n = review::through(&link);
    let Some(next) = review::write_brief(env, &view, &link, Some(&brief), n, false, Some(&check))?
    else {
        return Ok(());
    };
    sherpa_brief::write::write_brief(env.root, &next)?;
    env.fail("clarify.merge")?;
    Ok(())
}

/// The questions answered "I don't know.": (question turn, answer turn, entries it names).
fn unknown_answers(link: &Link) -> Vec<(u32, u32, Vec<EntryId>)> {
    answered_pairs(link)
        .into_iter()
        .filter(|(_, a)| link.turn(*a).is_some_and(|t| t.text().trim() == DONT_KNOW))
        .map(|(q, a)| {
            let about = link
                .turn(q)
                .map_or_else(Vec::new, sherpa_brief::Turn::about_entries);
            (q, a, about)
        })
        .collect()
}

/// FS-WRITE-07: an unknown answer changes no entry its question names, and an open question
/// cites both the ask and the answer.
fn unknown_kept(
    before: &Brief,
    after: &Brief,
    unknown: &[(u32, u32, Vec<EntryId>)],
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (q, a, about) in unknown {
        for id in about {
            let was = before.entry(*id).map(|e| e.to_json());
            let is = after.entry(*id).map(|e| e.to_json());
            if was != is {
                out.push(
                    Diagnostic::error(sherpa_base::RuleId::new("merge/unknown-changed"))
                        .with("entry", id.to_string())
                        .with("turn", a.to_string()),
                );
            }
        }
        let cited = after
            .open_questions
            .iter()
            .any(|o| o.turns.contains(q) && o.turns.contains(a));
        if !cited {
            out.push(
                Diagnostic::error(sherpa_base::RuleId::new("merge/unknown-not-open"))
                    .with("question", q.to_string())
                    .with("answer", a.to_string()),
            );
        }
    }
    out
}

/// The harmonise pass after a merge (FS-WRITE-08): G1 in harmonise mode on the whole brief, its
/// findings appended to the link as questions; a clean pass carries the confirmation (FS-WRITE-09).
///
/// # Errors
///
/// G1's errors (an independence refusal included), a record that does not read, a write error.
pub fn harmonise(env: &Env<'_>, id: &RecordId, link_id: &LinkId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let readied = readied(env.root, &record)?;
    let brief = current_brief(env, &record)?;
    if let Some(start) = &readied {
        // A brief changed outside the flow's clarify links is not the confirmed brief carried
        // along: harmonise refuses it before any call (FS-WRITE-01, FS-WRITE-09).
        let view = View::load(env.root, &record)?;
        let links = clarify_links(&view);
        let cites_a_link = |id: &str| {
            let Ok(id) = id.parse::<EntryId>() else {
                return false;
            };
            brief.entry(id).map_or_else(
                || {
                    brief
                        .withdrawn
                        .iter()
                        .any(|w| w.id == id && links.iter().any(|l| l.id == w.link))
                },
                |e| {
                    e.turns()
                        .iter()
                        .any(|t| links.iter().any(|l| (l.from..=l.last()).contains(t)))
                },
            )
        };
        if !changed_since(start, &brief)
            .iter()
            .all(|id| cites_a_link(id))
        {
            return Err(unconfirmed(&brief));
        }
    }
    let snapshot = sherpa_ir::project::Snapshot::read(env.root)?;
    let reached = (!snapshot.working.is_empty()).then(|| reached(&snapshot, &brief));
    let mut keep: BTreeSet<Hash> = BTreeSet::new();
    if let Some(c) = &record.confirmed {
        keep.insert(c.brief);
        keep.extend(c.carried.iter().map(|c| c.to));
    }
    let g1 = G1 {
        root: env.root,
        runner: env.runner,
        ids: env.ids,
        context: env.context,
        keep,
    };
    let outcome = g1.harmonise(
        &brief.id,
        link_id,
        &HarmoniseInputs {
            from: readied.as_ref(),
            reached: reached.as_ref(),
        },
    )?;
    env.fail("clarify.harmonise")?;
    if outcome.clean {
        carry(env, id)?;
    }
    Ok(())
}

/// The entries a draft element reaches (02 FS-IR-85).
fn reached(snapshot: &sherpa_ir::project::Snapshot, brief: &Brief) -> BTreeSet<EntryId> {
    let ids: BTreeSet<String> = brief.entries().iter().map(|e| e.id().to_string()).collect();
    sherpa_ir::trace::matrix(snapshot, &ids)
        .entries
        .iter()
        .filter(|(_, elements)| !elements.is_empty())
        .filter_map(|(id, _)| id.parse().ok())
        .collect()
}

/// Writes the carried item a clean harmonise pass gives, when the flow record lacks it
/// (FS-WRITE-09): after the brief, so a stop between the two is repaired here.
///
/// # Errors
///
/// A record that does not read, a write error.
pub fn carry(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let Some(confirmed) = record.confirmed.clone() else {
        return Ok(());
    };
    let view = View::load(env.root, &record)?;
    let Some(link) = clarify_links(&view).last().map(|l| (*l).clone()) else {
        return Ok(());
    };
    let Ok(brief) = current_brief(env, &record) else {
        return Ok(());
    };
    let hash = brief.hash()?;
    let covered = confirmed_hashes(env.root, &record, &brief);
    if covered.contains(&hash) || !merged(&brief, &link) || !unanswered(&link).is_empty() {
        return Ok(());
    }
    if !records::harmonise_clean(env.root, &brief.id, &hash) {
        return Ok(());
    }
    let from = confirmed
        .carried
        .iter()
        .rev()
        .map(|c| c.to)
        .find(|h| covered.contains(h))
        .unwrap_or(confirmed.brief);
    // The entries this link changed: those that differ from the brief readied and that no
    // earlier carried item names.
    let Some(start) = readied(env.root, &record)? else {
        return Ok(());
    };
    let earlier: BTreeSet<String> = confirmed
        .carried
        .iter()
        .flat_map(|c| c.changed.iter().map(ToString::to_string))
        .collect();
    let mut changed: Vec<EntryId> = changed_since(&start, &brief)
        .into_iter()
        .filter(|id| !earlier.contains(id))
        .filter_map(|id| id.parse().ok())
        .collect();
    changed.sort();
    let item = Carried {
        from,
        to: hash,
        link: link.id.clone(),
        changed,
    };
    if !verified(env.root, &record, &brief, &item) {
        return Ok(());
    }
    if let Some(c) = record.confirmed.as_mut() {
        c.carried.push(item);
    }
    flow::write(env.root, &record)?;
    Ok(())
}
