//! The local JSON-RPC server (14-protocol.md): a Unix file socket at mode 0600 in a 0700 folder,
//! or standard input and output; no network port of any kind (FS-PROTO-13, decision 0210).
//!
//! Each connection has a reader thread and a writer thread. Reads run at once on their own
//! thread and never wait for the writer (FS-PROTO-06); writes go to one queue served by one
//! worker, in arrival order (FS-PROTO-07). Events are numbered, kept in memory and replayed by
//! `rpc.since` (FS-PROTO-25 to FS-PROTO-28).

pub mod events;
pub mod picture;
pub mod place;
pub mod tail;

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use sherpa_base::Cancel;
use sherpa_protocol::dispatch::{self, Host};
use sherpa_protocol::event::{Event, TYPES};
use sherpa_protocol::outcome::Outcome;
use sherpa_protocol::params::{self, is_key_material};
use sherpa_protocol::rpc::{self, Incoming, Message};
use sherpa_protocol::table::{self, Kind};
use sherpa_protocol::{PROTOCOL, catalogue};

use events::{Log, Out, Outbound, lock};
use picture::Picture;

/// Why the server could not start or stopped.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    /// The socket's folder is wider than 0700 or another user's (`server/folder`, exit 5).
    #[error("the server's folder {0} is not the person's own or is open to others")]
    Folder(String),
    /// A server already serves the project (`server/running`, exit 4).
    #[error("a server already serves this project: process {pid}, socket {socket}")]
    Running {
        /// Its process.
        pid: u32,
        /// Its socket.
        socket: String,
    },
    /// A file could not be made or read.
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
}

impl ServerError {
    /// The exit and rule (FS-PROTO-12).
    #[must_use]
    pub fn exit(&self) -> (u8, &'static str) {
        match self {
            Self::Folder(_) => (5, "server/folder"),
            Self::Running { .. } => (4, "server/running"),
            Self::Io(..) => (1, "server/io"),
        }
    }
}

/// How the server runs.
#[derive(Debug, Clone)]
pub struct Options {
    /// The watch period (FS-PROTO-24).
    pub watch: Duration,
    /// The engine's version and commit (FS-PROTO-20).
    pub engine: String,
    /// The commit the engine was built from.
    pub commit: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            watch: Duration::from_secs(2),
            engine: env!("CARGO_PKG_VERSION").to_owned(),
            commit: "unknown".to_owned(),
        }
    }
}

/// One write waiting for the worker.
struct Job {
    call: String,
    id: Option<Value>,
    method: &'static table::Method,
    params: params::Params,
    cancel: Cancel,
    answered: Arc<(Mutex<Option<Value>>, Condvar)>,
}

/// The state of a call (FS-PROTO-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Queued,
    Running,
    Done,
}

/// What every connection shares.
pub struct Core {
    host: Arc<dyn Host>,
    options: Options,
    log: Mutex<Log>,
    queue: Mutex<VecDeque<Job>>,
    queued: Condvar,
    calls: Mutex<BTreeMap<String, (State, Cancel, usize)>>,
    next_call: AtomicU64,
    picture: Mutex<Picture>,
    stopping: AtomicBool,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core")
            .field("root", &self.host.root())
            .finish_non_exhaustive()
    }
}

/// How often the run log is read while a write runs.
const TAIL_EVERY: Duration = Duration::from_millis(25);

fn epoch() -> String {
    uuid::Uuid::now_v7().to_string()
}

impl Core {
    /// A server's shared state on `host`.
    #[must_use]
    pub fn new(host: Arc<dyn Host>, options: Options) -> Arc<Self> {
        let picture = Picture::take(host.as_ref(), &Picture::default());
        Arc::new(Self {
            host,
            options,
            log: Mutex::new(Log::new(epoch())),
            queue: Mutex::new(VecDeque::new()),
            queued: Condvar::new(),
            calls: Mutex::new(BTreeMap::new()),
            next_call: AtomicU64::new(1),
            picture: Mutex::new(picture),
            stopping: AtomicBool::new(false),
        })
    }

    /// The epoch.
    #[must_use]
    pub fn epoch(&self) -> String {
        lock(&self.log).epoch.clone()
    }

