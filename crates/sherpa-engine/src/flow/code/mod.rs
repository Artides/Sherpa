//! The code flow (FS-FLOW-38…52): a person's edit of one target's generated code taken back into
//! the specification, or kept on its platform.
//!
//! The start keeps the diff with the flow, finds the touched units from the target's lock and the
//! feature they belong to, and holds the person's bytes as they are on disk (FS-FLOW-38,
//! FS-FLOW-39). Then the route is tried rung by rung, each recorded (FS-FLOW-40): the token rung
//! ([`token`]); the diff reader's questions and the person's intent ([`read`]); the checks on the
//! person's code ([`check`]); the cross-platform proposal ([`cross`]); a backport's rounds, whose
//! scenarios must tell the intent apart from the last frozen version ([`backport`]). What becomes
//! of each of the person's files, and the person units adopted under the green light, are in
//! [`keep`]. When the flow cannot go on by itself it stages an exception packet ([`exception`]).
//!
//! The record holds what a step found (a read, a check, a cross-platform reading) with the hash
//! of what it read, so that a step runs again exactly when what it read changed; the route and
//! the fates are computed from the record and the person's answers, never stored twice.

pub mod backport;
pub mod check;
pub mod cross;
pub mod exception;
pub mod keep;
pub mod read;
pub mod token;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, Hashed, RecordId, RecordKind, RuleId};
use sherpa_ir::project::Snapshot;

use super::spec::{empty, verify_status, wait};
use super::start::{Request, held_by, holder, open_record};
use super::{Choice, Entry, FlowRecord, Params, Question, Source, Subject};
use crate::interview::acts::Acted;
use crate::interview::status::{Act, Next, Phase, Status};
use crate::interview::{Env, InterviewError, NOT_WAITING, Settings};

/// A diff path outside the target's root, or naming no generated file (FS-FLOW-04, exit 5).
pub const PATHS: RuleId = RuleId::new("diff/paths");
/// A diff touching no unit of the lock, or only test units (FS-FLOW-38, exit 5).
pub const NO_UNIT: RuleId = RuleId::new("diff/no-unit");
/// An intent that repeats the reader's words (FS-FLOW-42, exit 5).
pub const COPIED: RuleId = RuleId::new("intent/copied");
/// A backport before the checks on the person's code passed (FS-FLOW-44, exit 5).
pub const UNCHECKED: RuleId = RuleId::new("backport/unchecked");
/// A path that is not a person unit of the target, for a flow with entry `unit` (exit 5).
pub const NOT_PERSON: RuleId = RuleId::new("flow/not-person-unit");

/// The answer that takes an edit as it is now (FS-FLOW-39).
pub const YES: &str = "yes";
/// The answer that waits until the edit is back (FS-FLOW-39).
pub const NO: &str = "no";

/// A code flow's own state (FS-FLOW-03).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeState {
    /// The target.
    pub target: String,
    /// The diff's files, by path in the target's tree, with the hash of the person's bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, Hash>,
    /// The IR files the touched model units belong to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub irs: Vec<String>,
    /// The touched units, by path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub units: BTreeMap<String, Touched>,
    /// The rungs tried, in order, each with its result (FS-FLOW-40).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rungs: Vec<RungTried>,
    /// The diff reader's reads made (FS-FLOW-42).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub reads: u32,
    /// The hash of the person's files the last read was made on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<Hash>,
    /// The reader's questions a program refused, with the reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<read::RefusedQuestion>,
    /// The scenarios a backport's writer proposed and a program dropped (FS-FLOW-43).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<backport::Dropped>,
    /// Why the flow cannot go on by itself, once it could not (FS-FLOW-48).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exception: Option<exception::Exception>,
    /// The checks on the person's code, in order (FS-FLOW-44).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<check::CheckRun>,
    /// The cross-platform reading, once made (FS-FLOW-46).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cross: Option<cross::CrossRead>,
    /// The divergence groups asked, in order (FS-FLOW-45).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<check::Group>,
    /// The asset values the token rung named (FS-FLOW-41).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<token::TokenChange>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if signature"
)]
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A touched unit (FS-FLOW-38).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Touched {
    /// The unit's ID.
    pub unit: String,
    /// `template`, `data` or `model`.
    pub writer: String,
    /// The IR it is made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ir: Option<String>,
}

