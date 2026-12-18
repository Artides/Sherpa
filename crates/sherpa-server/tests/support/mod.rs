//! Test support: a host on a project written by the test kit, whose models answer nothing, and a
//! line client for the server's socket. Nothing here reaches a model, Xcode or Gradle.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers fail by panicking"
)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use sherpa_base::{Cancel, FixedClock, SeededIds, Timestamp};
use sherpa_brief::check::Context;
use sherpa_brief::proposal::Vocabulary;
use sherpa_brief::question::PlatformWords;
use sherpa_engine::interview::{Env, NoFailpoints, Settings};
use sherpa_model::{CallCache, ModelConfig, Providers, Recording, RunLog, Runner};
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;

pub const AUTHOR: &str = "Ada Tester <ada@example.com> 1798000000 +0000";
pub const NOW: &str = "2027-01-05T10:00:00Z";

const CONFIG: &str = "
providers:
  sub: {kind: claude-code}
models:
  m-big: {inputPerMTok: 4, outputPerMTok: 20}
  m-mid: {inputPerMTok: 2, outputPerMTok: 10}
  m-small: {inputPerMTok: 1, outputPerMTok: 5}
tiers:
  top: {provider: sub, model: m-big, effort: high}
  balanced: {provider: sub, model: m-mid, effort: medium}
  low: {provider: sub, model: m-small, effort: low}
";

/// A host on `root` whose models answer nothing.
pub struct TestHost {
    pub root: PathBuf,
    pub home: Option<PathBuf>,
    pub settings: Settings,
    pub runner: Runner,
    pub ids: SeededIds<FixedClock>,
    pub clock: FixedClock,
    pub context: Context,
    pub platform: PlatformWords,
    pub vocabulary: Vocabulary,
    pub secrets: Vec<String>,
    /// The run log the runner appends to, which the server tails.
    pub run_log: PathBuf,
    _machine: tempfile::TempDir,
}

fn at(t: &str) -> Timestamp {
    t.parse().unwrap()
}

impl TestHost {
    pub fn new(root: &Path) -> Self {
        let machine = tempfile::tempdir().unwrap();
        let source = sherpa_text::read(CONFIG, "config.yaml");
        let value = source.root.map_or(Value::Null, |n| n.to_json());
        let (config, d) = ModelConfig::load(&value, ".sherpa/config.yaml");
        let config = config.unwrap_or_else(|| panic!("{d:?}"));
        let recording = Recording::parse("answers: []\n", "none.yaml").unwrap();
        let runner = Runner::new(
            config,
            Providers::Every(Arc::new(recording)),
            CallCache::new(machine.path().join("cache/calls")),
            RunLog::open(
                machine.path().join("runs/R1.jsonl"),
                "R1",
                Box::new(FixedClock::new(at(NOW))),
            ),
        );
        Self {
            root: root.to_path_buf(),
            home: None,
            settings: Settings::default(),
            runner,
            ids: SeededIds::new(FixedClock::new(at(NOW)), 7),
            clock: FixedClock::new(at(NOW)),
            context: Context {
                targets: Some(["android".to_owned(), "ios".to_owned()].into()),
            },
            platform: PlatformWords::default(),
            vocabulary: Vocabulary::all(),
            secrets: Vec::new(),
            run_log: machine.path().join("runs/R1.jsonl"),
            _machine: machine,
        }
    }
}

impl Host for TestHost {
    fn root(&self) -> &Path {
        &self.root
    }
    fn settings(&self) -> &Settings {
        &self.settings
    }
    fn now(&self) -> Timestamp {
        at(NOW)
    }
    fn author(&self) -> String {
        AUTHOR.to_owned()
    }
    fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }
    fn secrets(&self) -> Vec<String> {
        self.secrets.clone()
    }
    fn run_log(&self) -> Option<PathBuf> {
        Some(self.run_log.clone())
    }
    fn with_env(&self, _cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        let env = Env {
            root: &self.root,
            runner: &self.runner,
            ids: &self.ids,
            clock: &self.clock,
            settings: &self.settings,
            context: &self.context,
            platform: &self.platform,
            vocabulary: &self.vocabulary,
            failpoints: &NoFailpoints,
            code: None,
            acts: None,
        };
        f(&env)
    }
}

/// Lend's eight IR files written by the test kit into a new project.
pub fn lend() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    sherpa_testkit::lend::write(dir.path()).unwrap();
    dir
}

/// Every file under `dir` with its bytes.
pub fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries {
            let path = e.unwrap().path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    std::fs::read(&path).unwrap_or_default(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// A client on one connection: lines written, answers and events read on a thread.
pub struct Client {
    stream: UnixStream,
    inbox: Receiver<Value>,
    pub answers: Arc<Mutex<BTreeMap<String, Value>>>,
    pub events: Arc<Mutex<Vec<Value>>>,
    next: u64,
}

impl Client {
    pub fn connect(socket: &Path) -> Self {
        let stream = UnixStream::connect(socket).unwrap();
        let reader = BufReader::new(stream.try_clone().unwrap());
        let (tx, rx) = channel();
        let answers = Arc::new(Mutex::new(BTreeMap::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let (a, e) = (Arc::clone(&answers), Arc::clone(&events));
        std::thread::spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { return };
                let v: Value = serde_json::from_str(&line).unwrap();
                if v["method"] == "event" {
                    e.lock().unwrap().push(v["params"].clone());
                } else if let Some(id) = v.get("id").filter(|i| !i.is_null()) {
                    a.lock().unwrap().insert(id.to_string(), v.clone());
                }
                if tx.send(v).is_err() {
                    return;
                }
            }
        });
        Self {
            stream,
            inbox: rx,
            answers,
            events,
            next: 1,
        }
    }

    /// Connects and says hello.
    pub fn hello(socket: &Path) -> Self {
        let mut c = Self::connect(socket);
        let a = c.call(
            "rpc.hello",
            json!({"protocol": "1.0.0", "client": {"name": "test", "version": "1"}}),
        );
        assert!(a.get("result").is_some(), "{a}");
        c
    }

    pub fn line(&mut self, text: &str) {
        writeln!(self.stream, "{text}").unwrap();
        self.stream.flush().unwrap();
    }

    /// Sends a request; returns its ID.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "callers build the parameters in place"
    )]
    pub fn send(&mut self, method: &str, params: Value) -> Value {
        let id = json!(self.next);
        self.next += 1;
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.line(&line.to_string());
        id
    }

    /// The answer to request `id`, waiting up to a minute.
    pub fn answer(&self, id: &Value) -> Value {
        let key = id.to_string();
        for _ in 0..6000 {
            if let Some(a) = self.answers.lock().unwrap().get(&key) {
                return a.clone();
            }
            match self.inbox.recv_timeout(Duration::from_millis(10)) {
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.answers
            .lock()
            .unwrap()
            .get(&key)
            .cloned()
            .unwrap_or_else(|| panic!("no answer to {key}"))
    }

    pub fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params);
        self.answer(&id)
    }

    /// The next message, if one arrives within `wait`.
    pub fn next_message(&self, wait: Duration) -> Option<Value> {
        self.inbox.recv_timeout(wait).ok()
    }

    pub fn events(&self) -> Vec<Value> {
        self.events.lock().unwrap().clone()
    }

    pub fn close(self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}
