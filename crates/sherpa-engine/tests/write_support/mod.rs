//! Helpers for the IR writing tests (06): E01 continued from its architectural ready through the
//! pre-flight clarification, the merge, harmonise and the writing of Lend's eight files, with the
//! authored answers of FS-APP-43…45 keyed by call label and the developer's keyed answers of
//! FS-APP-32. Nothing here reaches a model.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sherpa_brief::Brief;
use sherpa_engine::flow;
use sherpa_engine::interview::{InterviewError, Next, Settings, Status, acts, next};
use sherpa_model::Request;
use sherpa_testkit::authored::Authored;
use sherpa_testkit::developer::Script;

use crate::interview_support::{
    AUTHOR, Answerer, World, confirmed, copy_dir, e01_answers, run, yaml,
};

/// The IR files of Lend, in kind order.
pub const FILES: [(&str, &str); 8] = [
    ("domain", "lend.domain"),
    ("port", "lend.clock"),
    ("port", "lend.contacts"),
    ("port", "lend.loan-store"),
    ("port", "lend.reminders"),
    ("feature", "lend.friends"),
    ("feature", "lend.loans"),
    ("composition", "lend.app"),
];

/// Lend's IR fixture.
pub fn ir_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sherpa-ir/tests/fixtures/lend")
}

/// The fixture's data of IR file `id`.
pub fn fixture_data(id: &str) -> Value {
    let text = std::fs::read_to_string(ir_fixture().join(format!(".sherpa/ir/{id}.yaml"))).unwrap();
    yaml(&text)
}

/// What `LoanDetail`'s saving state says before E01's judge question: the reference Lend holds the
/// reviser's answer to it (FS-APP-32), so the writer's authored answer is the text before.
pub const SAVING_BEFORE_JUDGE: &str = "The change is being stored.";

/// The fixture's data of `id` as the writer wrote it, before E01's judge exchange.
pub fn written_data(id: &str) -> Value {
    let mut data = fixture_data(id);
    if id == "lend.loans" {
        let saving = data["screens"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|s| s["id"] == "LoanDetail")
            .unwrap()["machine"]["states"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|s| s["id"] == "saving")
            .unwrap();
        saving["description"] = SAVING_BEFORE_JUDGE.into();
    }
    data
}

/// The data a writer returns for file `id`: the fixture's as written, without what the engine
/// sets.
pub fn writer_data(id: &str) -> Value {
    let mut data = written_data(id);
    let o = data.as_object_mut().unwrap();
    for k in ["sherpa", "kind", "status", "frozen", "scenarios", "version"] {
        o.remove(k);
    }
    if let Some(reqs) = o.get_mut("requires").and_then(Value::as_array_mut) {
        for r in reqs {
            r.as_object_mut().unwrap().remove("pinned");
        }
    }
    if let Some(assets) = o.get_mut("assets").and_then(Value::as_array_mut) {
        for a in assets {
            a.as_object_mut().unwrap().remove("hash");
        }
    }
    data
}

/// The texts of every key of the fixture's catalogue at `path`.
pub fn texts(path: &str) -> Value {
    let text = std::fs::read_to_string(ir_fixture().join(path)).unwrap();
    let rows = sherpa_ir::catalogue::rows(&text);
    let header = rows[0].clone();
    let mut out = serde_json::Map::new();
    for r in rows.iter().skip(1) {
        let mut t = serde_json::Map::new();
        for (i, lang) in header.iter().enumerate().skip(1) {
            t.insert(lang.clone(), json!(r[i]));
        }
        out.insert(r[0].clone(), Value::Object(t));
    }
    Value::Object(out)
}

