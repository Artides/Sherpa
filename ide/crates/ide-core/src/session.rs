//! A session with one project: starts the engine (plan 7.1's discovery), keeps the project model current from the
//! engine's events and from file notifications under `generated/` and `native/`, and publishes snapshots the UI draws. The
//! UI never waits on the engine: it reads the latest snapshot and sends commands.

use std::collections::{BTreeMap, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use sherpa_client::{Client, ClientError, Discovery, EngineCommand, Spawn, discover_in};
use sherpa_protocol::{ErrorKind, Hello, Signing};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

use crate::model::{Approvers, DriftCheck, FlowStatus, Inbox, WorkspaceState};
use crate::project::{Project, list_files};
use crate::settings::Settings;

/// How long changes are gathered before the model is read again.
const SETTLE: Duration = Duration::from_millis(150);
/// Lines kept in the Output panel.
const OUTPUT_LINES: usize = 500;

/// Where the connection to the engine stands (plan 7.1).
#[derive(Debug, Clone, PartialEq)]
pub enum Connection {
    Starting,
    /// Discovery found no engine, or it could not be started: what to do is in the message.
    NotFound {
        message: String,
    },
    /// The engine refused the handshake (a protocol of another major, or another reason).
    HelloFailed {
        message: String,
        server: Option<String>,
    },
    /// The engine exited. Restart is offered; nothing restarts on its own.
    Exited {
        message: String,
        stderr: Vec<String>,
    },
    Connected(Connected),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Connected {
    pub engine: String,
    pub protocol: String,
    pub signing: Signing,
    pub found_by: Discovery,
    /// The command line that started the engine, as shown in the status bar's popover.
    pub command: String,
}

impl Connection {
    pub fn word(&self) -> &'static str {
        match self {
            Connection::Starting => "Starting the engine",
            Connection::NotFound { .. } => "Engine not found",
            Connection::HelloFailed { .. } => "Engine refused the connection",
            Connection::Exited { .. } => "Engine exited",
            Connection::Connected(_) => "Connected",
        }
    }
}

/// What the UI draws, whole: replaced, never changed in place.
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// Grows by one with every snapshot.
    pub revision: u64,
    pub connection: Connection,
    pub project: Project,
    /// Calls the model failed to make, for the Problems panel.
    pub problems: Vec<String>,
    /// The Output panel: events and calls, newest last.
    pub output: VecDeque<String>,
    /// The `by` of the last `workspace` event (a call's ID, or `outside`).
    pub last_change_by: Option<String>,
    /// The engine's state was read at least once since the IDE started: the tree shows the project, not only its files.
    pub loaded: bool,
}

pub struct SessionOptions {
    pub root: PathBuf,
    pub settings: Settings,
    /// The engine's repository when the IDE runs from it (plan 7.1, steps 2 and 3).
    pub repository: Option<PathBuf>,
    /// Given to the engine beside the IDE's own environment.
    pub env: Vec<(OsString, OsString)>,
    /// The login shell's `PATH`, when the IDE did not start from a terminal: the engine is looked for and started with it.
    pub login_path: Option<crate::login::LoginPath>,
    /// The IDE's version, sent in `rpc.hello`.
    pub version: String,
}

enum Command {
    Restart,
    Reload,
    Stop,
}

/// A running session. Dropping it stops the engine.
pub struct Session {
    commands: mpsc::UnboundedSender<Command>,
    snapshots: watch::Receiver<Arc<Snapshot>>,
    client: Arc<Mutex<Option<Arc<Client>>>>,
}

impl Session {
    /// Starts the session on the current Tokio runtime.
    pub fn open(options: SessionOptions) -> Self {
        let (commands, receiver) = mpsc::unbounded_channel();
        let first = Snapshot {
            revision: 0,
            connection: Connection::Starting,
            // What the IDE can see without the engine: the files of generated/ and native/.
            project: Project {
                root: options.root.clone(),
                has_sherpa: options.root.join(".sherpa").is_dir(),
                generated: list_files(&options.root, "generated"),
                native: list_files(&options.root, "native"),
                ..Default::default()
            },
            problems: Vec::new(),
            output: VecDeque::new(),
            last_change_by: None,
            loaded: false,
        };
        let (publish, snapshots) = watch::channel(Arc::new(first));
        let client = Arc::new(Mutex::new(None));
        let runner = Runner { options, publish, client: client.clone(), commands: receiver };
        tokio::spawn(runner.run());
        Self { commands, snapshots, client }
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.snapshots.borrow().clone()
    }

