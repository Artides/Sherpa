//! The green-light packet's staging (FS-FLOW-26…30, FS-FLOW-36, FS-FLOW-37; 07 FS-GATE-39, -40,
//! -44, -50): the shadow policy first, then, in the flow's staging copy, the freeze of each held
//! draft in freeze order, the stored oracles, generation of every target, G3 on every IR and
//! target and G4 on every composition holding a held file. Nothing reaches the project but the
//! flow record and its packets: a program that fails becomes a question of the flow (FS-FLOW-34),
//! code people own that the new code would rewrite becomes one question per file (FS-FLOW-36).
//!
//! The copy is `.sherpa/cache/staging/<flow>/`, made once per staging with the unit cache linked;
//! beside it, the hashes of what it was copied from, so the apply moves only what the attempt
//! changed. The freezes in the copy already name the green light the person's act will write: its
//! ID is drawn when the packet is staged and kept in the attempt (FS-GATE-36).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId, RecordKind};
use sherpa_ir::project::Snapshot;

use super::packet::{Clarified, Freezes, GreenLightPacket};
use super::{Attempt, Choice, FlowRecord, Outcome, Question, Source, Subject};
use crate::gate::g2::Limits;
use crate::gate::g3::{G3, When};
use crate::gate::g4::G4;
use crate::gate::language::LanguageRule;
use crate::gate::{Gate, evaluator, policy, records};
use crate::generate::person;
use crate::generate::run::{GenerateError, Generation, Outcome as GenOutcome, generate};
use crate::generate::view::frozen_view;
use crate::interview::{Env, InterviewError};
use crate::write::status::KIND_ORDER;

/// The folder of the flows' staging copies, a machine folder.
pub const STAGING: &str = ".sherpa/cache/staging";
/// The escalation of a person unit at generation (09 FS-GEN-37).
pub const ESCALATION: &str = crate::generate::run::ESCALATION;

/// The project-relative folder of flow `flow`'s staging copy.
#[must_use]
pub fn copy_dir(flow: &RecordId) -> String {
    format!("{STAGING}/{flow}")
}

/// Where flow `flow` keeps the implementer's proposal for an escalated person unit at `path` of
/// `target` (FS-FLOW-36).
#[must_use]
pub fn proposal_kept(flow: &RecordId, target: &str, path: &str) -> String {
    format!(
        "{}/{flow}/proposals/{target}/{path}",
        crate::gate::CHANGES_DIR
    )
}

fn base_path(flow: &RecordId) -> String {
    format!("{STAGING}/{flow}.base.json")
}

/// The IR files flow `record` holds, in freeze order (FS-FLOW-28): kind order, providers first,
/// then name.
///
/// # Errors
///
/// [`InterviewError`] when the project does not read.
pub fn held(root: &Path, record: &FlowRecord) -> Result<Vec<String>, InterviewError> {
    let ids = crate::write::verify::drafts(record);
    let snapshot = Snapshot::read(root)?;
    let kind = |id: &String| {
        snapshot.working.get(id).map_or(usize::MAX, |e| {
            KIND_ORDER
                .iter()
                .position(|k| *k == e.ir.kind())
                .unwrap_or(usize::MAX)
        })
    };
    let mut left: Vec<String> = ids;
    left.sort_by(|a, b| kind(a).cmp(&kind(b)).then(a.cmp(b)));
    let mut out: Vec<String> = Vec::new();
    while !left.is_empty() {
        let pick = left
            .iter()
            .position(|id| {
                snapshot.working.get(id).is_none_or(|e| {
                    e.ir.header()
                        .requires
                        .iter()
                        .all(|r| !left.contains(&r.ir) || r.ir == *id)
                })
            })
            .unwrap_or(0);
        out.push(left.remove(pick));
    }
    Ok(out)
}

/// What failed while the packet was staged or applied, for the flow's question (FS-FLOW-34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// What failed, in words.
    pub what: String,
    /// The IDs it is about: IR files, `<ir>@<target>`, rules.
    pub about: Vec<String>,
    /// The answer the engine proposes: `spec`, `hand` or `pack`.
    pub proposed: &'static str,
}

/// One escalated person unit (FS-FLOW-36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Escalated {
    /// The target.
    pub target: String,
    /// Its path in the target's tree.
    pub path: String,
    /// The escalation: `contract`, `outside` or `gone`.
    pub kind: String,
}

/// What the copy gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Built {
    /// Every program passed: the code hashes and the gates' results.
    Ready(Checked),
    /// A program failed.
    Failed(Failure),
    /// Code people own would be rewritten.
    Escalated(Vec<Escalated>),
    /// A question of the flow was asked before generation (08 FS-FLOW-52).
    Asked,
}

/// The results of the programs in the copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checked {
    /// The targets generated.
    pub targets: Vec<String>,
    /// Each code hash, by `<ir>@<target>`.
    pub code: BTreeMap<String, Hash>,
    /// G3's status by `<ir>@<target>`.
    pub g3: BTreeMap<String, String>,
    /// G4's completeness by composition.
    pub g4: BTreeMap<String, bool>,
    /// Each IR file frozen: its version and content hash.
    pub froze: Vec<super::Froze>,
}

/// When the programs run: before the green light, or at its apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// While the packet is staged.
    Staging,
    /// At the apply, after the green light: G3 replays what it ran at staging.
    Apply {
        /// The staged packet's hash.
        packet: Hash,
    },
}

/// The hashes of the files a copy was made from, by project-relative path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    /// The green light the copy's freezes name.
    pub green_light: Option<RecordId>,
    /// The files.
    pub files: BTreeMap<String, Hash>,
}

fn skipped(rel: &str) -> bool {
    rel == ".git"
        || rel == ".sherpa/cache"
        || rel == ".sherpa/apply"
        || rel.starts_with(".git/")
        || rel.starts_with(".sherpa/cache/")
        || rel.starts_with(".sherpa/apply/")
        || rel.starts_with(".sherpa/changes/")
        || rel == ".sherpa/changes"
        // A live server's socket and description (01 `run/`, 14 FS-PROTO-14): not the project's.
        || rel == ".sherpa/run"
        || rel.starts_with(".sherpa/run/")
        || rel == super::lock::LOCK
}