/// One rung tried (FS-FLOW-40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RungTried {
    /// `token`, `neutral` or `backport`.
    pub rung: String,
    /// Whether it holds.
    pub held: bool,
    /// Why, in words.
    pub reason: String,
}

/// The route of a code flow (FS-FLOW-40).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Route {
    /// A change of a design-token asset's values (FS-FLOW-41).
    Token,
    /// No change of behaviour (FS-FLOW-46).
    Neutral,
    /// The intent taken back into the specification (FS-FLOW-42…45).
    Backport,
}

#[derive(Serialize)]
struct FilesInput<'a> {
    files: &'a BTreeMap<String, Hash>,
}

impl Hashed for FilesInput<'_> {
    const PURPOSE: &'static str = "code-flow-files/1";
}

/// The hash of the person's files as the record holds them.
///
/// # Errors
///
/// When it has no canonical form, which it never lacks.
pub fn files_hash(c: &CodeState) -> Result<Hash, InterviewError> {
    Ok(sherpa_base::hash_of(&FilesInput { files: &c.files })?)
}

/// The person's files whose bytes on disk are not the bytes the record holds, with their hash
/// now (a file gone has the hash of no bytes).
#[must_use]
pub fn changed(root: &Path, c: &CodeState) -> BTreeMap<String, Hash> {
    let tree = crate::generate::plan::target_root(root, &c.target);
    c.files
        .iter()
        .filter_map(|(p, h)| {
            let now = Hash::of_bytes(&std::fs::read(tree.join(p)).unwrap_or_default());
            (now != *h).then(|| (p.clone(), now))
        })
        .collect()
}

/// The feature a code flow works on: its one held IR file.
#[must_use]
pub fn feature(record: &FlowRecord) -> Option<String> {
    record
        .code
        .as_ref()
        .filter(|c| c.irs.len() == 1)
        .and_then(|c| c.irs.first().cloned())
}

pub(crate) fn is_draft(root: &Path, ir: &str) -> Result<bool, InterviewError> {
    let snapshot = Snapshot::read(root)?;
    Ok(snapshot
        .working
        .get(ir)
        .is_some_and(|e| e.ir.header().status == sherpa_ir::model::Status::Draft))
}

/// The answered questions of `source` and `step`, in the order asked.
pub(crate) fn answered<'r>(
    record: &'r FlowRecord,
    source: Source,
    step: &'r str,
) -> impl Iterator<Item = &'r Question> {
    record
        .questions
        .iter()
        .filter(move |q| q.by == source && q.step == step && q.answer.is_some())
}

/// The option the answer of `q` chose: the first word of the answer when it names one, else the
/// whole answer.
#[must_use]
pub fn chosen(q: &Question) -> Option<String> {
    let a = q.answer.as_ref()?;
    let text = a.text.trim();
    if let Some(o) = q.options.iter().find(|o| o.text == text) {
        return Some(o.text.clone());
    }
    let first = text
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_end_matches([':', ',', '.']);
    Some(
        q.options
            .iter()
            .find(|o| o.text == first)
            .map_or_else(|| text.to_owned(), |o| o.text.clone()),
    )
}

/// Asks one of the code flow's own questions; one with the same source, step and `about` that is
/// open or answered is not asked again. Returns whether it was asked now.
pub(crate) fn ask(env: &Env<'_>, id: &RecordId, q: Asking) -> Result<bool, InterviewError> {
    let mut record = env.record(id)?;
    if record
        .questions
        .iter()
        .any(|x| x.by == q.by && x.step == q.step && x.about == q.about)
    {
        return Ok(false);
    }
    let attempt = record.attempt_number();
    record.questions.push(Question {
        id: RecordId::draw(RecordKind::Question, env.ids),
        by: q.by,
        subject: q.subject,
        step: q.step.to_owned(),
        limit: String::new(),
        bound: 0,
        question: q.question,
        options: q
            .options
            .into_iter()
            .map(|(text, consequence)| Choice {
                text: text.to_owned(),
                consequence: Some(consequence.to_owned()),
            })
            .collect(),
        proposed: q.proposed.map(str::to_owned),
        about: q.about,
        attempt: Some(attempt),
        answer: None,
        asked: Some(env.clock.now()),
    });
    super::write(env.root, &record)?;
    Ok(true)
}

