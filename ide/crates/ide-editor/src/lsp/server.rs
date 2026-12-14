//! One running language server over its standard input and output.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lsp_types::{CompletionResponse, Diagnostic, Hover, LocationLink, Position, Range};
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, mpsc, oneshot};

use super::{frame, path_of, uri_of};

/// How to start a server: its program, arguments, working folder, extra environment, and the options of `initialize`.
#[derive(Clone, Debug)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// The workspace: the server's working folder and the `rootUri`.
    pub root: PathBuf,
    pub env: Vec<(String, String)>,
    pub init_options: Value,
}

/// What the server says without being asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// New pushed diagnostics for this file.
    Diagnostics(PathBuf),
    /// The server asks the client to pull diagnostics again (`workspace/diagnostic/refresh`).
    Refresh,
    /// Work-done progress began or ended: `true` while some work is under way.
    Busy(bool),
    /// The server's process ended: the reason, in words.
    Exited(String),
}

type Pending = Arc<Mutex<HashMap<i64, oneshot::Sender<Result<Value, String>>>>>;

#[derive(Default)]
struct Shared {
    pushed: HashMap<PathBuf, Vec<Diagnostic>>,
    progress: HashSet<String>,
    exited: Option<String>,
}

pub struct Server {
    out: mpsc::UnboundedSender<Vec<u8>>,
    pending: Pending,
    next: AtomicI64,
    shared: Arc<Mutex<Shared>>,
    events: broadcast::Sender<Event>,
    versions: Mutex<HashMap<PathBuf, i32>>,
    child: Mutex<Option<Child>>,
    /// The server's `capabilities`, from `initialize`.
    pub capabilities: Value,
    pub root: PathBuf,
    /// How long a request may take before it is given up.
    pub timeout: Duration,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server").field("root", &self.root).finish()
    }
}

const CLIENT_CAPABILITIES: &str = r#"{
  "general": {"positionEncodings": ["utf-16"]},
  "window": {"workDoneProgress": true},
  "workspace": {"configuration": true, "diagnostics": {"refreshSupport": true}},
  "textDocument": {
    "synchronization": {"didSave": false, "dynamicRegistration": false},
    "completion": {"completionItem": {"snippetSupport": false, "documentationFormat": ["markdown", "plaintext"],
                   "insertReplaceSupport": true, "labelDetailsSupport": true}, "contextSupport": true},
    "hover": {"contentFormat": ["markdown", "plaintext"]},
    "definition": {"linkSupport": true},
    "publishDiagnostics": {"relatedInformation": false},
    "diagnostic": {"dynamicRegistration": false, "relatedDocumentSupport": false}
  }
}"#;

