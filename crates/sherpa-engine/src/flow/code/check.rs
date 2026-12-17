//! The checks on the person's code (FS-FLOW-44) and the divergence groups (FS-FLOW-45).
//!
//! The step stages the draft as if frozen (or the frozen version, when the route has no draft)
//! in a copy of its own, writes the oracles the engine computes, renders the program units again,
//! keeps the person's bytes in the touched model units, and runs the target's check: format,
//! rules, lint, build, tests. It passes when the new scenarios hold on the person's code (C2),
//! the existing ones hold (C3), and nothing else failed. A scenario whose observations differ
//! from the draft's is a divergence: its first differing step is grouped by cause (screen and
//! state, action, first field that differs) and each group is one question. Any other failure is
//! a `failure` question (FS-FLOW-34).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, Hashed, RecordId, RecordKind};
use sherpa_ir::project::Snapshot;
use sherpa_pack::read::{self, OBSERVED};
use sherpa_pack::recipe::Roots;

use super::{chosen, feature, files_hash};
use crate::flow::stage::{self, Failure, copy_dir};
use crate::flow::{Choice, FlowRecord, NO_CODE, Question, Source, Subject};
use crate::generate::check::{Checked, Checker, Stage, expected};
use crate::generate::write::Written;
use crate::interview::{Env, InterviewError};

/// The answer that says the person's code holds: the intent grows (FS-FLOW-45).
pub const CODE: &str = "code";
/// The answer that says the confirmed intent holds: the person's code is regenerated.
pub const INTENT: &str = "intent";
/// The answer that says the difference holds on this platform only.
pub const PLATFORM: &str = "platform";

/// The placeholder green light the check's copy freezes under: no green light is drawn for a
/// check, and the copy never reaches the project.
const CHECK_LIGHT: &str = "GL-00000000-0000-4000-8000-000000000000";

/// One run of the checks (FS-FLOW-44).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "C2, C3 and the walks are each passed or not, as FS-FLOW-44 records them"
)]
pub struct CheckRun {
    /// The hash of what it read: the draft, the person's files and the groups closed.
    pub on: Hash,
    /// Whether it passed.
    pub passed: bool,
    /// Whether the new scenarios hold on the person's code.
    pub c2: bool,
    /// Whether the existing scenarios hold on it.
    pub c3: bool,
    /// Whether the walks hold on it.
    pub walks: bool,
    /// What failed, in words, when something other than a divergence failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
}

/// A divergence group (FS-FLOW-45).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// The cause: screen and state, action, first field that differs.
    pub key: String,
    /// The scenarios that first differ there.
    pub scenarios: Vec<String>,
    /// The question asked on it.
    pub question: RecordId,
    /// How it closed: `intent` or `platform`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    /// The round it was asked in.
    pub round: u32,
}

#[derive(Serialize)]
struct KeyInput<'a> {
    ir: Option<Hash>,
    files: Hash,
    closed: BTreeSet<&'a str>,
    answered: usize,
    round: u32,
}

impl Hashed for KeyInput<'_> {
    const PURPOSE: &'static str = "code-flow-check/1";
}

/// What a check reads (FS-FLOW-44): the feature's working data, the person's files, the groups
/// closed, the failures answered and the round. The check runs again when it changes.
///
/// # Errors
///
/// [`InterviewError`] when the project does not read.
pub fn key(root: &Path, record: &FlowRecord) -> Result<Hash, InterviewError> {
    let Some(c) = &record.code else {
        return Ok(Hash::of_bytes(b""));
    };
    let snapshot = Snapshot::read(root)?;
    let ir = feature(record)
        .and_then(|ir| snapshot.working.get(&ir).map(|e| e.data.clone()))
        .map(|d| sherpa_ir::hash::data_hash(&d))
        .transpose()?;
    let closed = c
        .groups
        .iter()
        .filter(|g| g.closed.is_some())
        .map(|g| g.key.as_str())
        .collect();
    let answered = record
        .questions
        .iter()
        .filter(|q| q.by == Source::Failure && q.answer.is_some())
        .count();
    Ok(sherpa_base::hash_of(&KeyInput {
        ir,
        files: files_hash(c)?,
        closed,
        answered,
        round: record.intents.last().map_or(0, |i| i.round),
    })?)
}

/// Whether the last check asks for a grown intent: it did not pass.
#[must_use]
pub const fn needs_intent(_record: &FlowRecord, run: &CheckRun) -> bool {
    !run.passed
}