    /// A receiver that wakes on every new snapshot.
    pub fn subscribe(&self) -> watch::Receiver<Arc<Snapshot>> {
        self.snapshots.clone()
    }

    /// The connection to the engine, while there is one (for the calls of later milestones).
    pub fn client(&self) -> Option<Arc<Client>> {
        self.client.lock().expect("client").clone()
    }

    /// Starts the engine again: after it exited, or when the person asks.
    pub fn restart(&self) {
        let _ = self.commands.send(Command::Restart);
    }

    /// Reads the whole model again.
    pub fn reload(&self) {
        let _ = self.commands.send(Command::Reload);
    }

    /// Waits until a snapshot satisfies `test`, or the time runs out.
    pub async fn wait_for(&self, limit: Duration, test: impl Fn(&Snapshot) -> bool) -> Option<Arc<Snapshot>> {
        let mut receiver = self.subscribe();
        let wait = async {
            loop {
                let current = receiver.borrow_and_update().clone();
                if test(&current) {
                    return current;
                }
                if receiver.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        };
        tokio::time::timeout(limit, wait).await.ok()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
    }
}

struct Runner {
    options: SessionOptions,
    publish: watch::Sender<Arc<Snapshot>>,
    client: Arc<Mutex<Option<Arc<Client>>>>,
    commands: mpsc::UnboundedReceiver<Command>,
}

/// What must be read again.
#[derive(Default)]
struct Dirty {
    state: bool,
    files: bool,
    at: Option<Instant>,
}

impl Dirty {
    fn mark(&mut self, state: bool, files: bool) {
        self.state |= state;
        self.files |= files;
        self.at.get_or_insert_with(|| Instant::now() + SETTLE);
    }
}

impl Runner {
    fn update(&self, change: impl FnOnce(&mut Snapshot)) {
        self.publish.send_modify(|current| {
            let mut next = (**current).clone();
            change(&mut next);
            next.revision = current.revision + 1;
            *current = Arc::new(next);
        });
    }

    fn log(&self, line: String) {
        self.update(|s| {
            if s.output.len() == OUTPUT_LINES {
                s.output.pop_front();
            }
            s.output.push_back(line);
        });
    }

    async fn run(mut self) {
        loop {
            self.update(|s| s.connection = Connection::Starting);
            match self.connect().await {
                Ok((client, connected)) => {
                    *self.client.lock().expect("client") = Some(client.clone());
                    self.log(format!("engine {} · protocol {} · {}", connected.engine, connected.protocol, connected.command));
                    crate::diag::log(format!(
                        "connected: engine {} protocol {} found by {:?}: {}",
                        connected.engine, connected.protocol, connected.found_by, connected.command
                    ));
                    self.update(|s| s.connection = Connection::Connected(connected));
                    let stop = self.serve(&client).await;
                    *self.client.lock().expect("client") = None;
                    let _ = client.kill().await;
                    match stop {
                        Stop::Exited => {
                            let stderr = client.stderr_tail();
                            crate::diag::log(format!("engine exited; its last error output: {}", stderr.join(" | ")));
                            self.update(|s| {
                                s.connection = Connection::Exited { message: "The engine exited. Restart starts it again.".into(), stderr }
                            });
                        }
                        Stop::Restart => continue,
                        Stop::Quit => return,
                    }
                }
                Err(connection) => {
                    crate::diag::log(format!("not connected: {connection:?}"));
                    self.update(|s| s.connection = connection)
                }
            }
            // Not connected: wait for the person.
            loop {
                match self.commands.recv().await {
                    Some(Command::Restart) => break,
                    Some(Command::Reload) => {}
                    Some(Command::Stop) | None => return,
                }
            }
        }
    }

