//! Authoring the sample's recordings (16-reference-app.md FS-APP-43…47). E01 runs on the
//! production host with three pieces put in its place: the models answer from the authored
//! recording matched by the *shape* of each label (the label with its input hashes and flow ID left
//! out, so an engine change that moves a hash re-keys the entry without changing its answer), the
//! implementer the same way (or from a folder of unit files, to write new bodies), and the tools
//! from a stand-in that answers as the engine's test `Lab` does (every build passes, every scenario
//! test passes and observes what the stored oracle says) while recording each call. The run gives
//! the recording (exact labels, in call order) and the tool recording; the committed inputs are a
//! fixed point of it, and the production run replays both with nothing put in place.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sherpa_base::{Cancel, Timestamp};
use sherpa_engine::flow::Code;
use sherpa_engine::generate::model::ModelImplementer;
use sherpa_engine::interview::{Env, Settings};
use sherpa_model::{
    Answer, CallCache, Providers, Recording, Request, Role, RunLog, Runner, Unbound,
};
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::outcome::Outcome;
use sherpa_tools::{Exit, ToolCall, ToolError, ToolOutcome, ToolRunner};

/// The shape of a call label: each part of eight hex digits becomes `#`, a flow ID `CH`.
pub fn shape(label: &str) -> String {
    let mut out = String::new();
    let mut part = String::new();
    let flush = |part: &mut String, out: &mut String| {
        if is_hash8(part) {
            out.push('#');
        } else if part.starts_with("CH-") {
            out.push_str("CH");
        } else {
            out.push_str(part);
        }
        part.clear();
    };
    for c in label.chars() {
        if c == ':' || c == '#' {
            flush(&mut part, &mut out);
            out.push(c);
        } else {
            part.push(c);
        }
    }
    flush(&mut part, &mut out);
    out
}

fn is_hash8(s: &str) -> bool {
    s.len() == 8
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// The answers of a recording file, by the shape of their labels, each list in file order.
pub fn by_shape(path: &Path) -> BTreeMap<String, VecDeque<Value>> {
    let mut out: BTreeMap<String, VecDeque<Value>> = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return out;
    };
    let source = sherpa_text::read(&text, "recording.yaml");
    let value = source.root.map_or(Value::Null, |n| n.to_json());
    for a in value["answers"].as_array().into_iter().flatten() {
        let label = a["label"].as_str().unwrap();
        out.entry(shape(label))
            .or_default()
            .push_back(a["output"].clone());
    }
    out
}

/// What the authoring run answers models with, and every answer it gave, in call order.
pub struct Source {
    answers: Mutex<BTreeMap<String, VecDeque<Value>>>,
    /// New bodies for the implementer, as files under `<dir>/<target>/<path>`: a unit with a file
    /// takes it in place of its recorded body; a unit with neither gets a placeholder body.
    pub units: Option<PathBuf>,
    /// The answers given: `(label, output)`.
    pub given: Mutex<Vec<(String, Value)>>,
    /// The labels nothing answered.
    pub missing: Mutex<Vec<String>>,
}

fn message_texts(r: &Request) -> Vec<String> {
    let v = serde_json::to_value(&r.prompt.messages).unwrap_or(Value::Null);
    let mut out = Vec::new();
    for m in v.as_array().into_iter().flatten() {
        for b in m["blocks"].as_array().into_iter().flatten() {
            if let Some(t) = b["text"].as_str() {
                out.push(t.to_owned());
            }
        }
    }
    out
}

impl Source {
    pub fn new(answers: BTreeMap<String, VecDeque<Value>>) -> Self {
        Self {
            answers: Mutex::new(answers),
            units: None,
            given: Mutex::new(Vec::new()),
            missing: Mutex::new(Vec::new()),
        }
    }

    /// The unit `r` asks for and its path, from the first block of a writing prompt ("The unit
    /// {unit} at {path}. Its slice: …", 09-generation.md FS-GEN-27).
    fn unit_of(r: &Request) -> Option<(String, String)> {
        let texts = message_texts(r);
        let rest = texts.first()?.strip_prefix("The unit ")?;
        let (unit, rest) = rest.split_once(" at ")?;
        let (path, _) = rest.split_once(". Its slice:")?;
        Some((unit.to_owned(), path.to_owned()))
    }

