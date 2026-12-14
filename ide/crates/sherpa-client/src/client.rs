//! One connection to one engine: requests and their answers, events, cancel, and the checks the client makes before it
//! sends anything (plan, section 3).

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sherpa_protocol::{
    Exit, Hello, Incoming, MAX_FRAME, Method, PROTOCOL, Request, RpcError, Signing, looks_like_key_material, method_info,
};
use tokio::process::Child;
use tokio::sync::{Mutex as AsyncMutex, broadcast, mpsc, oneshot, watch};

/// The two directions of a connection: one JSON message per string.
pub struct Wire {
    pub outgoing: mpsc::UnboundedSender<String>,
    pub incoming: mpsc::UnboundedReceiver<String>,
}

impl Wire {
    /// Two connected ends: the client's wire and the peer's (for an in-process peer such as a test's fake engine).
    pub fn pair() -> (Wire, Wire) {
        let (to_peer, from_client) = mpsc::unbounded_channel();
        let (to_client, from_peer) = mpsc::unbounded_channel();
        (Wire { outgoing: to_peer, incoming: from_peer }, Wire { outgoing: to_client, incoming: from_client })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("the engine could not be started: {0}")]
    Spawn(std::io::Error),
    #[error("the engine could not be reached: {0}")]
    Connect(String),
    #[error("the engine exited{}", tail_text(.0))]
    Exited(Vec<String>),
    #[error("{} ({})", .0.message, .0.code)]
    Rpc(RpcError),
    #[error("the engine's answer is not what the protocol says: {0}")]
    Protocol(String),
    #[error("{0} is not a method the IDE calls (deprecated, an advanced flow step, or unknown)")]
    NotBound(String),
    #[error("this connection cannot sign (capabilities.signing is none): {0} is a signing act; sign on the engine's machine")]
    CannotSign(String),
    #[error("`key` must be the path of a key file on the engine's machine, never the key itself; nothing was sent")]
    KeyMaterial,
    #[error("the message is {0} bytes, over the protocol's limit of 16 MiB; nothing was sent")]
    FrameTooLarge(usize),
}

fn tail_text(tail: &[String]) -> String {
    if tail.is_empty() { String::new() } else { format!(":\n{}", tail.join("\n")) }
}

/// A refused write whose `base` was stale (`-32001`): what the person is shown before they redo the act (plan 3.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub artifact: String,
    pub base: String,
    pub live: Option<String>,
}

impl ClientError {
    /// The exit meaning of an error the server gave; `None` for errors of the client or the connection.
    pub fn exit(&self) -> Option<Exit> {
        match self {
            Self::Rpc(e) => Some(e.exit()),
            _ => None,
        }
    }

    pub fn rpc(&self) -> Option<&RpcError> {
        match self {
            Self::Rpc(e) => Some(e),
            _ => None,
        }
    }

    pub fn conflict(&self) -> Option<Conflict> {
        let e = self.rpc().filter(|e| e.code == -32001)?;
        Some(Conflict {
            artifact: e.data["artifact"].as_str().unwrap_or_default().to_string(),
            base: e.data["base"].as_str().unwrap_or_default().to_string(),
            live: e.data["live"].as_str().map(str::to_string),
        })
    }
}

/// What `rpc.cancel` says of the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelState {
    Queued,
    Running,
    Done,
}

type Answer = Result<Value, ClientError>;
type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Answer>>>>;

/// A request sent and not yet answered: its ID (for `rpc.cancel`, and as events name it in `request`) and its answer.
pub struct Call {
    pub id: u64,
    answer: oneshot::Receiver<Answer>,
    tail: Arc<Mutex<VecDeque<String>>>,
}

impl Call {
    pub async fn answer(self) -> Answer {
        self.answer.await.unwrap_or_else(|_| Err(ClientError::Exited(self.tail.lock().expect("tail").iter().cloned().collect())))
    }
}

