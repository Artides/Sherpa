//! `sherpa serve --root <project>` as a child process, one JSON message per line each way.

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sherpa_protocol::{Hello, Incoming, PROTOCOL, Request, RpcError};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Mutex as AsyncMutex, broadcast, oneshot};

use crate::EngineCommand;

/// How many lines of the engine's standard error are kept, to show when it exits.
const STDERR_TAIL: usize = 50;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("the engine could not be started: {0}")]
    Spawn(std::io::Error),
    #[error("the engine exited{}", tail_text(.0))]
    Exited(Vec<String>),
    #[error("{} ({})", .0.message, .0.code)]
    Rpc(RpcError),
    #[error("the engine's answer is not what the protocol says: {0}")]
    Protocol(String),
}

fn tail_text(tail: &[String]) -> String {
    if tail.is_empty() {
        String::new()
    } else {
        format!(":\n{}", tail.join("\n"))
    }
}

/// What to start: the engine, the project, and the environment the engine gets beside the IDE's own.
#[derive(Debug, Clone)]
pub struct Spawn {
    pub engine: EngineCommand,
    pub root: PathBuf,
    /// Seconds between the server's checks for changes no call made (`--watch`); 0 for none.
    pub watch_seconds: u32,
    pub env: Vec<(OsString, OsString)>,
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, ClientError>>>>>;

/// One connection to one engine process.
pub struct Client {
    stdin: AsyncMutex<ChildStdin>,
    pending: Pending,
    events: broadcast::Sender<Value>,
    next: AtomicU64,
    stderr: Arc<Mutex<VecDeque<String>>>,
    child: AsyncMutex<Child>,
}

impl Client {
    /// Starts the engine on the project and connects over its standard streams. No call is made yet.
    pub fn spawn(spawn: &Spawn) -> Result<Self, ClientError> {
        let mut command = Command::new(&spawn.engine.program);
        command
            .args(&spawn.engine.args)
            .arg("serve")
            .arg("--root")
            .arg(&spawn.root)
            .arg("--watch")
            .arg(spawn.watch_seconds.to_string())
            .envs(spawn.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(ClientError::Spawn)?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ClientError::Protocol("no standard input".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ClientError::Protocol("no standard output".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| ClientError::Protocol("no standard error".into()))?;

        let pending: Pending = Arc::default();
        let tail: Arc<Mutex<VecDeque<String>>> = Arc::default();
        let (events, _) = broadcast::channel(1024);

        let tail_for_err = tail.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let mut tail = tail_for_err.lock().expect("stderr tail");
                if tail.len() == STDERR_TAIL {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        });

        let (pending_for_out, events_for_out, tail_for_out) =
            (pending.clone(), events.clone(), tail.clone());
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.trim().is_empty() {
                    continue;
                }
                match Incoming::parse(&line) {
                    Ok(Some(Incoming::Event(event))) => {
                        let _ = events_for_out.send(event);
                    }
                    Ok(Some(Incoming::Response { id, outcome })) => {
                        let Some(id) = id.as_u64() else { continue };
                        if let Some(waiter) = pending_for_out.lock().expect("pending").remove(&id) {
                            let _ = waiter.send(outcome.map_err(ClientError::Rpc));
                        }
                    }
                    Ok(None) | Err(_) => {}
                }
            }
            // The engine's output closed: every call still waiting learns that it exited, with the tail of its errors.
            // The stderr reader may still be draining; give it a moment so the tail is useful.
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let tail: Vec<String> = tail_for_out
                .lock()
                .expect("stderr tail")
                .iter()
                .cloned()
                .collect();
            for (_, waiter) in pending_for_out.lock().expect("pending").drain() {
                let _ = waiter.send(Err(ClientError::Exited(tail.clone())));
            }
        });

        Ok(Self {
            stdin: AsyncMutex::new(stdin),
            pending,
            events,
            next: AtomicU64::new(1),
            stderr: tail,
            child: AsyncMutex::new(child),
        })
    }

    /// Sends a request and waits for its answer.
    pub async fn call(&self, method: &str, params: Value) -> Result<Value, ClientError> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().expect("pending").insert(id, tx);
        let mut line = serde_json::to_string(&Request::new(id, method, params))
            .map_err(|e| ClientError::Protocol(e.to_string()))?;
        line.push('\n');
        let written = self.stdin.lock().await.write_all(line.as_bytes()).await;
        if written.is_err() {
            self.pending.lock().expect("pending").remove(&id);
            return Err(ClientError::Exited(self.stderr_tail()));
        }
        rx.await
            .unwrap_or_else(|_| Err(ClientError::Exited(self.stderr_tail())))
    }

    /// The first call of the connection.
    pub async fn hello(&self, version: &str) -> Result<Hello, ClientError> {
        let answer = self
            .call(
                "rpc.hello",
                json!({"protocol": PROTOCOL, "client": {"name": "sherpa-ide", "version": version}}),
            )
            .await?;
        serde_json::from_value(answer).map_err(|e| ClientError::Protocol(e.to_string()))
    }

    /// Every event from now on.
    pub fn events(&self) -> broadcast::Receiver<Value> {
        self.events.subscribe()
    }

    /// The last lines the engine wrote to its standard error.
    pub fn stderr_tail(&self) -> Vec<String> {
        self.stderr
            .lock()
            .expect("stderr tail")
            .iter()
            .cloned()
            .collect()
    }

    /// Closes the engine's input and waits for it to end.
    pub async fn shutdown(self) -> std::io::Result<std::process::ExitStatus> {
        drop(self.stdin);
        let mut child = self.child.into_inner();
        match tokio::time::timeout(std::time::Duration::from_secs(10), child.wait()).await {
            Ok(status) => status,
            Err(_) => {
                child.kill().await?;
                child.wait().await
            }
        }
    }
}