    /// The body of the unit `r` asks for from the units folder, when it holds the unit at
    /// `<units>/<target>/<path>`. The prompt names the unit and its path, not the target: the
    /// path's language tells it.
    fn unit_file(&self, r: &Request) -> Option<Value> {
        let (_, path) = Self::unit_of(r)?;
        let target = if Path::new(&path).extension().is_some_and(|e| e == "swift") {
            "ios"
        } else {
            "android"
        };
        let body = std::fs::read_to_string(self.units.as_ref()?.join(target).join(path)).ok()?;
        Some(json!({"body": body}))
    }

    /// A placeholder body for a unit nobody has written yet: the stub, its marker replaced so
    /// that the engine's check of an unchanged stub passes and the unit is found by the word
    /// `unwritten`.
    fn unit_body(r: &Request) -> Option<Value> {
        Self::unit_of(r)?;
        let stub = message_texts(r)
            .iter()
            .find_map(|t| t.strip_prefix("Its stub:\n").map(str::to_owned))?;
        let body = stub.replace("not implemented: generated stub", "unwritten");
        Some(json!({"body": body}))
    }

    /// The answer to `r`, or none.
    pub fn answer(&self, r: &Request) -> Option<Value> {
        let label = r.label.as_str();
        let s = shape(label);
        let mut found = self
            .answers
            .lock()
            .unwrap()
            .get_mut(&s)
            .and_then(VecDeque::pop_front);
        // A unit's file in the units folder replaces its recorded body.
        if label.starts_with("gen.write:") && self.units.is_some() {
            if let Some(file) = self.unit_file(r) {
                found = Some(file);
            } else if found.is_none() {
                found = Self::unit_body(r);
            }
        }
        match &found {
            Some(v) => self
                .given
                .lock()
                .unwrap()
                .push((label.to_owned(), v.clone())),
            None => {
                self.missing.lock().unwrap().push(label.to_owned());
            }
        }
        found
    }

    /// The recording of every answer given, in call order, in the format `SHERPA_RECORDING`
    /// reads.
    pub fn recording(&self) -> String {
        let mut given = self.given.lock().unwrap().clone();
        // Steps that call in parallel (G1's samples and traces, G2's checks) call in any order, and
        // an entry is matched by its label: the file is in E01's order of steps, each step's
        // labels in the natural order of their shapes, the entries of one shape in call order (a
        // stable sort; authoring matches by shape, and one unit's two targets share a shape).
        given.sort_by_cached_key(|(l, _)| order(&shape(l)));
        let answers: Vec<Value> = given
            .iter()
            .map(|(l, o)| json!({"label": l, "output": o}))
            .collect();
        let mut text = String::from(
            "# Lend's authored recording (16-reference-app.md FS-APP-43…47): the answer of every model\n\
             # call E01 makes, keyed by call label, in E01's order of steps; the entries of one label\n\
             # in call order. Written by people (here, the implementing session); read by the\n\
             # production host through SHERPA_RECORDING.\n",
        );
        text.push_str(&sherpa_text::to_yaml(&json!({"answers": answers})).unwrap());
        text
    }
}

/// The steps of E01 that call models, in the order E01 first reaches them.
const STEPS: [&str; 22] = [
    "interview.turn",
    "brief.write",
    "g1.contradictions",
    "g1.trace",
    "g1.harmonise",
    "brief.merge",
    "architecture.propose",
    "ir.write.clarify",
    "ir.write",
    "scenario.write",
    "g2.trace",
    "g2.rule",
    "g2.coverage",
    "g2.risk",
    "g2.probe",
    "g2.blind",
    "g2.intent",
    "ir.revise",
    "gate.evaluate",
    "g3.risk",
    "gen.write",
    "gen.repair",
];

