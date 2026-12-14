//! What an app opened from the Finder lacks (I9): the person's `PATH`, which the login shell sets, and a project folder.
//! A GUI app on macOS starts with `/usr/bin:/bin:/usr/sbin:/sbin`, where Node, a `sherpa` command and the platform tools
//! often are not. The IDE asks the login shell once, at start, and gives the result to the engine it starts.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long the login shell may take before the IDE goes on with its own `PATH`.
pub const SHELL_TIMEOUT: Duration = Duration::from_secs(3);

/// The login shell's `PATH`, asked on a thread of its own so the window draws meanwhile (the shell takes a few hundred
/// milliseconds). The engine's start waits for it; every window shares the one answer.
#[derive(Clone, Default)]
pub struct LoginPath {
    asking: Arc<Mutex<Option<JoinHandle<Option<OsString>>>>>,
    answer: Arc<OnceLock<Option<OsString>>>,
}

impl LoginPath {
    /// Starts asking `shell` now.
    pub fn ask(shell: OsString, current: Option<OsString>) -> Self {
        let handle = std::thread::spawn(move || login_path(&shell, current.as_deref(), SHELL_TIMEOUT));
        Self { asking: Arc::new(Mutex::new(Some(handle))), answer: Arc::default() }
    }

    /// The `PATH`, waiting for the shell if it has not answered yet; `None` if it gave none.
    pub fn get(&self) -> Option<OsString> {
        self.answer
            .get_or_init(|| {
                let handle = self.asking.lock().ok()?.take()?;
                handle.join().ok().flatten()
            })
            .clone()
    }
}

/// Whether this process runs from an app bundle (`….app/Contents/MacOS/`), as when opened from the Finder or the Dock.
pub fn in_bundle(exe: &Path) -> bool {
    exe.to_string_lossy().contains(".app/Contents/MacOS/")
}

/// The `PATH` of `shell -i -l -c` (interactive too, as many people set Node's folder in `.zshrc`), its folders first, then those of `current` it lacks. `None` when the shell fails, prints
/// nothing, or takes longer than `timeout` (it is then stopped).
pub fn login_path(shell: &OsStr, current: Option<&OsStr>, timeout: Duration) -> Option<OsString> {
    let mut child = Command::new(shell)
        .args(["-i", "-l", "-c", "printf '\\n%s\\n' \"$PATH\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let until = Instant::now() + timeout;
    loop {
        match child.try_wait().ok()? {
            Some(status) if status.success() => break,
            Some(_) => return None,
            None if Instant::now() >= until => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(15)),
        }
    }
    let mut out = String::new();
    std::io::Read::read_to_string(child.stdout.as_mut()?, &mut out).ok()?;
    // A shell that prints a banner before the command: the PATH is the last line.
    let login = out.lines().map(str::trim).rfind(|l| !l.is_empty())?;
    merge(OsStr::new(login), current)
}

/// The folders of `first`, then those of `then` not already there.
pub fn merge(first: &OsStr, then: Option<&OsStr>) -> Option<OsString> {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(first).collect();
    for dir in then.map(|t| std::env::split_paths(t).collect::<Vec<_>>()).unwrap_or_default() {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    std::env::join_paths(dirs).ok()
}

/// The project opened last, if it still has `.sherpa/`: where an app opened with no folder starts.
pub fn last_project(folder: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(folder.join("last-project")).ok()?;
    let path = PathBuf::from(text.trim());
    path.join(".sherpa").is_dir().then_some(path)
}

/// Remembers a project with `.sherpa/` as the one opened last. A folder without it is not remembered.
pub fn remember_project(folder: &Path, root: &Path) {
    if root.join(".sherpa").is_dir() && std::fs::create_dir_all(folder).is_ok() {
        let _ = std::fs::write(folder.join("last-project"), root.to_string_lossy().as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_path_comes_first_and_keeps_the_rest() {
        let merged = merge(OsStr::new("/opt/homebrew/bin:/usr/bin"), Some(OsStr::new("/usr/bin:/bin"))).unwrap();
        assert_eq!(merged, OsString::from("/opt/homebrew/bin:/usr/bin:/bin"));
    }

    #[test]
    fn a_shell_is_asked_and_a_slow_one_is_stopped() {
        let got = login_path(OsStr::new("/bin/sh"), Some(OsStr::new("/nowhere")), SHELL_TIMEOUT).unwrap();
        assert!(got.to_string_lossy().ends_with(":/nowhere"), "{got:?}");

        let dir = tempfile::tempdir().unwrap();
        let slow = dir.path().join("slow-shell");
        std::fs::write(&slow, "#!/bin/sh\nsleep 5\n").unwrap();
        Command::new("chmod").arg("+x").arg(&slow).status().unwrap();
        let start = Instant::now();
        assert_eq!(login_path(slow.as_os_str(), None, Duration::from_millis(300)), None);
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(login_path(OsStr::new("/no/such/shell"), None, SHELL_TIMEOUT), None);
    }

    #[test]
    fn the_path_is_asked_once_and_shared() {
        let asked = LoginPath::ask("/bin/sh".into(), Some("/nowhere".into()));
        let other = asked.clone();
        let first = asked.get().unwrap();
        assert_eq!(other.get(), Some(first));
        assert_eq!(LoginPath::default().get(), None);
    }

    #[test]
    fn the_last_project_is_remembered_only_with_sherpa() {
        let dir = tempfile::tempdir().unwrap();
        let (home, project, plain) = (dir.path().join("home"), dir.path().join("p"), dir.path().join("plain"));
        std::fs::create_dir_all(project.join(".sherpa")).unwrap();
        std::fs::create_dir_all(&plain).unwrap();
        remember_project(&home, &plain);
        assert_eq!(last_project(&home), None);
        remember_project(&home, &project);
        assert_eq!(last_project(&home), Some(project.clone()));
        std::fs::remove_dir_all(project.join(".sherpa")).unwrap();
        assert_eq!(last_project(&home), None, "gone since");
        assert!(in_bundle(Path::new("/Applications/Sherpa IDE.app/Contents/MacOS/sherpa-ide")));
        assert!(!in_bundle(Path::new("/Users/x/ide/target/release/sherpa-ide")));
    }
}
