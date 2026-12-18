//! The runner: every call takes the same path in the same order (FS-MODEL-21), independent calls
//! run in parallel and look sequential (FS-MODEL-33), and agent loops run engine tools
//! (FS-MODEL-30…32).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use sherpa_base::{Cancel, Hash};

use crate::answer::{Answer, StopReason, Usage, cost};
use crate::config::{ModelConfig, Resolved, base_model};
use crate::prompt::{Block, Label, Message, Prompt, Speaker, SystemPart, ToolDecl, call_key};
use crate::provider::{Provider, ProviderError, Request};
use crate::redact::{leaks, scrub};
use crate::role::{Gate, Role};
use crate::stop::{Stop, StopKind};
use crate::store::{CacheEntry, CallCache, RunLog};

/// What the caller asks: everything of the prompt but the effort and the output token limit, which
/// come from the resolution.
#[derive(Clone, Debug)]
pub struct Ask {
    /// The call's label.
    pub label: Label,
    /// Its role.
    pub role: Role,
    /// System parts.
    pub system: Vec<SystemPart>,
    /// Messages.
    pub messages: Vec<Message>,
    /// Engine tools.
    pub tools: Vec<ToolDecl>,
    /// The answer's schema.
    pub schema: Option<Value>,
}

/// Where a call is made.
#[derive(Clone, Debug, Default)]
pub struct Context {
    /// The gate, when the call runs inside one.
    pub gate: Option<Gate>,
    /// The flow's phase, for the meter.
    pub phase: Option<String>,
    /// A cold run neither reads nor writes the cache (FS-MODEL-24).
    pub cold: bool,
}

/// A usable answer.
#[derive(Clone, Debug)]
pub struct Answered {
    /// The answer.
    pub answer: Answer,
    /// Whether it came from the cache.
    pub cached: bool,
    /// The call key.
    pub key: Hash,
    /// The resolved model.
    pub resolved: Resolved,
}

/// Whether G0 lets a role, as resolved, make a real call (FS-MODEL-20).
pub trait G0Bind: Send + Sync {
    /// The changed groups that block the call, or `None` when it may run.
    fn blocked(&self, resolved: &Resolved) -> Option<Vec<String>>;
}

/// No accepted baseline: every role is blocked for real use (CR-1 OQ-5).
#[derive(Clone, Copy, Debug, Default)]
pub struct Unmeasured;

impl G0Bind for Unmeasured {
    fn blocked(&self, resolved: &Resolved) -> Option<Vec<String>> {
        Some(vec![format!("role:{}", resolved.role)])
    }
}

/// G0 does not bind (tests of the runner itself).
#[derive(Clone, Copy, Debug, Default)]
pub struct Unbound;

impl G0Bind for Unbound {
    fn blocked(&self, _: &Resolved) -> Option<Vec<String>> {
        None
    }
}

/// The providers a runner calls.
pub enum Providers {
    /// One per configured name.
    Named(BTreeMap<String, Arc<dyn Provider>>),
    /// A scripted or recorded provider for every call of the process (FS-MODEL-14).
    Every(Arc<dyn Provider>),
}

impl Providers {
    fn get(&self, name: &str) -> Option<Arc<dyn Provider>> {
        match self {
            Self::Named(m) => m.get(name).cloned(),
            Self::Every(p) => Some(Arc::clone(p)),
        }
    }

    fn all(&self) -> Vec<Arc<dyn Provider>> {
        match self {
            Self::Named(m) => m.values().cloned().collect(),
            Self::Every(p) => vec![Arc::clone(p)],
        }
    }
}