/// Every file of the tree at `root` that a copy holds, by project-relative path.
///
/// # Errors
///
/// An I/O error.
pub fn files(root: &Path) -> std::io::Result<BTreeMap<String, PathBuf>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)? {
            let e = e?;
            let path = e.path();
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if skipped(&rel) {
                continue;
            }
            if e.file_type()?.is_dir() {
                stack.push(path);
            } else {
                out.insert(rel, path);
            }
        }
    }
    Ok(out)
}

/// Makes a fresh copy of the project at `root` in `copy`, with the unit cache linked, and returns
/// the base it was made from.
fn make_copy(root: &Path, copy: &Path) -> Result<BTreeMap<String, Hash>, InterviewError> {
    if copy.exists() {
        std::fs::remove_dir_all(copy)?;
    }
    let mut base = BTreeMap::new();
    for (rel, path) in files(root)? {
        let bytes = std::fs::read(&path)?;
        let to = copy.join(&rel);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&to, &bytes)?;
        base.insert(rel, Hash::of_bytes(&bytes));
    }
    // The unit cache is shared, not copied (FS-FLOW-28): a body written in the copy is paid once.
    let units = root.join(crate::generate::cache::UNITS);
    std::fs::create_dir_all(&units)?;
    let linked = copy.join(crate::generate::cache::UNITS);
    if let Some(parent) = linked.parent() {
        std::fs::create_dir_all(parent)?;
    }
    link_dir(&units, &linked)?;
    Ok(base)
}

/// Copies every file of the tree at `root` that a copy holds into `to`, which is made anew.
///
/// # Errors
///
/// An I/O error.
pub fn copy_tree(root: &Path, to: &Path) -> Result<(), InterviewError> {
    if to.exists() {
        std::fs::remove_dir_all(to)?;
    }
    for (rel, path) in files(root)? {
        let dest = to.join(&rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&path, &dest)?;
    }
    Ok(())
}

/// The changes that make the files under `prefix` of the project at `root` those of the tree at
/// `copy`: new or changed files written, files the copy no longer has removed.
///
/// # Errors
///
/// An I/O error.
pub fn diff_trees(
    root: &Path,
    copy: &Path,
    prefix: &str,
) -> Result<Vec<sherpa_store::Change>, InterviewError> {
    let under = |rel: &String| rel == prefix || rel.starts_with(&format!("{prefix}/"));
    let mine: BTreeMap<String, PathBuf> =
        files(root)?.into_iter().filter(|(r, _)| under(r)).collect();
    let theirs: BTreeMap<String, PathBuf> =
        files(copy)?.into_iter().filter(|(r, _)| under(r)).collect();
    let mut out = Vec::new();
    for (rel, path) in &theirs {
        let bytes = std::fs::read(path)?;
        if mine
            .get(rel)
            .is_none_or(|p| std::fs::read(p).ok().as_deref() != Some(bytes.as_slice()))
        {
            out.push(sherpa_store::Change::write(rel.clone(), bytes));
        }
    }
    for rel in mine.keys() {
        if !theirs.contains_key(rel) {
            out.push(sherpa_store::Change::remove(rel.clone()));
        }
    }
    Ok(out)
}

/// `data` of the working file `ir` with its requirements pinned as the snapshot, with it, links
/// them (02 FS-IR-66).
#[must_use]
pub fn repin(
    snapshot: &Snapshot,
    ctx: &sherpa_ir::check::Context,
    ir: &str,
    mut data: serde_json::Value,
) -> serde_json::Value {
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for e in snapshot.working.values() {
        texts.insert(e.path.clone(), e.text.clone());
    }
    for versions in snapshot.frozen.values() {
        for e in versions.values() {
            texts.insert(e.path.clone(), e.text.clone());
        }
    }
    if let Ok(text) = sherpa_text::to_yaml(&data) {
        texts.insert(sherpa_ir::ops::working_path(ir), text);
    }
    let with = Snapshot::from_texts(texts);
    let pins = sherpa_ir::check::expected_pins(&with, ctx);
    if let Some(by_alias) = pins.get(ir)
        && let Some(reqs) = data
            .get_mut("requires")
            .and_then(serde_json::Value::as_array_mut)
    {
        for r in reqs.iter_mut() {
            let alias = r
                .get("as")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned);
            if let (Some(alias), Some(o)) = (alias, r.as_object_mut())
                && let Some(pin) = by_alias.get(&alias)
                && let Ok(v) = serde_json::to_value(pin)
            {
                o.insert("pinned".into(), v);
            }
        }
    }
    data
}

