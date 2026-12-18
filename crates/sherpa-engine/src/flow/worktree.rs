//! A code flow in a git worktree (08-flows.md FS-FLOW-61; readings of 2026-12-18 (M10)).
//!
//! `flow.start {kind: code, …, worktree}` checks that the work the flow rests on is committed,
//! creates a worktree from `HEAD` on the flow's branch, carries the person's edit into it, writes
//! the flow record there and a stub of it in the main tree. The engine never removes a worktree,
//! never commits and never merges.

use std::path::{Path, PathBuf};

use sherpa_base::{Diagnostic, RuleId};

use super::code::CodeState;
use super::start::{Request, branch_name, git};
use super::{FlowRecord, State};
use crate::interview::{Env, InterviewError};

/// A worktree from work that is not committed (exit 5): the files are named.
pub const UNCOMMITTED: RuleId = RuleId::new("worktree/uncommitted");
/// A worktree folder that exists already (exit 5).
pub const EXISTS: RuleId = RuleId::new("worktree/exists");

/// The worktree folder `folder` names, read from the project's root when relative.
#[must_use]
pub fn folder_of(root: &Path, folder: &str) -> PathBuf {
    let p = Path::new(folder);
    if p.is_absolute() {
        p.to_owned()
    } else {
        root.join(p)
    }
}

/// The checks of a worktree start, made before anything is written (FS-FLOW-01): a git
/// repository, no branch asked beside it, the folder free, and nothing uncommitted under
/// `.sherpa/` or the target's root but the edit's own files (`own`, relative to the project).
///
/// # Errors
///
/// `flow/entry` (exit 2) with `branch`; `flow/no-git`, `worktree/exists`, `worktree/uncommitted`
/// (exit 5); `flow/git` when git cannot say.
pub fn check(
    env: &Env<'_>,
    r: &Request,
    target: &str,
    own: &[String],
) -> Result<(), InterviewError> {
    let Some(folder) = r.worktree.as_deref() else {
        return Ok(());
    };
    if r.branch {
        return Err(InterviewError::Usage(Box::new(
            Diagnostic::error(super::ENTRY).with("given", "branch, worktree"),
        )));
    }
    if super::start::head_commit(env.root).is_none() {
        return Err(InterviewError::refused(Diagnostic::error(
            super::start::NO_GIT,
        )));
    }
    if folder_of(env.root, folder).exists() {
        return Err(InterviewError::refused(
            Diagnostic::error(EXISTS).with("worktree", folder),
        ));
    }
    let tree = format!("generated/{target}");
    let root = env.root.to_string_lossy();
    let out = git(
        env,
        &[
            "-C",
            &root,
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            ".sherpa",
            &tree,
        ],
    )?;
    let dirty: Vec<String> = changed(&out)
        .into_iter()
        .filter(|p| !own.contains(p) && !machine(p))
        .collect();
    if dirty.is_empty() {
        Ok(())
    } else {
        Err(InterviewError::refused(
            Diagnostic::error(UNCOMMITTED).with("files", dirty.join(", ")),
        ))
    }
}

/// Whether `path` (relative to the project) is a machine file of `.sherpa/` (01 FS-REC-01): never
/// committed, so never uncommitted work, whether or not a `.gitignore` says so yet.
fn machine(path: &str) -> bool {
    path.strip_prefix(".sherpa/")
        .is_some_and(|rel| crate::records::class_of(rel) == Some(crate::records::Class::Machine))
}

/// The paths `git status --porcelain=v1 -z` names, both sides of a rename.
fn changed(out: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    while let Some(f) = fields.next() {
        let (code, path) = f.split_at(f.len().min(3));
        paths.push(path.to_owned());
        if (code.starts_with('R') || code.starts_with('C'))
            && let Some(from) = fields.next()
        {
            paths.push(from.to_owned());
        }
    }
    paths
}

/// Opens flow `record` in the worktree `folder`: the worktree on `flow/<id>` from `HEAD`, the
/// person's edit (`own`, relative to the project) carried in as the main tree holds it, the diff
/// kept beside the record, the base computed there, the record written there, and the stub in the
/// main tree.
///
/// # Errors
///
/// `flow/git` when git refuses; a write error.
pub fn open(
    env: &Env<'_>,
    mut record: FlowRecord,
    folder: &str,
    own: &[String],
    diff: Option<&str>,
) -> Result<FlowRecord, InterviewError> {
    let at = folder_of(env.root, folder);
    let root = env.root.to_string_lossy();
    let at_text = at.to_string_lossy();
    git(
        env,
        &[
            "-C",
            &root,
            "worktree",
            "add",
            "-q",
            "-b",
            &branch_name(&record.id),
            &at_text,
            "HEAD",
        ],
    )?;
    for p in own {
        let bytes = std::fs::read(env.root.join(p)).map_err(|e| {
            InterviewError::Record(Box::new(
                Diagnostic::error(super::UNREADABLE)
                    .with("path", p.clone())
                    .with("reason", e.to_string()),
            ))
        })?;
        sherpa_store::write_atomic(&at.join(p), &bytes)?;
    }
    if let Some(diff) = diff {
        let dir = at.join(super::record_path(&record.id)).with_extension("");
        sherpa_store::write_atomic(&dir.join("diff.patch"), diff.as_bytes())?;
    }
    record.base = super::start::base_of(&at)?;
    record.worktree = Some(folder.to_owned());
    super::write(&at, &record)?;
    let stub = stub(&record);
    super::write(env.root, &stub)?;
    Ok(record)
}

/// The main tree's stub of `record` (FS-FLOW-61): state `elsewhere`, the worktree's folder, the
/// flow's ID, kind, title, author and brief, and what it holds (its target and IR files).
#[must_use]
pub fn stub(record: &FlowRecord) -> FlowRecord {
    let mut stub = FlowRecord {
        state: State::Elsewhere,
        questions: Vec::new(),
        writing: super::Writing::default(),
        dependents: Vec::new(),
        confirmations: Vec::new(),
        staged: Vec::new(),
        attempts: Vec::new(),
        running: None,
        steps: Vec::new(),
        outcome: None,
        intents: Vec::new(),
        parked: None,
        decided: Vec::new(),
        ..record.clone()
    };
    stub.code = record.code.as_ref().map(|c| CodeState {
        target: c.target.clone(),
        irs: c.irs.clone(),
        ..CodeState::default()
    });
    stub
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn porcelain_names_both_sides_of_a_rename() {
        let out = " M .sherpa/config.yaml\0R  new.txt\0old.txt\0?? generated/ios/x.swift\0";
        assert_eq!(
            changed(out),
            [
                ".sherpa/config.yaml",
                "new.txt",
                "old.txt",
                "generated/ios/x.swift"
            ]
        );
    }
}