    /// Numbers and sends `event`, withholding one that carries a secret (FS-PROTO-29).
    pub fn emit(&self, event: Event) {
        let text = serde_json::to_string(&event).unwrap_or_default();
        let event = if self.carries_secret(&text) {
            Event::new("log", json!({"entry": {"withheld": event.kind}}))
        } else {
            event
        };
        lock(&self.log).emit(event);
    }

    fn carries_secret(&self, text: &str) -> bool {
        is_key_material(text)
            || self
                .host
                .secrets()
                .iter()
                .any(|s| !s.is_empty() && text.contains(s.as_str()))
    }

    /// Starts the write worker and the watch.
    pub fn start(self: &Arc<Self>) {
        let me = Arc::clone(self);
        std::thread::spawn(move || me.work());
        let me = Arc::clone(self);
        std::thread::spawn(move || me.watch());
    }

    /// Stops the worker and the watch after the current write.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.queued.notify_all();
    }

    fn work(&self) {
        loop {
            let job = {
                let mut q = lock(&self.queue);
                loop {
                    if let Some(j) = q.pop_front() {
                        break j;
                    }
                    if self.stopping.load(Ordering::SeqCst) {
                        return;
                    }
                    q = self
                        .queued
                        .wait_timeout(q, Duration::from_millis(200))
                        .map_or_else(|e| e.into_inner().0, |(g, _)| g);
                }
            };
            self.run_write(job);
        }
    }

    fn set_state(&self, call: &str, state: State) {
        if let Some(c) = lock(&self.calls).get_mut(call) {
            c.0 = state;
        }
    }

    /// Runs one write (FS-PROTO-26): `stage` started, the call, then `workspace`, `flow`,
    /// `inbox`, `waiting`, `stage` finished, then the answer.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the job is the worker's; it ends here"
    )]
    fn run_write(&self, job: Job) {
        let cancelled = lock(&self.calls)
            .get(&job.call)
            .is_some_and(|c| c.0 == State::Done);
        let outcome = if cancelled || job.cancel.is_cancelled() {
            Outcome::rule(&catalogue::CANCELLED).with("started", false)
        } else {
            self.set_state(&job.call, State::Running);
            self.emit(Event::new(
                "stage",
                json!({"call": job.call, "method": job.method.name, "phase": "started", "flow": job.params.text("id")}),
            ));
            let before = lock(&self.picture).clone();
            // 08 FS-FLOW-62, FS-PROTO-19: a call on a flow in a worktree changes that tree; its
            // events name paths relative to it and carry the flow.
            let flow = job
                .params
                .flow_id(if job.method.is_flow() { "id" } else { "flow" })
                .map(|f| f.to_string());
            let worktree = dispatch::scope::worktree(self.host.as_ref(), job.method, &job.params)
                .ok()
                .flatten()
                .map(|root| dispatch::scope::Scoped {
                    inner: self.host.as_ref(),
                    root,
                });
            let tree_before = worktree
                .as_ref()
                .map(|w| Picture::take(w, &Picture::default()));
            // FS-PROTO-26: findings and approvals are sent as the call records them, in the tree
            // it runs on; the events after it leave out what was sent.
            let (call_root, start) = match (&worktree, &tree_before) {
                (Some(w), Some(tb)) => (w.root.clone(), picture::Raised::from_picture(tb)),
                _ => (
                    self.host.root().to_owned(),
                    picture::Raised::from_picture(&before),
                ),
            };
            let (out, raised) = self.tailed(&job, flow.as_deref(), &before, &call_root, start);
            let (tree_raised, main_raised) = if worktree.is_some() {
                (raised, picture::Raised::from_picture(&before))
            } else {
                (picture::Raised::default(), raised)
            };
            if let (Some(w), Some(tb)) = (&worktree, &tree_before) {
                let ta = Picture::take(w, tb);
                for mut e in tb.events_after(&ta, &job.call, &tree_raised) {
                    if let Some(f) = &flow {
                        e.members.insert("flow".to_owned(), json!(f));
                    }
                    self.emit(e);
                }
            }
            let after = Picture::take(self.host.as_ref(), &before);
            for e in before.events_after(&after, &job.call, &main_raised) {
                self.emit(e);
            }
            *lock(&self.picture) = after;
            if out.exit == 3 {
                let waiting = out
                    .result
                    .as_ref()
                    .and_then(|r| r.get("waiting"))
                    .cloned()
                    .unwrap_or(Value::Null);
                self.emit(Event::new(
                    "waiting",
                    json!({
                        "call": job.call, "method": job.method.name, "flow": job.params.text("id"),
                        "act": waiting.get("acts").cloned().unwrap_or(Value::Null),
                        "subject": waiting.get("link").cloned().unwrap_or(Value::Null),
                        "questions": waiting.get("list").map_or_default(|l| l.as_array().map_or_default(|a| a.iter().filter_map(|q| q.get("id").cloned()).collect::<Vec<_>>())),
                    }),
                ));
            }
            let phase = match out.exit {
                0 | 3 => "finished",
                4 if out.rule.as_deref() == Some(catalogue::CANCELLED.as_str()) => "cancelled",
                _ => "failed",
            };
            self.emit(Event::new(
                "stage",
                json!({"call": job.call, "method": job.method.name, "phase": phase, "exit": out.exit, "flow": job.params.text("id")}),
            ));
            out
        };
        self.finish(&job, &outcome);
    }

    /// Runs `job`'s call while its run log is tailed (FS-PROTO-26): every entry appended is sent
    /// as `log`, and as `progress` with the meter's figures so far (FS-MODEL-38); every finding
    /// and approval recorded under `call_root` is sent as `finding` and `approval` when it is
    /// recorded (flagged with the flow of a scoped call). The tail and the records are read again
    /// once the call has returned, so nothing is missed. Returns the answer and what was sent.
    fn tailed(
        &self,
        job: &Job,
        flow: Option<&str>,
        before: &Picture,
        call_root: &std::path::Path,
        raised: picture::Raised,
    ) -> (Outcome, picture::Raised) {
        let step = flow
            .and_then(|f| before.step_of(f))
            .unwrap_or_else(|| json!(job.method.name));
        let scoped = call_root != self.host.root();
        let fallback = raised.clone();
        let tail = self.host.run_log().map(tail::Tail::at_end);
        let mut watched = (tail, tail::Meter::default(), raised);
        let done = AtomicBool::new(false);
        let send = |watched: &mut (Option<tail::Tail>, tail::Meter, picture::Raised)| {
            let (tail, meter, raised) = watched;
            if let Some(tail) = tail.as_mut() {
                for entry in tail.drain() {
                    meter.count(&entry);
                    self.emit(Event::new("log", json!({"entry": entry})));
                    let mut members = json!({
                        "call": job.call, "method": job.method.name, "flow": flow, "step": step,
                    });
                    if let (Value::Object(m), Value::Object(fig)) = (&mut members, meter.members())
                    {
                        m.extend(fig);
                    }
                    self.emit(Event::new("progress", members));
                }
            }
            for mut e in raised.poll(call_root, &job.call) {
                if let (true, Some(f)) = (scoped, flow) {
                    e.members.insert("flow".to_owned(), json!(f));
                }
                self.emit(e);
            }
        };
        let (out, joined) = std::thread::scope(|s| {
            let poller = s.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    std::thread::sleep(TAIL_EVERY);
                    send(&mut watched);
                }
                watched
            });
            let out = dispatch::call(self.host.as_ref(), job.method, &job.params, &job.cancel);
            done.store(true, Ordering::SeqCst);
            (out, poller.join())
        });
        let raised = match joined {
            Ok(mut watched) => {
                send(&mut watched);
                watched.2
            }
            // The watcher cannot panic; were it to, the events after the call send everything.
            Err(_) => fallback,
        };
        (out, raised)
    }

    /// Marks `job` done and hands its answer to the connection that sent it.
    fn finish(&self, job: &Job, outcome: &Outcome) {
        self.set_state(&job.call, State::Done);
        let answer = job
            .id
            .as_ref()
            .map(|id| self.guarded(job.method.name, outcome, id));
        let (slot, ready) = &*job.answered;
        *lock(slot) = Some(answer.unwrap_or(Value::Null));
        ready.notify_all();
    }

    /// Takes a queued call out of the queue and answers it: it never starts (FS-PROTO-09).
    fn drop_queued(&self, call: &str) {
        let job = {
            let mut q = lock(&self.queue);
            q.iter()
                .position(|j| j.call == call)
                .and_then(|at| q.remove(at))
        };
        if let Some(job) = job {
            job.cancel.cancel();
            let out = Outcome::rule(&catalogue::CANCELLED).with("started", false);
            self.finish(&job, &out);
        }
    }

    /// The answer to a request, unless it would carry a secret (FS-PROTO-29).
    fn guarded(&self, method: &str, outcome: &Outcome, id: &Value) -> Value {
        let answer = outcome.answer(id);
        if self.carries_secret(&answer.to_string()) {
            Outcome::rule(&catalogue::SECRET)
                .with("method", method)
                .answer(id)
        } else {
            answer
        }
    }

    /// Notices changes made outside (FS-PROTO-24): every watch period, the picture is taken
    /// again; what changed is sent with `by: outside`. Reads only.
    fn watch(&self) {
        while !self.stopping.load(Ordering::SeqCst) {
            std::thread::sleep(self.options.watch);
            if !lock(&self.queue).is_empty() || self.busy() {
                continue;
            }
            let before = lock(&self.picture).clone();
            let after = Picture::take(self.host.as_ref(), &before);
            if self.busy() {
                continue;
            }
            let events = before.events(&after, "outside");
            if !events.is_empty() {
                for e in events {
                    self.emit(e);
                }
                *lock(&self.picture) = after;
            }
        }
    }

    fn busy(&self) -> bool {
        lock(&self.calls).values().any(|c| c.0 == State::Running)
    }
}