/// Bumps, in the copy at `copy`, every frozen file outside the flow that the new versions take out
/// of its range, at the same level as its provider's change, moves its range, pins it and freezes
/// it naming `green_light` (FS-FLOW-28). Returns what it froze, in order.
#[expect(
    clippy::too_many_lines,
    reason = "providers first, then per dependent: bump, range, pins, freeze"
)]
fn bump_dependents(
    copy: &Path,
    ctx: &sherpa_ir::check::Context,
    held: &[String],
    froze: &[super::Froze],
    green_light: RecordId,
    at: &str,
    judge: &dyn Fn(&str) -> Result<bool, InterviewError>,
) -> Result<Option<Vec<super::Froze>>, InterviewError> {
    use sherpa_ir::version::{Level, Version};
    let mut levels: BTreeMap<String, (Version, Level)> = BTreeMap::new();
    let first = Snapshot::read(copy)?;
    for f in froze {
        let Ok(to) = f.version.parse::<Version>() else {
            continue;
        };
        let from = first
            .frozen
            .get(&f.ir)
            .and_then(|c| c.keys().rfind(|v| **v < to).copied());
        let level = match from {
            Some(v) if to.major > v.major => Level::Major,
            Some(v) if to.minor > v.minor => Level::Minor,
            Some(_) => Level::Patch,
            None => continue,
        };
        levels.insert(f.ir.clone(), (to, level));
    }
    // Providers first, so that each dependent opens once.
    let mut order: Vec<String> = Vec::new();
    let mut left: Vec<String> = first.working.keys().cloned().collect();
    while !left.is_empty() {
        let pick = left
            .iter()
            .position(|id| {
                first.working.get(id).is_none_or(|e| {
                    e.ir.header()
                        .requires
                        .iter()
                        .all(|r| !left.contains(&r.ir) || r.ir == *id)
                })
            })
            .unwrap_or(0);
        order.push(left.remove(pick));
    }
    let mut out = Vec::new();
    for _ in 0..64 {
        let snapshot = Snapshot::read(copy)?;
        let mut due: Option<(String, Level)> = None;
        for id in &order {
            let Some(e) = snapshot.working.get(id) else {
                continue;
            };
            if held.contains(id) || e.ir.header().status != sherpa_ir::model::Status::Frozen {
                continue;
            }
            let level =
                e.ir.header()
                    .requires
                    .iter()
                    .filter_map(|r| {
                        levels
                            .get(&r.ir)
                            .filter(|(v, _)| !r.version.contains(*v))
                            .map(|(_, l)| *l)
                    })
                    .max_by_key(|l| match l {
                        Level::Patch => 0,
                        Level::Minor => 1,
                        Level::Major => 2,
                    });
            if let Some(l) = level {
                due = Some((id.clone(), l));
                break;
            }
        }
        let Some((id, level)) = due else {
            return Ok(Some(out));
        };
        let bumped = sherpa_ir::lifecycle::bump(
            copy,
            &snapshot,
            &id,
            level,
            sherpa_ir::ops::Provenance {
                at: Some(at.to_owned()),
                ..sherpa_ir::ops::Provenance::default()
            },
        )?;
        let snapshot = Snapshot::read(copy)?;
        let Some(entry) = snapshot.working.get(&id) else {
            continue;
        };
        let mut data = entry.data.clone();
        if let Some(reqs) = data
            .get_mut("requires")
            .and_then(serde_json::Value::as_array_mut)
        {
            for r in reqs {
                let target = r
                    .get("ir")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                if let Some(t) = target
                    && let Some((v, _)) = levels.get(&t)
                {
                    r["version"] = serde_json::json!(format!("^{v}"));
                }
            }
        }
        let data = repin(&snapshot, ctx, &id, data);
        if data != entry.data {
            sherpa_ir::ops::record(
                copy,
                &id,
                Some(&entry.data),
                &data,
                sherpa_ir::ops::By::Link,
                sherpa_ir::ops::Provenance {
                    at: Some(at.to_owned()),
                    ..sherpa_ir::ops::Provenance::default()
                },
            )?;
        }
        // Decision 0210: the bumped dependent's G2 judges run before it freezes under the same
        // green light; a question of theirs stops the staging.
        if !judge(&id)? {
            return Ok(None);
        }
        let snapshot = Snapshot::read(copy)?;
        let Some(entry) = snapshot.working.get(&id) else {
            continue;
        };
        let shown = sherpa_ir::hash::content_hash(&entry.data)?;
        sherpa_ir::lifecycle::freeze(
            copy,
            &snapshot,
            ctx,
            &id,
            &green_light.to_string(),
            at,
            &shown,
        )?;
        levels.insert(id.clone(), (bumped.version, level));
        out.push(super::Froze {
            ir: id,
            version: bumped.version.to_string(),
            hash: shown,
        });
    }
    Ok(Some(out))
}

/// G2, judges included, on the dependent `ir` as bumped in the copy at `copy` (decision 0210).
/// Returns whether it is settled: no question open and nothing blocking. When it is not, its
/// findings and verdicts are taken back to the project and the flow names it, so that the flow
/// waits on its questions (`finding.decide`) like on its own drafts'.
fn judge_dependent(
    env: &Env<'_>,
    record: &FlowRecord,
    copy: &Path,
    held: &[String],
    ir: &str,
) -> Result<bool, InterviewError> {
    use crate::gate::finding::{Severity, State};
    let brief = crate::write::current_brief(env, record)?;
    let confirmed = crate::write::clarify::is_confirmed(env.root, record, &brief)?;
    let mut drafts: BTreeSet<String> = held.iter().cloned().collect();
    drafts.insert(ir.to_owned());
    crate::gate::g2::G2 {
        root: copy,
        runner: env.runner,
        ids: env.ids,
        limits: Limits::from_settings(env.settings),
        targets: env
            .context
            .targets
            .as_ref()
            .map_or_else(Vec::new, |t| t.iter().cloned().collect()),
        keep: BTreeSet::new(),
        judges: true,
    }
    .run(&crate::gate::g2::Subject {
        ir,
        brief: &brief,
        brief_confirmed: confirmed,
        drafts: &drafts,
        flow: Some(record.id),
    })?;
    let open = crate::gate::g2::open_questions(copy, &[ir.to_owned()])?
        .iter()
        .any(|(_, es)| !es.is_empty());
    let blocking = records::read_findings(copy, Gate::G2, ir)?.is_some_and(|r| {
        r.findings.iter().any(|e| {
            (e.finding.severity == Severity::Blocking
                && matches!(e.state, State::Open | State::Asked))
                || e.state == State::ToChange
        })
    });
    if !open && !blocking {
        return Ok(true);
    }
    let mut paths = vec![copy.join(records::findings_path(Gate::G2, ir))];
    paths.extend(records::verdict_files(copy, Gate::G2, ir));
    for p in paths {
        if let (Ok(rel), Ok(bytes)) = (p.strip_prefix(copy), std::fs::read(&p)) {
            sherpa_store::write_atomic(&env.root.join(rel), &bytes)?;
        }
    }
    let mut record = env.record(&record.id)?;
    if !record.dependents.iter().any(|d| d == ir) {
        record.dependents.push(ir.to_owned());
        super::write(env.root, &record)?;
    }
    Ok(false)
}

#[cfg(unix)]
fn link_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(not(unix))]
fn link_dir(_from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)
}