    async fn connect(&self) -> Result<(Arc<Client>, Connected), Connection> {
        let settings = &self.options.settings;
        let mut env = self.options.env.clone();
        if let Some(login) = self.options.login_path.clone()
            && let Ok(Some(path)) = tokio::task::spawn_blocking(move || login.get()).await
        {
            crate::diag::log(format!("the engine gets the login shell's PATH ({} folders)", std::env::split_paths(&path).count()));
            env.retain(|(k, _)| k != "PATH");
            env.push(("PATH".into(), path));
        }
        let path = env.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.as_os_str());
        let engine: EngineCommand = discover_in(settings.engine().as_ref(), &settings.node(), self.options.repository.as_deref(), path)
            .map_err(|e| Connection::NotFound { message: e.to_string() })?;
        let command =
            std::iter::once(&engine.program).chain(&engine.args).map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        let spawn = Spawn { engine: engine.clone(), root: self.options.root.clone(), watch_seconds: settings.watch_seconds(), env };
        let client = Client::spawn(&spawn)
            .map_err(|e| Connection::NotFound { message: format!("The engine could not be started ({command}): {e}") })?;
        let hello: Hello = match client.hello(&self.options.version, None).await {
            Ok(hello) => hello,
            Err(ClientError::Exited(stderr)) => {
                return Err(Connection::Exited { message: format!("The engine exited before it answered ({command})."), stderr });
            }
            Err(e) => {
                let server = e
                    .rpc()
                    .filter(|r| r.kind() == ErrorKind::Protocol)
                    .and_then(|r| r.data.get("server"))
                    .and_then(Value::as_str)
                    .map(String::from);
                let _ = client.kill().await;
                return Err(Connection::HelloFailed { message: e.to_string(), server });
            }
        };
        let connected = Connected {
            engine: hello.engine.version.clone(),
            protocol: hello.protocol.clone(),
            signing: hello.capabilities.signing,
            found_by: engine.found_by,
            command,
        };
        Ok((Arc::new(client), connected))
    }

    /// Keeps the model current until the engine exits or the person asks for something else.
    async fn serve(&mut self, client: &Arc<Client>) -> Stop {
        let mut events = client.events();
        let (files_tx, mut files_rx) = mpsc::unbounded_channel();
        let mut watcher = Watcher::arm(&self.options.root, files_tx.clone());
        self.load(client, true, true).await;
        let mut dirty = Dirty::default();
        loop {
            let deadline = dirty.at;
            tokio::select! {
                event = events.recv() => match event {
                    Ok(event) => self.on_event(&event, &mut dirty),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => dirty.mark(true, true),
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return Stop::Exited,
                },
                Some(()) = files_rx.recv() => dirty.mark(false, true),
                _ = client.closed() => return Stop::Exited,
                command = self.commands.recv() => match command {
                    Some(Command::Restart) => return Stop::Restart,
                    Some(Command::Reload) => dirty.mark(true, true),
                    Some(Command::Stop) | None => return Stop::Quit,
                },
                _ = tokio::time::sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                    let (state, files) = (dirty.state, dirty.files);
                    dirty = Dirty::default();
                    self.load(client, state, files).await;
                    if files {
                        // `generated/` or `native/` may have appeared or gone.
                        watcher = Watcher::rearm(watcher, &self.options.root, files_tx.clone());
                    }
                }
            }
        }
    }

    fn on_event(&self, event: &Value, dirty: &mut Dirty) {
        let kind = event["type"].as_str().unwrap_or_default();
        match kind {
            "workspace" => {
                let by = event["by"].as_str().unwrap_or("?").to_string();
                let paths: Vec<&str> =
                    event["changed"].as_array().map(|a| a.iter().filter_map(|c| c["path"].as_str()).collect()).unwrap_or_default();
                self.log(format!("workspace changed by {by}: {}", paths.join(", ")));
                self.update(|s| s.last_change_by = Some(by));
                // A change of the lock or of the records can change drift too.
                dirty.mark(true, true);
            }
            "finding" | "approval" | "inbox" => {
                self.log(format!("{kind}: {}", compact(event)));
                dirty.mark(true, false);
            }
            "log" | "stage" | "progress" | "waiting" | "release" => self.log(format!("{kind}: {}", compact(event))),
            _ => {}
        }
    }

    /// Reads the parts of the model that changed. A call that fails leaves that part as it was and says so in Problems.
    async fn load(&self, client: &Client, state: bool, files: bool) {
        let root = self.options.root.clone();
        let started = Instant::now();
        // The project's state is read first, its reads together, and shown as soon as it arrives; the drift marks follow when
        // `drift.check` answers, the slowest read, as it hashes every generated file (I9, the start-up budget of plan 8.1).
        let state_part = async {
            if !state {
                return Vec::new();
            }
            let workspace = async {
                let s = read::<WorkspaceState>(client, "workspace.state", json!({})).await?;
                let open: Vec<String> =
                    s.changes.iter().filter(|c| !matches!(c.status.as_str(), "closed" | "parked")).map(|c| c.id.clone()).collect();
                let answers =
                    futures_util::future::join_all(open.iter().map(|id| read::<FlowStatus>(client, "flow.status", json!({"id": id}))))
                        .await;
                Ok::<_, String>((s, open.into_iter().zip(answers).collect::<Vec<_>>()))
            };
            let (workspace, inbox, approvers) = tokio::join!(
                workspace,
                read::<Inbox>(client, "inbox.list", json!({})),
                read::<Approvers>(client, "approvers.list", json!({}))
            );
            let mut problems = Vec::new();
            let mut next_state = None;
            let mut flows = None;
            match workspace {
                Ok((s, answers)) => {
                    let mut statuses = BTreeMap::new();
                    for (id, answer) in answers {
                        match answer {
                            Ok(f) => {
                                statuses.insert(id, f);
                            }
                            Err(e) => problems.push(format!("flow.status {id}: {e}")),
                        }
                    }
                    next_state = Some(s);
                    flows = Some(statuses);
                }
                Err(e) => problems.push(format!("workspace.state: {e}")),
            }
            let inbox = inbox.map_err(|e| problems.push(format!("inbox.list: {e}"))).ok();
            let approvers = approvers.map_err(|e| problems.push(format!("approvers.list: {e}"))).ok();
            let has_sherpa = root.join(".sherpa").is_dir();
            crate::diag::log(format!("read the project's state in {} ms", started.elapsed().as_millis()));
            crate::diag::mark("state read");
            self.update(move |s| {
                s.loaded = true;
                let p = &mut s.project;
                p.has_sherpa = has_sherpa;
                if let Some(state) = next_state {
                    p.state = state;
                }
                if let Some(a) = approvers {
                    p.approvers = a;
                }
                if let Some(f) = flows {
                    p.flows = f;
                }
                if let Some(i) = inbox {
                    p.inbox = i;
                }
            });
            problems
        };
        let files_part = async {
            if !files {
                return Vec::new();
            }
            let mut problems = Vec::new();
            let drift =
                read::<DriftCheck>(client, "drift.check", json!({})).await.map_err(|e| problems.push(format!("drift.check: {e}"))).ok();
            let listed = (list_files(&root, "generated"), list_files(&root, "native"));
            crate::diag::log(format!("read the drift in {} ms", started.elapsed().as_millis()));
            crate::diag::mark("drift read");
            self.update(move |s| {
                let p = &mut s.project;
                if let Some(d) = drift {
                    p.drift = d.entries;
                }
                (p.generated, p.native) = listed;
            });
            problems
        };
        // In this order, not together: the engine's hashing for `drift.check` holds its one thread, and reads sent beside it
        // wait behind it (measured in I9).
        let mut problems = state_part.await;
        let mut more = files_part.await;
        problems.append(&mut more);
        for problem in &problems {
            crate::diag::log(format!("call failed: {problem}"));
        }
        self.update(move |s| s.problems = problems);
    }
}

