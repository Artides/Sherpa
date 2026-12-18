//! Real programs.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use sherpa_base::Cancel;

use crate::{Exit, Places, ToolCall, ToolError, ToolOutcome, ToolRunner};

/// How often a running program is checked for its end, its time limit and a cancel.
const POLL: Duration = Duration::from_millis(20);
/// How long a stopped program has between `SIGTERM` and `SIGKILL`.
const GRACE: Duration = Duration::from_secs(5);

/// Runs real programs with their working folders under `root`.
#[derive(Debug, Clone)]
pub struct ProcessRunner {
    root: PathBuf,
    places: Places,
}

impl ProcessRunner {
    /// A runner whose calls' folders are relative to `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            places: Places::default(),
        }
    }

    /// The same runner, which writes the placeholders of `places` in a call as their paths before
    /// starting it (FS-PACK-37).
    #[must_use]
    pub fn with_places(mut self, places: Places) -> Self {
        self.places = places;
        self
    }
}

impl ToolRunner for ProcessRunner {
    fn run(&self, call: &ToolCall, cancel: &Cancel) -> Result<ToolOutcome, ToolError> {
        let call = &self.places.merged(Places::of_call(call)).expand_call(call);
        let io = |source| ToolError::Io {
            program: call.program.clone(),
            source,
        };
        let mut command = Command::new(&call.program);
        command
            .args(&call.args)
            .current_dir(self.root.join(&call.cwd))
            .envs(&call.env)
            .envs(call.secrets.values())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command.spawn().map_err(|source| ToolError::Start {
            program: call.program.clone(),
            source,
        })?;
        let stdout = drain(child.stdout.take());
        let stderr = drain(child.stderr.take());
        let started = Instant::now();
        let exit = loop {
            if let Some(status) = child.try_wait().map_err(io)? {
                break exit_of(status);
            }
            if cancel.is_cancelled() {
                stop(&mut child).map_err(io)?;
                break Exit::Cancelled;
            }
            if started.elapsed() >= call.timeout {
                stop(&mut child).map_err(io)?;
                break Exit::TimedOut;
            }
            thread::sleep(POLL);
        };
        Ok(ToolOutcome {
            exit,
            stdout: collect(stdout),
            stderr: collect(stderr),
            files: std::collections::BTreeMap::new(),
        })
    }
}

/// Reads a pipe to its end on its own thread, so a chatty program never blocks on a full pipe.
fn drain(pipe: Option<impl Read + Send + 'static>) -> Option<thread::JoinHandle<Vec<u8>>> {
    pipe.map(|mut pipe| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes
        })
    })
}

fn collect(reader: Option<thread::JoinHandle<Vec<u8>>>) -> String {
    reader
        .and_then(|r| r.join().ok())
        .map_or_else(String::new, |bytes| {
            String::from_utf8_lossy(&bytes).into_owned()
        })
}

fn exit_of(status: std::process::ExitStatus) -> Exit {
    if let Some(code) = status.code() {
        return Exit::Code(code);
    }
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return Exit::Signal(signal);
    }
    Exit::Code(-1)
}

/// Stops the program and everything it started: `SIGTERM` to its group, then `SIGKILL` after the grace
/// period, then waits for it.
fn stop(child: &mut Child) -> std::io::Result<()> {
    signal_group(child, false);
    let asked = Instant::now();
    while asked.elapsed() < GRACE {
        if child.try_wait()?.is_some() {
            signal_group(child, true);
            return Ok(());
        }
        thread::sleep(POLL);
    }
    signal_group(child, true);
    child.kill().ok();
    child.wait().map(|_| ())
}

#[cfg(unix)]
fn signal_group(child: &Child, kill: bool) {
    use rustix::process::{Pid, Signal, kill_process_group};
    let signal = if kill { Signal::KILL } else { Signal::TERM };
    // The group may already be gone; that is the goal.
    let _ = kill_process_group(Pid::from_child(child), signal);
}

#[cfg(not(unix))]
fn signal_group(child: &mut Child, _: bool) {
    let _ = child.kill();
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    fn runner() -> (tempfile::TempDir, ProcessRunner) {
        let dir = tempfile::tempdir().unwrap();
        let runner = ProcessRunner::new(dir.path());
        (dir, runner)
    }

    #[test]
    fn runs_without_a_shell_and_captures_output() {
        let (_dir, runner) = runner();
        let call = ToolCall::new(
            "sh",
            ["-c", "echo out; echo err >&2; exit 3"],
            Duration::from_secs(10),
        )
        .with_env("SHERPA_X", "1");
        let outcome = runner.run(&call, &Cancel::new()).unwrap();
        assert_eq!(outcome.exit, Exit::Code(3));
        assert_eq!(outcome.stdout, "out\n");
        assert_eq!(outcome.stderr, "err\n");
        let literal = runner
            .run(
                &ToolCall::new("echo", ["$HOME", "a;b"], Duration::from_secs(10)),
                &Cancel::new(),
            )
            .unwrap();
        assert_eq!(
            literal.stdout, "$HOME a;b\n",
            "arguments reach the program as they are"
        );
    }

    #[test]
    fn a_timeout_stops_the_whole_group() {
        let (dir, runner) = runner();
        let marker = dir.path().join("grandchild-alive");
        // The child starts a grandchild that would write the marker after 2 seconds.
        let script = format!("(sleep 2; touch {}) & sleep 30", marker.display());
        let started = Instant::now();
        let outcome = runner
            .run(
                &ToolCall::new("sh", ["-c", script.as_str()], Duration::from_millis(300)),
                &Cancel::new(),
            )
            .unwrap();
        assert_eq!(outcome.exit, Exit::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_secs(3));
        assert!(
            !marker.exists(),
            "the grandchild was stopped with its group"
        );
    }

    #[test]
    fn a_cancel_stops_the_program() {
        let (_dir, runner) = runner();
        let cancel = Cancel::new();
        let later = cancel.clone();
        let canceller = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            later.cancel();
        });
        let outcome = runner
            .run(
                &ToolCall::new("sleep", ["30"], Duration::from_secs(60)),
                &cancel,
            )
            .unwrap();
        canceller.join().unwrap();
        assert_eq!(outcome.exit, Exit::Cancelled);
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let (_dir, runner) = runner();
        assert!(matches!(
            runner.run(
                &ToolCall::new("sherpa-no-such-program", [""; 0], Duration::from_secs(1)),
                &Cancel::new()
            ),
            Err(ToolError::Start { .. })
        ));
    }
}