/// One connection's handling of its messages.
struct Connection {
    core: Arc<Core>,
    out: Arc<Outbound>,
    hello: AtomicBool,
    number: usize,
    requests: Mutex<Vec<(Value, String)>>,
}

static CONNECTIONS: AtomicU64 = AtomicU64::new(1);

impl Connection {
    fn new(core: Arc<Core>) -> Arc<Self> {
        let out = Arc::new(Outbound::default());
        lock(&core.log).connections.push(Arc::clone(&out));
        Arc::new(Self {
            core,
            out,
            hello: AtomicBool::new(false),
            requests: Mutex::new(Vec::new()),
            number: usize::try_from(CONNECTIONS.fetch_add(1, Ordering::SeqCst)).unwrap_or(0),
        })
    }

    /// Handles one line; returns the answer to queue, if any.
    fn line(self: &Arc<Self>, line: &str) {
        match rpc::parse(line) {
            Message::One(inc) => {
                let me = Arc::clone(self);
                if let Some(answer) = me.handle(*inc, true) {
                    self.out.answer(answer);
                }
            }
            Message::Batch(items) => {
                let answers: Vec<Value> = items
                    .into_iter()
                    .filter_map(|i| self.handle(i, false))
                    .collect();
                if !answers.is_empty() {
                    self.out.answer(Value::Array(answers));
                }
            }
        }
    }