/// Writes the stored oracles of `ids` at their highest frozen version in the project at `root`
/// (04 FS-SEM-38).
///
/// # Errors
///
/// [`InterviewError`] when an oracle cannot be computed or written.
pub fn write_oracles(root: &Path, ids: &[String]) -> Result<(), InterviewError> {
    let snapshot = Snapshot::read(root)?;
    let mut sink = Vec::new();
    let links = sherpa_ir::link::link(&snapshot, &mut sink);
    for id in ids {
        let Some(entry) = snapshot.working.get(id) else {
            continue;
        };
        let version = entry.ir.header().version.to_string();
        let prepared = sherpa_sem::scenarios::Prepared::new(&snapshot, &links, entry, Some(root));
        for oracle in sherpa_sem::oracle::Oracle::of(&entry.ir) {
            let text = sherpa_sem::oracle::compute(&prepared.program(), *oracle).map_err(|e| {
                InterviewError::Record(Box::new(
                    Diagnostic::error(sherpa_base::RuleId::new("oracle/compute"))
                        .with("ir", id.clone())
                        .with("reason", e.to_string()),
                ))
            })?;
            let path = root.join(".sherpa").join(oracle.path(id, &version));
            sherpa_store::write_atomic(&path, text.as_bytes())?;
        }
    }
    Ok(())
}

fn code_of<'a>(env: &'a Env<'a>) -> Result<&'a super::Code<'a>, InterviewError> {
    env.code
        .ok_or_else(|| InterviewError::Usage(Box::new(Diagnostic::error(super::NO_CODE))))
}

fn targets(code: &super::Code<'_>) -> Vec<String> {
    code.plan
        .targets
        .iter()
        .filter(|t| code.packs.contains_key(*t))
        .cloned()
        .collect()
}

/// What a green light names, as the apply checks it (FS-FLOW-33): each IR file's content hash
/// and each code hash by `<ir>@<target>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved {
    /// The staged packet's hash.
    pub packet: Hash,
    /// Each IR file's content hash.
    pub irs: BTreeMap<String, Hash>,
    /// Each code hash, by `<ir>@<target>`.
    pub code: BTreeMap<String, Hash>,
}

