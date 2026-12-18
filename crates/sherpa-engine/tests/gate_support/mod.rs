//! Helpers for the gate tests: a copy of Lend's brief fixture, model configurations, and runners
//! whose answers come from a script keyed by call label (FS-APP-43). Nothing here reaches a model.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sherpa_base::{FixedClock, Hash, SeededIds, Timestamp};
use sherpa_brief::check::Context;
use sherpa_brief::load;
use sherpa_brief::merge::{Delta, Entry, merge};
use sherpa_brief::model::{Answer as LinkAnswer, By, Link, LinkKind, Question};
use sherpa_brief::{Brief, EntryId, LinkId, Turn, TurnBody};
use sherpa_engine::gate::g1::G1;
use sherpa_model::{Answer, CallCache, ModelConfig, Providers, Recording, Request, RunLog, Runner};

pub const AUTHOR: &str = "Lend Developer <developer@lend.example>";
pub const FLOW: &str = "CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f";

/// The base configuration: three tiers on the subscription. The verifier runs on `low`, the
/// harmonise judge on `balanced`, the writer on `top` (11-models' defaults).
pub const BASE: &str = "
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

/// The fixture project's root.
pub fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sherpa-brief/tests/fixtures/lend")
}

/// The project's targets.
pub fn context() -> Context {
    Context {
        targets: Some(["android".to_owned(), "ios".to_owned()].into()),
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// A copy of Lend's `.sherpa/` in a temporary folder.
pub fn lend() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture().join(".sherpa"), &dir.path().join(".sherpa"));
    dir
}

/// A copy of the committed files of `from` (its `.sherpa/`), as a clone without machine files.
pub fn clone(from: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&from.join(".sherpa"), &dir.path().join(".sherpa"));
    dir
}

/// Every file under `dir`'s `.sherpa/`, with its bytes.
pub fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.join(".sherpa")];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            // The writer lock is a machine file every write takes (08 FS-FLOW-63).
            if path.ends_with(".sherpa/lock") {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.push((path.strip_prefix(dir).unwrap().to_path_buf(), bytes));
            }
        }
    }
    out.sort();
    out
}

pub fn yaml(text: &str) -> Value {
    let source = sherpa_text::read(text, "config.yaml");
    assert!(source.is_clean(), "{:?}", source.diagnostics);
    source.root.map_or(Value::Null, |n| n.to_json())
}

/// The base configuration with `extra` YAML appended.
pub fn config(extra: &str) -> ModelConfig {
    let text = format!("{BASE}{extra}");
    let (c, d) = ModelConfig::load(&yaml(&text), ".sherpa/config.yaml");
    c.unwrap_or_else(|| panic!("the configuration does not load: {d:?}"))
}

pub fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A rule of the script: a call whose label starts with `prefix` and ends with `suffix` gets
/// `output`.
#[derive(Clone, Debug)]
pub struct Rule {
    pub prefix: String,
    pub suffix: String,
    pub output: Value,
}

pub fn rule(prefix: &str, suffix: &str, output: Value) -> Rule {
    Rule {
        prefix: prefix.into(),
        suffix: suffix.into(),
        output,
    }
}

/// What each kind of check answers when no rule matches: nothing found.
fn nothing(label: &str) -> Value {
    if label.starts_with("g1.contradictions:") {
        json!({"contradictions": []})
    } else if label.starts_with("g1.trace:") {
        json!({"supported": true})
    } else {
        json!({"findings": []})
    }
}

/// The labels of the calls a scripted runner made.
pub type Calls = Arc<Mutex<Vec<String>>>;

/// A runner over `config` whose answers follow `rules` (first match), and otherwise report
/// nothing; its cache, run log and capture are in `machine`.
pub fn scripted(machine: &Path, config: ModelConfig, rules: Vec<Rule>) -> (Runner, Calls) {
    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&calls);
    let recording = Recording::parse("answers: []\n", "script.yaml")
        .unwrap()
        .with_stand_in(Box::new(move |request: &Request| {
            let label = request.label.as_str().to_owned();
            seen.lock().unwrap().push(label.clone());
            let output = rules
                .iter()
                .find(|r| label.starts_with(&r.prefix) && label.ends_with(&r.suffix))
                .map_or_else(|| nothing(&label), |r| r.output.clone());
            Some(Answer {
                output: Some(output),
                ..Answer::default()
            })
        }));
    (runner_with(machine, config, recording), calls)
}