    /// One request: answered at once for a read, after the worker for a write. `detach` lets a
    /// read or a write answer on its own thread so the connection keeps reading.
    fn handle(self: &Arc<Self>, inc: Incoming, detach: bool) -> Option<Value> {
        let (id, method, given) = match inc {
            Incoming::Invalid { id, outcome } => return Some(outcome.answer(&id)),
            Incoming::Call { id, method, params } => (id, method, params),
        };
        let answer = |o: Outcome| id.as_ref().map(|i| o.answer(i));
        if method != "rpc.hello" && !self.hello.load(Ordering::SeqCst) {
            return answer(Outcome::rule(&catalogue::NO_HELLO));
        }
        let Some(m) = table::method(&method) else {
            return answer(Outcome::rule(&catalogue::METHOD).with("method", method));
        };
        let checked = match params::check(m, given.as_ref()) {
            Ok(p) => p,
            Err(o) => return answer(*o),
        };
        if m.is_rpc() {
            return answer(self.rpc(m.name, &checked, id.as_ref()));
        }
        if m.kind == Kind::Read {
            if detach {
                let me = Arc::clone(self);
                std::thread::spawn(move || {
                    let out = dispatch::call(me.core.host.as_ref(), m, &checked, &Cancel::new());
                    if let Some(i) = &id {
                        me.out.answer(me.core.guarded(m.name, &out, i));
                    }
                });
                return None;
            }
            let out = dispatch::call(self.core.host.as_ref(), m, &checked, &Cancel::new());
            return id.as_ref().map(|i| self.core.guarded(m.name, &out, i));
        }
        let call = format!("C-{}", self.core.next_call.fetch_add(1, Ordering::SeqCst));
        let cancel = Cancel::new();
        let answered = Arc::new((Mutex::new(None), Condvar::new()));
        lock(&self.core.calls).insert(call.clone(), (State::Queued, cancel.clone(), self.number));
        if let Some(i) = &id {
            self.requests().push((i.clone(), call.clone()));
        }
        lock(&self.core.queue).push_back(Job {
            call,
            id: id.clone(),
            method: m,
            params: checked,
            cancel,
            answered: Arc::clone(&answered),
        });
        self.core.queued.notify_all();
        let wait = move || {
            let (slot, ready) = &*answered;
            let mut g = lock(slot);
            while g.is_none() {
                g = ready
                    .wait(g)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            g.take().filter(|v| !v.is_null())
        };
        if detach {
            let out = Arc::clone(&self.out);
            std::thread::spawn(move || {
                if let Some(a) = wait() {
                    out.answer(a);
                }
            });
            None
        } else {
            wait()
        }
    }

    fn requests(&self) -> std::sync::MutexGuard<'_, Vec<(Value, String)>> {
        lock(&self.requests)
    }