/// A piece of a label in natural order: text, or a number.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Piece {
    Number(u64),
    Text(String),
}

/// The sort key of a label: its step's place in [`STEPS`], then the label in natural order.
fn order(label: &str) -> (usize, Vec<Piece>) {
    let step = label.split(':').next().unwrap_or_default();
    let place = STEPS.iter().position(|s| *s == step).unwrap_or(STEPS.len());
    let mut pieces = Vec::new();
    let mut digits = String::new();
    let mut text = String::new();
    for c in label.chars() {
        if c.is_ascii_digit() {
            if !text.is_empty() {
                pieces.push(Piece::Text(std::mem::take(&mut text)));
            }
            digits.push(c);
        } else {
            if !digits.is_empty() {
                pieces.push(Piece::Number(
                    std::mem::take(&mut digits).parse().unwrap_or(u64::MAX),
                ));
            }
            text.push(c);
        }
    }
    if !digits.is_empty() {
        pieces.push(Piece::Number(digits.parse().unwrap_or(u64::MAX)));
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    (place, pieces)
}

/// A stand-in for Xcode and Gradle that answers as the engine's test `Lab` does on the engine's
/// packs: the scheme listings, every build, format, lint and contract passing, and every
/// scenario test passing and printing what the stored oracle says it observes.
pub struct Lab {
    root: PathBuf,
}

impl Lab {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
        }
    }

    /// A portable path with `{root}` the project, or the staging copy where it exists (a check
    /// at staging runs in the copy).
    fn expand(&self, text: &str) -> PathBuf {
        let mut bases = Vec::new();
        if let Ok(dir) = std::fs::read_dir(self.root.join(sherpa_engine::flow::stage::STAGING)) {
            bases.extend(dir.filter_map(Result::ok).map(|e| e.path()));
        }
        bases.push(self.root.clone());
        // A generation checks its units in its own stage folder before they reach the tree.
        let mut roots = Vec::new();
        for b in &bases {
            if let Ok(dir) = std::fs::read_dir(b.join(sherpa_engine::generate::run::STAGE)) {
                roots.extend(dir.filter_map(Result::ok).map(|e| e.path()));
            }
        }
        roots.extend(bases);
        let at = |r: &Path| PathBuf::from(text.replace("{root}", &r.display().to_string()));
        roots
            .iter()
            .map(|r| at(r))
            .find(|p| p.exists())
            .unwrap_or_else(|| at(&self.root))
    }

    /// The latest stored vectors of `ir`, in the project or a staging copy.
    fn vectors(&self, ir: &str) -> Option<Value> {
        let mut roots = vec![self.root.clone()];
        if let Ok(dir) = std::fs::read_dir(self.root.join(sherpa_engine::flow::stage::STAGING)) {
            roots.extend(dir.filter_map(Result::ok).map(|e| e.path()));
        }
        let mut found: Vec<(sherpa_ir::version::Version, PathBuf)> = Vec::new();
        for r in roots {
            let Ok(versions) = std::fs::read_dir(r.join(".sherpa/tests").join(ir)) else {
                continue;
            };
            found.extend(versions.filter_map(Result::ok).filter_map(|e| {
                let v = e.file_name().to_string_lossy().parse().ok()?;
                let p = e.path().join("vectors.json");
                p.exists().then_some((v, p))
            }));
        }
        found.sort();
        let (_, p) = found.last()?;
        serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
    }

    /// The test output of `ir` in the pack's words: `suite` names the test class.
    fn test_output(&self, ir: &str, line: impl Fn(&str) -> String) -> String {
        let mut out = String::new();
        let Some(v) = self.vectors(ir) else {
            return out;
        };
        for sc in v["scenarios"].as_array().into_iter().flatten() {
            let id = sc["id"].as_str().unwrap_or_default();
            for r in sc["records"].as_array().into_iter().flatten() {
                let observed = sherpa_engine::generate::check::expected(r);
                let l =
                    json!({"suite": ir, "scenario": id, "step": r["step"], "observed": observed});
                let _ = writeln!(out, "SCENARIO-OBSERVED {l}");
            }
            let _ = writeln!(out, "{}", line(id));
        }
        out
    }

    /// The IR file a package folder of the iOS pack is, from its `Package.swift` comment.
    fn ios_ir(&self, cwd: &str) -> Option<String> {
        let text = std::fs::read_to_string(self.expand(cwd).join("Package.swift")).ok()?;
        text.lines()
            .filter_map(|l| l.strip_prefix("// "))
            .find(|l| !l.starts_with("swift-tools-version"))
            .and_then(|l| l.split(':').next())
            .map(str::to_owned)
    }

    fn listing(&self, cwd: &str) -> String {
        let dir = self.expand(cwd);
        let name = dir
            .file_name()
            .map_or_default(|n| n.to_string_lossy().into_owned());
        let text = std::fs::read_to_string(dir.join("Package.swift")).unwrap_or_default();
        let products: Vec<String> = text
            .lines()
            .filter_map(|l| {
                let at = l.find(".library(name: \"")?;
                let rest = &l[at + 16..];
                Some(rest[..rest.find('"')?].to_owned())
            })
            .collect();
        let mut schemes = products.clone();
        if products.len() > 1 {
            schemes.push(format!("{name}-Package"));
        }
        if schemes.is_empty() {
            schemes.push(name.clone());
        }
        schemes.sort();
        json!({"workspace": {"name": name, "schemes": schemes}}).to_string()
    }
}

