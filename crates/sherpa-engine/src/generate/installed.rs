//! What a process composes generation from on a real project: the installed packs
//! (10-packs.md FS-PACK-02), the repair bounds (09-generation.md FS-GEN-32) and the plan's
//! settings, all read from the project's files. Tests build the same values from stand-ins.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId, Severity};
use sherpa_model::{ModelConfig, Role};
use sherpa_pack::load::Pack;

use super::key::Process;
use super::plan::Settings;
use super::run::Limits;

/// The folder of the installed packs, relative to the project.
pub const PACKS_DIR: &str = ".sherpa/packs";

/// The installed pack of each target that has one and loads without an error (FS-PACK-02,
/// FS-PACK-03); each other target's errors, with `pack/missing` for a target with no folder.
#[must_use]
pub fn packs(root: &Path, targets: &[String]) -> (BTreeMap<String, Pack>, Vec<Diagnostic>) {
    let mut out = BTreeMap::new();
    let mut found = Vec::new();
    for target in targets {
        let dir = root.join(PACKS_DIR).join(target);
        if !dir.is_dir() {
            found.push(
                Diagnostic::error(RuleId::new("pack/missing")).with("target", target.as_str()),
            );
            continue;
        }
        let (files, mut read) = match sherpa_pack::read_folder(&dir) {
            Ok(r) => r,
            Err(e) => {
                found.push(
                    Diagnostic::error(RuleId::new("pack/missing"))
                        .with("target", target.as_str())
                        .with("why", e.to_string()),
                );
                continue;
            }
        };
        let loaded = sherpa_pack::load(files, Some(target));
        read.extend(loaded.diagnostics);
        let errors: Vec<Diagnostic> = read
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        match loaded.pack {
            Some(p) if errors.is_empty() => {
                out.insert(target.clone(), p);
            }
            _ => found.extend(errors),
        }
    }
    (out, found)
}

/// The repair bounds of `.sherpa/config.yaml`'s `limits` (FS-GEN-32): `implementerAttempts`,
/// `escalationAttempts` and `implementerTurns`, each at least 1, 3 / 2 / 30 when unsaid.
// spec: FS-GEN-32
#[must_use]
pub fn limits(config: &Value) -> Limits {
    let d = Limits::default();
    let get = |k: &str, or: u32| {
        config["limits"][k]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n >= 1)
            .unwrap_or(or)
    };
    Limits {
        implementer_attempts: get("implementerAttempts", d.implementer_attempts),
        escalation_attempts: get("escalationAttempts", d.escalation_attempts),
        turns: get("implementerTurns", d.turns),
    }
}

/// The configuration's `targets` (13 FS-REL-01): a list of target names, in order. Any other
/// form names no target (reading of 2026-12-18 (M10)); the release side reports it.
#[must_use]
pub fn targets(config: &Value) -> Vec<String> {
    config
        .get("targets")
        .and_then(Value::as_array)
        .map_or_default(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
}

/// The plan's settings on a project (FS-GEN-10's process half): the configuration's targets, the
/// implementer's resolved model and the versions of its prompt files.
#[must_use]
pub fn settings(config: &Value, models: Option<&ModelConfig>) -> Settings {
    let targets = targets(config);
    let model = models
        .and_then(|m| m.resolve(Role::Implementer, None).ok())
        .map_or_default(|r| r.model);
    Settings {
        targets,
        process: Process {
            model,
            prompts: super::model::prompt_versions(),
            team: None,
        },
        ..Settings::default()
    }
}

/// `pack install <target>` with the folder already there and no `force` (exit 5).
pub const INSTALLED: RuleId = RuleId::new("pack/installed");
/// `pack install <target>` for a target the engine has no pack for (exit 2).
pub const NO_ENGINE_PACK: RuleId = RuleId::new("pack/unknown");

/// `pack install <target> [force]` (FS-PACK-02): copies the engine's pack `files` for `target`
/// into `.sherpa/packs/<target>/`. An installed folder is refused (`pack/installed`) unless
/// `force`, and then replaced whole: the new folder is written beside it and put in its place.
/// The one command that writes under `.sherpa/packs/`. Returns the paths written, in order.
///
/// # Errors
///
/// `pack/unknown` when `files` is empty; `pack/installed`; `io/failed` when a file cannot be
/// written.
pub fn install(
    root: &Path,
    target: &str,
    files: &BTreeMap<String, Vec<u8>>,
    force: bool,
) -> Result<Vec<String>, Box<Diagnostic>> {
    if files.is_empty() {
        return Err(Box::new(
            Diagnostic::error(NO_ENGINE_PACK).with("target", target),
        ));
    }
    let dir = root.join(PACKS_DIR).join(target);
    if dir.exists() && !force {
        return Err(Box::new(
            Diagnostic::error(INSTALLED).with("target", target),
        ));
    }
    let io = |e: &dyn std::fmt::Display| {
        Box::new(
            Diagnostic::error(RuleId::new("io/failed"))
                .with("target", target)
                .with("why", e.to_string()),
        )
    };
    let fresh = root.join(PACKS_DIR).join(format!("{target}.sherpa-tmp"));
    if fresh.exists() {
        std::fs::remove_dir_all(&fresh).map_err(|e| io(&e))?;
    }
    let mut written = Vec::new();
    for (rel, bytes) in files {
        if rel.split('/').any(|p| p == ".." || p.is_empty()) {
            return Err(io(&format!("a pack path leaves its folder: {rel}")));
        }
        sherpa_store::write_atomic(&fresh.join(rel), bytes).map_err(|e| io(&e))?;
        written.push(format!("{PACKS_DIR}/{target}/{rel}"));
    }
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| io(&e))?;
    }
    std::fs::rename(&fresh, &dir).map_err(|e| io(&e))?;
    Ok(written)
}
