//! The check of an IR on a target (FS-GEN-28 to FS-GEN-30): format, rules, lint, build and test,
//! in order, the first failure ends it; and the triage that tells a failure a repair can touch
//! from one it cannot.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use sherpa_base::{Cancel, Diagnostic, RuleId};
use sherpa_pack::load::Pack;
use sherpa_pack::read::{self, OBSERVED, Problem};
use sherpa_pack::recipe::{self, Call, Ended, Environment, Inputs, Roots};
use sherpa_tools::ToolRunner;

/// A stage of the check, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    /// The pack's formatter on the model units.
    Format,
    /// The program rules on model-written code (FS-GEN-29).
    Rules,
    /// The pack's linter.
    Lint,
    /// The build.
    Build,
    /// The tests.
    Test,
}

impl Stage {
    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Format => "format",
            Self::Rules => "rules",
            Self::Lint => "lint",
            Self::Build => "build",
            Self::Test => "test",
        }
    }
}

/// A failed stage, with what it reported.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Failure {
    /// The stage.
    pub stage: Stage,
    /// The problems, each with the file and line it names when the tool gave them.
    pub problems: Vec<Problem>,
}

/// How a check ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Checked {
    /// Every stage passed.
    Passed,
    /// A stage failed on the code.
    Failed(Failure),
    /// A tool could not be started, ran past its time, or had no recorded answer (`gen/tool`):
    /// the machine's failure, not the code's.
    Tool(Box<Diagnostic>),
    /// A person cancelled.
    Cancelled,
}

/// A command of a gate's tool layer that failed once and passed when run again (07 FS-GATE-23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Flake {
    /// The recipe's role.
    pub role: String,
    /// The stage it ran in.
    pub stage: String,
}

/// A check run as a gate's tool layer runs it.
#[derive(Debug, Clone, PartialEq)]
pub struct Retried {
    /// How it ended.
    pub checked: Checked,
    /// The commands that failed once and then passed.
    pub flakes: Vec<Flake>,
    /// The test stage's output, when the tests ran.
    pub test_output: Option<String>,
}

/// One model unit of the IR being checked.
#[derive(Debug, Clone)]
pub struct ModelUnit {
    /// Its ID.
    pub id: String,
    /// Its path under the target's root.
    pub path: String,
    /// Its header line, when the pack writes one.
    pub header: Option<String>,
    /// Its stub's body.
    pub stub: String,
    /// The IDs of its slice's elements (FS-GEN-10).
    pub elements: BTreeSet<String>,
}

/// The IR being checked.
#[derive(Debug, Clone)]
pub struct Subject {
    /// Its ID.
    pub id: String,
    /// Its version.
    pub version: String,
    /// Its kind's name.
    pub kind: String,
    /// Its model units.
    pub units: Vec<ModelUnit>,
    /// Its stored scenarios: each record by scenario and step (FS-SEM-40).
    pub scenarios: BTreeMap<String, Vec<Value>>,
}

/// What a check runs with.
pub struct Checker<'a> {
    /// The pack.
    pub pack: &'a Pack,
    /// The folders, rooted at the staging copy.
    pub roots: &'a Roots,
    /// The tools.
    pub tools: &'a dyn ToolRunner,
    /// The cancel signal.
    pub cancel: &'a Cancel,
    /// The settings recipes may read.
    pub settings: BTreeMap<String, String>,
}

impl std::fmt::Debug for Checker<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Checker")
            .field("target", &self.pack.manifest.target)
            .finish_non_exhaustive()
    }
}

fn failed(stage: Stage, problems: Vec<Problem>) -> Checked {
    Checked::Failed(Failure { stage, problems })
}

fn problem(message: impl Into<String>, file: Option<&str>) -> Problem {
    Problem {
        message: message.into(),
        file: file.map(str::to_owned),
        line: None,
    }
}

/// What a recipe's end means for the check: `None` when it passed.
enum Ran {
    Passed(String),
    Code(String),
    Stop(Checked),
}

