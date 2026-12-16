//! Restore (FS-GEN-18): puts back the bytes the engine knows without a model, for `edited` and
//! `missing` files whose lock entry was validated under the plan's key. Never changes the lock,
//! never calls a model, never removes a file.

use std::path::Path;

use sherpa_base::{Diagnostic, RuleId, Severity};
use sherpa_pack::load::Pack;
use sherpa_pack::model::Writer;
use sherpa_store::{Change, apply};

use super::cache;
use super::drift::drift;
use super::plan::{Plan, State, has_header, header_line};

/// What a restore did.
#[derive(Debug, Default)]
pub struct Restored {
    /// The paths written back.
    pub restored: Vec<String>,
    /// What was left, each named with why: every other drift.
    pub left: Vec<Diagnostic>,
    /// Whether something blocking is left: exit 1.
    pub blocking: bool,
}

fn left(path: &str, state: State, reason: &str) -> Diagnostic {
    let d = if state.blocks() {
        Diagnostic::error(RuleId::new("gen/drift"))
    } else {
        Diagnostic::warning(RuleId::new("gen/drift"))
    };
    d.with("path", path.to_owned())
        .with("state", state.name())
        .with("left", reason.to_owned())
}

/// Restores what needs no model in `plan`, limited to `paths` when given.
///
/// # Errors
///
/// When the apply fails.
pub fn restore(
    root: &Path,
    plan: &Plan,
    pack: &Pack,
    paths: Option<&[String]>,
) -> Result<Restored, sherpa_store::StoreError> {
    let mut out = Restored::default();
    if plan.refused() {
        out.left.extend(plan.diagnostics.iter().cloned());
        out.blocking = true;
        return Ok(out);
    }
    let wanted = |p: &str| paths.is_none_or(|ps| ps.iter().any(|x| x == p));
    let prefix = format!("generated/{}/", plan.target);
    let mut changes = Vec::new();
    for p in &plan.units {
        if !matches!(p.state, State::Edited | State::Missing) || !wanted(&p.unit.path) {
            continue;
        }
        let entry = plan.lock.as_ref().and_then(|l| l.files.get(&p.unit.path));
        let Some(entry) = entry.filter(|e| e.validated_under == p.key) else {
            out.left.push(left(
                &p.unit.path,
                p.state,
                "not validated under the plan's key",
            ));
            continue;
        };
        let bytes = match p.unit.decl.writer {
            Writer::Template | Writer::Data => p.bytes.clone(),
            Writer::Model => cache::lookup(root, &p.key)
                .filter(|c| c.content == entry.content)
                .map(|c| {
                    let line = has_header(pack, &p.unit)
                        .then(|| header_line(pack, &p.unit, &p.key).ok())
                        .flatten();
                    match line {
                        Some(l) => format!("{l}\n{}", c.body).into_bytes(),
                        None => c.body.into_bytes(),
                    }
                }),
        };
        match bytes {
            Some(b) => {
                changes.push(Change::write(format!("{prefix}{}", p.unit.path), b));
                out.restored.push(p.unit.path.clone());
            }
            None => out.left.push(left(&p.unit.path, p.state, "no cached body")),
        }
    }
    if !changes.is_empty() {
        apply(root, &changes)?;
    }
    for d in drift(plan).diagnostics {
        let path = d.params.get("path").cloned().unwrap_or_default();
        if !out.restored.contains(&path)
            && !out.left.iter().any(|l| l.params.get("path") == Some(&path))
        {
            out.left.push(d.with("left", "needs a person"));
        }
    }
    out.blocking = out.left.iter().any(|d| d.severity == Severity::Error);
    Ok(out)
}
