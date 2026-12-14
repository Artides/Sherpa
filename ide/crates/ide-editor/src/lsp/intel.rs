//! The servers of one window: one per Swift package, started on the first file opened in it, started again once after
//! a stop, and the one line the code view shows when a file cannot be served fully (decision 0010).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio::sync::Mutex;

use super::server::{Launch, Server};
use super::swift;

/// After this many stops of a package's server in one window, it is not started again.
pub const MAX_STOPS: u32 = 2;

/// What the code view can offer for a file.
#[derive(Clone, Debug, PartialEq)]
pub enum Health {
    /// Completion, hover, definition and diagnostics.
    Ready,
    /// The server is preparing the package: answers come once it is done.
    Indexing,
    /// The server answers about this file alone: why.
    Partial(String),
    /// Highlighting only: why.
    Off(String),
}

impl Health {
    /// The one line the code view shows.
    pub fn line(&self) -> String {
        match self {
            Health::Ready => "Swift: completion, hover, definition and errors from sourcekit-lsp.".into(),
            Health::Indexing => "Swift: sourcekit-lsp is preparing the package; completion and errors come once it is done.".into(),
            Health::Partial(why) | Health::Off(why) => why.clone(),
        }
    }

    pub fn serves(&self) -> bool {
        !matches!(self, Health::Off(_))
    }
}

/// A file handed to its server: the server (none when highlighting only) and what it can offer.
#[derive(Clone, Debug)]
pub struct Attached {
    /// The file's absolute path.
    pub path: PathBuf,
    pub server: Option<Arc<Server>>,
    pub health: Health,
}

#[derive(Default)]
struct Slot {
    server: Option<Arc<Server>>,
    stops: u32,
}

pub struct Intel {
    project: PathBuf,
    data: PathBuf,
    remote: bool,
    timeout: Duration,
    program: Option<String>,
    found: OnceLock<Result<swift::Found, String>>,
    slots: Mutex<HashMap<PathBuf, Slot>>,
}

pub const KOTLIN: &str = "Highlighting only: no Kotlin language server is used (decision 0010). Open in Android Studio for more.";
pub const REMOTE: &str = "Highlighting only: the engine runs on another machine, and a language server needs the files here.";
pub const LOOSE: &str = "Swift, partial: this file is in no Swift package target, so answers cover this file alone.";

fn stopped_twice() -> String {
    format!("Highlighting only: the Swift language server stopped {MAX_STOPS} times in this window; it is not started again.")
}

impl Intel {
    /// The servers of a project. `data` is the IDE's data folder (servers keep their build there); `remote` says the
    /// engine runs on another machine.
    pub fn new(project: &Path, data: &Path, remote: bool) -> Self {
        Intel {
            // Servers answer with real paths (`/private/var/...` for `/var/...`): so does the IDE.
            project: project.canonicalize().unwrap_or_else(|_| project.to_path_buf()),
            data: data.to_path_buf(),
            remote,
            timeout: Duration::from_secs(20),
            program: None,
            found: OnceLock::new(),
            slots: Mutex::default(),
        }
    }

    /// The project's root, as a real path.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// The path from the project's root of a file a server named, if it is in the project.
    pub fn relative(&self, path: &Path) -> Option<String> {
        let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        real.strip_prefix(&self.project).ok().map(|r| r.to_string_lossy().into_owned())
    }

    /// The server's program instead of looking for it (`none`: not on this machine). See [`swift::PROGRAM_VARIABLE`].
    pub fn with_program(mut self, program: Option<String>) -> Self {
        self.program = program;
        self
    }

    /// How long one request may take.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Hands a file (by its path from the project's root) to its server, starting the server if needed. `None` for a
    /// file no language server is for (YAML, JSON, ...).
    pub async fn attach(&self, rel: &str, text: &str) -> Option<Attached> {
        let path = self.project.join(rel);
        let off = |why: String| Some(Attached { path: path.clone(), server: None, health: Health::Off(why) });
        match super::super::language(rel) {
            "swift" => {}
            "kotlin" => return off(KOTLIN.into()),
            _ => return None,
        }
        if self.remote {
            return off(REMOTE.into());
        }
        let found = match self.found.get_or_init(|| swift::find(self.program.as_deref())) {
            Ok(f) => f.clone(),
            Err(why) => return off(why.clone()),
        };
        let package = swift::package_of(&self.project, &path);
        let partial = !package.as_ref().is_some_and(|p| swift::in_target(p, &path));
        let workspace = package.unwrap_or_else(|| self.project.clone());

        let mut slots = self.slots.lock().await;
        let slot = slots.entry(workspace.clone()).or_default();
        let server = loop {
            if let Some(s) = slot.server.as_ref().filter(|s| s.exited().is_none()) {
                break s.clone();
            }
            if slot.server.take().is_some() {
                slot.stops += 1;
            }
            if slot.stops >= MAX_STOPS {
                return off(stopped_twice());
            }
            let launch = Launch {
                program: found.program.clone(),
                args: vec![],
                root: workspace.clone(),
                env: vec![],
                init_options: swift::init_options(&found, &workspace, &self.data),
            };
            match Server::start(&launch, self.timeout).await {
                Ok(s) => slot.server = Some(s),
                Err(_) => slot.stops += 1,
            }
        };
        drop(slots);
        server.open(&path, "swift", text);
        let health = if partial {
            Health::Partial(LOOSE.into())
        } else if server.busy() {
            Health::Indexing
        } else {
            Health::Ready
        };
        Some(Attached { path, server: Some(server), health })
    }

    /// The health of an attached file now (indexing comes and goes; a stopped server is off until attached again).
    pub fn health(&self, attached: &Attached) -> Health {
        match (&attached.health, &attached.server) {
            (Health::Ready | Health::Indexing, Some(s)) if s.exited().is_some() => {
                Health::Off("Swift: the language server stopped; it is being started again.".into())
            }
            (Health::Ready | Health::Indexing, Some(s)) => {
                if s.busy() {
                    Health::Indexing
                } else {
                    Health::Ready
                }
            }
            (h, _) => h.clone(),
        }
    }

    /// Records that a server stopped (its `Exited` event): the next attach starts it again, up to [`MAX_STOPS`].
    pub async fn stopped(&self, server: &Arc<Server>) {
        let mut slots = self.slots.lock().await;
        for slot in slots.values_mut() {
            if slot.server.as_ref().is_some_and(|s| Arc::ptr_eq(s, server)) {
                slot.server = None;
                slot.stops += 1;
            }
        }
    }

    /// The servers running now.
    pub async fn running(&self) -> usize {
        self.slots.lock().await.values().filter(|s| s.server.as_ref().is_some_and(|s| s.exited().is_none())).count()
    }

    /// Stops every server (the window closes, or the project changes).
    pub async fn stop_all(&self) {
        let servers: Vec<Arc<Server>> = self.slots.lock().await.values_mut().filter_map(|s| s.server.take()).collect();
        for s in servers {
            s.stop().await;
        }
    }
}