impl Checker<'_> {
    fn target_dir(&self) -> std::path::PathBuf {
        self.roots
            .root
            .join("generated")
            .join(&self.pack.manifest.target)
    }

    fn run(&self, role: &str, inputs: Inputs, flakes: &mut Option<&mut Vec<Flake>>) -> Option<Ran> {
        let id = recipe::for_role(self.pack, role, None)?;
        let call = Call {
            pack: self.pack,
            roots: self.roots,
            environment: Environment::Debug,
            project: serde_json::json!({}),
            settings: self.settings.clone(),
            secrets: BTreeMap::new(),
            inputs,
        };
        let mut o = recipe::run(&call, id, self.tools, self.cancel);
        let code_failed = matches!(&o.ended, Ended::Failed(d) if d.rule.as_str() == "recipe/exit");
        if let Some(found) = flakes.as_deref_mut()
            && code_failed
        {
            // A gate's tool layer runs a failing command once more (07 FS-GATE-23); one that
            // could not start or has no recorded answer is not run again.
            o = recipe::run(&call, id, self.tools, self.cancel);
            if o.ended == Ended::Done {
                found.push(Flake {
                    role: role.to_owned(),
                    stage: role.to_owned(),
                });
            }
        }
        Some(match o.ended {
            Ended::Done => Ran::Passed(o.output),
            Ended::Cancelled => Ran::Stop(Checked::Cancelled),
            Ended::Failed(d) => match d.rule.as_str() {
                "recipe/exit" => Ran::Code(o.output),
                "recipe/start" | "recipe/timeout" | "tool/unrecorded" => {
                    let mut tool = Diagnostic::error(RuleId::new("gen/tool"))
                        .with("role", role)
                        .with("cause", d.rule.as_str());
                    for (k, v) in &d.params {
                        tool = tool.with(k, v);
                    }
                    Ran::Stop(Checked::Tool(Box::new(tool)))
                }
                _ => Ran::Stop(Checked::Tool(d)),
            },
        })
    }

    fn files(&self, subject: &Subject) -> Vec<String> {
        let dir = self.target_dir();
        subject
            .units
            .iter()
            .map(|u| dir.join(&u.path).to_string_lossy().into_owned())
            .collect()
    }

    fn problems_of(&self, stage: Stage, output: &str) -> Checked {
        let mut found = read::problems(&self.pack.manifest.read, output).unwrap_or_default();
        if found.is_empty() {
            found.push(problem(format!("the {} failed", stage.name()), None));
        }
        failed(stage, found)
    }

    fn tool_stage(
        &self,
        stage: Stage,
        role: &str,
        inputs: Inputs,
        flakes: &mut Option<&mut Vec<Flake>>,
    ) -> Option<Checked> {
        match self.run(role, inputs, flakes)? {
            Ran::Passed(_) => None,
            Ran::Code(output) => Some(self.problems_of(stage, &output)),
            Ran::Stop(c) => Some(c),
        }
    }

    fn subject_inputs(subject: &Subject) -> Inputs {
        Inputs {
            subject: Some(serde_json::json!({
                "id": subject.id,
                "kind": subject.kind,
                "version": subject.version,
            })),
            ..Inputs::default()
        }
    }

    /// Runs the check of `subject` (FS-GEN-28).
    #[must_use]
    pub fn check(&self, subject: &Subject) -> Checked {
        self.check_inner(subject, &mut None, &mut None)
    }

    /// Runs the check of `subject` as a gate's tool layer does (07 FS-GATE-23): a command that
    /// fails is run once more, and each that then passed is returned as a flake.
    #[must_use]
    pub fn check_retrying(&self, subject: &Subject) -> Retried {
        let mut flakes = Vec::new();
        let mut test_output = None;
        let checked = self.check_inner(subject, &mut Some(&mut flakes), &mut test_output);
        Retried {
            checked,
            flakes,
            test_output,
        }
    }

    fn check_inner(
        &self,
        subject: &Subject,
        flakes: &mut Option<&mut Vec<Flake>>,
        test_output: &mut Option<String>,
    ) -> Checked {
        let files = self.files(subject);
        if !files.is_empty() {
            let inputs = Inputs {
                files: Some(files.clone()),
                ..Inputs::default()
            };
            if let Some(c) = self.tool_stage(Stage::Format, "format", inputs, flakes) {
                return c;
            }
        }
        let problems = rules(self.pack, &self.target_dir(), subject);
        if !problems.is_empty() {
            return failed(Stage::Rules, problems);
        }
        if !files.is_empty() {
            let inputs = Inputs {
                files: Some(files),
                ..Inputs::default()
            };
            if let Some(c) = self.tool_stage(Stage::Lint, "lint", inputs, flakes) {
                return c;
            }
        }
        if let Some(c) =
            self.tool_stage(Stage::Build, "build", Self::subject_inputs(subject), flakes)
        {
            return c;
        }
        let output = match self.run("test", Self::subject_inputs(subject), flakes) {
            None => return Checked::Passed,
            Some(Ran::Stop(c)) => return c,
            Some(Ran::Passed(o) | Ran::Code(o)) => o,
        };
        let problems = test_problems(self.pack, subject, &output);
        *test_output = Some(output);
        if problems.is_empty() {
            Checked::Passed
        } else {
            failed(Stage::Test, problems)
        }
    }
}