fn ok(stdout: String) -> ToolOutcome {
    ToolOutcome {
        exit: Exit::Code(0),
        stdout,
        stderr: String::new(),
        files: BTreeMap::new(),
    }
}

impl ToolRunner for Lab {
    fn run(&self, call: &ToolCall, _: &Cancel) -> Result<ToolOutcome, ToolError> {
        let args: Vec<&str> = call.args.iter().map(String::as_str).collect();
        match (call.program.as_str(), args.as_slice()) {
            ("xcodebuild", ["-list", "-json"]) => Ok(ok(self.listing(&call.cwd))),
            ("xcodebuild", ["test", ..]) => {
                let Some(ir) = self.ios_ir(&call.cwd) else {
                    return Ok(ok(String::new()));
                };
                let package = self
                    .expand(&call.cwd)
                    .file_name()
                    .map_or_default(|n| n.to_string_lossy().into_owned());
                let suite = if ir.rsplit('.').next() == Some("app") {
                    format!("{package}Tests.EndToEndTests")
                } else {
                    format!("{package}Tests.ScenarioTests")
                };
                Ok(ok(self.test_output(&ir, |id| {
                    format!("Test Case '-[{suite} test_{id}]' passed (0.001 seconds).")
                })))
            }
            ("gradle", [.., task]) if task.ends_with(":verifyTests") => {
                let module = task
                    .trim_start_matches(':')
                    .trim_end_matches(":verifyTests");
                if module.ends_with("-conformance") {
                    return Ok(ok(String::new()));
                }
                let ir = module.replacen('-', ".", 1);
                let package = ir.replace('-', "");
                let suite = if ir.rsplit('.').next() == Some("app") {
                    format!("{package}.EndToEndTests")
                } else {
                    format!("{package}.ScenarioTests")
                };
                Ok(ok(self.test_output(&ir, |id| {
                    format!("{suite} > test_{id}() PASSED")
                })))
            }
            _ => Ok(ok(String::new())),
        }
    }
}

/// The machine settings the engine's packs' recipes read, as the placeholders a tool recording
/// holds in their place (00-principles.md FS-PRIN-16: no machine value in the repository).
pub fn machine_settings() -> BTreeMap<String, BTreeMap<String, String>> {
    BTreeMap::from([
        (
            "ios".to_owned(),
            BTreeMap::from([(
                "destination".to_owned(),
                "{machine:ios.destination}".to_owned(),
            )]),
        ),
        (
            "android".to_owned(),
            BTreeMap::from([("sdk".to_owned(), "{machine:android.sdk}".to_owned())]),
        ),
    ])
}