fn status_name(s: crate::gate::Status) -> String {
    serde_json::to_value(s)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Makes flow `record`'s staging copy and, in it, freezes each held draft naming the green light
/// `green_light`, writes their stored oracles and generates every target (FS-FLOW-28). Returns
/// what was frozen, or what stopped it.
///
/// # Errors
///
/// [`InterviewError`]: a refused freeze (`packet/stale` when a draft is not the hash the green
/// light names, 07 FS-GATE-36), a cancellation (exit 4), a record that does not read.
pub fn prepare(
    env: &Env<'_>,
    record: &FlowRecord,
    green_light: RecordId,
    approved: Option<&Approved>,
) -> Result<Result<Vec<super::Froze>, Built>, InterviewError> {
    let code = code_of(env)?;
    let root = env.root;
    let copy = root.join(copy_dir(&record.id));
    let irs = held(root, record)?;
    let snapshot = Snapshot::read(root)?;
    // 07 FS-GATE-36: a freeze needs the exact hash the green light names; nothing is frozen
    // otherwise.
    if let Some(a) = approved {
        for (ir, named) in a.irs.iter().filter(|(ir, _)| irs.contains(ir)) {
            let shown = snapshot
                .working
                .get(ir)
                .map(|e| sherpa_ir::hash::content_hash(&e.data))
                .transpose()?;
            if shown.as_ref() != Some(named) {
                return Err(InterviewError::refused(
                    Diagnostic::error(crate::gate::packet::PACKET_STALE).with("ir", ir.clone()),
                ));
            }
        }
    }
    let base = make_copy(root, &copy)?;
    let ctx = freeze_context(env, record, &copy);
    let at = env.clock.now().to_string();
    let mut froze = Vec::new();
    for ir in &irs {
        let Some(entry) = snapshot.working.get(ir) else {
            continue;
        };
        if entry.ir.header().status == sherpa_ir::model::Status::Frozen {
            continue;
        }
        let shown = sherpa_ir::hash::content_hash(&entry.data)?;
        let in_copy = Snapshot::read(&copy)?;
        sherpa_ir::lifecycle::freeze(
            &copy,
            &in_copy,
            &ctx,
            ir,
            &green_light.to_string(),
            &at,
            &shown,
        )?;
        froze.push(super::Froze {
            ir: ir.clone(),
            version: entry.ir.header().version.to_string(),
            hash: shown,
        });
    }
    // FS-FLOW-28: the dependents the new versions take out of their range, at the same level.
    // A rename asks no model (FS-FLOW-20): its dependents' judges do not run.
    let judges = record.entry != super::Entry::Refactor;
    let judge = |ir: &str| -> Result<bool, InterviewError> {
        if judges {
            judge_dependent(env, record, &copy, &irs, ir)
        } else {
            Ok(true)
        }
    };
    let Some(dependents) = bump_dependents(&copy, &ctx, &irs, &froze, green_light, &at, &judge)?
    else {
        return Ok(Err(Built::Asked));
    };
    let mut all_irs = irs.clone();
    all_irs.extend(dependents.iter().map(|f| f.ir.clone()));
    froze.extend(dependents);
    write_oracles(&copy, &all_irs)?;
    env.fail("stage.frozen")?;
    // FS-FLOW-47: the fates of the person's files, in the copy, before generation.
    if let crate::flow::code::keep::Prepared::Asked =
        crate::flow::code::keep::prepare_copy(env, record, &copy, green_light)?
    {
        return Ok(Err(Built::Asked));
    }
    if let Err(stopped) = generate_all(code, root, &record.id, &copy)? {
        return Ok(Err(stopped));
    }
    crate::flow::code::keep::settle_copy(record, &copy, green_light)?;
    // Written last: a copy with a base is a complete copy.
    let bytes = serde_json::to_vec(&Base {
        green_light: Some(green_light),
        files: base,
    })
    .map_err(|e| record_error("staging/base", &e.to_string()))?;
    std::fs::write(root.join(base_path(&record.id)), bytes)?;
    env.fail("stage.generated")?;
    Ok(Ok(froze))
}

/// The check context a freeze in the copy at `copy` runs with.
#[must_use]
pub fn freeze_context(
    env: &Env<'_>,
    record: &FlowRecord,
    copy: &Path,
) -> sherpa_ir::check::Context {
    let brief = crate::write::current_brief(env, record).ok();
    let mut ctx = brief.as_ref().map_or_else(
        || sherpa_ir::check::Context {
            targets: env.context.targets.clone(),
            ..sherpa_ir::check::Context::default()
        },
        |b| crate::write::kinds::check_context(env, b),
    );
    ctx.root = Some(copy.to_owned());
    ctx
}

/// Generates every target in the copy at `copy` (FS-FLOW-28): what stops it, if anything. The
/// files other open code flows of the project at `root` hold stay as they are (FS-FLOW-39).
fn generate_all(
    code: &super::Code<'_>,
    root: &Path,
    flow: &RecordId,
    copy: &Path,
) -> Result<Result<(), Built>, InterviewError> {
    let mut escalated = Vec::new();
    for target in targets(code) {
        let Some(pack) = code.packs.get(&target) else {
            continue;
        };
        let in_copy = Snapshot::read(copy)?;
        let mut settings = code.plan.clone();
        settings
            .declared
            .extend(crate::flow::code::declared(root, &target, Some(flow)));
        let g = Generation {
            root: copy,
            snapshot: &in_copy,
            pack,
            settings: &settings,
            recipe_settings: code
                .recipe_settings
                .get(&target)
                .cloned()
                .unwrap_or_default(),
            tools: code.tools,
            implementer: code.implementer,
            escalation: code.escalation,
            limits: code.limits,
            cancel: code.cancel,
        };
        match generate(&g, &target) {
            Ok(GenOutcome::Applied(_)) => {}
            Ok(GenOutcome::Cancelled) => return Err(InterviewError::Cancelled),
            Ok(GenOutcome::Waiting(_, diags)) => {
                let mut other = Vec::new();
                for d in diags {
                    if d.rule.as_str() == ESCALATION {
                        escalated.push(Escalated {
                            target: target.clone(),
                            path: d.params.get("path").cloned().unwrap_or_default(),
                            kind: d.params.get("kind").cloned().unwrap_or_default(),
                        });
                    } else {
                        other.push(d);
                    }
                }
                if let Some(d) = other.first() {
                    return Ok(Err(Built::Failed(failure_of(&target, d, "spec"))));
                }
            }
            Ok(GenOutcome::Failed(_, diags)) => {
                let d = diags
                    .first()
                    .cloned()
                    .unwrap_or_else(|| Diagnostic::error(sherpa_base::RuleId::new("gen/failed")));
                return Ok(Err(Built::Failed(failure_of(&target, &d, "pack"))));
            }
            Err(GenerateError::Refused(diags)) => {
                let d = diags
                    .first()
                    .cloned()
                    .unwrap_or_else(|| Diagnostic::error(sherpa_base::RuleId::new("gen/refused")));
                return Ok(Err(Built::Failed(failure_of(&target, &d, "pack"))));
            }
            Err(e) => {
                return Err(InterviewError::Record(Box::new(
                    Diagnostic::error(sherpa_base::RuleId::new("gen/staging"))
                        .with("reason", e.to_string()),
                )));
            }
        }
    }
    if !escalated.is_empty() {
        return Ok(Err(Built::Escalated(escalated)));
    }
    Ok(Ok(()))
}

/// Runs the attempt's programs on flow `record`'s copy (FS-FLOW-28, FS-FLOW-32): G3 on every IR
/// and target, at staging or replayed at the apply, then G4 on every frozen composition holding a
/// held file.
///
/// # Errors
///
/// [`InterviewError`]: a stopped call, a cancellation (exit 4), a record that does not read.
#[expect(
    clippy::too_many_lines,
    reason = "G3 per IR and target, then G4 per composition, each failure a question"
)]
pub fn programs(
    env: &Env<'_>,
    record: &FlowRecord,
    green_light: RecordId,
    moment: Moment,
    approved: Option<&Approved>,
) -> Result<Built, InterviewError> {
    let code = code_of(env)?;
    let copy = env.root.join(copy_dir(&record.id));
    let irs = held(env.root, record)?;
    let in_copy = Snapshot::read(&copy)?;
    let view = frozen_view(&in_copy);
    let mut checked = Checked {
        targets: targets(code),
        ..Checked::default()
    };
    // 07 FS-GATE-40, Q-GATE-2: the questions G3's judges ask at staging are the flow's.
    let mut asked = false;
    for target in &checked.targets.clone() {
        let Some(pack) = code.packs.get(target) else {
            continue;
        };
        for ir in view.ids_for(target) {
            let subject = crate::gate::g3::subject(&ir, target);
            if code.cancel.is_cancelled() {
                return Err(InterviewError::Cancelled);
            }
            let when = match (moment, approved.and_then(|a| a.code.get(&subject))) {
                (Moment::Apply { packet }, Some(staged)) => When::Apply {
                    green_light,
                    packet,
                    staged: *staged,
                },
                _ => When::Staging,
            };
            let out = G3 {
                root: &copy,
                pack,
                settings: code.plan,
                recipe_settings: code
                    .recipe_settings
                    .get(target)
                    .cloned()
                    .unwrap_or_default(),
                tools: code.tools,
                runner: env.runner,
                ids: env.ids,
                cancel: code.cancel,
                keep: BTreeSet::new(),
                rerun: true,
            }
            .run(&ir, target, when)?;
            // FS-FLOW-35, FS-FLOW-58: a cancelled run is never a failure.
            if code.cancel.is_cancelled() {
                return Err(InterviewError::Cancelled);
            }
            if matches!(moment, Moment::Staging)
                && out.result.status == crate::gate::Status::Waits
                && crate::gate::g3::ask_of_flow(env.root, &copy, &subject, record.id)?
            {
                asked = true;
                continue;
            }
            if out.result.status != crate::gate::Status::Pass {
                let layer = out
                    .result
                    .layers
                    .iter()
                    .find(|l| l.status != crate::gate::Status::Pass)
                    .map_or_else(String::new, |l| l.name.clone());
                let key = out
                    .result
                    .layers
                    .iter()
                    .flat_map(|l| l.findings.iter())
                    .next()
                    .map_or_else(String::new, |f| f.key.to_string());
                // FS-FLOW-33: code that moved since the green light is not what it named.
                if matches!(moment, Moment::Apply { .. })
                    && (key.starts_with(crate::gate::g3::MOVED)
                        || key.starts_with(crate::gate::g3::UNIT))
                {
                    return Ok(Built::Failed(Failure {
                        what: "The code to be applied is not the code the green light named."
                            .to_owned(),
                        about: vec![super::APPROVAL_MISMATCH.to_string(), subject, key],
                        proposed: "pack",
                    }));
                }
                return Ok(Built::Failed(Failure {
                    what: format!(
                        "The checks of the code of one part failed on one platform, at the {layer} step."
                    ),
                    about: vec![subject, key],
                    proposed: if layer == "check" { "pack" } else { "spec" },
                }));
            }
            checked
                .g3
                .insert(subject.clone(), status_name(out.result.status));
            if let Some(c) = out.code {
                checked.code.insert(subject, c);
            }
        }
    }
    if asked {
        return Ok(Built::Asked);
    }
    env.fail("stage.g3")?;
    let compositions: Vec<String> = view
        .snapshot
        .working
        .iter()
        .filter(|(_, e)| e.ir.kind() == sherpa_ir::Kind::Composition)
        .map(|(id, _)| id.clone())
        .filter(|c| {
            crate::gate::g4::closure(&in_copy, c)
                .iter()
                .any(|i| irs.contains(i))
        })
        .collect();
    let voided: BTreeSet<RecordId> = record
        .attempts
        .iter()
        .filter(|a| a.outcome == Some(Outcome::Failed))
        .filter_map(|a| a.green_light)
        .collect();
    for c in compositions {
        if code.cancel.is_cancelled() {
            return Err(InterviewError::Cancelled);
        }
        let out = G4 {
            root: &copy,
            packs: code.packs,
            settings: code.plan,
            recipe_settings: code.recipe_settings.clone(),
            tools: code.tools,
            cancel: code.cancel,
            voided: voided.clone(),
            person_units: code.person_units,
            caps: caps_in(&copy, &checked.targets),
            delivery: Vec::new(),
            staged: if matches!(moment, Moment::Staging) {
                checked.code.clone()
            } else {
                BTreeMap::new()
            },
        }
        .run(&c)?;
        if code.cancel.is_cancelled() {
            return Err(InterviewError::Cancelled);
        }
        if !out.complete {
            let layer = out
                .result
                .layers
                .iter()
                .find(|l| l.status != crate::gate::Status::Pass)
                .map_or_else(String::new, |l| l.name.clone());
            let key = out
                .result
                .layers
                .iter()
                .flat_map(|l| l.findings.iter())
                .next()
                .map_or_else(String::new, |f| f.key.to_string());
            return Ok(Built::Failed(Failure {
                what: format!("The check of the app as a whole failed, at the {layer} step."),
                about: vec![c.clone(), key],
                proposed: "spec",
            }));
        }
        checked.g4.insert(c, out.complete);
    }
    Ok(Built::Ready(checked))
}