/// One connection.
pub struct Client {
    outgoing: mpsc::UnboundedSender<String>,
    pending: Pending,
    events: broadcast::Sender<Value>,
    next: AtomicU64,
    /// Set when the connection closed: a call sent after it is answered at once instead of waiting forever.
    closed: Arc<AtomicBool>,
    /// Turns true once the connection closed and every waiting call was answered.
    ended: watch::Receiver<bool>,
    signing: Mutex<Option<Signing>>,
    pub(crate) stderr: Arc<Mutex<VecDeque<String>>>,
    pub(crate) child: AsyncMutex<Option<Child>>,
    pid: Option<u32>,
    stdio: bool,
}

impl Client {
    /// A client over a wire; the connection is told apart from others by nothing but the wire.
    pub fn over(wire: Wire) -> Self {
        Self::assemble(wire, Arc::default(), None, false)
    }

    /// `stdio`: the engine ends when its input closes; a WebSocket server is stopped instead.
    pub(crate) fn assemble(wire: Wire, stderr: Arc<Mutex<VecDeque<String>>>, child: Option<Child>, stdio: bool) -> Self {
        let pending: Pending = Arc::default();
        let (events, _) = broadcast::channel(4096);
        let Wire { outgoing, mut incoming } = wire;
        let closed = Arc::new(AtomicBool::new(false));
        let (pending_in, events_in, tail_in, closed_in) = (pending.clone(), events.clone(), stderr.clone(), closed.clone());
        let (ended_tx, ended) = watch::channel(false);
        tokio::spawn(async move {
            while let Some(line) = incoming.recv().await {
                if line.trim().is_empty() {
                    continue;
                }
                match Incoming::parse(&line) {
                    Ok(Some(Incoming::Event(event))) => {
                        let _ = events_in.send(event);
                    }
                    Ok(Some(Incoming::Response { id, outcome })) => {
                        let Some(id) = id.as_u64() else { continue };
                        if let Some(waiter) = pending_in.lock().expect("pending").remove(&id) {
                            let _ = waiter.send(outcome.map_err(ClientError::Rpc));
                        }
                    }
                    Ok(None) | Err(_) => {}
                }
            }
            closed_in.store(true, Ordering::SeqCst);
            // The connection closed: every call still waiting learns it, with the tail of the engine's errors. The reader
            // of standard error may still be draining; give it a moment so the tail is useful.
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let tail: Vec<String> = tail_in.lock().expect("tail").iter().cloned().collect();
            for (_, waiter) in pending_in.lock().expect("pending").drain() {
                let _ = waiter.send(Err(ClientError::Exited(tail.clone())));
            }
            let _ = ended_tx.send(true);
        });
        let pid = child.as_ref().and_then(Child::id);
        Self {
            outgoing,
            pending,
            events,
            next: AtomicU64::new(1),
            closed,
            ended,
            signing: Mutex::new(None),
            stderr,
            child: AsyncMutex::new(child),
            pid,
            stdio,
        }
    }

