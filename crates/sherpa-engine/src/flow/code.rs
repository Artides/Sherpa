//! The code flow (FS-FLOW-38…52): a person's edit of one target's generated code. This part
//! builds its start (FS-FLOW-38, FS-FLOW-39): the diff kept with the flow, the touched units found
//! from the target's lock, the person's bytes hashed as they are on disk, the feature they belong
//! to held. The route (token, neutral, backport), the reader and the fates are not built yet: a
//! code flow waits for a person to park or close it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, RecordId, RuleId};

use super::start::{Request, held_by, holder, open_record};
use super::{Entry, FlowRecord, Params};
use crate::interview::status::{Act, Phase, Status};
use crate::interview::{Env, InterviewError, Settings};

/// A diff path outside the target's root, or naming no generated file (FS-FLOW-04, exit 5).
pub const PATHS: RuleId = RuleId::new("diff/paths");
/// A diff touching no unit of the lock, or only test units (FS-FLOW-38, exit 5).
pub const NO_UNIT: RuleId = RuleId::new("diff/no-unit");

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

fn refused(rule: RuleId, key: &str, value: String) -> InterviewError {
    InterviewError::refused(Diagnostic::error(rule).with(key, value))
}

/// Starts a code flow (FS-FLOW-38): every check first, then the diff and the record.
///
/// # Errors
///
/// `flow/target` (exit 2); `diff/paths`, `diff/no-unit`, `flow/held` (exit 5); a write error.
pub fn start(env: &Env<'_>, r: &Request, entry: Entry) -> Result<RecordId, InterviewError> {
    if entry == Entry::Unit {
        // FS-FLOW-51 is not built yet.
        return Err(InterviewError::usage(super::ENTRY));
    }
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
    let paths = diff_paths(&diff, &target);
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
    let mut irs: Vec<String> = Vec::new();
    let mut units = 0;
    for p in &paths {
        let outside = p.starts_with('/') || p.split('/').any(|s| s == "..");
        let Some(entry) = lock.files.get(p).filter(|_| !outside) else {
            return Err(refused(PATHS, "path", p.clone()));
        };
        let decl = entry.unit.split('/').nth(1).unwrap_or_default();
        if tests.contains(decl) {
            continue;
        }
        units += 1;
        let bytes = std::fs::read(tree.join(p)).unwrap_or_default();
        files.insert(p.clone(), Hash::of_bytes(&bytes));
        if entry.writer == "model"
            && let Some(ir) = &entry.ir
            && !irs.contains(ir)
        {
            irs.push(ir.clone());
        }
    }
    if paths.is_empty() || units == 0 {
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
    let title = format!("A change of the generated code of {target}");
    let mut record = open_record(env, Entry::Diff, &title, &brief, params, &r.author)?;
    record.code = Some(CodeState { target, files, irs });
    let dir = env.root.join(super::record_path(&record.id));
    let dir = dir.with_extension("");
    sherpa_store::write_atomic(&dir.join("diff.patch"), diff.as_bytes())?;
    super::write(env.root, &record)?;
    env.fail("start.record")?;
    Ok(record.id)
}

/// The status of a code flow: its route is not built yet, so it waits for a person to park or
/// close it (FS-FLOW-08: never neither a step nor a wait).
///
/// # Errors
///
/// None yet.
pub fn status(
    _root: &std::path::Path,
    _record: &FlowRecord,
    _settings: &Settings,
) -> Result<Status, InterviewError> {
    let mut st = super::spec::empty(Phase::Diff);
    st.waiting = Some(super::spec::wait(
        vec![Act::DecideFlow],
        "This engine does not take a change of generated code further yet; park or close the flow.",
    ));
    Ok(st)
}

/// `flow.decide continue` on the exception packet (FS-FLOW-48).
///
/// # Errors
///
/// A write error.
pub fn continued(
    _env: &Env<'_>,
    _id: &RecordId,
    _author: &str,
) -> Result<crate::interview::acts::Acted, InterviewError> {
    // The exception packet is not built yet: nothing waits for `continue`.
    Err(InterviewError::refused(
        Diagnostic::error(crate::interview::NOT_WAITING).with("act", "flow.decide continue"),
    ))
}

/// Runs a step of the code flow.
///
/// # Errors
///
/// Not yet.
pub fn run(
    _env: &Env<'_>,
    _id: &RecordId,
    _step: &crate::interview::status::Next,
) -> Result<(), InterviewError> {
    Ok(())
}
