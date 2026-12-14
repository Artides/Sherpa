//! A person's acts on a flow, and the machine steps they run (plan 3.3–3.6, 3.9, 3.11; docs/sherpa.md 6.2). Every write
//! goes through here: one at a time, with `base` set to the version last read, the signing key added only to signing acts
//! (as a path), and a signature sent only over the packet that was shown and read to its end. Nothing here ever answers or
//! signs for a person: every call starts from an act the UI was given.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sherpa_client::{Call, Client, ClientError, Conflict};
use sherpa_protocol::{Exit, method_info};
use tokio::sync::Mutex as AsyncMutex;

use crate::flow::{Approve, Failure};
use crate::model::{FlowCost, FlowCount, FlowStatus};

/// A call as it was sent: what the tests read to prove that nothing was sent for a person.
#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub method: String,
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ActError {
    /// The engine refused or failed the call; what to offer depends on its exit (3.9).
    #[error("{}: {}", .0.method, .0.message)]
    Failed(Failure),
    /// `-32001`: what the act was based on changed. Not retried: the model is read again and shown (3.4).
    #[error("{} changed since it was read: it is {} now, the act was based on {}", .0.artifact, .0.live.as_deref().unwrap_or("gone"), .0.base)]
    Conflict(Conflict),
    /// What the act answers is no longer what the flow waits for (another window or the terminal acted first).
    #[error("the flow moved on: {0}")]
    Moved(String),
    /// Refused here, before anything was sent.
    #[error("{0}")]
    Refused(String),
    /// The connection, not the engine.
    #[error("{0}")]
    Connection(String),
}

impl ActError {
    pub fn failure(&self) -> Option<&Failure> {
        match self {
            ActError::Failed(f) => Some(f),
            _ => None,
        }
    }
}

/// `flow.status` and the version of the change's record read with it: what an act is based on.
#[derive(Debug, Clone, PartialEq)]
pub struct Observed {
    pub status: FlowStatus,
    /// `sha256:` of `.sherpa/changes/<id>.yaml` when the status was read (the engine's `artifactVersion`).
    pub version: Option<String>,
}

impl Observed {
    fn waiting_act(&self) -> Option<&str> {
        self.status.waiting.as_ref().and_then(|w| w.act.as_deref())
    }
}

/// A packet as the drawer shows it. Sign is enabled only when `hash` is what `waiting.packet` names and the person
/// scrolled to the end of `text`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownPacket {
    pub flow: String,
    pub what: Approve,
    pub hash: String,
    pub text: String,
    /// Why the packet is not wholly in words; a packet with problems is shown, never signed.
    pub problems: Vec<String>,
    /// The Result's fate and reason the packet was staged with: sent again with the signature.
    pub fate: Option<String>,
    pub reason: Option<String>,
    pub read_to_end: bool,
}

impl ShownPacket {
    pub fn short_hash(&self) -> &str {
        let hex = self.hash.strip_prefix("sha256:").unwrap_or(&self.hash);
        &hex[..hex.len().min(12)]
    }

    /// Why Sign is disabled, or nothing when it may be pressed.
    pub fn cannot_sign(&self, waiting_packet: Option<&str>) -> Option<String> {
        if waiting_packet != Some(self.hash.as_str()) {
            return Some("this is not the packet the flow waits for: read it again".into());
        }
        if !self.problems.is_empty() {
            return Some(format!("the packet is not wholly in words: {}", self.problems.join("; ")));
        }
        if !self.read_to_end {
            return Some("read the packet to its end first".into());
        }
        None
    }

    /// What signing does, in one sentence (7.4).
    pub fn effect(&self) -> &'static str {
        match self.what {
            Approve::Brief => "Approves the brief at G1: the IR is written from it next.",
            Approve::Behavior => "Locks the new scenarios: the draft is revised to make them hold.",
            Approve::Result => "Freezes, writes the code and gives every G2 and G3 approval the packet names, in one signature.",
        }
    }
}

/// A long call under way, for its Cancel button.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub method: String,
    pub request: u64,
}