enum Stop {
    Exited,
    Restart,
    Quit,
}

async fn read<T: serde::de::DeserializeOwned>(client: &Client, method: &str, params: Value) -> Result<T, String> {
    let value = client.call(method, params).await.map_err(|e| e.to_string())?;
    serde_json::from_value(value).map_err(|e| format!("unexpected answer: {e}"))
}

fn compact(event: &Value) -> String {
    let mut text = event.to_string();
    if text.len() > 300 {
        let mut cut = 300;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push('…');
    }
    text
}

/// File notifications under `generated/` and `native/` (follow-up F-05: the engine sends none for them). When neither
/// exists yet, the root is watched alone, so their creation is seen.
struct Watcher {
    _inner: Option<notify::RecommendedWatcher>,
    watched: Vec<PathBuf>,
}

impl Watcher {
    fn targets(root: &Path) -> Vec<PathBuf> {
        ["generated", "native"].iter().map(|f| root.join(f)).filter(|p| p.is_dir()).collect()
    }

    fn arm(root: &Path, tx: mpsc::UnboundedSender<()>) -> Self {
        use notify::{RecursiveMode, Watcher as _};
        let watched = Self::targets(root);
        let handler = move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event
                && !event.kind.is_access()
            {
                let _ = tx.send(());
            }
        };
        let inner = notify::recommended_watcher(handler).ok().map(|mut w| {
            let _ = w.watch(root, RecursiveMode::NonRecursive);
            for dir in &watched {
                let _ = w.watch(dir, RecursiveMode::Recursive);
            }
            w
        });
        Self { _inner: inner, watched }
    }

    fn rearm(current: Self, root: &Path, tx: mpsc::UnboundedSender<()>) -> Self {
        if Self::targets(root) == current.watched { current } else { Self::arm(root, tx) }
    }
}