/// A runner whose provider refuses every call (`model/unrecorded`).
pub fn refusing(machine: &Path) -> Runner {
    let recording = Recording::parse("answers: []\n", "none.yaml").unwrap();
    runner_with(machine, config(""), recording)
}

fn runner_with(machine: &Path, config: ModelConfig, recording: Recording) -> Runner {
    Runner::new(
        config,
        Providers::Every(Arc::new(recording)),
        CallCache::new(machine.join("cache/calls")),
        RunLog::open(
            machine.join("runs/R1.jsonl"),
            "R1",
            Box::new(FixedClock::new(at("2027-01-05T10:00:00Z"))),
        ),
    )
    .with_capture(Some(machine.join("capture.jsonl")))
}

/// The captured prompts, one JSON object per call.
pub fn captured(machine: &Path) -> Vec<Value> {
    std::fs::read_to_string(machine.join("capture.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// The ID source of a test, at `now`.
pub fn ids(now: &str) -> SeededIds<FixedClock> {
    SeededIds::new(FixedClock::new(at(now)), 7)
}

/// G1 over `root` with `runner`.
pub fn g1<'a>(
    root: &'a Path,
    runner: &'a Runner,
    ids: &'a SeededIds<FixedClock>,
    context: &'a Context,
) -> G1<'a> {
    G1 {
        root,
        runner,
        ids,
        context,
        keep: BTreeSet::new(),
    }
}

pub fn id(text: &str) -> EntryId {
    text.parse().unwrap()
}

pub fn link_id(n: u32) -> LinkId {
    LinkId::new("lend", n)
}

/// The brief of the project at `root`, with its links, when it loads clean.
pub fn load_clean(root: &Path) -> (Brief, Vec<Link>) {
    let loaded = load::load(root, "lend", &context());
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    (loaded.brief.unwrap(), loaded.links)
}

pub fn brief_bytes(root: &Path) -> Vec<u8> {
    std::fs::read(root.join(".sherpa/briefs/lend.brief.yaml")).unwrap()
}

pub fn the_link(root: &Path, n: u32) -> Link {
    let loaded = load::load(root, "lend", &context());
    loaded
        .links
        .into_iter()
        .find(|l| l.id == link_id(n))
        .unwrap()
}

/// The question turns `by` wrote in link `n`.
pub fn questions_by(root: &Path, n: u32, by: By) -> Vec<(u32, Question)> {
    the_link(root, n)
        .turns
        .into_iter()
        .filter(|t| t.by == by)
        .filter_map(|t| match t.body {
            TurnBody::Question(q) => Some((t.n, q)),
            _ => None,
        })
        .collect()
}

/// Appends the developer's answer to link `n`.
pub fn answer_in(root: &Path, n: u32, text: &str, chose: Option<&str>) -> u32 {
    let mut link = the_link(root, n);
    let turn = link.last() + 1;
    sherpa_brief::write::append_turn(
        root,
        &mut link,
        Turn {
            n: turn,
            by: By::Developer,
            body: TurnBody::Answer(LinkAnswer {
                text: text.into(),
                chose: chose.map(String::from),
                author: AUTHOR.into(),
                at: at(&format!("2027-01-05T11:{:02}:00Z", turn % 60)),
            }),
        },
    )
    .unwrap();
    turn
}

/// Rewrites the statement of `entry` in the brief file, keeping its turns.
pub fn restate(root: &Path, entry: &str, text: &str) {
    let (mut brief, _) = load_clean(root);
    let id = id(entry);
    for s in brief
        .results
        .iter_mut()
        .chain(brief.out_of_scope.iter_mut())
    {
        if s.id == id {
            s.statement = text.into();
        }
    }
    for m in brief
        .guardrails
        .iter_mut()
        .chain(brief.non_functional.iter_mut())
    {
        if m.id == id {
            m.statement = text.into();
        }
    }
    for a in &mut brief.architecture {
        if a.id == id {
            a.statement = text.into();
        }
    }
    sherpa_brief::write::write_brief(root, &brief).unwrap();
}

fn ask_turn(n: u32, about: &[&str], text: &str) -> Turn {
    Turn {
        n,
        by: By::IrWriter,
        body: TurnBody::Question(Question {
            text: text.into(),
            topic: None,
            about: about.iter().map(|a| (*a).to_owned()).collect(),
            affects: Vec::new(),
            options: Vec::new(),
            proposed: None,
            settled: BTreeMap::new(),
            flag: None,
        }),
    }
}

fn answer_turn(n: u32, text: &str) -> Turn {
    Turn {
        n,
        by: By::Developer,
        body: TurnBody::Answer(LinkAnswer {
            text: text.into(),
            chose: None,
            author: AUTHOR.into(),
            at: at(&format!("2027-01-05T10:{:02}:00Z", n % 60)),
        }),
    }
}

/// E01 after its clarify merge (FS-APP-41): writes `lend.3` and the merged brief (R-3 and G-4
/// changed, R-15 added) into `root`; gives the brief as readied, before the merge.
pub fn e01_after_clarify(root: &Path) -> Brief {
    let (brief, mut links) = load_clean(root);
    let clarify = Link {
        sherpa: sherpa_brief::model::Format::V1,
        record: sherpa_brief::model::LinkRecord::Marker,
        id: link_id(3),
        brief: "lend".into(),
        kind: LinkKind::Clarify,
        flow: FLOW.parse().unwrap(),
        from: 57,
        turns: vec![
            ask_turn(57, &["R-3"], "Is a loan due on its due date itself?"),
            answer_turn(58, "Yes: on the due date itself it's due."),
            ask_turn(59, &["R-3", "G-4"], "Can the due date be pushed later?"),
            answer_turn(
                60,
                "Yes, I can push it later on a lent or due loan, and it's lent again; still at most 365 days after the day I lent it.",
            ),
        ],
    };
    sherpa_brief::write::write_link(root, &clarify).unwrap();
    links.push(clarify);
    let mut r3 = brief.results[2].clone();
    r3.statement =
        "A loan is lent until its due date; on the due date itself the loan is due.".into();
    r3.turns = vec![5, 58];
    let mut g4 = brief.guardrails[3].clone();
    g4.turns = vec![27, 37, 60];
    let mut r15 = brief.results[2].clone();
    r15.statement = "The user can push the due date later on a lent or due loan, and the loan is then lent again.".into();
    r15.turns = vec![60];
    let delta = Delta {
        new: vec![Entry::Result(r15)],
        changed: vec![Entry::Result(r3), Entry::Guardrail(g4)],
        ..Delta::default()
    };
    let merged = merge(&brief, &links, &link_id(3), &delta, &context()).unwrap();
    sherpa_brief::write::write_brief(root, &merged).unwrap();
    load_clean(root);
    brief
}

/// Merges the answer at `turn` of link `n` into the brief by restating `entry` citing it.
pub fn merge_answer(root: &Path, n: u32, entry: &str, text: &str, turn: u32) {
    let (brief, links) = load_clean(root);
    let id = id(entry);
    let changed = if let Some(m) = brief
        .guardrails
        .iter()
        .chain(brief.non_functional.iter())
        .find(|m| m.id == id)
    {
        let mut m = m.clone();
        m.statement = text.into();
        m.turns.push(turn);
        if id.section == sherpa_brief::Section::Guardrails {
            Entry::Guardrail(m)
        } else {
            Entry::NonFunctional(m)
        }
    } else {
        let mut s = brief.results.iter().find(|s| s.id == id).cloned().unwrap();
        s.statement = text.into();
        s.turns.push(turn);
        Entry::Result(s)
    };
    let delta = Delta {
        changed: vec![changed],
        ..Delta::default()
    };
    let merged = merge(&brief, &links, &link_id(n), &delta, &context()).unwrap();
    sherpa_brief::write::write_brief(root, &merged).unwrap();
    load_clean(root);
}

/// The hash of the brief at `root`.
pub fn brief_hash(root: &Path) -> Hash {
    load_clean(root).0.hash().unwrap()
}

/// A contradiction answer naming `a` and `b` with quotes.
pub fn contradiction(a: &str, b: &str, qa: &str, qb: &str, why: &str) -> Value {
    json!({"contradictions": [{"a": a, "b": b, "quoteA": qa, "quoteB": qb, "why": why}]})
}

/// A trace answer: not supported, quoting `quote`.
pub fn untraced(quote: &str, why: &str) -> Value {
    json!({"supported": false, "quote": quote, "why": why})
}

/// Entries of the Lend brief by ID, for expected neighbour sets.
pub fn entry_ids(brief: &Brief) -> Vec<EntryId> {
    brief
        .entries()
        .iter()
        .map(sherpa_brief::model::EntryView::id)
        .collect()
}