/// A question of the code flow, before it is asked.
pub(crate) struct Asking {
    /// Who asks.
    pub by: Source,
    /// What it is about.
    pub subject: Subject,
    /// Which of the source's questions it is.
    pub step: &'static str,
    /// The words.
    pub question: String,
    /// The options with their consequences.
    pub options: Vec<(&'static str, &'static str)>,
    /// The proposed option.
    pub proposed: Option<&'static str>,
    /// The IDs it is about.
    pub about: Vec<String>,
}

/// The paths a unified diff touches, relative to the target's root (FS-FLOW-38): with or without
/// the `a/` and `b/` prefixes, a path starting with `generated/<target>/` reduced to it.
#[must_use]
pub fn diff_paths(diff: &str, target: &str) -> Vec<String> {
    let root = format!("generated/{target}/");
    let mut out: Vec<String> = Vec::new();
    for line in diff.lines() {
        let Some(rest) = line
            .strip_prefix("--- ")
            .or_else(|| line.strip_prefix("+++ "))
        else {
            continue;
        };
        let path = rest.split('\t').next().unwrap_or_default().trim();
        if path == "/dev/null" {
            continue;
        }
        let path = path
            .strip_prefix("a/")
            .or_else(|| path.strip_prefix("b/"))
            .unwrap_or(path);
        let path = path.strip_prefix(&root).unwrap_or(path).to_owned();
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// The diff a code flow keeps, with its paths reduced to the target's root: what a model reads.
#[must_use]
pub fn diff_text(root: &Path, record: &FlowRecord) -> String {
    let dir = root.join(super::record_path(&record.id)).with_extension("");
    let text = std::fs::read_to_string(dir.join("diff.patch")).unwrap_or_default();
    let target = record.code.as_ref().map_or("", |c| c.target.as_str());
    let prefix = format!("generated/{target}/");
    text.lines()
        .map(|l| {
            if l.starts_with("--- ") || l.starts_with("+++ ") {
                l.replacen(&prefix, "", 1)
            } else {
                l.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn refused(rule: RuleId, key: &str, value: String) -> InterviewError {
    InterviewError::refused(Diagnostic::error(rule).with(key, value))
}

/// The paths a person's edit holds in open code flows of the project at `root` on `target`, other
/// than `except`: generation and the staging of another flow leave them as they are, `in-change`
/// (FS-FLOW-39).
#[must_use]
pub fn declared(root: &Path, target: &str, except: Option<&RecordId>) -> BTreeSet<String> {
    super::all(root)
        .into_iter()
        .filter(|f| {
            matches!(
                f.state,
                super::State::Open | super::State::Parked | super::State::Elsewhere
            ) && Some(&f.id) != except
        })
        .filter_map(|f| f.code)
        .filter(|c| c.target == target)
        .flat_map(|c| c.files.into_keys())
        .collect()
}

/// Starts a code flow (FS-FLOW-38, FS-FLOW-51): every check first, then the diff and the record.
///
/// # Errors
///
/// `flow/target` (exit 2); `diff/paths`, `diff/no-unit`, `flow/held`, `flow/not-person-unit`
/// (exit 5); a write error.
#[expect(
    clippy::too_many_lines,
    reason = "every check before the record, then the record and the diff"
)]
pub fn start(env: &Env<'_>, r: &Request, entry: Entry) -> Result<RecordId, InterviewError> {
    let target = r.target.clone().unwrap_or_default();
    if !env
        .context
        .targets
        .as_ref()
        .is_some_and(|t| t.contains(&target))
    {
        return Err(InterviewError::Usage(Box::new(
            Diagnostic::error(super::TARGET).with("target", target),
        )));
    }
    let diff = r.diff.clone().unwrap_or_default();
    let paths = if entry == Entry::Unit {
        vec![r.path.clone().unwrap_or_default()]
    } else {
        diff_paths(&diff, &target)
    };
    let Some(lock) =
        crate::generate::lock::read(env.root, &target).map_err(InterviewError::Record)?
    else {
        return Err(refused(PATHS, "target", target));
    };
    let tree = crate::generate::plan::target_root(env.root, &target);
    let tests: BTreeSet<String> =
        env.code
            .and_then(|c| c.packs.get(&target))
            .map_or_else(BTreeSet::new, |p| {
                p.manifest
                    .units
                    .iter()
                    .filter(|u| u.test)
                    .map(|u| u.id.clone())
                    .collect()
            });
    let mut files = BTreeMap::new();
    let mut units = BTreeMap::new();
    let mut irs: Vec<String> = Vec::new();
    for p in &paths {
        let outside = p.starts_with('/') || p.split('/').any(|s| s == "..");
        let Some(entry_) = lock.files.get(p).filter(|_| !outside) else {
            return Err(refused(PATHS, "path", p.clone()));
        };
        let decl = entry_.unit.split('/').nth(1).unwrap_or_default();
        if tests.contains(decl) {
            continue;
        }
        if entry == Entry::Unit && entry_.origin != crate::generate::lock::Origin::Person {
            return Err(refused(NOT_PERSON, "path", p.clone()));
        }
        let bytes = std::fs::read(tree.join(p)).unwrap_or_default();
        files.insert(p.clone(), Hash::of_bytes(&bytes));
        units.insert(
            p.clone(),
            Touched {
                unit: entry_.unit.clone(),
                writer: entry_.writer.clone(),
                ir: entry_.ir.clone(),
            },
        );
        if entry_.writer == "model"
            && let Some(ir) = &entry_.ir
            && !irs.contains(ir)
        {
            irs.push(ir.clone());
        }
    }
    if paths.is_empty() || files.is_empty() {
        return Err(refused(NO_UNIT, "target", target));
    }
    for ir in &irs {
        if let Some(h) = holder(env.root, ir) {
            return Err(held_by(ir, &h));
        }
    }
    let brief = irs
        .first()
        .and_then(|ir| super::start::brief_of(env.root, ir))
        .unwrap_or_default();
    let params = Params {
        target: Some(target.clone()),
        files: files.keys().cloned().collect(),
        ..Params::default()
    };
    let title = if entry == Entry::Unit {
        format!("Code people keep on {target}, which the new code would rewrite")
    } else {
        format!("A change of the generated code of {target}")
    };
    // FS-FLOW-61: the edit's own files, relative to the project, are the only uncommitted work a
    // worktree may start from.
    let own: Vec<String> = files
        .keys()
        .map(|p| format!("generated/{target}/{p}"))
        .collect();
    super::worktree::check(env, r, &target, &own)?;
    let mut record = open_record(env, entry, &title, &brief, params, r)?;
    // FS-FLOW-48: code of no feature, or of several, goes at once to the exception packet.
    let exception = (entry == Entry::Diff && irs.len() != 1).then(|| exception::Exception {
        reason: if irs.is_empty() {
            "The code you changed belongs to no feature of the specification, so the change cannot be taken back into it by itself.".to_owned()
        } else {
            format!(
                "The code you changed belongs to {} features of the specification ({}), so the change cannot be taken back into one of them by itself.",
                irs.len(),
                irs.join(", ")
            )
        },
        continued: false,
    });
    record.code = Some(CodeState {
        target,
        files,
        irs,
        units,
        exception,
        ..CodeState::default()
    });
    if let Some(folder) = r.worktree.as_deref() {
        let diff = (entry == Entry::Diff).then_some(diff.as_str());
        let record = super::worktree::open(env, record, folder, &own, diff)?;
        env.fail("start.record")?;
        return Ok(record.id);
    }
    if entry == Entry::Diff {
        let dir = env.root.join(super::record_path(&record.id));
        let dir = dir.with_extension("");
        sherpa_store::write_atomic(&dir.join("diff.patch"), diff.as_bytes())?;
    }
    super::write(env.root, &record)?;
    env.fail("start.record")?;
    Ok(record.id)
}

/// The status of a code flow (FS-FLOW-10: `diff` → (`backport` → `ir`) → `g2` →
/// `green-light`): a pure read.
///
/// # Errors
///
/// [`InterviewError`] when a record does not read.
pub fn status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
) -> Result<Status, InterviewError> {
    let mut st = empty(Phase::Diff);
    let Some(c) = &record.code else {
        return Ok(st);
    };
    if let Some(e) = &c.exception
        && !e.continued
    {
        let p = exception::packet(record);
        if p.staged(root) {
            let mut w = wait(
                vec![Act::DecideFlow],
                "The change cannot go on by itself: read the exception packet and decide: continue, park or close.",
            );
            w.packet = Some(p.hash()?);
            st.waiting = Some(w);
        } else {
            st.next = Some(Next::Exception);
        }
        return Ok(st);
    }
    if edit_waits(root, record, c, &mut st) {
        return Ok(st);
    }
    if record.entry == Entry::Unit {
        return unit_status(root, record, settings, st);
    }
    let continued = c.exception.as_ref().is_some_and(|e| e.continued);
    let feature = feature(record);
    let has_draft = match &feature {
        Some(ir) => is_draft(root, ir)?,
        None => false,
    };
    if !continued || has_draft {
        if !c.rungs.iter().any(|r| r.rung == "token") {
            st.next = Some(Next::Token);
            return Ok(st);
        }
        if route(record) == Some(Route::Token) {
            return token::status(root, record, settings, st);
        }
        if c.read != Some(files_hash(c)?) && !has_draft {
            st.next = Some(Next::Read);
            return Ok(st);
        }
        if record.intents.is_empty() {
            st.waiting = Some(wait(
                vec![Act::Intent],
                "Say in your own words what your change means for the app, or that it changes no behaviour.",
            ));
            return Ok(st);
        }
    }
    match route(record) {
        Some(Route::Backport) => backport_status(root, record, settings, st),
        _ => neutral_status(root, record, st),
    }
}

/// The route a code flow takes now (FS-FLOW-40): the token rung when it held; a backport when the
/// cross-platform proposal was accepted or the last intent is not neutral; else neutral.
#[must_use]
pub fn route(record: &FlowRecord) -> Option<Route> {
    let c = record.code.as_ref()?;
    if c.rungs.iter().any(|r| r.rung == "token" && r.held) {
        return Some(Route::Token);
    }
    if cross::accepted(record) {
        return Some(Route::Backport);
    }
    if c.exception.as_ref().is_some_and(|e| e.continued) && record.irs.is_empty() {
        return Some(Route::Neutral);
    }
    match record.intents.last() {
        Some(i) if !i.neutral => Some(Route::Backport),
        Some(_) => Some(Route::Neutral),
        None => None,
    }
}

/// FS-FLOW-39: an edit that changed since the flow started holds every step that reads it.
fn edit_waits(root: &Path, record: &FlowRecord, c: &CodeState, st: &mut Status) -> bool {
    let now = changed(root, c);
    if now.is_empty() {
        return false;
    }
    let about = edit_about(&now);
    match record
        .questions
        .iter()
        .rev()
        .find(|q| q.by == Source::Edit && q.about == about)
    {
        Some(q) if q.answer.is_some() && chosen(q).as_deref() == Some(NO) => {
            st.waiting = Some(wait(
                vec![Act::Unblock],
                "Your edit changed since the flow started and you chose not to take it as it is: put the files back as they were, then run the next step.",
            ));
        }
        Some(_) => return false,
        None => st.next = Some(Next::Edit),
    }
    true
}

pub(crate) fn edit_about(now: &BTreeMap<String, Hash>) -> Vec<String> {
    now.iter()
        .map(|(p, h)| format!("{p}@{}", h.short(12)))
        .collect()
}

fn neutral_status(
    root: &Path,
    record: &FlowRecord,
    mut st: Status,
) -> Result<Status, InterviewError> {
    let Some(c) = &record.code else {
        return Ok(st);
    };
    let continued = c.exception.as_ref().is_some_and(|e| e.continued);
    if !continued && feature(record).is_some() {
        // FS-FLOW-46: the checks find whether the frozen specification holds on the person's
        // code; when it does not, the change is not neutral.
        let on = check::key(root, record)?;
        match c.checks.last() {
            Some(r) if r.on == on => {
                if !r.passed {
                    st.waiting = Some(wait(
                        vec![Act::Intent],
                        "Your change alters what the specification's scenarios see, so it is not neutral: say in your own words what it should do.",
                    ));
                    return Ok(st);
                }
            }
            _ => {
                st.next = Some(Next::Check);
                return Ok(st);
            }
        }
    }
    if c.cross.as_ref().map(|x| x.on) != Some(files_hash(c)?) {
        st.next = Some(Next::CrossPlatform);
        return Ok(st);
    }
    if !keep::fates_settled(record) {
        st.next = Some(Next::Fates);
        st.phase = Phase::GreenLight;
        return Ok(st);
    }
    st.next = Some(Next::Stage);
    st.phase = Phase::GreenLight;
    Ok(st)
}

fn backport_status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
    mut st: Status,
) -> Result<Status, InterviewError> {
    let Some(ir) = feature(record) else {
        return Ok(st);
    };
    st.phase = Phase::Backport;
    // An accepted proposal not yet asked on the draft opens it again (a step stopped after the
    // bump takes it up, FS-FLOW-64).
    if is_draft(root, &ir)?
        && cross::accepted(record)
        && !backport::proposal_upheld(root, record, &ir)?
    {
        st.next = Some(Next::Open { ir });
        return Ok(st);
    }
    if !is_draft(root, &ir)? {
        if cross::accepted(record) {
            st.next = Some(Next::Open { ir });
        } else if let Some(i) = record.intents.last() {
            st.next = Some(Next::Backport { ir, round: i.round });
        }
        return Ok(st);
    }
    if let Some(i) = record.intents.last()
        && !i.written
        && !i.neutral
    {
        st.next = Some(Next::Backport { ir, round: i.round });
        return Ok(st);
    }
    if super::spec::round_waits(root, record, &mut st)? {
        st.phase = Phase::Backport;
        return Ok(st);
    }
    if cross::accepted(record) && backport::proposal_pending(root, record, &ir)? {
        st.next = Some(Next::Revise { ir });
        st.phase = Phase::G2;
        return Ok(st);
    }
    verify_status(root, record, settings, &mut st)?;
    if st.next != Some(Next::Stage) {
        return Ok(st);
    }
    // FS-FLOW-44: the checks on the person's code, once the draft passed Verify.
    let on = check::key(root, record)?;
    let Some(c) = &record.code else {
        return Ok(st);
    };
    match c.checks.last() {
        Some(r) if r.on == on => {
            // Its failure and divergence questions wait first (the driver lists them); a group
            // answered `code` asks for the round's grown intent (FS-FLOW-45).
            if check::needs_intent(record, r) {
                st.next = None;
                st.phase = Phase::Backport;
                st.waiting = Some(wait(
                    vec![Act::Intent],
                    "Your code does what the confirmed intent does not say: say in your own words what the intent should grow to.",
                ));
                return Ok(st);
            }
        }
        _ => {
            st.next = Some(Next::Check);
            st.phase = Phase::Backport;
            return Ok(st);
        }
    }
    if !keep::fates_settled(record) {
        st.next = Some(Next::Fates);
        st.phase = Phase::GreenLight;
    }
    Ok(st)
}

/// A flow with entry `unit` (FS-FLOW-51): the `personCode` question at once; `keep` opens the IR's
/// next minor version and goes through the reviser and Verify; `accept` and `adapt` go to the
/// green light with the IR unchanged.
fn unit_status(
    root: &Path,
    record: &FlowRecord,
    settings: &Settings,
    mut st: Status,
) -> Result<Status, InterviewError> {
    let Some(q) = keep::escalation_answers(record).into_iter().next_back() else {
        st.next = Some(Next::Fates);
        st.phase = Phase::GreenLight;
        return Ok(st);
    };
    if q.1 == "keep" {
        let Some(ir) = record.code.as_ref().and_then(|c| c.irs.first().cloned()) else {
            return Ok(st);
        };
        if !is_draft(root, &ir)? {
            st.next = Some(Next::Open { ir });
            st.phase = Phase::Ir;
            return Ok(st);
        }
        verify_status(root, record, settings, &mut st)?;
        return Ok(st);
    }
    st.next = Some(Next::Stage);
    st.phase = Phase::GreenLight;
    Ok(st)
}

/// `flow.decide continue` on the exception packet (FS-FLOW-48): with a draft, the flow goes on to
/// Verify with the draft as it is and the open divergence groups close as `intent`; with none, the
/// route becomes neutral.
///
/// # Errors
///
/// A write error.
pub fn continued(env: &Env<'_>, id: &RecordId, author: &str) -> Result<Acted, InterviewError> {
    let mut record = env.record(id)?;
    let Some(c) = record.code.as_mut() else {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("act", "flow.decide continue"),
        ));
    };
    let Some(e) = c.exception.as_mut() else {
        return Err(InterviewError::refused(
            Diagnostic::error(NOT_WAITING).with("act", "flow.decide continue"),
        ));
    };
    e.continued = true;
    let now = env.clock.now();
    let open: Vec<RecordId> = c
        .groups
        .iter()
        .filter(|g| g.closed.is_none())
        .map(|g| g.question)
        .collect();
    for g in &mut c.groups {
        if g.closed.is_none() {
            g.closed = Some("intent".to_owned());
        }
    }
    for q in &mut record.questions {
        if open.contains(&q.id) && q.answer.is_none() {
            q.answer = Some(super::Answered {
                text: "intent".to_owned(),
                rung: None,
                author: author.to_owned(),
                at: now,
            });
        }
    }
    record.decided.push(super::Decided {
        choice: "continue".to_owned(),
        author: author.to_owned(),
        at: now,
    });
    super::write(env.root, &record)?;
    Ok(Acted::Written)
}

