//! Freezing a draft and bumping a frozen file to its next version, each one recorded operation
//! (FS-IR-71, FS-IR-73). Who asks for either is a flow (08-flows.md).

use std::path::Path;

use sherpa_base::{Diagnostic, Hash, RuleId, Severity};

use crate::check::{Context, check};
use crate::hash::content_hash;
use crate::integrity;
use crate::link::link;
use crate::model::Status;
use crate::model::header::Frozen;
use crate::ops::{By, OpError, Provenance, record};
use crate::project::{IR_DIR, Snapshot};
use crate::version::{Level, Version};

/// Why a freeze or bump was refused; nothing was written.
#[derive(Debug, thiserror::Error)]
pub enum LifecycleError {
    /// No working file has the ID.
    #[error("no IR file `{0}`")]
    NotFound(String),
    /// The file is already frozen.
    #[error("`{0}` is already frozen")]
    Frozen(String),
    /// The content changed since the person saw it.
    #[error("the content hash is not the one shown")]
    Stale,
    /// Located refusals: the file's errors, unfrozen providers (`ir/freeze/provider`), or a bump of a
    /// draft (`ir/bump/draft`).
    #[error("refused: {}", .0.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>().join(", "))]
    Refused(Vec<Diagnostic>),
    /// Recording or writing failed.
    #[error(transparent)]
    Op(#[from] OpError),
}

/// The path of a frozen copy.
#[must_use]
pub fn frozen_path(id: &str, version: Version) -> String {
    format!("{IR_DIR}/frozen/{id}/{version}.yaml")
}

/// Freezes the draft `id` on the act `act` made at `at` over the content hash `shown`: one operation
/// `by: freeze`, then the frozen copy with the same bytes. Returns the content hash.
///
/// # Errors
///
/// [`LifecycleError`]: refused with nothing written when the file is not a draft, its content is not
/// `shown`, it has an error, or a provider it resolves to is not frozen.
pub fn freeze(
    root: &Path,
    snapshot: &Snapshot,
    context: &Context,
    id: &str,
    act: &str,
    at: &str,
    shown: &Hash,
) -> Result<Hash, LifecycleError> {
    let entry = snapshot
        .working
        .get(id)
        .ok_or_else(|| LifecycleError::NotFound(id.to_owned()))?;
    if entry.ir.header().status == Status::Frozen {
        return Err(LifecycleError::Frozen(id.to_owned()));
    }
    let hash = content_hash(&entry.data).map_err(OpError::from)?;
    if &hash != shown {
        return Err(LifecycleError::Stale);
    }
    let mut refusals: Vec<Diagnostic> = check(snapshot, context)
        .into_iter()
        .chain(integrity::check(snapshot))
        .filter(|d| d.severity == Severity::Error && d.file.as_deref() == Some(&entry.path))
        .collect();
    let mut sink = Vec::new();
    let links = link(snapshot, &mut sink);
    for (i, req) in entry.ir.header().requires.iter().enumerate() {
        let frozen = links
            .get(id, &req.alias)
            .is_some_and(|r| r.provider.ir.header().status == Status::Frozen);
        if !frozen {
            refusals.push(
                Diagnostic::error(RuleId::new("ir/freeze/provider"))
                    .at(&entry.path, None)
                    .pointer(format!("/requires/{i}"))
                    .with("ir", req.ir.as_str()),
            );
        }
    }
    if !refusals.is_empty() {
        return Err(LifecycleError::Refused(refusals));
    }
    let mut ir = entry.ir.clone();
    let header = ir.header_mut();
    header.status = Status::Frozen;
    header.frozen = Some(Frozen {
        hash: hash.to_string(),
        act: act.to_owned(),
        at: at.to_owned(),
    });
    let version = header.version;
    let after = ir
        .to_json()
        .map_err(|e| OpError::Invalid(vec![json_error(&e)]))?;
    let provenance = Provenance {
        at: Some(at.to_owned()),
        ..Provenance::default()
    };
    let (_, text) = record(root, id, Some(&entry.data), &after, By::Freeze, provenance)?;
    sherpa_store::write_atomic(&root.join(frozen_path(id, version)), text.as_bytes())
        .map_err(OpError::from)?;
    Ok(hash)
}

fn json_error(e: &serde_json::Error) -> Diagnostic {
    Diagnostic::error(RuleId::new("ir/deserialize")).with("reason", e.to_string())
}

/// What a dependent must do after a bump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// The new version is in its range: link again.
    LinkAgain,
    /// It is not: the dependent needs a new version of its own, through G2.
    NewVersion,
}

/// One dependent of a bumped file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Impact {
    /// The dependent's IR ID.
    pub ir: String,
    /// The alias it requires the bumped file as.
    pub alias: String,
    /// What it must do.
    pub action: Action,
}

/// What a bump did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bumped {
    /// The new working version.
    pub version: Version,
    /// The dependents and what each must do.
    pub impact: Vec<Impact>,
}

/// Opens the next version of the frozen file `id` at `level` as a draft: one operation `by: bump`
/// from the frozen copy's data (FS-IR-73).
///
/// # Errors
///
/// [`LifecycleError::Refused`] with `ir/bump/draft` for a draft; recording errors otherwise.
pub fn bump(
    root: &Path,
    snapshot: &Snapshot,
    id: &str,
    level: Level,
    provenance: Provenance,
) -> Result<Bumped, LifecycleError> {
    let entry = snapshot
        .working
        .get(id)
        .ok_or_else(|| LifecycleError::NotFound(id.to_owned()))?;
    if entry.ir.header().status == Status::Draft {
        return Err(LifecycleError::Refused(vec![
            Diagnostic::error(RuleId::new("ir/bump/draft"))
                .at(&entry.path, None)
                .pointer("/status"),
        ]));
    }
    let mut ir = entry.ir.clone();
    let header = ir.header_mut();
    header.version = header.version.bump(level);
    header.status = Status::Draft;
    header.frozen = None;
    let version = header.version;
    let after = ir
        .to_json()
        .map_err(|e| OpError::Invalid(vec![json_error(&e)]))?;
    record(root, id, Some(&entry.data), &after, By::Bump, provenance)?;
    let impact = snapshot
        .working
        .iter()
        .flat_map(|(dependent, e)| {
            e.ir.header()
                .requires
                .iter()
                .filter(|r| r.ir == id)
                .map(move |r| Impact {
                    ir: dependent.clone(),
                    alias: r.alias.clone(),
                    action: if r.version.contains(version) {
                        Action::LinkAgain
                    } else {
                        Action::NewVersion
                    },
                })
        })
        .collect();
    Ok(Bumped { version, impact })
}
