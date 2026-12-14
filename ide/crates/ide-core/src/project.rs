//! One project as the IDE holds it: what the engine said (`workspace.state`, `drift.check`, `approvers.list`, the status
//! of each flow) and the files of `generated/` and `native/`, which the IDE lists itself (the engine sends no event for
//! them, follow-up F-05).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sherpa_protocol::Signing;

use crate::model::{Approvers, DriftEntry, FlowStatus, Inbox, WorkspaceState};

/// Folders under `generated/` and `native/` that are build output or tool state, never shown.
const SKIPPED: [&str; 11] =
    [".build", "build", ".gradle", ".swiftpm", ".kotlin", "DerivedData", "node_modules", ".idea", ".DS_Store", "xcuserdata", ".cxx"];

#[derive(Debug, Clone, Default)]
pub struct Project {
    pub root: PathBuf,
    /// Whether the root holds `.sherpa/`; the engine serves a folder without it as an empty project.
    pub has_sherpa: bool,
    pub state: WorkspaceState,
    pub drift: Vec<DriftEntry>,
    pub approvers: Approvers,
    /// The status of each flow that is not over, by ID.
    pub flows: BTreeMap<String, FlowStatus>,
    /// `inbox.list`.
    pub inbox: Inbox,
    /// Paths from the root (`generated/ios/...`), by target, sorted.
    pub generated: BTreeMap<String, Vec<String>>,
    pub native: BTreeMap<String, Vec<String>>,
}

/// Whether signing acts are offered, and if not, the reason shown beside them (plan 5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigningState {
    Enabled { key: PathBuf },
    Disabled { reason: String },
}

impl Project {
    pub fn name(&self) -> String {
        self.state.briefs.first().map(|b| b.id.clone()).unwrap_or_else(|| {
            self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.root.display().to_string())
        })
    }

    /// The drift entry of a file, by its path from the root.
    pub fn drift_of(&self, path: &str) -> Option<&DriftEntry> {
        self.drift.iter().find(|d| d.path == path)
    }

    /// The count of what waits for a person: open inbox entries and flows waiting for someone.
    pub fn needs_you(&self) -> usize {
        self.state.inbox.iter().filter(|e| e.status == "open").count() + self.flows.values().filter(|f| f.waiting.is_some()).count()
    }

    /// Signing is offered when the connection can sign, a trusted approvers file is there, and a key path is set that
    /// names a file. Checked in that order; the first reason is the one shown.
    pub fn signing(&self, connection: Signing, key: Option<&Path>) -> SigningState {
        if connection == Signing::None {
            return SigningState::Disabled {
                reason: "This connection cannot sign: the engine is not on this machine. Sign from a local connection.".into(),
            };
        }
        if !self.approvers.ok {
            let why = if self.approvers.problems.is_empty() {
                "the approvers file is not trusted here".to_string()
            } else {
                self.approvers.problems.join("; ")
            };
            return SigningState::Disabled { reason: format!("Signing is disabled: {why}.") };
        }
        let Some(key) = key else {
            return SigningState::Disabled { reason: "No signing key is set: choose the path of your key in Settings.".into() };
        };
        if !key.is_file() {
            return SigningState::Disabled { reason: format!("The signing key {} is not a file.", key.display()) };
        }
        SigningState::Enabled { key: key.to_path_buf() }
    }
}

/// The files under `<root>/<folder>/<target>/`, by target, as paths from the root with `/`.
pub fn list_files(root: &Path, folder: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let Ok(targets) = std::fs::read_dir(root.join(folder)) else { return out };
    for target in targets.flatten() {
        let path = target.path();
        if !path.is_dir() {
            continue;
        }
        let name = target.file_name().to_string_lossy().into_owned();
        if SKIPPED.contains(&name.as_str()) {
            continue;
        }
        let mut files = Vec::new();
        walk(root, &path, &mut files);
        files.sort();
        out.insert(name, files);
    }
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if SKIPPED.contains(&name.to_string_lossy().as_ref()) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            walk(root, &path, out);
        } else if let Ok(relative) = path.strip_prefix(root) {
            out.push(relative.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_skips_build_output() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for p in ["generated/ios/App/A.swift", "generated/ios/.build/x.o", "generated/android/app/build/y", "generated/android/app/B.kt"] {
            std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
            std::fs::write(root.join(p), "").unwrap();
        }
        let files = list_files(root, "generated");
        assert_eq!(files["ios"], vec!["generated/ios/App/A.swift"]);
        assert_eq!(files["android"], vec!["generated/android/app/B.kt"]);
        assert!(list_files(root, "native").is_empty());
    }

    #[test]
    fn signing_says_why_it_is_off() {
        let dir = tempfile::tempdir().unwrap();
        let key = dir.path().join("id");
        std::fs::write(&key, "").unwrap();
        let mut project = Project::default();
        let off = |s: SigningState| match s {
            SigningState::Disabled { reason } => reason,
            SigningState::Enabled { .. } => panic!("enabled"),
        };
        assert!(off(project.signing(Signing::None, Some(&key))).contains("cannot sign"));
        project.approvers.problems = vec!["there is no approvers file: .sherpa/approvers/0001.yaml".into()];
        assert!(off(project.signing(Signing::Local, Some(&key))).contains("there is no approvers file"));
        project.approvers.ok = true;
        assert!(off(project.signing(Signing::Local, None)).contains("No signing key"));
        assert!(off(project.signing(Signing::Local, Some(&dir.path().join("missing")))).contains("not a file"));
        assert_eq!(project.signing(Signing::Local, Some(&key)), SigningState::Enabled { key });
    }
}
