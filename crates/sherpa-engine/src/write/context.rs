//! What a writer call reads (FS-WRITE-02, FS-WRITE-23), and the contexts refused before a call.
//!
//! A context is assembled by program from an allowlist: the confirmed brief, the decision log's
//! `spec` entries and the `code` entries that touch an element of the files written, the
//! conventions, the project's assets, the IR files already written, the team's rules. It never
//! holds a link of the brief, a path or a body of a person's code (`generated/`, `native/`,
//! `.sherpa/units/`), a run log, the meter or a finding; [`refuse`] checks the assembled blocks
//! before any call.

use std::collections::BTreeSet;
use std::path::Path;

use sherpa_base::Diagnostic;
use sherpa_brief::Brief;
use sherpa_brief::model::Side;
use sherpa_brief::write::{BRIEFS_DIR, CONVENTIONS, decisions_path};
use sherpa_model::Block;

use super::{CONTEXT_REFUSED, PERSON_CONTEXT};
use crate::interview::{InterviewError, prompt};

/// The folders of a person's code and of generated code: never read by a writer (09 FS-GEN-38).
pub const PERSON_PATHS: [&str; 3] = ["generated/", "native/", ".sherpa/units/"];

/// The folders whose files are never a writer's input: run logs, the meter, findings, reports.
const MACHINE_PATHS: [&str; 5] = [
    ".sherpa/runs/",
    ".sherpa/meter",
    ".sherpa/findings/",
    ".sherpa/verdicts/",
    ".sherpa/reports/",
];

/// The folders that hold the project's asset files (02 FS-IR-80).
const ASSET_DIRS: [&str; 3] = ["strings", "tokens", "assets"];

/// Refuses a context before its call (FS-WRITE-02): a data element whose source or text names a
/// path of a person's code is `gen/person-context`; one whose source is a link of the brief, a run
/// log, the meter or a finding is `write/context-refused`. Both exit 5.
///
/// # Errors
///
/// [`InterviewError::Refused`] with the first refusal found.
pub fn refuse(blocks: &[Block]) -> Result<(), InterviewError> {
    for block in blocks {
        let Block::Data { source, text, .. } = block else {
            continue;
        };
        // An IR file names where a hand-written module lives (a binding's `module`): that is the
        // IR's own content. Every other element is refused when its text names such a path.
        let ir_file = source.starts_with(&format!("{}/", sherpa_ir::project::IR_DIR));
        if let Some(path) = PERSON_PATHS
            .iter()
            .find(|p| source.starts_with(*p) || (!ir_file && names_path(text, p)))
        {
            return Err(InterviewError::refused(
                Diagnostic::error(PERSON_CONTEXT)
                    .with("source", source.clone())
                    .with("path", (*path).to_owned()),
            ));
        }
        if is_link(source) || MACHINE_PATHS.iter().any(|p| source.starts_with(p)) {
            return Err(InterviewError::refused(
                Diagnostic::error(CONTEXT_REFUSED).with("source", source.clone()),
            ));
        }
    }
    Ok(())
}

/// Whether `text` names a path under `prefix`: the prefix not preceded by a character of a word
/// or of a path.
fn names_path(text: &str, prefix: &str) -> bool {
    text.match_indices(prefix).any(|(i, _)| {
        text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')))
    })
}

/// Whether `source` is a link file of a brief (`.sherpa/briefs/<brief>.<n>.<kind>.yaml`).
fn is_link(source: &str) -> bool {
    let Some(name) = source.strip_prefix(&format!("{BRIEFS_DIR}/")) else {
        return false;
    };
    let parts: Vec<&str> = name.split('.').collect();
    parts.len() == 4 && parts[1].parse::<u32>().is_ok() && parts[3] == "yaml"
}