/// The raised caps on person units in the copy at `copy`, by `<ir>@<target>` (08 FS-FLOW-52).
fn caps_in(copy: &Path, targets: &[String]) -> BTreeMap<String, u32> {
    targets
        .iter()
        .filter_map(|t| crate::generate::person::read(copy, t).ok().flatten())
        .flat_map(|r| r.caps_by_subject())
        .collect()
}

fn record_error(rule: &'static str, reason: &str) -> InterviewError {
    InterviewError::Record(Box::new(
        Diagnostic::error(sherpa_base::RuleId::new(rule)).with("reason", reason.to_owned()),
    ))
}

fn failure_of(target: &str, d: &Diagnostic, proposed: &'static str) -> Failure {
    let ir = d.params.get("ir").cloned().unwrap_or_default();
    let mut about = vec![d.rule.to_string()];
    if !ir.is_empty() {
        about.push(format!("{ir}@{target}"));
    }
    Failure {
        what: "Generating the code failed on one platform.".to_owned(),
        about,
        proposed,
    }
}

/// Asks the flow's `failure` question (FS-FLOW-34): what failed and what should change. When
/// `ends` is set (a failure after the green light) the attempt ends.
///
/// # Errors
///
/// [`InterviewError`] when the record cannot be written.
pub fn ask_failure(
    env: &Env<'_>,
    id: &RecordId,
    failure: &Failure,
    ends: bool,
) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let attempt = record.attempt_number();
    if ends && let Some(a) = record.attempts.last_mut() {
        a.outcome = Some(Outcome::Failed);
    }
    record.questions.push(Question {
        id: RecordId::draw(RecordKind::Question, env.ids),
        by: Source::Failure,
        subject: Subject::Ir(record.id.to_string()),
        step: String::new(),
        limit: String::new(),
        bound: 0,
        question: format!("{} What should change?", failure.what),
        options: vec![
            Choice {
                text: "spec".to_owned(),
                consequence: Some(
                    "The specification changes: the reviser makes it and a new packet is staged."
                        .to_owned(),
                ),
            },
            Choice {
                text: "hand".to_owned(),
                consequence: Some(
                    "You change the code people own, then run the next step.".to_owned(),
                ),
            },
            Choice {
                text: "pack".to_owned(),
                consequence: Some("The pack changes, then you run the next step.".to_owned()),
            },
        ],
        proposed: Some(failure.proposed.to_owned()),
        about: failure.about.clone(),
        attempt: Some(attempt),
        answer: None,
        asked: Some(env.clock.now()),
    });
    super::write(env.root, &record)?;
    Ok(())
}

