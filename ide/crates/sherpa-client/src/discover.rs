//! Where the engine is (plan, section 7.1). The engine's package is private, so the IDE looks, in this order, for: the
//! person's setting; `node <repo>/dist/cli/main.js` when `dist/` was built; the sources through the repository's own `tsx`;
//! a `sherpa` on the `PATH`. Node must be at least 22. A `dist/` older than the repository's `src/` is not used: the
//! sources are.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What the person set, if anything.
#[derive(Debug, Clone)]
pub enum EngineSetting {
    /// A full command line, program first; `serve …` is appended.
    Command(Vec<OsString>),
    /// The engine's repository: it is then used as in the steps that follow.
    Repository(PathBuf),
}

/// Which rule found the engine: shown to the person in the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discovery {
    Setting,
    RepositoryBuild,
    RepositorySources,
    Path,
}

/// How to start the engine: a program and the arguments that come before `serve`.
#[derive(Debug, Clone)]
pub struct EngineCommand {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub found_by: Discovery,
}

#[derive(Debug, thiserror::Error)]
pub enum DiscoveryError {
    #[error("Node was not found ({0}): install Node 22 or later, or set the Node path in the settings")]
    NoNode(String),
    #[error("Node {0} is too old: the engine needs Node 22 or later")]
    OldNode(String),
    #[error(
        "the engine was not found: set its repository or command in the settings, build it there (npm install && npm run build), or run npm link in it"
    )]
    NotFound,
    #[error("the setting names an empty command")]
    EmptyCommand,
}

/// Finds the engine. `node` is the Node program (a setting, or `node` from the `PATH`); `repository` is the engine's
/// repository when the IDE runs from it.
pub fn discover(setting: Option<&EngineSetting>, node: &Path, repository: Option<&Path>) -> Result<EngineCommand, DiscoveryError> {
    discover_in(setting, node, repository, None)
}

/// [`discover`] with the `PATH` the engine will be given, when it is not the IDE's own: an app opened from the Finder gets
/// a short system `PATH`, so the IDE asks the login shell for the person's (I9) and looks for `node` and `sherpa` there.
pub fn discover_in(
    setting: Option<&EngineSetting>,
    node: &Path,
    repository: Option<&Path>,
    path: Option<&std::ffi::OsStr>,
) -> Result<EngineCommand, DiscoveryError> {
    let resolved;
    let node = if node.components().count() == 1 && path.is_some() {
        resolved = path.and_then(|p| on_path_in(&node.to_string_lossy(), p)).unwrap_or_else(|| node.to_path_buf());
        resolved.as_path()
    } else {
        node
    };
    if let Some(EngineSetting::Command(line)) = setting {
        let (program, args) = line.split_first().ok_or(DiscoveryError::EmptyCommand)?;
        return Ok(EngineCommand { program: program.clone(), args: args.to_vec(), found_by: Discovery::Setting });
    }
    let (repository, by_setting) = match setting {
        Some(EngineSetting::Repository(repo)) => (Some(repo.as_path()), true),
        _ => (repository, false),
    };
    if let Some(repo) = repository {
        let built = repo.join("dist").join("cli").join("main.js");
        if built.is_file() && !stale(&built, &repo.join("src")) {
            check_node(node)?;
            let found_by = if by_setting { Discovery::Setting } else { Discovery::RepositoryBuild };
            return Ok(EngineCommand { program: node.into(), args: vec![built.into()], found_by });
        }
        // tsx as a loader of the one Node process (`node --import <tsx> main.ts`), not its CLI: the CLI runs the engine in
        // a child process, which survives when the IDE stops the parent.
        let loader = repo.join("node_modules").join("tsx").join("dist").join("loader.mjs");
        let sources = repo.join("src").join("cli").join("main.ts");
        if loader.is_file() && sources.is_file() {
            check_node(node)?;
            let found_by = if by_setting { Discovery::Setting } else { Discovery::RepositorySources };
            return Ok(EngineCommand {
                program: node.into(),
                args: vec!["--import".into(), file_url(&loader).into(), sources.into()],
                found_by,
            });
        }
    }
    let found = match path {
        Some(p) => on_path_in("sherpa", p),
        None => on_path("sherpa"),
    };
    if let Some(sherpa) = found {
        return Ok(EngineCommand { program: sherpa.into(), args: vec![], found_by: Discovery::Path });
    }
    Err(DiscoveryError::NotFound)
}