/// The data elements every writer of `brief` reads (FS-WRITE-02): the brief, the decision log's
/// `spec` entries and the `code` entries touching an element of `touching`, the conventions, the
/// team's rules and the project's assets but those in `unseen` (the catalogues a stopped run of
/// the same turn wrote, so the call run again is the same call).
///
/// # Errors
///
/// [`InterviewError`] when the brief has no canonical text or the decision log does not read.
pub fn author_blocks(
    root: &Path,
    brief: &Brief,
    touching: &BTreeSet<String>,
    unseen: &BTreeSet<String>,
) -> Result<Vec<Block>, InterviewError> {
    let mut out = vec![
        Block::Text {
            text: "The confirmed brief:".into(),
        },
        prompt::brief_block(brief)?,
    ];
    if let Some(log) = decision_block(root, &brief.id, touching)? {
        out.push(Block::Text {
            text: "The decisions a writer reads:".into(),
        });
        out.push(log);
    }
    if let Ok(text) = std::fs::read_to_string(root.join(CONVENTIONS)) {
        out.push(Block::Text {
            text: "The conventions:".into(),
        });
        out.push(Block::data(CONVENTIONS, text));
    }
    let rules = prompt::rule_blocks(root);
    if !rules.is_empty() {
        out.push(Block::Text {
            text: "The team's rules:".into(),
        });
        out.extend(rules);
    }
    let assets: Vec<String> = assets(root)
        .into_iter()
        .filter(|a| !unseen.iter().any(|u| a.starts_with(&format!("{u} "))))
        .collect();
    if !assets.is_empty() {
        out.push(Block::Text {
            text: format!(
                "The project's asset files (path, format):\n{}",
                assets.join("\n")
            ),
        });
    }
    Ok(out)
}

/// The decision log's entries a writer of the files touching `touching` reads: every `spec` entry,
/// and the `code` entries that touch one of them; `None` when the log is missing or empty.
fn decision_block(
    root: &Path,
    brief: &str,
    touching: &BTreeSet<String>,
) -> Result<Option<Block>, InterviewError> {
    let path = decisions_path(brief);
    let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
        return Ok(None);
    };
    let read = sherpa_brief::load::read_decisions(&text, &path);
    let Some(mut log) = read.value.map(|l| crate::flow::seal::log_counted(root, l)) else {
        return Err(InterviewError::Record(Box::new(
            read.diagnostics
                .into_iter()
                .next()
                .unwrap_or_else(|| Diagnostic::error(sherpa_brief::load::UNREADABLE)),
        )));
    };
    log.entries.retain(|d| {
        d.side == Side::Spec
            || d.touches.iter().any(|t| {
                touching
                    .iter()
                    .any(|f| t == f || t.starts_with(&format!("{f}/")))
            })
    });
    if log.entries.is_empty() {
        return Ok(None);
    }
    let text = prompt_text(&log)?;
    Ok(Some(Block::data(path, text)))
}

/// The decision log as a prompt reads it: who decided is a person's identity, kept in the log and
/// never in a prompt (11 FS-MODEL-34).
///
/// # Errors
///
/// [`InterviewError::Record`] when the log has no text form.
pub(crate) fn prompt_text(
    log: &sherpa_brief::model::DecisionLog,
) -> Result<String, InterviewError> {
    let unreadable = |reason: String| {
        InterviewError::Record(Box::new(
            Diagnostic::error(sherpa_brief::load::UNREADABLE).with("reason", reason),
        ))
    };
    let mut value = serde_json::to_value(log).map_err(|e| unreadable(e.to_string()))?;
    if let Some(entries) = value
        .get_mut("entries")
        .and_then(serde_json::Value::as_array_mut)
    {
        for e in entries {
            if let Some(o) = e.as_object_mut() {
                o.remove("author");
            }
        }
    }
    sherpa_text::to_yaml(&value).map_err(|e| unreadable(e.to_string()))
}

/// The decision log of `brief` as a prompt reads it, when it exists and reads.
#[must_use]
pub(crate) fn decisions_text(root: &Path, brief: &str) -> Option<String> {
    let path = decisions_path(brief);
    let text = std::fs::read_to_string(root.join(&path)).ok()?;
    let log = sherpa_brief::load::read_decisions(&text, &path).value?;
    prompt_text(&crate::flow::seal::log_counted(root, log)).ok()
}

/// The project's asset files, `path (format)`, sorted.
fn assets(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for dir in ASSET_DIRS {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        for e in entries.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let format = match Path::new(&name).extension().and_then(|x| x.to_str()) {
                Some("csv") => "strings",
                Some("json") if name.ends_with(".tokens.json") => "dtcg",
                Some("riv") => "rive",
                Some("json") => "lottie",
                Some("svg") => "vector",
                Some("png") => "png",
                _ => continue,
            };
            out.push(format!("{dir}/{name} ({format})"));
        }
    }
    out.sort();
    out
}

/// The working IR files of the project whose IDs are in `ids`, each as a data element by path.
#[must_use]
pub fn file_blocks(root: &Path, ids: &[String]) -> Vec<Block> {
    ids.iter()
        .filter_map(|id| {
            let path = sherpa_ir::ops::working_path(id);
            std::fs::read_to_string(root.join(&path))
                .ok()
                .map(|text| Block::data(path, text))
        })
        .collect()
}