    /// The server's own methods.
    fn rpc(&self, name: &str, p: &params::Params, _id: Option<&Value>) -> Outcome {
        match name {
            "rpc.hello" => self.hello(p),
            "rpc.describe" => describe(),
            "rpc.since" => {
                let (Some(epoch), Some(seq)) = (p.text("epoch"), p.count("seq")) else {
                    return Outcome::rule(&catalogue::PARAMS);
                };
                Outcome::ok(lock(&self.core.log).since(&self.out, epoch, seq))
            }
            "rpc.cancel" => self.cancel(p),
            _ => Outcome::rule(&catalogue::METHOD),
        }
    }

    fn hello(&self, p: &params::Params) -> Outcome {
        let Some(given) = p.text("protocol") else {
            return Outcome::rule(&catalogue::PARAMS);
        };
        if !compatible(given) {
            return Outcome::rule(&catalogue::VERSION).with("speaks", PROTOCOL);
        }
        let table_hash = table::table_hash().map_or_default(|h| h.to_string());
        let types: Vec<String> = {
            let asked = p.list("events");
            if asked.is_empty() {
                TYPES.iter().map(|t| (*t).to_owned()).collect()
            } else {
                asked
            }
        };
        let log = lock(&self.core.log);
        *lock(&self.out.types) = Some(types.clone());
        self.hello.store(true, Ordering::SeqCst);
        let mut result = json!({
            "protocol": PROTOCOL,
            "engine": self.core.options.engine,
            "commit": self.core.options.commit,
            "root": self.core.host.root().display().to_string(),
            "epoch": log.epoch,
            "seq": log.seq,
            "table": table_hash,
            "events": types,
        });
        if let Some(theirs) = p.text("table")
            && let Value::Object(o) = &mut result
        {
            o.insert("sameTable".to_owned(), json!(theirs == table_hash));
        }
        Outcome::ok(result)
    }

    fn cancel(&self, p: &params::Params) -> Outcome {
        let call = if let Some(c) = p.text("call") {
            Some(c.to_owned())
        } else {
            p.0.get("request").and_then(|r| {
                self.requests()
                    .iter()
                    .rev()
                    .find(|(id, _)| id == r)
                    .map(|(_, c)| c.clone())
            })
        };
        let Some(call) = call else {
            return Outcome::failed(2, "call/unknown");
        };
        let state = {
            let mut calls = lock(&self.core.calls);
            let Some(entry) = calls.get_mut(&call) else {
                return Outcome::failed(2, "call/unknown").with("call", call);
            };
            match entry.0 {
                State::Queued => "queued",
                State::Running => {
                    entry.1.cancel();
                    "running"
                }
                State::Done => "done",
            }
        };
        if state == "queued" {
            self.core.drop_queued(&call);
        }
        Outcome::ok(json!({"call": call, "state": state}))
    }
}

