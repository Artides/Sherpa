//! The pre-commit hook (FS-GEN-19): runs `sherpa drift` and refuses a commit when it exits 1.

use std::path::{Path, PathBuf};

use sherpa_base::{Diagnostic, RuleId};

/// The line that marks a hook the engine wrote.
pub const MARK: &str = "# sherpa: pre-commit hook";

/// The repository holding `root`, and the hooks folder of its git directory.
fn hooks_of(root: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut at = Some(root);
    while let Some(dir) = at {
        let git = dir.join(".git");
        if git.is_dir() {
            return Some((dir.to_path_buf(), git.join("hooks")));
        }
        if let Ok(text) = std::fs::read_to_string(&git) {
            // A worktree: `.git` names its git directory, whose `commondir` holds the hooks.
            let gitdir = text.trim().strip_prefix("gitdir:").map(str::trim)?;
            let gitdir = dir.join(gitdir);
            let common = std::fs::read_to_string(gitdir.join("commondir"))
                .map_or_else(|_| gitdir.clone(), |c| gitdir.join(c.trim()));
            return Some((dir.to_path_buf(), common.join("hooks")));
        }
        at = dir.parent();
    }
    None
}

/// The hook's text for a project at `relative` from the repository's root.
#[must_use]
pub fn text(relative: &str) -> String {
    let cd = if relative.is_empty() {
        String::new()
    } else {
        format!("cd '{}' || exit 1\n", relative.replace('\'', "'\\''"))
    };
    format!(
        "#!/bin/sh\n{MARK}\n# Written by `sherpa hook install`; delete this file to remove it.\n{cd}sherpa drift\nif [ $? -eq 1 ]; then\n  echo 'sherpa: generated code has drifted; run sherpa drift to see it.' >&2\n  exit 1\nfi\nexit 0\n"
    )
}

/// Installs the hook for the project at `root`; returns its path.
///
/// # Errors
///
/// `hook/no-repository` outside a git repository; `hook/exists` when a hook without the mark is
/// there; `hook/write` when it cannot be written.
pub fn install(root: &Path) -> Result<PathBuf, Box<Diagnostic>> {
    let (repo, hooks) = hooks_of(root)
        .ok_or_else(|| Box::new(Diagnostic::error(RuleId::new("hook/no-repository"))))?;
    let path = hooks.join("pre-commit");
    if let Ok(existing) = std::fs::read_to_string(&path)
        && !existing.lines().any(|l| l == MARK)
    {
        return Err(Box::new(
            Diagnostic::error(RuleId::new("hook/exists")).with("path", path.display().to_string()),
        ));
    }
    let relative = root.strip_prefix(&repo).map_or_else(
        |_| String::new(),
        |r| r.to_string_lossy().replace('\\', "/"),
    );
    let write = |e: sherpa_store::StoreError| {
        Box::new(Diagnostic::error(RuleId::new("hook/write")).with("reason", e.to_string()))
    };
    sherpa_store::write_atomic(&path, text(&relative).as_bytes()).map_err(write)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).map_err(|e| {
            Box::new(Diagnostic::error(RuleId::new("hook/write")).with("reason", e.to_string()))
        })?;
    }
    Ok(path)
}