/// Runs a step of the code flow.
///
/// # Errors
///
/// [`InterviewError`] from the step.
pub fn run(env: &Env<'_>, id: &RecordId, step: &Next) -> Result<(), InterviewError> {
    match step {
        Next::Exception => exception::stage(env, id),
        Next::Edit => ask_edit(env, id),
        Next::Token => token::run(env, id),
        Next::Read => read::run(env, id),
        Next::Check => check::run(env, id),
        Next::CrossPlatform => cross::run(env, id),
        Next::Backport { ir, round } => backport::run(env, id, ir, *round),
        Next::Fates => keep::ask(env, id),
        Next::Open { ir } => backport::open(env, id, ir),
        _ => super::spec::run(env, id, step),
    }
}

fn ask_edit(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let Some(c) = &record.code else {
        return Ok(());
    };
    let now = changed(env.root, c);
    if now.is_empty() {
        return Ok(());
    }
    ask(
        env,
        id,
        Asking {
            by: Source::Edit,
            subject: Subject::Ir(record.id.to_string()),
            step: "edit",
            question: "Your edit changed since the flow started: take the files as they are now?"
                .to_owned(),
            options: vec![
                (YES, "The files are taken as they are now and read again."),
                (NO, "The flow waits until the files are back as they were."),
            ],
            proposed: None,
            about: edit_about(&now),
        },
    )?;
    Ok(())
}

