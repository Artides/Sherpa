//! The person's edit as a unified diff (plan 7.6, decision 0002): each file against the snapshot of the engine's bytes taken
//! when the person unlocked it, with paths relative to the target's root (`a/` and `b/` prefixes, which the engine strips,
//! `filesOfDiff` in `src/core/backport/change.ts`, and which `git apply --directory` takes in worktree mode). The text built
//! here is both what the diff view shows and what `flow.start` is sent: one string, never rebuilt between the two.

use similar::TextDiff;

/// One edited file: its path relative to the target's root, the engine's bytes and the saved bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEdit {
    pub path: String,
    pub before: String,
    pub after: String,
}

impl FileEdit {
    pub fn changed(&self) -> bool {
        self.before != self.after
    }

    /// The unified diff of this file, empty when nothing changed.
    pub fn unified(&self) -> String {
        unified(&self.path, &self.before, &self.after)
    }

    /// Lines added and removed.
    pub fn counts(&self) -> (usize, usize) {
        counts(&self.unified())
    }
}

/// The unified diff of one file, with three lines of context; empty when the two are equal.
pub fn unified(path: &str, before: &str, after: &str) -> String {
    if before == after {
        return String::new();
    }
    TextDiff::from_lines(before, after).unified_diff().context_radius(3).header(&format!("a/{path}"), &format!("b/{path}")).to_string()
}

/// The diff of a whole target: every changed file, in path order.
pub fn whole(files: &[FileEdit]) -> String {
    let mut sorted: Vec<&FileEdit> = files.iter().filter(|f| f.changed()).collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    sorted.iter().map(|f| f.unified()).collect()
}

/// The files a diff names, as the engine reads them (`+++ b/<path>`).
pub fn files_of(diff: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ ") {
            let path = rest.trim_end();
            let path = path.strip_prefix("b/").unwrap_or(path);
            if path != "/dev/null" && !out.iter().any(|p| p == path) {
                out.push(path.to_string());
            }
        }
    }
    out
}

/// Lines added and removed in a diff, headers excluded.
pub fn counts(diff: &str) -> (usize, usize) {
    let mut added = 0;
    let mut removed = 0;
    for line in diff.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            added += 1;
        } else if line.starts_with('-') {
            removed += 1;
        }
    }
    (added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "a\nb\nc\nd\ne\nf\ng\n";

    #[test]
    fn one_file_with_paths_relative_to_the_target_root() {
        let d = unified("Sources/F/M.swift", BEFORE, "a\nb\nc\nD\ne\nf\ng\n");
        assert!(d.starts_with("--- a/Sources/F/M.swift\n+++ b/Sources/F/M.swift\n@@ "), "{d}");
        assert!(d.contains("\n-d\n+D\n"));
        assert_eq!(files_of(&d), vec!["Sources/F/M.swift"]);
        assert_eq!(counts(&d), (1, 1));
        assert_eq!(unified("x", BEFORE, BEFORE), "");
    }

    #[test]
    fn a_whole_target_is_its_changed_files_in_path_order() {
        let files = vec![
            FileEdit { path: "b.swift".into(), before: "1\n".into(), after: "2\n".into() },
            FileEdit { path: "a.swift".into(), before: "1\n".into(), after: "1\n".into() },
            FileEdit { path: "A/c.swift".into(), before: "x\n".into(), after: "y\n".into() },
        ];
        let d = whole(&files);
        assert_eq!(files_of(&d), vec!["A/c.swift", "b.swift"]);
    }

    #[test]
    fn a_missing_final_newline_is_said_as_git_says_it() {
        let d = unified("k.kt", "a\nb", "a\nc");
        assert!(d.contains("\\ No newline at end of file"), "{d}");
    }

    /// The diff applies with `git apply --directory`, as the engine applies it in worktree mode.
    #[test]
    fn git_applies_the_diff_under_the_target_root() {
        let Ok(out) = std::process::Command::new("git").arg("--version").output() else { return };
        if !out.status.success() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let s = std::process::Command::new("git").args(args).current_dir(root).output().unwrap();
            assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
        };
        git(&["init", "-q"]);
        let file = root.join("generated/ios/Sources/F/M.swift");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, BEFORE).unwrap();
        let after = "a\nb\nc\nD\ne\nf\ng\nh\n";
        let patch = root.join("p.patch");
        std::fs::write(&patch, unified("Sources/F/M.swift", BEFORE, after)).unwrap();
        git(&["apply", "--directory=generated/ios", "p.patch"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), after);
    }
}