/// Asks one `personCode` question per escalated file (FS-FLOW-36): keep, accept or adapt; no
/// `keep` for an escalation `outside` or `gone`; proposed `keep` for a unit that fails its
/// contract, `accept` for a seed.
///
/// # Errors
///
/// [`InterviewError`] when the record cannot be written.
pub fn ask_person_code(
    env: &Env<'_>,
    id: &RecordId,
    escalated: &[Escalated],
) -> Result<(), InterviewError> {
    let mut record = env.record(id)?;
    let attempt = record.attempt_number();
    for e in escalated {
        // The proposal's place (FS-FLOW-36): kept with the flow, since the copy it was written in
        // is made anew at the next staging.
        let proposal = person::proposal_path(&e.target, &e.path);
        if let Ok(bytes) = std::fs::read(env.root.join(copy_dir(&record.id)).join(&proposal)) {
            sherpa_store::write_atomic(
                &env.root.join(proposal_kept(&record.id, &e.target, &e.path)),
                &bytes,
            )?;
        }
        let mut options = Vec::new();
        let keep = !matches!(e.kind.as_str(), "outside" | "gone");
        if keep {
            options.push(Choice {
                text: "keep".to_owned(),
                consequence: Some(
                    "Your code stays; the specification changes so that it holds.".to_owned(),
                ),
            });
        }
        options.push(Choice {
            text: "accept".to_owned(),
            consequence: Some("The code the engine proposes replaces yours.".to_owned()),
        });
        options.push(Choice {
            text: "adapt".to_owned(),
            consequence: Some("You change your code, then run the next step.".to_owned()),
        });
        record.questions.push(Question {
            id: RecordId::draw(RecordKind::Question, env.ids),
            by: Source::PersonCode,
            subject: Subject::Ir(format!("{}:{}", e.target, e.path)),
            step: "escalation".to_owned(),
            limit: String::new(),
            bound: 0,
            question: "Code people own would be rewritten by the new code. Keep it, accept the proposal, or adapt it?".to_owned(),
            options,
            proposed: Some(if keep && e.kind == "contract" { "keep" } else { "accept" }.to_owned()),
            about: vec![format!("{}:{}", e.target, e.path), e.kind.clone()],
            attempt: Some(attempt),
            answer: None,
            asked: Some(env.clock.now()),
        });
    }
    super::write(env.root, &record)?;
    Ok(())
}

/// What a person clarified during the flow, in the order they met it (FS-FLOW-29): the clarify
/// links' answers, the judges' and the evaluator's answers, and the flow's own answered
/// questions.
///
/// # Errors
///
/// [`InterviewError`] when a link or a record does not read.
pub fn clarified(
    root: &Path,
    record: &FlowRecord,
) -> Result<(Vec<Clarified>, Vec<Clarified>), InterviewError> {
    let mut out = Vec::new();
    let view = crate::interview::view::View::load(root, record)?;
    for link in view.flow_links() {
        if link.kind != sherpa_brief::model::LinkKind::Clarify {
            continue;
        }
        for (q, a) in crate::write::clarify::answered_pairs(link) {
            let (Some(qt), Some(at)) = (link.turn(q), link.turn(a)) else {
                continue;
            };
            let source = match qt.by {
                sherpa_brief::model::By::G1 | sherpa_brief::model::By::Harmonise => "harmonise",
                sherpa_brief::model::By::Reviser => "reviser",
                sherpa_brief::model::By::Judge => "judge",
                _ => "irWriter",
            };
            out.push(Clarified {
                source: source.to_owned(),
                question: turn_text(qt),
                answer: turn_text(at),
                provenance: format!("answered by {}", author_of(at)),
                about: Vec::new(),
            });
        }
    }
    let mut subjects = crate::write::verify::drafts(record);
    subjects.sort();
    for ir in &subjects {
        if let Some(r) = records::read_findings(root, Gate::G2, ir)? {
            for e in &r.findings {
                for g in &e.answers {
                    out.push(Clarified {
                        source: "judge".to_owned(),
                        question: e.question.as_deref().map_or_else(
                            || e.title.clone(),
                            |q| crate::gate::language::body(q).trim().to_owned(),
                        ),
                        answer: g
                            .reason
                            .clone()
                            .or_else(|| g.chose.clone())
                            .unwrap_or_default(),
                        provenance: format!(
                            "answered by {}",
                            g.author.as_deref().unwrap_or("a person")
                        ),
                        about: e.finding.about.clone(),
                    });
                }
            }
        }
    }
    let mut ev = Vec::new();
    if let Some(r) = records::read_findings(root, Gate::G2, &evaluator::subject(&record.id))? {
        for e in &r.findings {
            for g in &e.answers {
                ev.push(Clarified {
                    source: "evaluator".to_owned(),
                    question: e.question.as_deref().map_or_else(
                        || e.title.clone(),
                        |q| crate::gate::language::body(q).trim().to_owned(),
                    ),
                    answer: g
                        .reason
                        .clone()
                        .or_else(|| g.chose.clone())
                        .unwrap_or_default(),
                    provenance: format!(
                        "answered by {}",
                        g.author.as_deref().unwrap_or("a person")
                    ),
                    about: e.finding.about.clone(),
                });
            }
        }
    }
    for q in &record.questions {
        if let Some(a) = &q.answer {
            out.push(Clarified {
                source: super::drive::source_name(q.by).to_owned(),
                question: q.question.clone(),
                answer: a.text.clone(),
                provenance: format!("answered by {}", a.author),
                about: q.about.clone(),
            });
        }
    }
    Ok((out, ev))
}

fn turn_text(t: &sherpa_brief::model::Turn) -> String {
    use sherpa_brief::model::TurnBody;
    match &t.body {
        TurnBody::Question(q) => q.text.clone(),
        TurnBody::Answer(a) => a.text.clone(),
        other => serde_json::to_value(other)
            .ok()
            .and_then(|v| v.get("text").and_then(|t| t.as_str()).map(str::to_owned))
            .unwrap_or_default(),
    }
}

fn author_of(t: &sherpa_brief::model::Turn) -> String {
    use sherpa_brief::model::TurnBody;
    match &t.body {
        TurnBody::Answer(a) => a.author.clone(),
        _ => "a person".to_owned(),
    }
}