pub struct Acts {
    client: Arc<Client>,
    root: PathBuf,
    /// The signing key's path, from Settings; never read here.
    key: Option<PathBuf>,
    /// Writes go one at a time (3.11).
    writes: AsyncMutex<()>,
    sent: Mutex<Vec<Sent>>,
    running: Mutex<Option<Running>>,
}

impl Acts {
    pub fn new(client: Arc<Client>, root: &Path, key: Option<PathBuf>) -> Self {
        Self { client, root: root.to_path_buf(), key, writes: AsyncMutex::new(()), sent: Mutex::new(Vec::new()), running: Mutex::new(None) }
    }

    /// Every call sent, oldest first.
    pub fn sent(&self) -> Vec<Sent> {
        self.sent.lock().expect("sent").clone()
    }

    pub fn running(&self) -> Option<Running> {
        self.running.lock().expect("running").clone()
    }

    /// Cancels the long call under way, if there is one (`rpc.cancel`).
    pub async fn cancel(&self) -> Result<(), ActError> {
        let Some(running) = self.running() else { return Ok(()) };
        self.client.cancel(running.request).await.map(|_| ()).map_err(|e| ActError::Connection(e.to_string()))
    }

    fn record_version(&self, id: &str) -> Option<String> {
        let bytes = std::fs::read(self.root.join(".sherpa").join("changes").join(format!("{id}.yaml"))).ok()?;
        Some(format!("sha256:{:x}", Sha256::digest(bytes)))
    }

    /// Reads `flow.status` with the version of the record it describes: the version is read before and after, and the
    /// status again until both agree, so the act is based on exactly what was shown.
    pub async fn observe(&self, id: &str) -> Result<Observed, ActError> {
        for _ in 0..5 {
            let before = self.record_version(id);
            let status: FlowStatus = self.read("flow.status", json!({"id": id})).await?;
            if self.record_version(id) == before {
                return Ok(Observed { status, version: before });
            }
        }
        Err(ActError::Moved(format!("{id} keeps changing while it is read")))
    }

    pub async fn cost(&self, id: &str) -> Result<FlowCost, ActError> {
        self.read("flow.cost", json!({"id": id})).await
    }

    pub async fn count(&self, id: &str) -> Result<FlowCount, ActError> {
        self.read("flow.count", json!({"id": id})).await
    }

    pub async fn show(&self, id: &str) -> Result<Value, ActError> {
        self.read("flow.show", json!({"id": id})).await
    }

    async fn read<T: serde::de::DeserializeOwned>(&self, method: &str, params: Value) -> Result<T, ActError> {
        let value = self.send(method, params).await?;
        serde_json::from_value(value).map_err(|e| ActError::Connection(format!("{method}: the answer is not what the IDE reads: {e}")))
    }

    /// A read, through the same log as every act.
    pub(crate) async fn call_read(&self, method: &str, params: Value) -> Result<Value, ActError> {
        self.send(method, params).await
    }

    /// A write: it waits for the write before it (3.11).
    pub(crate) async fn call_write(&self, method: &str, params: Value) -> Result<Value, ActError> {
        self.send(method, params).await
    }

    pub(crate) async fn read_as<T: serde::de::DeserializeOwned>(&self, method: &str, params: Value) -> Result<T, ActError> {
        self.read(method, params).await
    }

    /// Sends one call: writes wait for the one before; a signing act gets the key's path; a long one can be cancelled.
    async fn send(&self, method: &str, mut params: Value) -> Result<Value, ActError> {
        let info = method_info(method).ok_or_else(|| ActError::Refused(format!("{method} is not a method the IDE calls")))?;
        let _turn = if info.reads { None } else { Some(self.writes.lock().await) };
        if info.signs
            && let (Some(key), Value::Object(map)) = (&self.key, &mut params)
        {
            map.insert("key".into(), Value::String(key.to_string_lossy().into_owned()));
        }
        self.sent.lock().expect("sent").push(Sent { method: method.into(), params: params.clone() });
        let call: Call = self.client.send(method, params).map_err(|e| self.error(method, e, None))?;
        if info.long {
            *self.running.lock().expect("running") = Some(Running { method: method.into(), request: call.id });
        }
        let answer = call.answer().await;
        if info.long {
            *self.running.lock().expect("running") = None;
        }
        answer.map_err(|e| self.error(method, e, None))
    }