/// One run-log entry not yet written.
type Pending = (&'static str, Map<String, Value>);

struct Outcome {
    result: Result<Answered, Stop>,
    entries: Vec<Pending>,
}

/// A tool's result in an agent loop.
#[derive(Clone, Debug)]
pub struct ToolOutput {
    /// The text given back to the model.
    pub content: String,
    /// Whether the tool failed.
    pub failed: bool,
    /// When set, the loop ends with this as its answer.
    pub ends: Option<Value>,
}

/// The engine's tools in an agent loop.
pub trait ToolHost {
    /// Runs `name` on `input`.
    fn run(&self, name: &str, input: &Value) -> ToolOutput;
}

/// The end of an agent loop.
#[derive(Clone, Debug)]
pub struct LoopEnd {
    /// The final answer, or the ending tool's value.
    pub output: Option<Value>,
    /// The final answer's text.
    pub text: String,
    /// Turns made.
    pub turns: u32,
}

/// The runner.
pub struct Runner {
    config: ModelConfig,
    providers: Providers,
    cache: CallCache,
    log: RunLog,
    g0: Box<dyn G0Bind>,
    secrets: Mutex<Vec<String>>,
    cancel: Cancel,
    capture: Option<sherpa_store::Appender>,
    /// The machine's lower bound of calls in flight per provider name.
    provider_parallel: BTreeMap<String, usize>,
}

fn s(v: impl Into<String>) -> Value {
    Value::String(v.into())
}

impl Runner {
    /// A runner over a loaded configuration.
    #[must_use]
    pub fn new(config: ModelConfig, providers: Providers, cache: CallCache, log: RunLog) -> Self {
        Self {
            config,
            providers,
            cache,
            log,
            g0: Box::new(Unmeasured),
            secrets: Mutex::new(Vec::new()),
            cancel: Cancel::new(),
            capture: std::env::var_os("SHERPA_CALL_LOG").map(sherpa_store::Appender::new),
            provider_parallel: BTreeMap::new(),
        }
    }

    /// The same runner with another G0 bind.
    #[must_use]
    pub fn with_g0(mut self, g0: Box<dyn G0Bind>) -> Self {
        self.g0 = g0;
        self
    }

    /// The same runner with a cancel flag.
    #[must_use]
    pub fn with_cancel(mut self, cancel: Cancel) -> Self {
        self.cancel = cancel;
        self
    }

    /// The same runner writing the call capture to `path` (FS-MODEL-15).
    #[must_use]
    pub fn with_capture(mut self, path: Option<PathBuf>) -> Self {
        self.capture = path.map(sherpa_store::Appender::new);
        self
    }

    /// The same runner with a machine limit of calls in flight for provider `name`.
    #[must_use]
    pub fn with_provider_parallel(mut self, name: &str, n: usize) -> Self {
        self.provider_parallel.insert(name.into(), n.max(1));
        self
    }

    /// Registers a secret resolved in this process: never in a prompt, a log or a message.
    pub fn register_secret(&self, value: &str) {
        let mut secrets = self
            .secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !secrets.iter().any(|s| s == value) {
            secrets.push(value.to_string());
        }
    }

    /// The secrets resolved in this process, for leak checks outside a call (FS-MODEL-34).
    #[must_use]
    pub fn secrets(&self) -> Vec<String> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The configuration the runner resolves calls with.
    #[must_use]
    pub const fn config(&self) -> &ModelConfig {
        &self.config
    }

    /// The run log.
    #[must_use]
    pub const fn log(&self) -> &RunLog {
        &self.log
    }

    /// Makes one call.
    ///
    /// # Errors
    ///
    /// The [`Stop`] that ended it.
    pub fn call(&self, ask: &Ask, ctx: &Context) -> Result<Answered, Stop> {
        let outcome = self.execute(ask, ctx);
        self.flush(outcome.entries);
        outcome.result
    }

    /// Makes independent calls with at most `limits.parallelCalls` in flight; answers, cache
    /// writes' effects and run-log entries are in request order (FS-MODEL-33).
    ///
    /// # Errors
    ///
    /// The stop of the first request, in request order, that stopped.
    // spec: FS-MODEL-33
    pub fn call_many(&self, asks: &[(Ask, Context)]) -> Result<Vec<Answered>, Stop> {
        let mut limit = self.config.limits.parallel_calls;
        for (ask, ctx) in asks {
            if let Ok(r) = self.config.resolve(ask.role, ctx.gate)
                && let Some(n) = self.provider_parallel.get(&r.provider)
            {
                limit = limit.min(*n);
            }
        }
        let next = AtomicUsize::new(0);
        let stopped = AtomicBool::new(false);
        let results: Mutex<Vec<Option<Outcome>>> =
            Mutex::new((0..asks.len()).map(|_| None).collect());
        std::thread::scope(|scope| {
            for _ in 0..limit.max(1).min(asks.len()) {
                scope.spawn(|| {
                    loop {
                        if stopped.load(Ordering::SeqCst) {
                            break;
                        }
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        let Some((ask, ctx)) = asks.get(i) else { break };
                        let outcome = self.execute(ask, ctx);
                        if outcome.result.is_err() {
                            stopped.store(true, Ordering::SeqCst);
                        }
                        results
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)[i] = Some(outcome);
                    }
                });
            }
        });
        let results = results
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut answers = Vec::new();
        let mut first_stop = None;
        for outcome in results.into_iter().flatten() {
            self.flush(outcome.entries);
            match outcome.result {
                Ok(a) => answers.push(a),
                Err(stop) => {
                    first_stop.get_or_insert(stop);
                }
            }
        }
        first_stop.map_or(Ok(answers), Err)
    }

    fn flush(&self, entries: Vec<Pending>) {
        for (kind, fields) in entries {
            // A run log that cannot be written changes the meter only (FS-MODEL-38).
            let _ = self.log.append(kind, fields);
        }
    }

    fn stop_entry(&self, ask: &Ask, stop: &Stop, extra: Option<(&str, Value)>) -> Pending {
        let secrets = self.secrets();
        let mut f = Map::new();
        f.insert("label".into(), s(ask.label.as_str()));
        f.insert("role".into(), s(ask.role.as_str()));
        f.insert("diagnostic".into(), s(stop.diagnostic.rule.as_str()));
        f.insert("exit".into(), json!(stop.exit()));
        let params: Map<String, Value> = stop
            .diagnostic
            .params
            .iter()
            .filter(|(k, _)| k.as_str() != "leaks")
            .map(|(k, v)| (k.clone(), s(scrub(v, &secrets))))
            .collect();
        if !params.is_empty() {
            f.insert("params".into(), Value::Object(params));
        }
        if let Some((k, v)) = extra {
            f.insert(k.into(), v);
        }
        ("stop", f)
    }

    fn capture(&self, ask: &Ask, r: &Resolved, prompt: &Prompt) {
        let Some(capture) = &self.capture else { return };
        let line = json!({
            "label": ask.label.as_str(),
            "role": ask.role.as_str(),
            "model": r.model,
            "effort": prompt.effort.as_str(),
            "maxTokens": prompt.max_tokens,
            "system": prompt.system.iter().map(|p| p.text.clone()).collect::<Vec<_>>(),
            "messages": prompt.messages,
            "tools": prompt.tools,
            "schema": prompt.schema,
        });
        let _ = capture.append(&line);
    }

    /// Steps 1–9 of FS-MODEL-21, writing nothing to the run log.
    // spec: FS-MODEL-21
    #[expect(
        clippy::too_many_lines,
        reason = "the nine steps of one call, in order"
    )]
    fn execute(&self, ask: &Ask, ctx: &Context) -> Outcome {
        let mut entries = Vec::new();
        let stopped = |stop: Stop, entries: &mut Vec<Pending>, extra: Option<(&str, Value)>| {
            entries.push(self.stop_entry(ask, &stop, extra));
            Outcome {
                result: Err(stop),
                entries: std::mem::take(entries),
            }
        };
        // 1. Resolution.
        let r = match self.config.resolve(ask.role, ctx.gate) {
            Ok(r) => r,
            Err(stop) => return stopped(stop, &mut entries, None),
        };
        let Some(provider) = self.providers.get(&r.provider) else {
            let stop = Stop::new(StopKind::UnknownProvider).with("provider", &r.provider);
            return stopped(stop, &mut entries, None);
        };
        // 2. Capabilities.
        let caps = provider.capabilities();
        let missing = if ask.schema.is_some() && !caps.structured_output {
            Some("structured output")
        } else if !ask.tools.is_empty() && !caps.tools {
            Some("tools")
        } else {
            None
        };
        if let Some(cap) = missing {
            let stop = Stop::new(StopKind::Capability)
                .with("role", ask.role.as_str())
                .with("provider", &r.provider)
                .with("capability", cap);
            return stopped(stop, &mut entries, None);
        }
        let prompt = Prompt {
            system: ask.system.clone(),
            messages: ask.messages.clone(),
            tools: ask.tools.clone(),
            schema: ask.schema.clone(),
            effort: r.effort,
            max_tokens: r.max_tokens,
        };
        // 3. Redaction.
        let secrets = self.secrets();
        let found = leaks(&prompt, &secrets, &self.config.redaction_allow);
        if !found.is_empty() {
            let list = serde_json::to_value(&found).unwrap_or(Value::Null);
            let stop = Stop::new(StopKind::Redaction).with("leaks", list.to_string());
            return stopped(stop, &mut entries, Some(("leaks", list)));
        }
        // 4. Cancellation.
        if self.cancel.is_cancelled() {
            return stopped(Stop::new(StopKind::Cancelled), &mut entries, None);
        }
        self.capture(ask, &r, &prompt);
        let prompt_hash = prompt.hash();
        let key = call_key(&r.model, &ask.label, prompt_hash);
        let prompt_tokens = prompt.estimate_tokens();
        let call_entry = |usage: &Usage, cached: bool, answer: &Answer, latency: u64| -> Pending {
            let prices = self.config.prices(&r.model);
            let cost_usd = if cached {
                0.0
            } else {
                prices.map_or(0.0, |p| cost(usage, p))
            };
            let mut f = Map::new();
            f.insert("label".into(), s(ask.label.as_str()));
            f.insert("role".into(), s(ask.role.as_str()));
            f.insert("tier".into(), s(r.tier.as_str()));
            f.insert("provider".into(), s(r.provider.as_str()));
            f.insert("model".into(), s(r.model.as_str()));
            f.insert("effort".into(), s(r.effort.as_str()));
            f.insert("effortSent".into(), json!(caps.effort));
            f.insert(
                "answeredBy".into(),
                answer.model.clone().map_or(Value::Null, s),
            );
            f.insert("prompt".into(), s(prompt_hash.to_string()));
            f.insert("key".into(), s(key.to_string()));
            f.insert("cached".into(), json!(cached));
            f.insert(
                "usage".into(),
                serde_json::to_value(usage).unwrap_or(Value::Null),
            );
            f.insert("costUsd".into(), json!(cost_usd));
            f.insert("notional".into(), json!(provider.is_notional()));
            f.insert("latencyMs".into(), json!(latency));
            f.insert(
                "tools".into(),
                Value::Array(
                    answer
                        .tool_calls
                        .iter()
                        .map(|t| s(t.name.as_str()))
                        .collect(),
                ),
            );
            f.insert(
                "stop".into(),
                serde_json::to_value(answer.stop).unwrap_or(Value::Null),
            );
            if let Some(phase) = &ctx.phase {
                f.insert("phase".into(), s(phase.as_str()));
            }
            ("call", f)
        };
        // 5. The call cache.
        if !ctx.cold
            && let Some(hit) = self.cache.get(key)
        {
            entries.push(call_entry(&hit.usage, true, &hit.answer, 0));
            return Outcome {
                result: Ok(Answered {
                    answer: hit.answer,
                    cached: true,
                    key,
                    resolved: r,
                }),
                entries,
            };
        }
        // 6. The G0 bind.
        if !provider.is_simulated()
            && let Some(groups) = self.g0.blocked(&r)
        {
            let stop = Stop::new(StopKind::G0Blocked).with("groups", groups.join(", "));
            return stopped(stop, &mut entries, None);
        }
        // 7. The call, with retries of unavailability.
        let request = Request {
            label: ask.label.clone(),
            model: r.model.clone(),
            prompt,
            timeout: r.timeout,
        };
        let started = Instant::now();
        let answer = match self.attempt(&provider, &request, &mut entries, ask) {
            Ok(a) => a,
            Err(stop) => return stopped(stop, &mut entries, None),
        };
        let latency = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        // 8. The checks of the answer.
        let answer = match check(answer, &request, &r) {
            Ok(a) => a,
            Err(stop) => return stopped(stop, &mut entries, None),
        };
        // 9. The cache write, then the run-log entry.
        let usage = answer.usage_or_estimate(prompt_tokens);
        if !ctx.cold {
            let _ = self.cache.put(
                key,
                &CacheEntry {
                    answer: answer.clone(),
                    usage,
                },
            );
        }
        entries.push(call_entry(&usage, false, &answer, latency));
        Outcome {
            result: Ok(Answered {
                answer,
                cached: false,
                key,
                resolved: r,
            }),
            entries,
        }
    }

    /// One provider call on its own thread, so a cancel never waits for it (FS-MODEL-29).
    fn once(
        &self,
        provider: &Arc<dyn Provider>,
        request: &Request,
    ) -> Result<Answer, ProviderError> {
        let (tx, rx) = mpsc::channel();
        let p = Arc::clone(provider);
        let req = request.clone();
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let _ = tx.send(p.call(&req, &cancel));
        });
        loop {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if self.cancel.is_cancelled() {
                        return Err(ProviderError::Failed("cancelled".into()));
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(ProviderError::Failed("the provider stopped".into()));
                }
            }
        }
    }

    // spec: FS-MODEL-28
    fn attempt(
        &self,
        provider: &Arc<dyn Provider>,
        request: &Request,
        entries: &mut Vec<Pending>,
        ask: &Ask,
    ) -> Result<Answer, Stop> {
        let retries = self.config.limits.provider_retries;
        let mut tries = 0u32;
        loop {
            if self.cancel.is_cancelled() {
                return Err(Stop::new(StopKind::Cancelled));
            }
            tries += 1;
            match self.once(provider, request) {
                Ok(a) => return Ok(a),
                Err(_) if self.cancel.is_cancelled() => return Err(Stop::new(StopKind::Cancelled)),
                Err(ProviderError::Unavailable {
                    retry_after,
                    message,
                }) => {
                    if tries > retries {
                        return Err(Stop::new(StopKind::ProviderUnavailable)
                            .with("tries", tries.to_string())
                            .with("message", scrub(&message, &self.secrets())));
                    }
                    let wait = retry_after.unwrap_or_else(|| Duration::from_secs(1 << (tries - 1)));
                    let mut f = Map::new();
                    f.insert("label".into(), s(ask.label.as_str()));
                    f.insert("try".into(), json!(tries));
                    f.insert(
                        "waitMs".into(),
                        json!(u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)),
                    );
                    entries.push(("retry", f));
                    if !provider.is_simulated() {
                        let until = Instant::now() + wait;
                        while Instant::now() < until && !self.cancel.is_cancelled() {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                    }
                }
                Err(ProviderError::Timeout) => return Err(Stop::new(StopKind::Timeout)),
                Err(ProviderError::Unrecorded) => {
                    return Err(Stop::new(StopKind::Unrecorded).with("label", ask.label.as_str()));
                }
                Err(ProviderError::Failed(message)) => {
                    return Err(Stop::new(StopKind::ProviderFailed)
                        .with("message", scrub(&message, &self.secrets())));
                }
            }
        }
    }

    /// Lists the recorded answers no call used, at the end of a command (FS-MODEL-14).
    pub fn finish(&self) {
        let unused: Vec<Value> = self
            .providers
            .all()
            .iter()
            .flat_map(|p| p.unused())
            .map(Value::String)
            .collect();
        if !unused.is_empty() {
            let mut f = Map::new();
            f.insert("labels".into(), Value::Array(unused));
            self.flush(vec![("recording-unused", f)]);
        }
    }

    /// Runs an agent loop: each turn one call labelled `<label>#<n>`; tools asked for are run by
    /// `host`; older tool results are trimmed to stubs (FS-MODEL-30, 31). Past `bound` turns the
    /// loop stops with `model/bound-reached` (FS-MODEL-32).
    ///
    /// # Errors
    ///
    /// The [`Stop`] of a turn, or the bound.
    // spec: FS-MODEL-30
    pub fn agent(
        &self,
        ask: &Ask,
        ctx: &Context,
        host: &dyn ToolHost,
        bound: u32,
    ) -> Result<LoopEnd, Stop> {
        let keep = self.config.limits.loop_keep_turns;
        // Per turn: the assistant message and the user message of tool results.
        let mut turns: Vec<(Message, Message)> = Vec::new();
        for n in 1..=bound {
            let mut messages = ask.messages.clone();
            let total = turns.len();
            for (i, (assistant, results)) in turns.iter().enumerate() {
                messages.push(assistant.clone());
                // spec: FS-MODEL-31
                if total >= keep && i < total - keep {
                    messages.push(stub(results));
                } else {
                    messages.push(results.clone());
                }
            }
            let turn_ask = Ask {
                label: ask.label.turn(n),
                messages,
                ..ask.clone()
            };
            let answered = self.call(&turn_ask, ctx)?;
            let a = answered.answer;
            if a.tool_calls.is_empty() {
                return Ok(LoopEnd {
                    output: a.output,
                    text: a.text,
                    turns: n,
                });
            }
            let mut assistant = Message {
                speaker: Speaker::Assistant,
                blocks: Vec::new(),
            };
            if !a.text.is_empty() {
                assistant.blocks.push(Block::Text {
                    text: a.text.clone(),
                });
            }
            let mut results = Message {
                speaker: Speaker::User,
                blocks: Vec::new(),
            };
            for t in &a.tool_calls {
                assistant.blocks.push(Block::ToolCall {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    input: t.input.clone(),
                });
                let out = if ask.tools.iter().any(|d| d.name == t.name) {
                    host.run(&t.name, &t.input)
                } else {
                    ToolOutput {
                        content: format!("there is no tool named {}", t.name),
                        failed: true,
                        ends: None,
                    }
                };
                let mut f = Map::new();
                f.insert("label".into(), s(ask.label.as_str()));
                f.insert("tool".into(), s(t.name.as_str()));
                f.insert("turn".into(), json!(n));
                f.insert("failed".into(), json!(out.failed));
                self.flush(vec![("tool", f)]);
                if let Some(value) = out.ends {
                    return Ok(LoopEnd {
                        output: Some(value),
                        text: String::new(),
                        turns: n,
                    });
                }
                results.blocks.push(Block::ToolResult {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    content: out.content,
                    failed: out.failed,
                });
            }
            turns.push((assistant, results));
        }
        let stop = Stop::new(StopKind::BoundReached)
            .with("bound", bound.to_string())
            .with("label", ask.label.as_str());
        self.flush(vec![self.stop_entry(ask, &stop, None)]);
        Err(stop)
    }
}