/// The copy the check runs in.
#[must_use]
pub fn check_dir(flow: &RecordId) -> String {
    format!("{}.check", copy_dir(flow))
}

/// One scenario's first differing step.
struct Diverged {
    scenario: String,
    key: String,
    screen: String,
    action: String,
    field: String,
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// The first differing step of each scenario the output observed, from the stored records.
fn divergences(subject: &crate::generate::check::Subject, output: &str) -> Vec<Diverged> {
    let mut first: BTreeMap<String, (u64, Diverged)> = BTreeMap::new();
    for line in read::printed(OBSERVED, output) {
        let v = &line.value;
        if v.get("suite").and_then(Value::as_str) != Some(subject.id.as_str()) {
            continue;
        }
        let (Some(scenario), Some(step)) = (
            v.get("scenario").and_then(Value::as_str),
            v.get("step").and_then(Value::as_u64),
        ) else {
            continue;
        };
        let Some(record) = subject.scenarios.get(scenario).and_then(|rs| {
            rs.iter()
                .find(|r| r.get("step").and_then(Value::as_u64) == Some(step))
        }) else {
            continue;
        };
        let want = expected(record);
        let observed = v.get("observed").cloned().unwrap_or(Value::Null);
        let Some(field) = want.as_object().and_then(|w| {
            w.iter()
                .find(|(k, x)| observed.get(k.as_str()) != Some(*x))
                .map(|(k, _)| k.clone())
        }) else {
            continue;
        };
        if first.get(scenario).is_some_and(|(s, _)| *s <= step) {
            continue;
        }
        let screen = text_of(record.get("screen"));
        let state = text_of(record.get("state"));
        let action = record.get("action").map_or_else(String::new, action_name);
        first.insert(
            scenario.to_owned(),
            (
                step,
                Diverged {
                    scenario: scenario.to_owned(),
                    key: format!("{screen}|{state}|{action}|{field}"),
                    screen,
                    action,
                    field,
                },
            ),
        );
    }
    first.into_values().map(|(_, d)| d).collect()
}

/// The name of a recorded action, without its data: the event sent, or the kind of step.
fn action_name(a: &Value) -> String {
    let Some(o) = a.as_object() else {
        return text_of(Some(a));
    };
    o.iter().next().map_or_else(String::new, |(kind, inner)| {
        ["event", "name", "action", "operation"]
            .iter()
            .find_map(|k| inner.get(*k).and_then(Value::as_str))
            .map_or_else(|| kind.clone(), str::to_owned)
    })
}

fn field_words(field: &str) -> &'static str {
    match field {
        "stack" | "screen" => "which screen comes next",
        "state" => "what state the screen is in",
        "fields" => "what the fields hold",
        "derived" => "what the screen works out",
        "visible" => "what a person can see and use",
        "calls" => "what the app asks of the outside",
        _ => "what a person sees",
    }
}

