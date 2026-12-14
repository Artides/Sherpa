//! The harness every live test uses (plan, sections 9 and 10): a copy of `examples/notes` in a temporary folder, a
//! settings folder of its own (`SHERPA_HOME`, so `approvers simulate` never touches the person's `~/.config/sherpa`), and
//! the engine of this repository started on the copy.
//!
//! The copy holds what a clean clone holds: the per-machine caches, run logs and build outputs are left behind.
//!
//! The engine always gets `SHERPA_RECORDING` (the sample's recording): a model call the recording does not hold fails, and
//! no test can ever reach a real model (plan 0.2.5).

pub mod audit;
pub mod fake;
pub use audit::Audit;
pub use fake::{FakeEngine, Reply};

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sherpa_client::{Client, ClientError, EngineCommand, Spawn, discover, discover::on_path};
use tempfile::TempDir;

/// The engine's repository: the folder above `ide/`.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).expect("ide/crates/sherpa-testkit sits three levels down").to_path_buf()
}

/// The owner's answer to the sample's question `Q-1` (plan 0.5, N-1).
pub const Q1_ANSWER: &str = "No, archived notes are not shown anywhere.";

/// Names never copied: per-machine state and build output (the engine's `.gitignore`).
const SKIPPED: &[&str] = &["cache", "runs", ".build", ".swiftpm", "build", ".gradle", ".kotlin", ".DS_Store", "node_modules"];

/// A copy of the sample with its own settings folder. Both go when it is dropped.
pub struct Sample {
    dir: TempDir,
}

impl Sample {
    /// Copies `examples/notes`.
    pub fn copy() -> io::Result<Self> {
        let dir = tempfile::Builder::new().prefix("sherpa-ide-").tempdir()?;
        copy_tree(&repository().join("examples").join("notes"), &dir.path().join("project"))?;
        fs::create_dir(dir.path().join("home"))?;
        Ok(Self { dir })
    }

    pub fn root(&self) -> PathBuf {
        self.dir.path().join("project")
    }

    /// The settings folder the engine gets as `SHERPA_HOME`.
    pub fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    /// The engine of this repository, as discovery finds it with no setting.
    pub fn engine() -> Result<EngineCommand, String> {
        let node = on_path("node").ok_or("node is not on the PATH")?;
        discover(None, &node, Some(&repository())).map_err(|e| e.to_string())
    }

    /// How the engine is started on the copy: its own settings folder, the sample's recording for every model call.
    pub fn spawn(&self, watch_seconds: u32) -> Result<Spawn, ClientError> {
        let engine = Self::engine().map_err(|e| ClientError::Spawn(io::Error::other(e)))?;
        Ok(Spawn { engine, root: self.root(), watch_seconds, env: self.env() })
    }

    /// The environment every engine started on this copy gets: its own settings folder and the recorded model answers.
    pub fn env(&self) -> Vec<(OsString, OsString)> {
        vec![
            (OsString::from("SHERPA_HOME"), self.home().into_os_string()),
            (OsString::from("SHERPA_RECORDING"), self.root().join("fixtures").join("recording.yaml").into_os_string()),
        ]
    }

    /// Runs the engine's command line on the copy, as a person would in a terminal, with [`Sample::env`]. Returns the
    /// exit code and the output.
    pub fn cli(&self, args: &[&str]) -> io::Result<(i32, String)> {
        let engine = Self::engine().map_err(io::Error::other)?;
        let output = std::process::Command::new(&engine.program)
            .args(&engine.args)
            .args(args)
            .arg("--root")
            .arg(self.root())
            .envs(self.env())
            .output()?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
        Ok((output.status.code().unwrap_or(-1), text))
    }

    /// Starts `sherpa serve` on the copy over standard streams, with no periodic check unless asked.
    pub fn serve(&self, watch_seconds: u32) -> Result<Client, ClientError> {
        Client::spawn(&self.spawn(watch_seconds)?)
    }

    /// Makes the copy one where signed work can run, over a connection that has said hello: a simulated owner
    /// (`approvers.simulate`, the copy's own throwaway key), and the sample's open question `Q-1` closed with the owner's
    /// answer, so the sample's IRs are not parked from 2026-12-24 (plan 0.5, N-1). `Q-1` is closed only while the copy
    /// still has the brief. Returns the simulated owner's key, a path. Never run on `examples/notes` itself.
    pub async fn prepare(&self, client: &Client) -> Result<PathBuf, ClientError> {
        let simulated = client.call("approvers.simulate", serde_json::json!({})).await?;
        let key = PathBuf::from(simulated["key"].as_str().unwrap_or_default());
        let brief = self.root().join(".sherpa").join("briefs").join("notes.brief.yaml");
        if fs::read_to_string(&brief).is_ok_and(|t| t.contains("id: Q-1")) {
            client
                .call(
                    "question.close",
                    serde_json::json!({
                        "brief": "notes",
                        "question": "Q-1",
                        "answer": Q1_ANSWER,
                        "key": key,
                    }),
                )
                .await?;
        }
        Ok(key)
    }

    /// Starts `sherpa serve` on the copy as a WebSocket server on loopback, and connects.
    pub async fn serve_websocket(&self) -> Result<Client, ClientError> {
        let token_file = self.dir.path().join("serve-address.json");
        Client::spawn_websocket(&self.spawn(0)?, &token_file).await
    }
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if SKIPPED.iter().any(|s| name == *s) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}