/// The step `stage` (FS-FLOW-28): the shadow policy, then the copy and its programs; the packet
/// when they pass, a question when they do not.
///
/// # Errors
///
/// [`InterviewError`] from the policy, the copy or its programs; a cancellation (exit 4) asks
/// nothing (FS-FLOW-35).
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let record = env.record(id)?;
    let brief = crate::write::current_brief(env, &record)?;
    let irs = held(env.root, &record)?;
    // 07 FS-GATE-39: the shadow policy, each failing condition a question first.
    policy::run(
        env.root,
        id,
        &brief,
        &irs,
        &Limits::from_settings(env.settings),
        env.ids,
    )?;
    if !evaluator::open(env.root, id)?.is_empty() {
        return Ok(());
    }
    let mut record = env.record(id)?;
    let n = record.attempt_number();
    if record.attempts.last().is_none_or(|a| a.n != n) {
        record.attempts.push(Attempt {
            n,
            packet: None,
            inputs: None,
            approval: None,
            green_light: None,
            outcome: None,
            froze: Vec::new(),
        });
        super::write(env.root, &record)?;
    }
    // The ID the green light will take: the copy's freezes name it (07 FS-GATE-36).
    let green_light = RecordId::draw(RecordKind::GreenLight, env.ids);
    let froze = match prepare(env, &record, green_light, None)? {
        Ok(froze) => froze,
        Err(Built::Failed(f)) => return ask_failure(env, id, &f, false),
        Err(Built::Escalated(e)) => return ask_person_code(env, id, &e),
        Err(Built::Asked) => return Ok(()),
        Err(Built::Ready(_)) => Vec::new(),
    };
    let mut checked = match programs(env, &record, green_light, Moment::Staging, None)? {
        Built::Ready(c) => c,
        Built::Failed(f) => return ask_failure(env, id, &f, false),
        Built::Escalated(e) => return ask_person_code(env, id, &e),
        Built::Asked => return Ok(()),
    };
    checked.froze = froze;
    let record = env.record(id)?;
    let packet = packet_of(env, &record, &brief, &irs, &checked)?;
    let hash = packet.stage(env.root, &LanguageRule::new())?;
    env.fail("stage.packet")?;
    let inputs = super::drive::inputs(env.root, &record)?;
    let mut record = env.record(id)?;
    if let Some(a) = record.attempts.last_mut() {
        a.packet = Some(hash);
        a.inputs = Some(inputs);
        a.approval = Some(green_light);
    }
    if !record.staged.contains(&hash) {
        record.staged.push(hash);
    }
    super::write(env.root, &record)?;
    Ok(())
}

/// The green-light packet of `record` from the programs' results `checked` (FS-FLOW-29).
///
/// # Errors
///
/// [`InterviewError`] when a record does not read.
pub fn packet_of(
    env: &Env<'_>,
    record: &FlowRecord,
    brief: &sherpa_brief::Brief,
    irs: &[String],
    checked: &Checked,
) -> Result<GreenLightPacket, InterviewError> {
    let snapshot = Snapshot::read(env.root)?;
    let mut freezes = Vec::new();
    for f in &checked.froze {
        let Some(entry) = snapshot.working.get(&f.ir) else {
            continue;
        };
        let Ok(version) = f.version.parse::<sherpa_ir::version::Version>() else {
            continue;
        };
        let from = snapshot
            .frozen
            .get(&f.ir)
            .and_then(|v| v.keys().rfind(|x| **x < version).copied());
        let level = from.map(|v| {
            if version.major > v.major {
                "major"
            } else if version.minor > v.minor {
                "minor"
            } else {
                "patch"
            }
            .to_owned()
        });
        freezes.push(Freezes {
            ir: f.ir.clone(),
            title: entry.ir.header().title.clone(),
            version: f.version.clone(),
            hash: f.hash,
            level,
        });
    }
    let entries: BTreeSet<String> = brief.entries().iter().map(|e| e.id().to_string()).collect();
    let mut drafts = Snapshot::read(env.root)?;
    drafts.working.retain(|id, _| irs.contains(id));
    let unread = crate::gate::unread::unread(&drafts, &entries);
    let (clarified, evaluator) = clarified(env.root, record)?;
    let mut g2 = BTreeMap::new();
    let mut policy = BTreeMap::new();
    for ir in irs {
        if let Ok(r) = crate::gate::g2::results(env.root, ir) {
            g2.insert(ir.clone(), status_name(r.status));
        }
        if let Some(p) = policy::compute(env.root, ir, &Limits::from_settings(env.settings))? {
            policy.insert(
                ir.clone(),
                serde_json::to_value(p.verdict)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
            );
        }
    }
    let confirmed = record
        .confirmed
        .as_ref()
        .map(|_| brief.hash())
        .transpose()?;
    Ok(GreenLightPacket {
        flow: record.id,
        title: record
            .params
            .intent
            .clone()
            .unwrap_or_else(|| record.title.clone()),
        attempt: record.attempt_number(),
        freezes,
        code: checked.code.clone(),
        targets: checked.targets.clone(),
        brief: confirmed,
        clarified,
        unread,
        fates: crate::flow::code::keep::packet_fates(env.root, record),
        g2,
        g3: checked.g3.clone(),
        g4: checked.g4.clone(),
        policy,
        evaluator,
    })
}

/// The base a staging copy of flow `flow` was made from, when it reads.
#[must_use]
pub fn base(root: &Path, flow: &RecordId) -> Option<Base> {
    let bytes = std::fs::read(root.join(base_path(flow))).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Removes flow `flow`'s staging copy and its base; a machine folder, so a failed removal is
/// cleaned at the next staging.
pub fn remove(root: &Path, flow: &RecordId) {
    let _ = std::fs::remove_dir_all(root.join(copy_dir(flow)));
    let _ = std::fs::remove_dir_all(root.join(crate::flow::code::check::check_dir(flow)));
    let _ = std::fs::remove_file(root.join(crate::flow::code::keep::fates_path(flow)));
    let _ = std::fs::remove_file(root.join(base_path(flow)));
}