/// The production host with the models, the implementer and the tools put in place.
pub struct AuthorHost {
    pub inner: Arc<dyn Host>,
    pub source: Arc<Source>,
    pub lab: sherpa_tools::Recorder<Lab>,
    providers: Providers,
}

impl AuthorHost {
    pub fn new(inner: Arc<dyn Host>, source: Source, tools: &Path) -> Self {
        let source = Arc::new(source);
        let s = Arc::clone(&source);
        let recording = Recording::new(Vec::new()).with_stand_in(Box::new(move |r: &Request| {
            s.answer(r).map(|output| Answer {
                output: Some(output),
                ..Answer::default()
            })
        }));
        let root = inner.root().to_path_buf();
        Self {
            inner,
            source,
            lab: sherpa_tools::Recorder::new(Lab::new(&root), tools),
            providers: Providers::Every(Arc::new(recording)),
        }
    }

    fn runner(&self, cancel: &Cancel) -> Runner {
        let root = self.inner.root();
        let clock = sherpa_base::FixedClock::new(self.inner.now());
        let providers = match &self.providers {
            Providers::Named(m) => Providers::Named(m.clone()),
            Providers::Every(one) => Providers::Every(Arc::clone(one)),
        };
        Runner::new(
            self.inner.model_config().unwrap().clone(),
            providers,
            CallCache::new(root.join(".sherpa/cache/calls")),
            RunLog::open(
                root.join(".sherpa/runs/R-author.jsonl"),
                "R-author",
                Box::new(clock),
            ),
        )
        .with_g0(Box::new(Unbound))
        .with_cancel(cancel.clone())
    }
}

impl Host for AuthorHost {
    fn root(&self) -> &Path {
        self.inner.root()
    }
    fn settings(&self) -> &Settings {
        self.inner.settings()
    }
    fn now(&self) -> Timestamp {
        self.inner.now()
    }
    fn author(&self) -> String {
        self.inner.author()
    }
    fn home(&self) -> Option<&Path> {
        self.inner.home()
    }
    fn env_vars(&self) -> BTreeMap<String, String> {
        self.inner.env_vars()
    }
    fn allow_env(&self) -> bool {
        self.inner.allow_env()
    }
    fn packs(&self) -> Option<&BTreeMap<String, sherpa_pack::load::Pack>> {
        self.inner.packs()
    }
    fn plan_settings(&self) -> Option<&sherpa_engine::generate::plan::Settings> {
        self.inner.plan_settings()
    }
    fn engine_packs(&self) -> &'static [(&'static str, &'static str, &'static [u8])] {
        self.inner.engine_packs()
    }
    fn model_config(&self) -> Option<&sherpa_model::ModelConfig> {
        self.inner.model_config()
    }
    fn run_log(&self) -> Option<PathBuf> {
        self.inner.run_log()
    }
    fn secrets(&self) -> Vec<String> {
        self.inner.secrets()
    }
    fn with_env(&self, cancel: &Cancel, f: &mut dyn FnMut(&Env<'_>) -> Outcome) -> Outcome {
        let runner = self.runner(cancel);
        let config = self.inner.model_config().unwrap().clone();
        let implementer = ModelImplementer::new(&runner, &config, Role::Implementer);
        let escalation = ModelImplementer::new(&runner, &config, Role::EscalationImplementer);
        self.inner.with_env(cancel, &mut |env: &Env<'_>| {
            let Some(c) = env.code else {
                let e = Env {
                    runner: &runner,
                    ..*env
                };
                return f(&e);
            };
            let code = Code {
                packs: c.packs,
                plan: c.plan,
                // The recorded calls hold the machine's settings as placeholders, whatever this
                // machine's values are.
                recipe_settings: machine_settings(),
                tools: &self.lab,
                implementer: &implementer,
                escalation: &escalation,
                limits: c.limits,
                cancel: c.cancel,
                person_units: c.person_units,
            };
            let e = Env {
                runner: &runner,
                code: Some(&code),
                ..*env
            };
            f(&e)
        })
    }
}