fn short_hash(text: &str) -> String {
    Hash::of_bytes(text.as_bytes()).short(12)
}

/// A program-made stub for a turn's tool results (FS-MODEL-31).
fn stub(results: &Message) -> Message {
    let blocks = results
        .blocks
        .iter()
        .map(|b| match b {
            Block::ToolResult {
                id,
                name,
                content,
                failed,
            } => Block::ToolResult {
                id: id.clone(),
                name: name.clone(),
                content: format!(
                    "[trimmed: result {} of {} characters; call {name} again to see it]",
                    short_hash(content),
                    content.chars().count()
                ),
                failed: *failed,
            },
            other => other.clone(),
        })
        .collect();
    Message {
        speaker: results.speaker,
        blocks,
    }
}

/// The checks of an answer (FS-MODEL-25…27).
fn check(mut answer: Answer, request: &Request, r: &Resolved) -> Result<Answer, Stop> {
    // spec: FS-MODEL-27
    match answer.stop {
        StopReason::Refusal => return Err(Stop::new(StopKind::RefusedByModel)),
        StopReason::MaxTokens => return Err(Stop::new(StopKind::Truncated)),
        StopReason::End | StopReason::ToolUse => {}
    }
    // spec: FS-MODEL-26
    if let Some(by) = &answer.model
        && by != &r.model
        && base_model(by) != r.model
    {
        return Err(Stop::new(StopKind::Mismatch)
            .with("resolved", &r.model)
            .with("answeredBy", by));
    }
    // spec: FS-MODEL-25
    if let (Some(schema), true) = (&request.prompt.schema, answer.tool_calls.is_empty()) {
        if answer.output.is_none() {
            answer.output = serde_json::from_str(&answer.text).ok();
        }
        let Some(output) = &answer.output else {
            return Err(Stop::new(StopKind::OutputInvalid).with("paths", "the answer is not JSON"));
        };
        let validator = jsonschema::validator_for(schema)
            .map_err(|e| Stop::new(StopKind::OutputInvalid).with("schema", e.to_string()))?;
        let paths: Vec<String> = validator
            .iter_errors(output)
            .map(|e| e.instance_path().to_string())
            .map(|p| if p.is_empty() { "/".into() } else { p })
            .collect();
        if !paths.is_empty() {
            return Err(Stop::new(StopKind::OutputInvalid).with("paths", paths.join(", ")));
        }
    }
    Ok(answer)
}

