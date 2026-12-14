//! Starting `sherpa serve` on a project: over its standard streams (the IDE's default, D6), or as a WebSocket server on
//! loopback whose address and token it writes to a file only its owner reads.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use crate::client::{Client, ClientError, Wire};
use crate::discover::EngineCommand;

/// How many lines of the engine's standard error are kept, to show when it exits.
const STDERR_TAIL: usize = 50;
/// How long a WebSocket server may take to write its address.
const ADDRESS_WAIT: Duration = Duration::from_secs(60);

/// What to start: the engine, the project, and the environment the engine gets beside the IDE's own.
#[derive(Debug, Clone)]
pub struct Spawn {
    pub engine: EngineCommand,
    pub root: PathBuf,
    /// Seconds between the server's checks for changes no call made (`--watch`); 0 for none.
    pub watch_seconds: u32,
    pub env: Vec<(OsString, OsString)>,
}

impl Spawn {
    fn command(&self) -> Command {
        let mut command = Command::new(&self.engine.program);
        command
            .args(&self.engine.args)
            .arg("serve")
            .arg("--root")
            .arg(&self.root)
            .arg("--watch")
            .arg(self.watch_seconds.to_string())
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        // Its own process group, so that stopping the engine stops whatever it started (plan 7.1: engine exited, Restart).
        #[cfg(unix)]
        command.process_group(0);
        command
    }
}

fn keep_stderr(child: &mut Child) -> Arc<Mutex<VecDeque<String>>> {
    let tail: Arc<Mutex<VecDeque<String>>> = Arc::default();
    if let Some(stderr) = child.stderr.take() {
        let tail = tail.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let mut tail = tail.lock().expect("tail");
                if tail.len() == STDERR_TAIL {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        });
    }
    tail
}

impl Client {
    /// Starts the engine on the project and connects over its standard streams. No call is made yet.
    pub fn spawn(spawn: &Spawn) -> Result<Self, ClientError> {
        let mut child = spawn.command().spawn().map_err(ClientError::Spawn)?;
        let mut stdin = child.stdin.take().ok_or_else(|| ClientError::Protocol("no standard input".into()))?;
        let stdout = child.stdout.take().ok_or_else(|| ClientError::Protocol("no standard output".into()))?;
        let tail = keep_stderr(&mut child);
        let (client_wire, mut engine_wire) = Wire::pair();
        tokio::spawn(async move {
            while let Some(mut line) = engine_wire.incoming.recv().await {
                line.push('\n');
                if stdin.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
            // The client went away: closing the engine's input ends it.
        });
        let to_client = engine_wire.outgoing;
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if to_client.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Client::assemble(client_wire, tail, Some(child), true))
    }

    /// Starts the engine as a WebSocket server on loopback (`--port 0 --token-file`), reads its address and token from
    /// the file, and connects. `token_file` must not exist yet; the IDE keeps it in its own data folder.
    pub async fn spawn_websocket(spawn: &Spawn, token_file: &Path) -> Result<Self, ClientError> {
        let mut command = spawn.command();
        command.arg("--port").arg("0").arg("--token-file").arg(token_file).stdin(Stdio::null()).stdout(Stdio::null());
        let mut child = command.spawn().map_err(ClientError::Spawn)?;
        let tail = keep_stderr(&mut child);
        let started = tokio::time::Instant::now();
        let address = loop {
            if let Ok(text) = std::fs::read_to_string(token_file)
                && let Ok(address) = serde_json::from_str::<serde_json::Value>(&text)
            {
                break address;
            }
            if let Ok(Some(_)) = child.try_wait() {
                tokio::time::sleep(Duration::from_millis(100)).await;
                return Err(ClientError::Exited(tail.lock().expect("tail").iter().cloned().collect()));
            }
            if started.elapsed() > ADDRESS_WAIT {
                return Err(ClientError::Connect("the engine wrote no address in its token file".into()));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let port = address["port"].as_u64().ok_or_else(|| ClientError::Protocol("the token file has no port".into()))?;
        let token = address["token"].as_str().ok_or_else(|| ClientError::Protocol("the token file has no token".into()))?;
        let wire = connect(&format!("ws://127.0.0.1:{port}/"), token).await?;
        Ok(Client::assemble(wire, tail, Some(child), false))
    }

    /// Connects to a WebSocket server already running at `url` (`ws://host:port/`), with its token.
    pub async fn connect_websocket(url: &str, token: &str) -> Result<Self, ClientError> {
        Ok(Client::over(connect(url, token).await?))
    }
}

/// Opens the WebSocket, the token in a header (kept out of URLs and logs), frames limited as the server limits them.
async fn connect(url: &str, token: &str) -> Result<Wire, ClientError> {
    let mut request = url.into_client_request().map_err(|e| ClientError::Connect(e.to_string()))?;
    let bearer = HeaderValue::from_str(&format!("Bearer {token}")).map_err(|e| ClientError::Connect(e.to_string()))?;
    request.headers_mut().insert("Authorization", bearer);
    let config = WebSocketConfig::default()
        .max_message_size(Some(sherpa_protocol::MAX_FRAME + 1024))
        .max_frame_size(Some(sherpa_protocol::MAX_FRAME + 1024));
    let (socket, _) = tokio_tungstenite::connect_async_with_config(request, Some(config), false)
        .await
        .map_err(|e| ClientError::Connect(e.to_string()))?;
    let (mut sink, mut stream) = socket.split();
    let (client_wire, mut engine_wire) = Wire::pair();
    tokio::spawn(async move {
        while let Some(line) = engine_wire.incoming.recv().await {
            if sink.send(Message::text(line)).await.is_err() {
                break;
            }
        }
        let _ = sink.close().await;
    });
    let to_client: mpsc::UnboundedSender<String> = engine_wire.outgoing;
    tokio::spawn(async move {
        while let Some(Ok(message)) = stream.next().await {
            match message {
                Message::Text(text) => {
                    if to_client.send(text.to_string()).is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    });
    Ok(client_wire)
}