/// The program rules on the model units of `subject` (FS-GEN-29), read from `dir`.
#[must_use]
pub fn rules(pack: &Pack, dir: &Path, subject: &Subject) -> Vec<Problem> {
    let read = &pack.manifest.read;
    let public = Regex::new(&read.public).ok();
    let mark = Regex::new(&read.mark).ok();
    let mut out = Vec::new();
    for u in &subject.units {
        let at = Some(u.path.as_str());
        let Ok(text) = std::fs::read_to_string(dir.join(&u.path)) else {
            out.push(problem("gen/rules/missing: the file is not there", at));
            continue;
        };
        let (first, body) = match &u.header {
            Some(_) => text.split_once('\n').unwrap_or((text.as_str(), "")),
            None => ("", text.as_str()),
        };
        if let Some(h) = &u.header
            && first != h
        {
            out.push(problem(
                "gen/rules/header: the header line is not the plan's",
                at,
            ));
        }
        if body.contains(&pack.manifest.stub_marker) {
            out.push(problem("gen/rules/stub-left: the stub marker remains", at));
        }
        if let Some(p) = &public {
            let declared = |t: &str| -> BTreeSet<(String, String)> {
                t.lines()
                    .filter_map(|l| p.captures(l))
                    .filter_map(|c| {
                        Some((
                            c.name("kind")?.as_str().to_owned(),
                            c.name("name")?.as_str().to_owned(),
                        ))
                    })
                    .collect()
            };
            let (want, got) = (declared(&u.stub), declared(body));
            for (kind, name) in got.difference(&want) {
                out.push(problem(
                    format!("gen/rules/declarations: {kind} {name} is not in the stub"),
                    at,
                ));
            }
            for (kind, name) in want.difference(&got) {
                out.push(problem(
                    format!("gen/rules/declarations: {kind} {name} of the stub is missing"),
                    at,
                ));
            }
        }
        if let Some(m) = &mark {
            let marks = |t: &str| -> BTreeSet<String> {
                t.lines()
                    .filter_map(|l| m.captures(l))
                    .filter_map(|c| Some(c.name("id")?.as_str().to_owned()))
                    .collect()
            };
            let got = marks(body);
            for id in got.iter().filter(|id| !u.elements.contains(*id)) {
                out.push(problem(
                    format!("gen/rules/marks: the mark {id} names no element of the slice"),
                    at,
                ));
            }
            for id in marks(&u.stub).difference(&got) {
                out.push(problem(
                    format!("gen/rules/marks: the element {id} has no mark"),
                    at,
                ));
            }
        }
    }
    out
}

/// The visible nodes of a stored view, by ID, mapped to whether they can be used: a node with no
/// `enabled` can be used; a node of a list's rows is named once, by its first row (FS-PACK-19).
fn visible(view: &Value, out: &mut BTreeMap<String, Value>) {
    let Some(nodes) = view.as_array() else {
        return;
    };
    for n in nodes {
        if let Some(id) = n.get("id").and_then(Value::as_str) {
            let enabled = n.get("enabled").cloned().unwrap_or(Value::Bool(true));
            out.entry(id.to_owned()).or_insert(enabled);
        }
        if let Some(children) = n.get("children") {
            visible(children, out);
        }
    }
}