impl Server {
    /// Starts the server and completes `initialize` / `initialized`. The process is killed when the server is dropped.
    pub async fn start(launch: &Launch, timeout: Duration) -> Result<Arc<Server>, String> {
        let mut command = Command::new(&launch.program);
        command
            .args(&launch.args)
            .current_dir(&launch.root)
            .envs(launch.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|e| format!("{} could not start: {e}", launch.program.display()))?;
        let mut stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let (out, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let pending: Pending = Arc::default();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (events, _) = broadcast::channel(64);

        tokio::spawn(async move {
            while let Some(bytes) = rx.recv().await {
                if stdin.write_all(&bytes).await.is_err() || stdin.flush().await.is_err() {
                    break;
                }
            }
        });
        tokio::spawn(read_loop(BufReader::new(stdout), out.clone(), pending.clone(), shared.clone(), events.clone()));

        let mut server = Server {
            out,
            pending,
            next: AtomicI64::new(0),
            shared,
            events,
            versions: Mutex::default(),
            child: Mutex::new(Some(child)),
            capabilities: Value::Null,
            root: launch.root.clone(),
            timeout,
        };
        let root = uri_of(&launch.root);
        let caps: Value = serde_json::from_str(CLIENT_CAPABILITIES).expect("the client's capabilities are JSON");
        let init = server
            .request(
                "initialize",
                json!({
                    "processId": std::process::id(),
                    "clientInfo": {"name": "Sherpa IDE"},
                    "rootUri": root,
                    "workspaceFolders": [{"uri": root, "name": "workspace"}],
                    "capabilities": caps,
                    "initializationOptions": launch.init_options,
                }),
            )
            .await?;
        server.capabilities = init.get("capabilities").cloned().unwrap_or(Value::Null);
        server.notify("initialized", json!({}));
        Ok(Arc::new(server))
    }

    /// Events from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    /// Why the process ended, once it has.
    pub fn exited(&self) -> Option<String> {
        self.shared.lock().expect("lsp state").exited.clone()
    }

    /// Some work-done progress is under way (the server is indexing or preparing the package).
    pub fn busy(&self) -> bool {
        !self.shared.lock().expect("lsp state").progress.is_empty()
    }

    pub fn notify(&self, method: &str, params: Value) {
        let _ = self.out.send(frame::encode(&json!({"jsonrpc": "2.0", "method": method, "params": params})));
    }

    /// A request and its result, within [`Server::timeout`]. An error reply, a stop or a timeout is an error in words.
    pub async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        self.pending.lock().expect("lsp pending").insert(id, tx);
        if let Some(why) = self.exited() {
            self.pending.lock().expect("lsp pending").remove(&id);
            return Err(why);
        }
        let _ = self.out.send(frame::encode(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})));
        match tokio::time::timeout(self.timeout, rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(self.exited().unwrap_or_else(|| "the language server stopped".into())),
            Err(_) => {
                self.pending.lock().expect("lsp pending").remove(&id);
                let _ = self.out.send(frame::encode(&json!({"jsonrpc": "2.0", "method": "$/cancelRequest", "params": {"id": id}})));
                Err(format!("{method} took more than {} s", self.timeout.as_secs()))
            }
        }
    }

    /// `textDocument/didOpen`, or `didChange` with the whole text if the file is already open.
    pub fn open(&self, path: &Path, language: &str, text: &str) {
        let mut versions = self.versions.lock().expect("lsp versions");
        let uri = uri_of(path);
        match versions.get_mut(path) {
            Some(v) => {
                *v += 1;
                self.notify(
                    "textDocument/didChange",
                    json!({"textDocument": {"uri": uri, "version": *v}, "contentChanges": [{"text": text}]}),
                );
            }
            None => {
                versions.insert(path.to_path_buf(), 1);
                self.notify(
                    "textDocument/didOpen",
                    json!({"textDocument": {"uri": uri, "languageId": language, "version": 1, "text": text}}),
                );
            }
        }
    }

    /// The whole new text of an open file.
    pub fn change(&self, path: &Path, text: &str) {
        let mut versions = self.versions.lock().expect("lsp versions");
        if let Some(v) = versions.get_mut(path) {
            *v += 1;
            self.notify(
                "textDocument/didChange",
                json!({"textDocument": {"uri": uri_of(path), "version": *v}, "contentChanges": [{"text": text}]}),
            );
        }
    }

    pub fn close(&self, path: &Path) {
        if self.versions.lock().expect("lsp versions").remove(path).is_some() {
            self.notify("textDocument/didClose", json!({"textDocument": {"uri": uri_of(path)}}));
        }
        self.shared.lock().expect("lsp state").pushed.remove(path);
    }

    fn at(path: &Path, position: Position) -> Value {
        json!({"textDocument": {"uri": uri_of(path)}, "position": position})
    }

    pub async fn completion(&self, path: &Path, position: Position) -> Result<Option<CompletionResponse>, String> {
        let r = self.request("textDocument/completion", Self::at(path, position)).await?;
        serde_json::from_value(r).map_err(|e| format!("completion: {e}"))
    }

    pub async fn hover(&self, path: &Path, position: Position) -> Result<Option<Hover>, String> {
        let r = self.request("textDocument/hover", Self::at(path, position)).await?;
        serde_json::from_value(r).map_err(|e| format!("hover: {e}"))
    }

    /// Definitions as links, whichever of the three shapes the server answers with.
    pub async fn definition(&self, path: &Path, position: Position) -> Result<Vec<LocationLink>, String> {
        let r = self.request("textDocument/definition", Self::at(path, position)).await?;
        Ok(links(&r))
    }

    /// The file's diagnostics: pulled if the server offers it, else the last ones it pushed.
    pub async fn diagnostics(&self, path: &Path) -> Result<Vec<Diagnostic>, String> {
        if self.capabilities.get("diagnosticProvider").is_some_and(|v| !v.is_null()) {
            let r = self.request("textDocument/diagnostic", json!({"textDocument": {"uri": uri_of(path)}})).await?;
            if r.get("kind").and_then(Value::as_str) == Some("full") {
                let items = r.get("items").cloned().unwrap_or(Value::Array(vec![]));
                return serde_json::from_value(items).map_err(|e| format!("diagnostics: {e}"));
            }
        }
        Ok(self.pushed(path).unwrap_or_default())
    }

    /// The diagnostics last pushed for a file.
    pub fn pushed(&self, path: &Path) -> Option<Vec<Diagnostic>> {
        self.shared.lock().expect("lsp state").pushed.get(path).cloned()
    }

    /// `shutdown` and `exit`, each given a few seconds; then the process is killed.
    pub async fn stop(&self) {
        let short = Duration::from_secs(3);
        if self.exited().is_none() {
            let _ = tokio::time::timeout(short, self.request("shutdown", Value::Null)).await;
            self.notify("exit", Value::Null);
        }
        let child = self.child.lock().expect("lsp child").take();
        if let Some(mut child) = child
            && tokio::time::timeout(short, child.wait()).await.is_err()
        {
            let _ = child.kill().await;
        }
    }
}