/// A build is stale when a file of the sources is newer than it: `npm run build` was not run since. The IDE then runs the
/// sources rather than an engine that does not match them.
fn stale(built: &Path, sources: &Path) -> bool {
    let Ok(built_at) = built.metadata().and_then(|m| m.modified()) else {
        return true;
    };
    newest(sources).is_some_and(|at| at > built_at)
}

fn newest(dir: &Path) -> Option<std::time::SystemTime> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let kind = e.file_type().ok()?;
            if kind.is_dir() { newest(&e.path()) } else { e.metadata().ok()?.modified().ok() }
        })
        .max()
}

/// A `file:` URL of an absolute path, as Node's `--import` takes it (`file:///C:/...` on Windows).
fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if text.starts_with('/') { format!("file://{text}") } else { format!("file:///{text}") }
}

/// Runs `node --version` and refuses a Node older than 22.
pub fn check_node(node: &Path) -> Result<String, DiscoveryError> {
    let tried = || {
        if node.components().count() > 1 {
            format!("no program at {}", node.display())
        } else {
            format!("{} is not on the PATH", node.display())
        }
    };
    let out = Command::new(node).arg("--version").output().map_err(|_| DiscoveryError::NoNode(tried()))?;
    let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let major = version.trim_start_matches('v').split('.').next().and_then(|m| m.parse::<u32>().ok());
    match major {
        Some(m) if m >= 22 => Ok(version),
        Some(_) => Err(DiscoveryError::OldNode(version)),
        None => Err(DiscoveryError::NoNode(tried())),
    }
}

/// The first file named `name` (with the platform's executable extensions) on the `PATH`.
pub fn on_path(name: &str) -> Option<PathBuf> {
    on_path_in(name, &std::env::var_os("PATH")?)
}

/// The first `name` in the folders of `path`.
pub fn on_path_in(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let extensions: &[&str] = if cfg!(windows) { &["exe", "cmd", "bat"] } else { &[""] };
    std::env::split_paths(path).find_map(|dir| {
        extensions.iter().map(|ext| if ext.is_empty() { dir.join(name) } else { dir.join(format!("{name}.{ext}")) }).find(|p| p.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_and_sherpa_are_looked_for_on_the_given_path() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("sherpa"), "").unwrap();
        let path = std::env::join_paths([dir.path().join("empty"), bin.clone()]).unwrap();
        let found = discover_in(None, Path::new("node"), None, Some(&path)).unwrap();
        assert_eq!(found.found_by, Discovery::Path);
        assert_eq!(PathBuf::from(&found.program), bin.join("sherpa"));
        assert_eq!(on_path_in("node", &path), None);
    }

    #[test]
    fn a_command_setting_wins() {
        let setting = EngineSetting::Command(vec!["/opt/sherpa".into(), "--flag".into()]);
        let found = discover(Some(&setting), Path::new("node"), None).unwrap();
        assert_eq!(found.found_by, Discovery::Setting);
        assert_eq!(found.program, OsString::from("/opt/sherpa"));
        assert_eq!(found.args, vec![OsString::from("--flag")]);
    }

    #[test]
    fn file_urls() {
        assert_eq!(file_url(Path::new("/repo/node_modules/tsx/dist/loader.mjs")), "file:///repo/node_modules/tsx/dist/loader.mjs");
    }

    #[test]
    fn an_empty_command_is_refused() {
        assert!(matches!(discover(Some(&EngineSetting::Command(vec![])), Path::new("node"), None), Err(DiscoveryError::EmptyCommand)));
    }
}
