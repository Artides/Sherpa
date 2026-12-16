//! The two engines the harness runs: the TypeScript oracle at `ts-oracle`, and the Rust candidate.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;

/// An engine is a command line that the case's words follow.
pub trait Engine {
    /// `oracle` or `candidate`.
    fn name(&self) -> &str;
    /// The program and the words before the case's.
    fn command(&self) -> (PathBuf, Vec<String>);
    /// The paths that name this engine in its output, replaced by `<SHERPA>` and `<NODE>` (N1).
    fn own_paths(&self) -> Vec<(String, &'static str)>;
}

/// The TypeScript engine at the tag, built in `target/oracle/` (a git worktree of the tag).
pub struct Oracle {
    pub dir: PathBuf,
    pub node: PathBuf,
}

impl Engine for Oracle {
    fn name(&self) -> &str {
        "oracle"
    }
    fn command(&self) -> (PathBuf, Vec<String>) {
        (
            self.node.clone(),
            vec![self.dir.join("dist/cli/main.js").display().to_string()],
        )
    }
    fn own_paths(&self) -> Vec<(String, &'static str)> {
        vec![
            (
                self.dir.join("dist/cli/main.js").display().to_string(),
                "<SHERPA>",
            ),
            (self.node.display().to_string(), "<NODE>"),
            (self.dir.display().to_string(), "<REPO>"),
        ]
    }
}

/// The Rust engine: `target/<profile>/sherpa`.
pub struct Candidate {
    pub binary: PathBuf,
}

impl Engine for Candidate {
    fn name(&self) -> &str {
        "candidate"
    }
    fn command(&self) -> (PathBuf, Vec<String>) {
        (self.binary.clone(), vec![])
    }
    fn own_paths(&self) -> Vec<(String, &'static str)> {
        vec![(self.binary.display().to_string(), "<SHERPA>")]
    }
}

/// The node program on PATH.
pub fn node() -> Result<PathBuf> {
    let out = Command::new("/usr/bin/env")
        .args(["node", "-p", "process.execPath"])
        .output()
        .context("node is needed to run the oracle")?;
    if !out.status.success() {
        bail!("node -p process.execPath failed");
    }
    Ok(PathBuf::from(String::from_utf8(out.stdout)?.trim()))
}

/// Builds the oracle once: a worktree of `ts-oracle` in `target/oracle`, its dependencies and `npm run build`. Rebuilt when the
/// tag's commit or the lockfile changes (the stamp `target/oracle/.built` holds both).
pub fn build_oracle(repo: &Path, tag: &str) -> Result<Oracle> {
    let dir = repo.join("target/oracle");
    let commit = git(repo, &["rev-parse", &format!("{tag}^{{commit}}")])?;
    let lock = std::fs::read(repo.join("package-lock.json")).unwrap_or_default();
    let tagged_lock = Command::new("git")
        .current_dir(repo)
        .args(["show", &format!("{tag}:package-lock.json")])
        .output()?
        .stdout;
    let stamp = format!("{commit}\n{}\n", sha(&tagged_lock));
    let stamp_file = dir.join(".built");
    if std::fs::read_to_string(&stamp_file).ok().as_deref() == Some(stamp.as_str()) {
        return Ok(Oracle { dir, node: node()? });
    }
    if dir.exists() {
        let _ = Command::new("git")
            .current_dir(repo)
            .args(["worktree", "remove", "--force"])
            .arg(&dir)
            .status();
        let _ = std::fs::remove_dir_all(&dir);
    }
    std::fs::create_dir_all(repo.join("target"))?;
    run(Command::new("git")
        .current_dir(repo)
        .args(["worktree", "add", "--detach"])
        .arg(&dir)
        .arg(&commit))?;
    // The repository's own node_modules serve when the tag's lockfile is the one installed; otherwise `npm ci`.
    if sha(&lock) == sha(&tagged_lock) && repo.join("node_modules").is_dir() {
        std::os::unix::fs::symlink(repo.join("node_modules"), dir.join("node_modules"))?;
    } else {
        run(Command::new("npm")
            .current_dir(&dir)
            .args(["ci", "--no-audit", "--no-fund"]))?;
    }
    run(Command::new("npm")
        .current_dir(&dir)
        .args(["run", "-s", "build"]))?;
    std::fs::write(&stamp_file, stamp)?;
    Ok(Oracle { dir, node: node()? })
}

fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").current_dir(repo).args(args).output()?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(String::from_utf8(out.stdout)?.trim_end().to_string())
}

fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("{command:?} did not start"))?;
    if !status.success() {
        bail!("{command:?} failed with {status}");
    }
    Ok(())
}

pub fn sha(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut out = String::from("sha256:");
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}