/// Whether a client's protocol version is one this server speaks (FS-PROTO-20): the same major,
/// a minor at most the server's.
#[must_use]
pub fn compatible(given: &str) -> bool {
    let parse = |v: &str| -> Option<(u64, u64)> {
        let mut parts = v.split('.');
        Some((
            parts.next()?.parse().ok()?,
            parts.next().unwrap_or("0").parse().ok()?,
        ))
    };
    match (parse(given), parse(PROTOCOL)) {
        (Some((ma, mi)), Some((sa, si))) => ma == sa && mi <= si,
        _ => false,
    }
}

/// `rpc.describe` (FS-PROTO-21).
#[must_use]
pub fn describe() -> Outcome {
    let described = table::described();
    let hash = table::table_hash().map_or_default(|h| h.to_string());
    match serde_json::to_value(&described) {
        Ok(Value::Object(mut o)) => {
            o.insert("hash".to_owned(), json!(hash));
            Outcome::ok(Value::Object(o))
        }
        _ => Outcome::failed(1, "write/failed"),
    }
}

/// Writes what waits for `out` to `w`, one message per line, until the connection closes.
fn write_loop(out: &Outbound, w: &mut dyn Write) {
    loop {
        let next = {
            let mut q = lock(&out.queue);
            loop {
                if let Some(m) = q.waiting.pop_front() {
                    if let Out::Event(e) = &m {
                        q.written = q.written.max(e.seq);
                    }
                    break Some(m);
                }
                if q.closed {
                    break None;
                }
                q = out
                    .ready
                    .wait(q)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        let Some(m) = next else { return };
        let value = match m {
            Out::Answer(v) => v,
            Out::Event(e) => e.notification(),
        };
        let line = rpc::line_of(&value);
        if writeln!(w, "{line}").and_then(|()| w.flush()).is_err() {
            out.close();
            return;
        }
    }
}

/// Serves one connection on `input` and `output` until the input ends, then answers what was
/// received and closes.
pub fn serve_connection(
    core: &Arc<Core>,
    input: impl Read,
    mut output: impl Write + Send + 'static,
) {
    let conn = Connection::new(Arc::clone(core));
    let out = Arc::clone(&conn.out);
    let writer = std::thread::spawn(move || write_loop(&out, &mut output));
    let mut reader = BufReader::new(input);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader
            .by_ref()
            .take(u64::try_from(rpc::MAX_MESSAGE).unwrap_or(u64::MAX) + 2)
            .read_until(b'\n', &mut buf)
        {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if buf.len() > rpc::MAX_MESSAGE {
            conn.out
                .answer(Outcome::rule(&catalogue::REQUEST).answer(&Value::Null));
            // Skip the rest of the oversized line.
            let mut rest = Vec::new();
            let _ = reader.read_until(b'\n', &mut rest);
            continue;
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        conn.line(line);
    }
    // The input ended: queued writes of this connection are cancelled, the others answered.
    {
        let calls = lock(&core.calls);
        for (state, cancel, n) in calls.values() {
            if *n == conn.number && *state == State::Queued {
                cancel.cancel();
            }
        }
    }
    loop {
        let pending = lock(&core.calls)
            .values()
            .any(|(s, _, n)| *n == conn.number && *s != State::Done);
        if !pending {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(5));
    conn.out.close();
    let _ = writer.join();
}

/// `sherpa serve --stdio` (FS-PROTO-16): one connection on standard input and output; exits
/// when the input ends and every call is answered.
///
/// # Errors
///
/// [`ServerError`] when the description cannot be written or a server already runs.
pub fn serve_stdio(
    host: Arc<dyn Host>,
    options: Options,
    input: impl Read,
    output: impl Write + Send + 'static,
) -> Result<(), ServerError> {
    let root = host.root().to_path_buf();
    claim(&root)?;
    let core = Core::new(host, options);
    place::write_description(&root, &description(&core, None))?;
    core.start();
    serve_connection(&core, input, output);
    core.stop();
    place::remove(&root, None);
    Ok(())
}

fn description(core: &Core, socket: Option<&std::path::Path>) -> place::Description {
    place::Description {
        socket: socket.map(|s| s.display().to_string()),
        pid: std::process::id(),
        epoch: core.epoch(),
        protocol: PROTOCOL.to_owned(),
        engine: core.options.engine.clone(),
        commit: core.options.commit.clone(),
    }
}

/// Refuses a second server on the project (FS-PROTO-17) and makes `.sherpa/run/` owner-only.
fn claim(root: &std::path::Path) -> Result<(), ServerError> {
    place::owned_dir(&root.join(place::RUN_DIR))?;
    if let Some(d) = place::read_description(root)
        && place::alive(&d)
    {
        return Err(ServerError::Running {
            pid: d.pid,
            socket: d.socket.unwrap_or_default(),
        });
    }
    Ok(())
}

/// A server listening on its socket.
#[derive(Debug)]
pub struct Listening {
    /// The socket's path.
    pub socket: PathBuf,
    core: Arc<Core>,
    stop: Arc<AtomicBool>,
    accept: Option<std::thread::JoinHandle<()>>,
}

impl Listening {
    /// The shared state.
    #[must_use]
    pub fn core(&self) -> &Arc<Core> {
        &self.core
    }

    /// A flag that stops the server when set (a signal handler sets it).
    #[must_use]
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stop)
    }

    /// Waits until the stop flag is set, then stops and removes the socket and description.
    pub fn wait(mut self) {
        if let Some(h) = self.accept.take() {
            let _ = h.join();
        }
        self.shutdown();
    }

    /// Stops now.
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.accept.take() {
            let _ = h.join();
        }
        self.shutdown();
    }

    fn shutdown(&self) {
        self.core.stop();
        place::remove(self.core.host.root(), Some(&self.socket));
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        if self.accept.is_some() {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(h) = self.accept.take() {
                let _ = h.join();
            }
            self.shutdown();
        }
    }
}

/// `sherpa serve`: listens on the project's Unix socket (FS-PROTO-13, FS-PROTO-14). Only the
/// user who started it may connect (FS-PROTO-15).
///
/// # Errors
///
/// [`ServerError`]: `server/folder`, `server/running`, or a socket that cannot be made.
pub fn listen(host: Arc<dyn Host>, options: Options) -> Result<Listening, ServerError> {
    let root = host.root().to_path_buf();
    claim(&root)?;
    let socket = place::socket_path(&root);
    if let Some(dir) = socket.parent() {
        place::owned_dir(dir)?;
    }
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)
        .map_err(|e| ServerError::Io(socket.display().to_string(), e))?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| ServerError::Io(socket.display().to_string(), e))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| ServerError::Io(socket.display().to_string(), e))?;
    let core = Core::new(host, options);
    place::write_description(&root, &description(&core, Some(&socket)))?;
    core.start();
    let stop = Arc::new(AtomicBool::new(false));
    let accept = {
        let core = Arc::clone(&core);
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || accept_loop(&listener, &core, &stop))
    };
    Ok(Listening {
        socket,
        core,
        stop,
        accept: Some(accept),
    })
}

fn accept_loop(listener: &UnixListener, core: &Arc<Core>, stop: &AtomicBool) {
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                if !same_user(&stream) {
                    // FS-PROTO-15: closed before any message is read or sent.
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                    continue;
                }
                let _ = stream.set_nonblocking(false);
                let core = Arc::clone(core);
                std::thread::spawn(move || {
                    let Ok(output) = stream.try_clone() else {
                        return;
                    };
                    serve_connection(&core, stream, output);
                });
            }
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// The user ID of a connection's peer, from the operating system.
#[must_use]
pub fn peer_uid(stream: &UnixStream) -> Option<u32> {
    #[cfg(any(target_os = "macos", target_os = "freebsd", target_os = "openbsd"))]
    {
        nix::unistd::getpeereid(stream)
            .ok()
            .map(|(uid, _)| uid.as_raw())
    }
    #[cfg(target_os = "linux")]
    {
        nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
            .ok()
            .map(|c| c.uid())
    }
}

fn same_user(stream: &UnixStream) -> bool {
    peer_uid(stream) == Some(place::uid())
}