    fn error(&self, method: &str, e: ClientError, step: Option<String>) -> ActError {
        if let Some(conflict) = e.conflict() {
            return ActError::Conflict(conflict);
        }
        match e.rpc() {
            Some(rpc) => ActError::Failed(Failure {
                method: method.into(),
                message: rpc.message.clone(),
                exit: Some(rpc.exit()),
                rule: rpc
                    .data
                    .get("rule")
                    .or_else(|| rpc.data.get("stop"))
                    .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())),
                step,
            }),
            None => match &e {
                ClientError::NotBound(_) | ClientError::CannotSign(_) | ClientError::KeyMaterial | ClientError::FrameTooLarge(_) => {
                    ActError::Refused(e.to_string())
                }
                _ => ActError::Connection(e.to_string()),
            },
        }
    }

    fn based(observed: &Observed, mut params: Map<String, Value>) -> Value {
        params.insert("id".into(), Value::String(observed.status.id.clone()));
        if let Some(version) = &observed.version {
            params.insert("base".into(), Value::String(version.clone()));
        }
        Value::Object(params)
    }

    fn expect_act(observed: &Observed, act: &str) -> Result<(), ActError> {
        if observed.status.behind.is_some() && act != "flow.rebase" {
            return Err(ActError::Refused("the flow is behind: only Rebase is offered".into()));
        }
        match (act, observed.waiting_act()) {
            ("flow.next", None) | ("flow.next", Some("flow.next")) => Ok(()),
            ("flow.rebase", _) if observed.status.behind.is_some() => Ok(()),
            (want, Some(have)) if want == have => Ok(()),
            (want, have) => Err(ActError::Refused(format!(
                "{want} is not what the flow asks for now (it asks for {})",
                have.unwrap_or("the next machine step")
            ))),
        }
    }

    /// Starts a flow (`flow.start`, a signing act: the key is added when the mode signs the intent).
    pub async fn start(&self, params: Value) -> Result<Value, ActError> {
        self.send("flow.start", params).await
    }

    /// Runs the one machine step (`flow.next`). A failure keeps the step it failed on, to tell a stall.
    pub async fn next(&self, observed: &Observed, fate: Option<&str>, reason: Option<&str>) -> Result<Value, ActError> {
        Self::expect_act(observed, "flow.next")?;
        let mut p = Map::new();
        if let Some(f) = fate {
            p.insert("fate".into(), json!(f));
        }
        if let Some(r) = reason {
            p.insert("reason".into(), json!(r));
        }
        self.send("flow.next", Self::based(observed, p)).await.map_err(|e| match e {
            ActError::Failed(mut f) => {
                f.step = observed.status.next.clone().or_else(|| observed.status.step.clone());
                ActError::Failed(f)
            }
            other => other,
        })
    }

    /// Answers one of the questions the flow waits on, with the person's own text (an option they picked is text too).
    pub async fn answer(&self, observed: &Observed, question: &str, answer: &str) -> Result<Value, ActError> {
        Self::expect_act(observed, "flow.answer")?;
        Self::question_waits(observed, question)?;
        if answer.trim().is_empty() {
            return Err(ActError::Refused("an answer is the person's words: it cannot be empty".into()));
        }
        self.person(observed, "flow.answer", Self::based(observed, obj(json!({"question": question, "answer": answer})))).await
    }

    /// A person's act that the engine failed: when the flow is no longer where it was read, the act answered a status
    /// that went (the interview's transcript moves without the record, so no `-32001` comes: follow-up F-15). Said as
    /// moved, so the model is read again and the person's words are kept.
    async fn person(&self, observed: &Observed, method: &str, params: Value) -> Result<Value, ActError> {
        match self.send(method, params).await {
            Err(ActError::Failed(f)) => match self.observe(&observed.status.id).await {
                Ok(now) if now.status != observed.status => Err(ActError::Moved(format!("{}: {}", f.method, f.message))),
                _ => Err(ActError::Failed(f)),
            },
            other => other,
        }
    }

    fn question_waits(observed: &Observed, question: &str) -> Result<(), ActError> {
        let waits = observed.status.waiting.as_ref().is_some_and(|w| w.questions.iter().any(|q| q.id == question));
        if waits { Ok(()) } else { Err(ActError::Moved(format!("{question} is no longer asked"))) }
    }

    pub async fn intent(&self, observed: &Observed, text: &str, neutral: bool) -> Result<Value, ActError> {
        Self::expect_act(observed, "flow.intent")?;
        if text.trim().is_empty() {
            return Err(ActError::Refused("the intent is the person's words: it cannot be empty".into()));
        }
        let mut p = obj(json!({"text": text}));
        if neutral {
            p.insert("neutral".into(), json!(true));
        }
        self.person(observed, "flow.intent", Self::based(observed, p)).await
    }

    pub async fn resolve(&self, observed: &Observed, question: &str, answer: &str) -> Result<Value, ActError> {
        Self::expect_act(observed, "flow.resolve")?;
        Self::question_waits(observed, question)?;
        if !matches!(answer, "code" | "intent" | "platform") {
            return Err(ActError::Refused(format!("{answer} is not code, intent or platform")));
        }
        self.person(observed, "flow.resolve", Self::based(observed, obj(json!({"question": question, "answer": answer})))).await
    }

    pub async fn decide(&self, observed: &Observed, choice: &str) -> Result<Value, ActError> {
        Self::expect_act(observed, "flow.decide")?;
        if !matches!(choice, "freeze" | "close" | "park") {
            return Err(ActError::Refused(format!("{choice} is not freeze, close or park")));
        }
        self.person(observed, "flow.decide", Self::based(observed, obj(json!({"choice": choice})))).await
    }

    pub async fn rebase(&self, observed: &Observed) -> Result<Value, ActError> {
        Self::expect_act(observed, "flow.rebase")?;
        self.send("flow.rebase", Self::based(observed, Map::new())).await
    }

    /// Closes a question of a brief (`question.close`), with the person's answer, or with no answer to take the default
    /// the brief states: that is still the person's click, never the IDE's choice. `brief_version` is the brief file's
    /// version last read.
    pub async fn close_question(
        &self,
        brief: &str,
        brief_version: Option<&str>,
        question: &str,
        answer: Option<&str>,
        convention: Option<&str>,
    ) -> Result<Value, ActError> {
        let mut p = obj(json!({"brief": brief, "question": question}));
        if let Some(a) = answer.filter(|a| !a.trim().is_empty()) {
            p.insert("answer".into(), json!(a));
        }
        if let Some(c) = convention.filter(|c| !c.trim().is_empty()) {
            p.insert("convention".into(), json!(c));
        }
        if let Some(v) = brief_version {
            p.insert("base".into(), json!(v));
        }
        self.send("question.close", Value::Object(p)).await
    }

    /// The packet the flow waits on, to show. The brief's is staged by `gate.packet` (a long call); Behavior's is read;
    /// the Result's comes from the `flow.next` that prepared it (`prepared`), else is asked for again with the fate it was
    /// staged with.
    pub async fn packet(&self, observed: &Observed, prepared: Option<&Value>) -> Result<ShownPacket, ActError> {
        let w = observed.status.waiting.as_ref().filter(|w| w.act.as_deref() == Some("flow.approve"));
        let w = w.ok_or_else(|| ActError::Moved("the flow does not wait for a signature".into()))?;
        let what = w.approve.as_deref().and_then(Approve::parse).ok_or_else(|| ActError::Refused("the engine names no packet".into()))?;
        let id = observed.status.id.clone();
        let asked = observed.status.asked();
        let (fate, reason) = (asked.as_ref().and_then(|a| a.fate.clone()), asked.as_ref().and_then(|a| a.reason.clone()));
        let (hash, text, problems) = match what {
            Approve::Brief => {
                let brief = w.subject.clone().unwrap_or_default();
                let out = self.send("gate.packet", json!({"gate": "G1", "artifact": brief})).await?;
                let hash = out["packetHash"].as_str().unwrap_or_default().to_string();
                (hash, brief_text(&out["packet"]), Vec::new())
            }
            Approve::Behavior => {
                let out = self.send("flow.packet", json!({"id": id})).await?;
                (str_of(&out["hash"]), str_of(&out["text"]), strings(&out["problems"]))
            }
            Approve::Result => {
                let given = prepared.filter(|p| p["hash"].as_str() == w.packet.as_deref());
                let out = match given {
                    Some(p) => p.clone(),
                    None => {
                        let mut p = obj(json!({"id": id}));
                        if let Some(f) = &fate {
                            p.insert("fate".into(), json!(f));
                        }
                        if let Some(r) = &reason {
                            p.insert("reason".into(), json!(r));
                        }
                        self.send("flow.resultPacket", Value::Object(p)).await?
                    }
                };
                (str_of(&out["hash"]), str_of(&out["text"]), strings(&out["problems"]))
            }
        };
        Ok(ShownPacket { flow: id, what, hash, text, problems, fate, reason, read_to_end: false })
    }

    /// Signs the packet shown (`flow.approve`). Refused before sending unless the drawer's packet is the one the flow waits
    /// for, wholly in words and read to its end; then the status is read again, and a flow that moved meanwhile is not
    /// signed.
    pub async fn approve(&self, observed: &Observed, shown: &ShownPacket) -> Result<Value, ActError> {
        Self::expect_act(observed, "flow.approve")?;
        let waiting = observed.status.waiting.as_ref().and_then(|w| w.packet.as_deref());
        if let Some(why) = shown.cannot_sign(waiting) {
            return Err(ActError::Refused(why));
        }
        if shown.flow != observed.status.id {
            return Err(ActError::Refused("the packet shown is of another flow".into()));
        }
        let now = self.observe(&observed.status.id).await?;
        if now.status.waiting.as_ref().and_then(|w| w.packet.as_deref()) != Some(shown.hash.as_str()) {
            return Err(ActError::Moved("the packet the flow waits for changed: it is shown again".into()));
        }
        let mut p = obj(json!({"packet": shown.hash}));
        if shown.what == Approve::Result {
            if let Some(f) = &shown.fate {
                p.insert("fate".into(), json!(f));
            }
            if let Some(r) = &shown.reason {
                p.insert("reason".into(), json!(r));
            }
        }
        self.person(&now, "flow.approve", Self::based(&now, p)).await
    }
}

fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect()).unwrap_or_default()
}

/// The G1 packet in words: the engine gives it as data, which the IDE lays out without changing (what is signed is its
/// hash, computed by the engine from the same data).
pub fn brief_text(packet: &Value) -> String {
    let mut out = format!(
        "# Brief {} — {}\n\nBrief hash: `{}`\n\n{} statements.\n",
        str_of(&packet["brief"]),
        str_of(&packet["title"]),
        str_of(&packet["hash"]),
        packet["statements"].as_i64().unwrap_or(0)
    );
    let questions = packet["openQuestions"].as_array().cloned().unwrap_or_default();
    out.push_str(&format!("\n## Open questions ({})\n\n", questions.len()));
    if questions.is_empty() {
        out.push_str("None.\n");
    }
    for q in &questions {
        out.push_str(&format!(
            "- **{}** {}\n  - Decided by {} by {}\n  - Default: {}\n",
            str_of(&q["id"]),
            str_of(&q["question"]),
            str_of(&q["owner"]),
            str_of(&q["closesAt"]),
            str_of(&q["default"])
        ));
    }
    let findings = packet["findings"].as_array().cloned().unwrap_or_default();
    out.push_str(&format!("\n## Findings ({})\n\n", findings.len()));
    if findings.is_empty() {
        out.push_str("None.\n");
    }
    for f in &findings {
        let line = f.get("message").and_then(Value::as_str).map(String::from).unwrap_or_else(|| f.to_string());
        out.push_str(&format!("- {line}\n"));
    }
    out
}

/// What the person must have done before an act: the exit of a failure says it (3.9).
pub fn offer(failure: &Failure) -> &'static str {
    match failure.exit {
        Some(Exit::WaitsForPerson) => "Shows who must act and on what.",
        Some(Exit::Paused) => "Run again",
        Some(Exit::Refused) => "Not offered again unchanged.",
        _ => "",
    }
}