/// What a stored record says a test observes (FS-PACK-19): `stack`, `screen`, `state`, `fields`
/// (the record's `viewState`), `derived`, `visible` and `calls`.
#[must_use]
pub fn expected(record: &Value) -> Value {
    let field = |k: &str| record.get(k).cloned().unwrap_or(Value::Null);
    let mut shown = BTreeMap::new();
    visible(&field("view"), &mut shown);
    serde_json::json!({
        "stack": field("stack"),
        "screen": field("screen"),
        "state": field("state"),
        "fields": record.get("viewState").cloned().unwrap_or_else(|| serde_json::json!({})),
        "derived": record.get("derived").cloned().unwrap_or_else(|| serde_json::json!({})),
        "visible": shown,
        "calls": record.get("calls").cloned().unwrap_or_else(|| serde_json::json!([])),
    })
}

/// The members of `observed` that differ from `want`, by name.
fn differences(want: &Value, observed: &Value) -> Vec<String> {
    let Some(w) = want.as_object() else {
        return Vec::new();
    };
    w.iter()
        .filter(|(k, v)| observed.get(k.as_str()) != Some(*v))
        .map(|(k, _)| k.clone())
        .collect()
}

/// The test stage's problems (FS-GEN-28): every stored scenario has a test that ran and passed,
/// and every step it observed is the stored record's.
#[must_use]
pub fn test_problems(pack: &Pack, subject: &Subject, output: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    let ran = read::tests(&pack.manifest.read, output).unwrap_or_default();
    for scenario in subject.scenarios.keys() {
        let Ok(name) = read::test_name(pack, scenario) else {
            continue;
        };
        match ran.get(&name) {
            None => out.push(problem(
                format!("the scenario {scenario} has no test that ran ({name})"),
                None,
            )),
            Some(false) => out.push(problem(format!("the test {name} failed"), None)),
            Some(true) => {}
        }
    }
    let mut seen: BTreeSet<(String, u64)> = BTreeSet::new();
    for line in read::printed(OBSERVED, output) {
        let v = &line.value;
        if v.get("suite").and_then(Value::as_str) != Some(subject.id.as_str()) {
            continue;
        }
        let (Some(scenario), Some(step)) = (
            v.get("scenario").and_then(Value::as_str),
            v.get("step").and_then(Value::as_u64),
        ) else {
            out.push(problem(
                format!(
                    "line {}: an observation without scenario and step",
                    line.line
                ),
                None,
            ));
            continue;
        };
        seen.insert((scenario.to_owned(), step));
        let record = subject.scenarios.get(scenario).and_then(|rs| {
            rs.iter()
                .find(|r| r.get("step").and_then(Value::as_u64) == Some(step))
        });
        let Some(record) = record else {
            out.push(problem(
                format!("the scenario {scenario} has no step {step} to observe"),
                None,
            ));
            continue;
        };
        let observed = v.get("observed").cloned().unwrap_or(Value::Null);
        let differ = differences(&expected(record), &observed);
        if !differ.is_empty() {
            out.push(problem(
                format!(
                    "the scenario {scenario}, step {step}: {} differ from the IR",
                    differ.join(", ")
                ),
                None,
            ));
        }
    }
    for (scenario, records) in &subject.scenarios {
        if ran.get(&read::test_name(pack, scenario).unwrap_or_default()) != Some(&true) {
            continue;
        }
        for r in records {
            if let Some(step) = r.get("step").and_then(Value::as_u64)
                && !seen.contains(&(scenario.clone(), step))
            {
                out.push(problem(
                    format!("the scenario {scenario}, step {step}: nothing was observed"),
                    None,
                ));
            }
        }
    }
    out
}

/// Whether a failure is one a repair cannot touch (FS-GEN-30): a format, lint or build failure
/// whose every problem names a file, none of them a model unit of the IR.
#[must_use]
pub fn outside_units(failure: &Failure, subject: &Subject) -> bool {
    if !matches!(failure.stage, Stage::Format | Stage::Lint | Stage::Build) {
        return false;
    }
    !failure.problems.is_empty()
        && failure.problems.iter().all(|p| {
            p.file.as_deref().is_some_and(|f| {
                !subject
                    .units
                    .iter()
                    .any(|u| f == u.path || f.ends_with(&format!("/{}", u.path)))
            })
        })
}