/// Runs a model-only loop: `attempt(n)` for n from 1 to `bound`; a failure of the call
/// (FS-MODEL-27) or a rejected result counts one round. Past the bound, `model/bound-reached`
/// names the bound, the rounds and the last failure (FS-MODEL-32).
///
/// # Errors
///
/// A stop that is not an attempt failure, or the bound.
// spec: FS-MODEL-32
pub fn attempts<T>(bound: u32, mut attempt: impl FnMut(u32) -> Result<T, Stop>) -> Result<T, Stop> {
    let mut last = String::new();
    for n in 1..=bound {
        match attempt(n) {
            Ok(v) => return Ok(v),
            Err(stop) if stop.kind.is_attempt_failure() => last = stop.diagnostic.rule.to_string(),
            Err(stop) => return Err(stop),
        }
    }
    Err(Stop::new(StopKind::BoundReached)
        .with("bound", bound.to_string())
        .with("rounds", bound.to_string())
        .with("last", last))
}

impl Providers {
    /// The configured providers, with this machine's connection values. Gives the providers and the
    /// credentials it resolved, to be registered as secrets (FS-MODEL-09).
    ///
    /// # Errors
    ///
    /// A message naming the provider whose connection values are missing or do not resolve.
    pub fn from_config(
        config: &ModelConfig,
        settings: &BTreeMap<String, crate::provider::ProviderSettings>,
    ) -> Result<(Self, Vec<String>), String> {
        use crate::config::ProviderKind;
        use crate::provider::{
            anthropic::Anthropic, claude_code::ClaudeCode, openai::OpenAiCompatible,
            resolve_credential,
        };
        let mut out: BTreeMap<String, Arc<dyn Provider>> = BTreeMap::new();
        let mut secrets = Vec::new();
        for (name, decl) in &config.providers {
            let set = settings.get(name).cloned().unwrap_or_default();
            let credential = match &set.credential {
                Some(r) => {
                    let value =
                        resolve_credential(r).map_err(|e| format!("provider {name}: {e}"))?;
                    secrets.push(value.clone());
                    Some(value)
                }
                None => None,
            };
            let provider: Arc<dyn Provider> = match decl.kind {
                ProviderKind::ClaudeCode => Arc::new(ClaudeCode::new(set.command.clone())),
                ProviderKind::Anthropic => Arc::new(Anthropic::new(
                    set.base_url.clone(),
                    credential.ok_or_else(|| {
                        format!("provider {name}: no credential in this machine's settings")
                    })?,
                )),
                ProviderKind::OpenAiCompatible => Arc::new(OpenAiCompatible::new(
                    set.base_url.clone().ok_or_else(|| {
                        format!("provider {name}: no server address in this machine's settings")
                    })?,
                    credential,
                    decl.structured_output,
                )),
            };
            out.insert(name.clone(), provider);
        }
        Ok((Self::Named(out), secrets))
    }
}