/// A writer's file: its data and, for a feature, the texts of its catalogue.
pub fn writer_file(id: &str) -> Value {
    let data = writer_data(id);
    let catalogue = data["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["format"] == "strings")
        .map(|a| a["path"].as_str().unwrap().to_owned());
    match catalogue {
        Some(p) => json!({"data": data, "texts": texts(&p)}),
        None => json!({"data": data}),
    }
}

/// The writer's answer for `kind`: every fixture file of the kind.
pub fn writer_answer(kind: &str) -> Value {
    let files: Vec<Value> = FILES
        .iter()
        .filter(|(k, _)| *k == kind)
        .map(|(_, id)| writer_file(id))
        .collect();
    json!({"files": files})
}

/// The pre-flight's R-3 ask (FS-APP-32, FS-WRITE-03).
pub fn r3_ask() -> Value {
    json!({
        "about": ["R-3"],
        "affects": ["domain", "feature", "LoanLifecycle"],
        "question": "On the due date itself, is a loan already due, or still lent?",
        "options": [
            {"text": "Due on the date", "consequence": "A loan due today shows as due."},
            {"text": "Due the day after", "consequence": "A loan due today still shows as lent."}
        ],
        "why": "The lifecycle's move from lent to due and the badge depend on it."
    })
}

/// The pre-flight's R-2 and R-5 ask.
pub fn extend_ask() -> Value {
    json!({
        "about": ["R-2", "R-5"],
        "affects": ["domain", "LoanLifecycle"],
        "question": "Can the due date of a loan change after it is lent?",
        "options": [
            {"text": "Yes, it can be pushed later", "consequence": "The lifecycle gets a move back to lent."},
            {"text": "No, it never changes", "consequence": "The due date is fixed when lending."}
        ],
        "why": "The brief says when a loan is lent and due, not whether the date may move."
    })
}

const R15: &str = "The user can push the due date later";
const G4: &str = "at most 365 days after it";

/// The harmonise judge's finding on R-15 and G-4 (FS-APP-26).
pub fn underspecified() -> Value {
    json!({"findings": [{
        "entry": "R-15",
        "against": "G-4",
        "kind": "underspecified",
        "quoteA": R15,
        "quoteB": G4,
        "why": "Pushing the date later does not say whether the year limit holds for the new date."
    }]})
}

/// The statements of the clarification (FS-APP-41).
pub const R3_TEXT: &str =
    "A loan is lent until its due date; on the due date itself the loan is due.";
pub const R15_TEXT: &str =
    "The user can push the due date later on a lent or due loan, and the loan is then lent again.";
pub const G4_TEXT: &str =
    "The due date, also a new one, is not before the lent date and at most 365 days after it.";

/// E01's authored answers through the writing of the IR: the interview's, the delta writer's of
/// the clarify link, the writer's per kind and the scenario writer's per file, all read from the
/// fixtures.
pub fn e01_ir_answers() -> Authored {
    let mut a = e01_answers();
    a.insert(
        "brief.merge:lend.3:60:1",
        json!({"results": [
            {"id": "R-3", "statement": R3_TEXT, "turns": [5, 59]},
            {"id": "new", "statement": R15_TEXT, "turns": [60]}
        ]}),
    );
    a.insert(
        "brief.merge:lend.3:62:1",
        json!({"guardrails": [{
            "id": "G-4",
            "statement": G4_TEXT,
            "criterion": {"metric": "due date minus lent date", "operator": "<=", "value": 365, "unit": "days"},
            "turns": [27, 37, 62]
        }]}),
    );
    for kind in ["domain", "port", "feature", "composition"] {
        a.insert(format!("ir.write:lend:*:{kind}:1"), writer_answer(kind));
    }
    for (kind, id) in FILES {
        if matches!(kind, "feature" | "composition") {
            a.insert(
                format!("scenario.write:{id}:*"),
                json!({"scenarios": fixture_data(id)["scenarios"]}),
            );
        }
    }
    a
}

/// The text of a request's messages.
pub fn request_text(request: &Request) -> String {
    serde_json::to_string(&request.prompt.messages).unwrap_or_default()
}

/// The scripted provider of E01's IR phase: the pre-flight asks two questions on the confirmed
/// brief and repeats the R-3 one once R-15 exists; the harmonise judge finds R-15 against G-4
/// until G-4 is restated; everything else from `authored`.
pub fn answerer(authored: Authored) -> Answerer {
    Box::new(move |request: &Request| {
        let label = request.label.as_str();
        let text = request_text(request);
        if label.starts_with("ir.write.clarify:lend:") && authored.get(label).is_none() {
            return Some(if text.contains("R-15") {
                json!({"ask": [r3_ask()]})
            } else {
                json!({"ask": [r3_ask(), extend_ask()]})
            });
        }
        if label.starts_with("g1.harmonise:lend:") {
            return Some(if text.contains("also a new one") {
                json!({"findings": []})
            } else {
                underspecified()
            });
        }
        authored.get(label).cloned()
    })
}

/// A world for E01's IR phase: the person's motion tokens in place, `authored` over E01's.
pub fn ir_world_with(extra: Authored, settings: Settings) -> World {
    let mut a = e01_ir_answers();
    a.extend(extra);
    let world = World::with_answerer(answerer(a), "", settings);
    copy_dir(&ir_fixture().join("tokens"), &world.root().join("tokens"));
    world
}

/// A world for E01's IR phase.
pub fn ir_world() -> World {
    ir_world_with(Authored::new(), Settings::default())
}

/// Whether the IR phase reached Verify.
pub fn at_verify(st: &Status) -> bool {
    matches!(st.next, Some(Next::Verify { .. }))
}

/// One step of the IR phase: `flow next` when a step is due, otherwise the developer's keyed
/// answer. Returns `false` at Verify, or when the flow waits on a question to a person.
pub fn ir_step(world: &World, script: &Script) -> Result<bool, InterviewError> {
    let st = world.status();
    if at_verify(&st) {
        return Ok(false);
    }
    let id = world.flow();
    let env = world.env();
    if st.next.is_some() {
        next(&env, &id)?;
        return Ok(true);
    }
    let Some(w) = st.waiting else {
        panic!("neither a step nor a wait: {st:?}");
    };
    if w.flow_question.is_some() || w.reviser_question.is_some() {
        return Ok(false);
    }
    let link = world.link(w.link.clone().unwrap().n);
    world.clock.turn(link.last() + 1);
    let q = w.question.unwrap();
    let text = script.keyed_answer(&link, q).unwrap();
    acts::answer(&env, &id, &text, AUTHOR)?;
    Ok(true)
}

/// Runs E01 to its brief confirmation, then the IR phase until `stop` holds or it ends.
pub fn run_ir(world: &World, stop: impl Fn(&Status) -> bool) {
    if flow::all(world.root()).is_empty()
        || world.status().phase == sherpa_engine::interview::status::Phase::Interview
    {
        run(world, "e01", confirmed);
    }
    let script = Script::lend().unwrap();
    for _ in 0..1000 {
        if stop(&world.status()) {
            return;
        }
        match ir_step(world, &script) {
            Ok(true) | Err(InterviewError::Killed(_)) => {}
            Ok(false) => return,
            Err(e) => panic!("{e:?}"),
        }
    }
    panic!(
        "the IR phase did not end: {:?}, stopped at {:?}",
        world.status(),
        world
            .kill
            .stopped()
            .iter()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
    );
}

/// The flow record of the world.
pub fn record(world: &World) -> flow::FlowRecord {
    flow::read(world.root(), &world.flow()).unwrap()
}

/// The brief the flow readied: the fixture's.
pub fn readied() -> Brief {
    let text = std::fs::read_to_string(
        crate::interview_support::fixture().join(".sherpa/briefs/lend.brief.yaml"),
    )
    .unwrap();
    serde_json::from_value(yaml(&text)).unwrap()
}

/// The labels of the calls made, in order, that start with `prefix`.
pub fn calls_to(world: &World, prefix: &str) -> Vec<String> {
    world
        .calls()
        .into_iter()
        .filter(|l| l.starts_with(prefix))
        .collect()
}

/// The run log's lines.
pub fn run_log(world: &World) -> Vec<Value> {
    std::fs::read_to_string(world.machine.path().join("runs/R1.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Every file under `dir` relative to it, with its bytes, for the folders given.
pub fn files_under(dir: &Path, folders: &[&str]) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for f in folders {
        let mut stack = vec![dir.join(f)];
        while let Some(d) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in entries {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    out.insert(
                        p.strip_prefix(dir).unwrap().to_string_lossy().into_owned(),
                        std::fs::read(&p).unwrap(),
                    );
                }
            }
        }
    }
    out
}

/// A project and machine folder kept at a stage of E01, cloned by each test that starts there.
pub struct Stage {
    pub root: tempfile::TempDir,
    pub machine: tempfile::TempDir,
}

/// Runs E01's IR phase in a new world until `stop`, and keeps its folders.
pub fn stage(stop: fn(&Status) -> bool) -> Stage {
    let world = ir_world();
    run_ir(&world, stop);
    Stage {
        root: world.root,
        machine: world.machine,
    }
}

/// A new world on a copy of `stage`: its project, and its call cache (the run log starts anew).
pub fn from_stage(stage: &Stage, extra: Authored, settings: Settings) -> World {
    let mut a = e01_ir_answers();
    a.extend(extra);
    from_stage_with(stage, answerer(a), settings)
}

/// As [`from_stage`], with a provider of its own.
pub fn from_stage_with(stage: &Stage, answer: Answerer, settings: Settings) -> World {
    let world = World::with_answerer(answer, "", settings);
    copy_dir(stage.root.path(), world.root());
    let cache = stage.machine.path().join("cache");
    if cache.exists() {
        copy_dir(&cache, &world.machine.path().join("cache"));
    }
    world
}

/// Whether the next step is the writer's turn of the domain.
pub fn at_domain(st: &Status) -> bool {
    st.next
        == Some(Next::Write {
            kind: sherpa_ir::Kind::Domain,
        })
}

/// Whether the flow waits on the clarify link's questions.
pub fn at_clarify(st: &Status) -> bool {
    st.waiting.as_ref().is_some_and(|w| !w.questions.is_empty())
}
