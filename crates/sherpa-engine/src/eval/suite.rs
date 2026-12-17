//! The suite: the engine's cases, built in like its prompt files (12 FS-EVAL-09, FS-EVAL-10), and
//! the project's own (FS-EVAL-14).

use std::path::Path;

use sherpa_base::Diagnostic;
use sherpa_model::Role;

use super::case::{CASE_INVALID, Case, Origin, load};

/// Where a project's own cases live (FS-EVAL-14).
pub const PROJECT_CASES: &str = ".sherpa/evals/cases";

/// The engine's case files, by name: CR-1 §8's cases on Lend (FS-EVAL-10, FS-APP-33).
pub const ENGINE_CASES: &[(&str, &str)] = &[
    (
        "lend-interview-functional-exhausted.yaml",
        include_str!("../../evals/lend-interview-functional-exhausted.yaml"),
    ),
    (
        "lend-interview-functional-deep.yaml",
        include_str!("../../evals/lend-interview-functional-deep.yaml"),
    ),
    (
        "lend-interview-arch-noui.yaml",
        include_str!("../../evals/lend-interview-arch-noui.yaml"),
    ),
    (
        "lend-interview-arch-coverage.yaml",
        include_str!("../../evals/lend-interview-arch-coverage.yaml"),
    ),
    (
        "lend-interview-contradiction-late.yaml",
        include_str!("../../evals/lend-interview-contradiction-late.yaml"),
    ),
    (
        "lend-interview-long.yaml",
        include_str!("../../evals/lend-interview-long.yaml"),
    ),
    (
        "lend-arch-proposals-consequence.yaml",
        include_str!("../../evals/lend-arch-proposals-consequence.yaml"),
    ),
    (
        "lend-arch-proposals-constrained.yaml",
        include_str!("../../evals/lend-arch-proposals-constrained.yaml"),
    ),
    (
        "lend-ir-clarify-planted.yaml",
        include_str!("../../evals/lend-ir-clarify-planted.yaml"),
    ),
    (
        "lend-ir-clarify-sound.yaml",
        include_str!("../../evals/lend-ir-clarify-sound.yaml"),
    ),
    (
        "lend-harmonise-planted.yaml",
        include_str!("../../evals/lend-harmonise-planted.yaml"),
    ),
    (
        "lend-brief-amend-correct.yaml",
        include_str!("../../evals/lend-brief-amend-correct.yaml"),
    ),
    (
        "lend-brief-amend-withdraw.yaml",
        include_str!("../../evals/lend-brief-amend-withdraw.yaml"),
    ),
];

/// A set of valid cases with distinct IDs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Suite {
    /// The cases, the engine's first, each in file order.
    pub cases: Vec<Case>,
}

impl Suite {
    /// The case `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Case> {
        self.cases.iter().find(|c| c.id() == id)
    }

    /// The cases that measure `role`.
    pub fn measuring(&self, role: Role) -> impl Iterator<Item = &Case> {
        self.cases.iter().filter(move |c| c.roles().contains(&role))
    }

    /// The roles no case measures (FS-EVAL-13).
    #[must_use]
    // spec: FS-EVAL-13
    pub fn unmeasured(&self) -> Vec<Role> {
        Role::ALL
            .into_iter()
            .filter(|r| self.measuring(*r).next().is_none())
            .collect()
    }

    fn add(&mut self, case: Case, file: &str, found: &mut Vec<Diagnostic>) {
        if self.get(case.id()).is_some() {
            found.push(
                Diagnostic::error(CASE_INVALID)
                    .at(file.to_owned(), None)
                    .with("case", case.id())
                    .with("reason", "duplicate-id"),
            );
        } else {
            self.cases.push(case);
        }
    }
}

/// The engine's suite (FS-EVAL-09): needs no file of any project.
///
/// # Errors
///
/// The diagnostics of the cases that do not load.
// spec: FS-EVAL-09
pub fn engine() -> Result<Suite, Vec<Diagnostic>> {
    let mut suite = Suite::default();
    let mut found = Vec::new();
    for (name, text) in ENGINE_CASES {
        let file = format!("evals/{name}");
        match load(text, &file, Origin::Engine) {
            Ok(case) => suite.add(case, &file, &mut found),
            Err(d) => found.extend(d),
        }
    }
    if found.is_empty() {
        Ok(suite)
    } else {
        Err(found)
    }
}

/// The engine's suite and the project's own cases at `root` (FS-EVAL-14), in name order.
///
/// # Errors
///
/// The diagnostics of the cases that do not load.
// spec: FS-EVAL-14
pub fn with_project(root: &Path) -> Result<Suite, Vec<Diagnostic>> {
    let mut suite = engine()?;
    let mut found = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(root.join(PROJECT_CASES)).map_or_else(
        |_| Vec::new(),
        |d| d.filter_map(Result::ok).map(|e| e.path()).collect(),
    );
    files.sort();
    for path in files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
    {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let file = format!("{PROJECT_CASES}/{name}");
        let text = std::fs::read_to_string(path).unwrap_or_default();
        match load(&text, &file, Origin::Project) {
            Ok(case) if format!("{}.yaml", case.id()) != name => found.push(
                Diagnostic::error(CASE_INVALID)
                    .at(file, None)
                    .with("case", case.id())
                    .with("reason", "file-name"),
            ),
            Ok(case) => suite.add(case, &file, &mut found),
            Err(d) => found.extend(d),
        }
    }
    if found.is_empty() {
        Ok(suite)
    } else {
        Err(found)
    }
}