/// `Location`, `Location[]` or `LocationLink[]` (or null), as links.
pub(crate) fn links(r: &Value) -> Vec<LocationLink> {
    let items = match r {
        Value::Array(a) => a.clone(),
        Value::Null => vec![],
        one => vec![one.clone()],
    };
    items
        .into_iter()
        .filter_map(|v| {
            if v.get("targetUri").is_some() {
                serde_json::from_value(v).ok()
            } else {
                let uri = v.get("uri")?.clone();
                let range: Range = serde_json::from_value(v.get("range")?.clone()).ok()?;
                serde_json::from_value(json!({"targetUri": uri, "targetRange": range, "targetSelectionRange": range})).ok()
            }
        })
        .collect()
}

async fn read_loop(
    mut stdout: BufReader<tokio::process::ChildStdout>,
    out: mpsc::UnboundedSender<Vec<u8>>,
    pending: Pending,
    shared: Arc<Mutex<Shared>>,
    events: broadcast::Sender<Event>,
) {
    let why = loop {
        let message = match frame::read(&mut stdout).await {
            Ok(Some(m)) => m,
            Ok(None) => break "the language server stopped".to_string(),
            Err(e) => break format!("the language server sent something unreadable: {e}"),
        };
        let method = message.get("method").and_then(Value::as_str).map(String::from);
        match (message.get("id"), method) {
            // A reply to one of ours.
            (Some(id), None) => {
                let Some(id) = id.as_i64() else { continue };
                if let Some(tx) = pending.lock().expect("lsp pending").remove(&id) {
                    let result = match message.get("error") {
                        Some(e) => Err(e.get("message").and_then(Value::as_str).unwrap_or("error").to_string()),
                        None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
                    };
                    let _ = tx.send(result);
                }
            }
            // A request from the server: every one gets an answer, so the server never waits on the IDE.
            (Some(id), Some(method)) => {
                let result = match method.as_str() {
                    "workspace/configuration" => {
                        let n = message.pointer("/params/items").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
                        Value::Array(vec![Value::Null; n])
                    }
                    "workspace/diagnostic/refresh" => {
                        let _ = events.send(Event::Refresh);
                        Value::Null
                    }
                    _ => Value::Null,
                };
                let _ = out.send(frame::encode(&json!({"jsonrpc": "2.0", "id": id, "result": result})));
            }
            (None, Some(method)) => match method.as_str() {
                "textDocument/publishDiagnostics" => {
                    let Some(path) = message.pointer("/params/uri").and_then(Value::as_str).and_then(path_of) else {
                        continue;
                    };
                    let items: Vec<Diagnostic> =
                        message.pointer("/params/diagnostics").cloned().and_then(|d| serde_json::from_value(d).ok()).unwrap_or_default();
                    shared.lock().expect("lsp state").pushed.insert(path.clone(), items);
                    let _ = events.send(Event::Diagnostics(path));
                }
                "$/progress" => {
                    let token = message.pointer("/params/token").map(|t| t.to_string()).unwrap_or_default();
                    let kind = message.pointer("/params/value/kind").and_then(Value::as_str).unwrap_or("");
                    let mut s = shared.lock().expect("lsp state");
                    let before = !s.progress.is_empty();
                    match kind {
                        "begin" => {
                            s.progress.insert(token);
                        }
                        "end" => {
                            s.progress.remove(&token);
                        }
                        _ => {}
                    }
                    let after = !s.progress.is_empty();
                    drop(s);
                    if before != after {
                        let _ = events.send(Event::Busy(after));
                    }
                }
                _ => {}
            },
            (None, None) => {}
        }
    };
    {
        let mut s = shared.lock().expect("lsp state");
        s.exited = Some(why.clone());
        s.progress.clear();
    }
    for (_, tx) in pending.lock().expect("lsp pending").drain() {
        let _ = tx.send(Err(why.clone()));
    }
    let _ = events.send(Event::Exited(why));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_definition_shapes_become_links() {
        let range = json!({"start": {"line": 5, "character": 1}, "end": {"line": 5, "character": 4}});
        let loc = json!({"uri": "file:///a.swift", "range": range});
        assert_eq!(links(&loc).len(), 1);
        assert_eq!(links(&json!([loc, loc])).len(), 2);
        let link = json!([{"targetUri": "file:///b.swift", "targetRange": range, "targetSelectionRange": range}]);
        assert_eq!(links(&link)[0].target_uri.as_str(), "file:///b.swift");
        assert!(links(&Value::Null).is_empty());
    }
}