    /// Sends a request by name. Refused before sending: a method the IDE does not bind, a signing act on a connection
    /// that cannot sign, a `key` that holds key material, a message over 16 MiB.
    pub fn send(&self, method: &str, params: Value) -> Result<Call, ClientError> {
        let info = method_info(method).ok_or_else(|| ClientError::NotBound(method.to_string()))?;
        if info.signs {
            if *self.signing.lock().expect("signing") == Some(Signing::None) {
                return Err(ClientError::CannotSign(method.to_string()));
            }
            if params.get("key").and_then(Value::as_str).is_some_and(looks_like_key_material) {
                return Err(ClientError::KeyMaterial);
            }
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let line = serde_json::to_string(&Request::new(id, method, params)).map_err(|e| ClientError::Protocol(e.to_string()))?;
        if line.len() > MAX_FRAME {
            return Err(ClientError::FrameTooLarge(line.len()));
        }
        let (tx, rx) = oneshot::channel();
        self.pending.lock().expect("pending").insert(id, tx);
        if self.closed.load(Ordering::SeqCst) || self.outgoing.send(line).is_err() {
            self.pending.lock().expect("pending").remove(&id);
            return Err(ClientError::Exited(self.stderr_tail()));
        }
        Ok(Call { id, answer: rx, tail: self.stderr.clone() })
    }

    /// Sends a request by name and waits for its answer.
    pub async fn call(&self, method: &str, params: Value) -> Answer {
        self.send(method, params)?.answer().await
    }

    /// Sends a typed request.
    pub fn request<M: Method>(&self, method: &M) -> Result<Call, ClientError> {
        let params = serde_json::to_value(method).map_err(|e| ClientError::Protocol(e.to_string()))?;
        self.send(M::NAME, params)
    }

    /// Sends a typed request and waits for its answer.
    pub async fn invoke<M: Method>(&self, method: &M) -> Answer {
        self.request(method)?.answer().await
    }

    /// The first call of the connection. `events` limits the event types this connection is sent (absent: every one).
    pub async fn hello(&self, version: &str, events: Option<&[&str]>) -> Result<Hello, ClientError> {
        let mut params = json!({"protocol": PROTOCOL, "client": {"name": "sherpa-ide", "version": version}});
        if let Some(events) = events {
            params["events"] = json!(events);
        }
        let answer = self.call("rpc.hello", params).await?;
        let hello: Hello = serde_json::from_value(answer).map_err(|e| ClientError::Protocol(e.to_string()))?;
        *self.signing.lock().expect("signing") = Some(hello.capabilities.signing);
        Ok(hello)
    }

    /// Cancels a call of this connection by its request ID.
    pub async fn cancel(&self, request: u64) -> Result<CancelState, ClientError> {
        let answer = self.call("rpc.cancel", json!({"id": request})).await?;
        match answer["state"].as_str() {
            Some("queued") => Ok(CancelState::Queued),
            Some("running") => Ok(CancelState::Running),
            Some("done") => Ok(CancelState::Done),
            other => Err(ClientError::Protocol(format!("rpc.cancel answered state {other:?}"))),
        }
    }

    /// Every event from now on.
    /// Resolves when the connection has closed (the engine exited or the socket ended), after every waiting call was
    /// answered.
    pub async fn closed(&self) {
        let mut ended = self.ended.clone();
        let _ = ended.wait_for(|e| *e).await;
    }

    /// Whether the connection has closed.
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    pub fn events(&self) -> broadcast::Receiver<Value> {
        self.events.subscribe()
    }

    /// Whether this connection may sign, once `rpc.hello` said.
    pub fn signing(&self) -> Option<Signing> {
        *self.signing.lock().expect("signing")
    }

    /// The last lines the engine wrote to its standard error (a spawned engine only).
    pub fn stderr_tail(&self) -> Vec<String> {
        self.stderr.lock().expect("tail").iter().cloned().collect()
    }

    /// The engine's process ID, for an engine this client started.
    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// Stops the engine this client started, at once, with every process it started.
    pub async fn kill(&self) -> std::io::Result<()> {
        if let Some(child) = self.child.lock().await.as_mut() {
            kill_group(child);
            child.kill().await?;
        }
        Ok(())
    }

    /// Closes the connection and, for an engine this client started, waits for it to end (killing it after 10 s).
    pub async fn shutdown(self) -> std::io::Result<Option<std::process::ExitStatus>> {
        drop(self.outgoing);
        let Some(mut child) = self.child.into_inner() else { return Ok(None) };
        if !self.stdio {
            kill_group(&child);
            child.kill().await?;
            return child.wait().await.map(Some);
        }
        match tokio::time::timeout(std::time::Duration::from_secs(10), child.wait()).await {
            Ok(status) => status.map(Some),
            Err(_) => {
                kill_group(&child);
                child.kill().await?;
                child.wait().await.map(Some)
            }
        }
    }
}

/// The engine runs in a process group of its own (Unix): stop the whole group, not only its first process.
#[cfg(unix)]
fn kill_group(child: &Child) {
    if let Some(pid) = child.id() {
        let _ = std::process::Command::new("kill").arg("-KILL").arg(format!("-{pid}")).status();
    }
}

#[cfg(not(unix))]
fn kill_group(_child: &Child) {}