/// What an answer to one of the code flow's questions does to the record before it is written
/// (FS-FLOW-39): `yes` to an `edit` question takes the files as they are now.
pub(crate) fn on_answer(root: &Path, record: &mut FlowRecord, q: &Question, chose: &str) {
    check::close_group(record, q, chose);
    if q.by == Source::Edit
        && chose == YES
        && let Some(c) = record.code.as_mut()
    {
        let now = changed(root, c);
        c.files.extend(now);
    }
}

/// What an answer to one of the code flow's questions does outside the record, before the record
/// is written: a vocabulary gap kept writes the follow-up (FS-FLOW-46); a divergence answered
/// `platform` and a `keep` on an escalation are changes asked on the draft (FS-FLOW-45,
/// FS-FLOW-36); a rung answer is checked (FS-FLOW-50).
///
/// # Errors
///
/// `hand/ir-gap`, `hand/not-model-unit` (exit 5); a write error.
pub(crate) fn before_answer(
    env: &Env<'_>,
    id: &RecordId,
    q: &Question,
    chose: &str,
    words: &str,
    author: &str,
) -> Result<Option<super::RungAnswer>, InterviewError> {
    let record = env.record(id)?;
    match (q.by, q.step.as_str()) {
        (Source::CrossPlatform, "gap") if chose == cross::KEEP => {
            cross::write_followup(env, &record)?;
            Ok(None)
        }
        (Source::Divergence, _) if chose == check::PLATFORM => {
            if let Some(ir) = feature(&record) {
                let target = record.code.as_ref().map_or("", |c| c.target.as_str());
                let fq = Question {
                    question: format!(
                        "{} The person answered that this holds on {target} only: add a variance for that platform.",
                        q.question
                    ),
                    ..q.clone()
                };
                super::acts::upheld_on(env, id, &ir, &fq.question, words, author)?;
            }
            Ok(None)
        }
        (Source::PersonCode, "escalation") if chose == keep::KEEP => {
            // FS-FLOW-36: `keep` is a change of the specification so that the code holds; a
            // flow with entry `unit` opens its version first (FS-FLOW-51).
            if record.entry != Entry::Unit {
                let drafts: Vec<String> = super::stage::held(env.root, &record)?
                    .into_iter()
                    .filter(|d| is_draft(env.root, d).unwrap_or(false))
                    .collect();
                if drafts.is_empty() {
                    return Err(InterviewError::refused(Diagnostic::error(super::NO_DRAFT)));
                }
                for d in drafts {
                    super::acts::upheld_on(env, id, &d, &q.question, words, author)?;
                }
            }
            Ok(None)
        }
        (Source::PersonCode, "rung") => keep::parse_rung(&record, q, words, author).map(Some),
        _ => Ok(None),
    }
}