/// The step `check` (FS-FLOW-44).
///
/// # Errors
///
/// `flow/no-code` (exit 2) with no code configuration; a cancellation (exit 4); a tool that could
/// not run; a record that does not read.
#[expect(
    clippy::too_many_lines,
    reason = "the copy, the freeze, the render, the check and what it found, in order"
)]
pub fn run(env: &Env<'_>, id: &RecordId) -> Result<(), InterviewError> {
    let code = env
        .code
        .ok_or_else(|| InterviewError::Usage(Box::new(Diagnostic::error(NO_CODE))))?;
    let record = env.record(id)?;
    let Some(c) = record.code.clone() else {
        return Ok(());
    };
    let Some(ir) = feature(&record) else {
        return Ok(());
    };
    let Some(pack) = code.packs.get(&c.target) else {
        return Ok(());
    };
    let on = key(env.root, &record)?;
    let copy = env.root.join(check_dir(id));
    stage::copy_tree(env.root, &copy)?;
    // The draft as if frozen, in the copy only.
    let snapshot = Snapshot::read(&copy)?;
    // With no draft the check reads the frozen version: it says whether the change is neutral
    // and asks nothing (FS-FLOW-46).
    let draft = snapshot
        .working
        .get(&ir)
        .is_some_and(|e| e.ir.header().status == sherpa_ir::model::Status::Draft);
    if let Some(entry) = snapshot.working.get(&ir)
        && draft
    {
        let shown = sherpa_ir::hash::content_hash(&entry.data)?;
        let ctx = stage::freeze_context(env, &record, &copy);
        sherpa_ir::lifecycle::freeze(
            &copy,
            &snapshot,
            &ctx,
            &ir,
            CHECK_LIGHT,
            &env.clock.now().to_string(),
            &shown,
        )?;
    }
    stage::write_oracles(&copy, std::slice::from_ref(&ir))?;
    env.fail("check.frozen")?;
    let snapshot = Snapshot::read(&copy)?;
    let mut settings = code.plan.clone();
    settings.declared.extend(c.files.keys().cloned());
    let plan = crate::generate::plan::plan(&copy, &snapshot, &c.target, pack, &settings);
    // Program units rendered again; every model unit keeps the bytes on disk, the touched ones
    // the person's.
    let tree = crate::generate::plan::target_root(&copy, &c.target);
    let mut bodies = BTreeMap::new();
    for p in &plan.units {
        if p.unit.decl.writer != sherpa_pack::model::Writer::Model {
            continue;
        }
        let header = crate::generate::plan::has_header(pack, &p.unit);
        let text = std::fs::read(tree.join(&p.unit.path))
            .ok()
            .and_then(|b| String::from_utf8(crate::generate::plan::body(&b, header).to_vec()).ok())
            .unwrap_or_else(|| p.stub.clone().unwrap_or_default());
        bodies.insert(
            p.unit.path.clone(),
            Written {
                body: text,
                provenance: crate::generate::implement::engine_provenance(),
            },
        );
    }
    if let Err(e) = crate::generate::write::commit(&copy, &plan, pack, &bodies) {
        return Err(InterviewError::Record(Box::new(
            Diagnostic::error(sherpa_base::RuleId::new("check/render"))
                .with("reason", e.to_string()),
        )));
    }
    // The header line names the key, not what the code does: the person's files take the plan's
    // header, their bodies kept.
    for p in plan
        .units
        .iter()
        .filter(|p| c.files.contains_key(&p.unit.path))
    {
        if !crate::generate::plan::has_header(pack, &p.unit) {
            continue;
        }
        let file = tree.join(&p.unit.path);
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        if let Ok(line) = crate::generate::plan::header_line(pack, &p.unit, &p.key) {
            let mut out = format!("{line}\n").into_bytes();
            out.extend_from_slice(crate::generate::plan::body(&bytes, true));
            std::fs::write(&file, out)?;
        }
    }
    let version = snapshot
        .working
        .get(&ir)
        .map_or_else(String::new, |e| e.ir.header().version.to_string());
    let units: Vec<&crate::generate::plan::Planned> = plan
        .units
        .iter()
        .filter(|p| p.unit.ir.as_ref().is_some_and(|(i, _)| *i == ir))
        .collect();
    let subject =
        crate::generate::run::check_subject(&copy, &snapshot, pack, &ir, &version, &units);
    let roots = Roots::of(&copy, &c.target);
    let checker = Checker {
        pack,
        roots: &roots,
        tools: code.tools,
        cancel: code.cancel,
        settings: code
            .recipe_settings
            .get(&c.target)
            .cloned()
            .unwrap_or_default(),
    };
    let retried = checker.check_retrying(&subject);
    let new: BTreeSet<String> = record
        .intents
        .iter()
        .flat_map(|i| i.scenarios.iter().cloned())
        .collect();
    let round = record.intents.last().map_or(0, |i| i.round);
    let mut run = CheckRun {
        on,
        passed: true,
        c2: true,
        c3: true,
        walks: true,
        failure: None,
    };
    let mut asked: Vec<(Group, Question)> = Vec::new();
    match retried.checked {
        Checked::Cancelled => return Err(InterviewError::Cancelled),
        Checked::Tool(d) => return Err(InterviewError::Record(d)),
        Checked::Passed => {}
        Checked::Failed(f) => {
            let found = retried
                .test_output
                .as_deref()
                .filter(|_| f.stage == Stage::Test)
                .map_or_else(Vec::new, |o| divergences(&subject, o));
            if !draft {
                run.passed = false;
                run.c3 = false;
                run.failure = None;
            } else if found.is_empty() {
                run.passed = false;
                run.c2 = f.stage != Stage::Test;
                run.c3 = f.stage != Stage::Test;
                run.walks = f.stage != Stage::Test;
                run.failure = Some(format!(
                    "The checks on your code failed at the {} step.",
                    f.stage.name()
                ));
            } else {
                let mut groups: BTreeMap<String, Vec<&Diverged>> = BTreeMap::new();
                for d in &found {
                    if new.contains(&d.scenario) {
                        run.c2 = false;
                    } else {
                        run.c3 = false;
                    }
                    groups.entry(d.key.clone()).or_default().push(d);
                }
                for (k, ds) in groups {
                    if c.groups.iter().any(|g| g.key == k && g.closed.is_some()) {
                        continue;
                    }
                    run.passed = false;
                    let open = c.groups.iter().any(|g| {
                        g.key == k
                            && record
                                .questions
                                .iter()
                                .any(|q| q.id == g.question && q.answer.is_none())
                    });
                    if open {
                        continue;
                    }
                    let Some(first) = ds.first() else {
                        continue;
                    };
                    let screen = if first.screen.is_empty() {
                        "this screen".to_owned()
                    } else {
                        format!("the {} screen", first.screen)
                    };
                    let after = if first.action.is_empty() {
                        String::new()
                    } else {
                        format!(", after {}", first.action)
                    };
                    let question = format!(
                        "On {screen}{after}, your code changes {} one way; by the confirmed intent it should change it another way. Which holds?",
                        field_words(&first.field)
                    );
                    let qid = RecordId::draw(RecordKind::Question, env.ids);
                    asked.push((
                        Group {
                            key: k.clone(),
                            scenarios: ds.iter().map(|d| d.scenario.clone()).collect(),
                            question: qid,
                            closed: None,
                            round,
                        },
                        Question {
                            id: qid,
                            by: Source::Divergence,
                            subject: Subject::Ir(ir.clone()),
                            step: format!("divergence:{round}"),
                            limit: String::new(),
                            bound: 0,
                            question,
                            options: vec![
                                Choice {
                                    text: CODE.to_owned(),
                                    consequence: Some(
                                        "Your code holds: the intent grows, in a new round."
                                            .to_owned(),
                                    ),
                                },
                                Choice {
                                    text: INTENT.to_owned(),
                                    consequence: Some(
                                        "The intent holds: your code is wrong there and is written again."
                                            .to_owned(),
                                    ),
                                },
                                Choice {
                                    text: PLATFORM.to_owned(),
                                    consequence: Some(
                                        "Only on this platform: the specification says so, and your file is kept as yours."
                                            .to_owned(),
                                    ),
                                },
                            ],
                            proposed: Some(INTENT.to_owned()),
                            about: ds.iter().map(|d| d.scenario.clone()).collect(),
                            attempt: None,
                            answer: None,
                            asked: Some(env.clock.now()),
                        },
                    ));
                }
            }
        }
    }
    env.fail("check.ran")?;
    let mut record = env.record(id)?;
    let attempt = record.attempt_number();
    for (g, mut q) in asked {
        q.attempt = Some(attempt);
        record.questions.push(q);
        if let Some(c) = record.code.as_mut() {
            c.groups.push(g);
        }
    }
    let failure = run.failure.clone();
    if let Some(c) = record.code.as_mut() {
        c.checks.push(run);
    }
    crate::flow::write(env.root, &record)?;
    if let Some(what) = failure {
        stage::ask_failure(
            env,
            id,
            &Failure {
                what,
                about: vec![format!("{ir}@{}", c.target)],
                proposed: "spec",
            },
            false,
        )?;
    }
    Ok(())
}

/// The divergence groups answered `platform` (FS-FLOW-45, FS-FLOW-50).
#[must_use]
pub fn platform_kept(record: &FlowRecord) -> bool {
    record.code.as_ref().is_some_and(|c| {
        c.groups.iter().any(|g| {
            record
                .questions
                .iter()
                .find(|q| q.id == g.question)
                .and_then(chosen)
                .as_deref()
                == Some(PLATFORM)
        })
    })
}

/// Closes the group a divergence answer names, when the answer closes it (`intent` or
/// `platform`).
pub(crate) fn close_group(record: &mut FlowRecord, q: &Question, chose: &str) {
    if q.by != Source::Divergence || !(chose == INTENT || chose == PLATFORM) {
        return;
    }
    if let Some(c) = record.code.as_mut() {
        for g in &mut c.groups {
            if g.question == q.id {
                g.closed = Some(chose.to_owned());
            }
        }
    }
}
