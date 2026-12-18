//! E01's IR phase (06 FS-WRITE-01…13, FS-WRITE-19, FS-WRITE-31…35; 05 FS-BRIEF-01, -28, -41;
//! 16 FS-APP-25, FS-APP-41): the pre-flight clarification, the merge, harmonise, the carried
//! confirmation and the writing of Lend's eight files from authored answers.

#![expect(clippy::unwrap_used, reason = "integration tests fail by panicking")]

mod interview_support;
mod write_support;

use std::sync::OnceLock;

use serde_json::Value;
use sherpa_brief::diff::{Frozen, State, diff};
use sherpa_brief::model::{By, LinkKind, TurnBody};
use sherpa_brief::{EntryId, LinkId};
use sherpa_engine::flow;
use sherpa_engine::interview::status::Phase;
use sherpa_engine::interview::{Next, Ran, Settings, next};
use sherpa_engine::write::{self, trace};
use sherpa_ir::Kind;
use sherpa_ir::ops::By as OpBy;
use sherpa_ir::project::Snapshot;
use sherpa_testkit::authored::Authored;
use sherpa_testkit::developer::Script;

use interview_support::{at_packet, captured, run};
use write_support::{
    FILES, Stage, at_clarify, at_domain, at_verify, calls_to, files_under, from_stage,
    from_stage_with, ir_fixture, readied, record, run_ir, run_log, stage,
};

fn id(s: &str) -> EntryId {
    s.parse().unwrap()
}

fn at_preflight(st: &sherpa_engine::interview::Status) -> bool {
    st.next == Some(Next::Clarify)
}

static CONFIRMED: OnceLock<Stage> = OnceLock::new();
static CLARIFY: OnceLock<Stage> = OnceLock::new();
static DOMAIN: OnceLock<Stage> = OnceLock::new();
static VERIFY: OnceLock<Stage> = OnceLock::new();

fn confirmed() -> &'static Stage {
    CONFIRMED.get_or_init(|| stage(at_preflight))
}
fn clarify() -> &'static Stage {
    CLARIFY.get_or_init(|| stage(at_clarify))
}
fn domain() -> &'static Stage {
    DOMAIN.get_or_init(|| stage(at_domain))
}
fn verify() -> &'static Stage {
    VERIFY.get_or_init(|| stage(at_verify))
}

fn world_at(s: &Stage) -> interview_support::World {
    from_stage(s, Authored::new(), Settings::default())
}

// spec: FS-WRITE-12, FS-WRITE-13, FS-WRITE-19, FS-APP-12
#[test]
fn e01_writing_reproduces_lend() {
    let root = verify().root.path();
    for (_, ir) in FILES {
        let got = std::fs::read_to_string(root.join(format!(".sherpa/ir/{ir}.yaml"))).unwrap();
        if ir == "lend.loans" {
            // The reference holds the judge exchange of G2, which comes after writing (FS-APP-32).
            assert_eq!(
                interview_support::yaml(&got),
                write_support::written_data(ir),
                "{ir}"
            );
            continue;
        }
        let want =
            std::fs::read_to_string(ir_fixture().join(format!(".sherpa/ir/{ir}.yaml"))).unwrap();
        assert_eq!(got, want, "{ir}");
    }
    for csv in ["strings/loans.csv", "strings/friends.csv"] {
        assert_eq!(
            std::fs::read(root.join(csv)).unwrap(),
            std::fs::read(ir_fixture().join(csv)).unwrap(),
            "{csv}"
        );
    }
}

// spec: FS-WRITE-03
#[test]
fn fs_write_03_e01_preflight_asks_two() {
    let world = world_at(confirmed());
    let (ran, _) = next(&world.env(), &world.flow()).unwrap();
    assert_eq!(ran, Ran::Step(Next::Clarify));
    let hash = world.brief().hash().unwrap();
    assert_eq!(
        calls_to(&world, "ir.write"),
        [format!("ir.write.clarify:lend:{}", hash.short(8))]
    );
    let link = world.link(3);
    assert_eq!(link.kind, LinkKind::Clarify);
    let abouts: Vec<Vec<String>> = link
        .turns
        .iter()
        .filter_map(|t| t.as_question().map(|q| q.about.clone()))
        .collect();
    assert_eq!(
        abouts,
        [vec!["R-3".to_owned()], vec!["R-2".into(), "R-5".into()]]
    );
    assert!(link.turns.iter().all(|t| t.by == By::IrWriter));
    assert!(!world.root().join(".sherpa/ir").exists());
}

// spec: FS-BRIEF-01
#[test]
fn fs_brief_01_lend_e01_chain() {
    let root = clarify().root.path();
    let mut names: Vec<String> = std::fs::read_dir(root.join(".sherpa/briefs"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "lend.1.functional.yaml",
            "lend.2.architecture.yaml",
            "lend.3.clarify.yaml",
            "lend.brief.yaml"
        ]
    );
    let world = world_at(clarify());
    let links: Vec<_> = (1..=3).map(|n| world.link(n)).collect();
    assert_eq!(links[0].from, 1);
    for pair in links.windows(2) {
        assert_eq!(pair[1].from, pair[0].last() + 1);
    }
}

// spec: FS-WRITE-06
#[test]
fn fs_write_06_flow_waits_on_clarify() {
    let world = world_at(clarify());
    let st = world.status();
    assert_eq!(st.phase, Phase::Ir);
    assert_eq!(st.next, None);
    let w = st.waiting.unwrap();
    assert_eq!(w.acts, [sherpa_engine::interview::Act::Answer]);
    assert_eq!(w.link, Some(LinkId::new("lend", 3)));
    assert_eq!(w.questions, [57, 58]);
    let (ran, _) = next(&world.env(), &world.flow()).unwrap();
    assert_eq!(ran, Ran::Waits);
}

// spec: FS-APP-25
#[test]
fn fs_app_25_clarify_answer_is_keyed_by_about() {
    let world = world_at(clarify());
    let script = Script::lend().unwrap();
    let link = world.link(3);
    assert_eq!(
        script.keyed_answer(&link, 57).unwrap(),
        "On the due date itself it's due."
    );
    assert_eq!(
        script.keyed_answer(&link, 58).unwrap(),
        "Yes: I can push the due date later on a lent or due loan, and then it's lent again."
    );
}

// spec: FS-WRITE-07
#[test]
fn fs_write_07_e01_merge() {
    let world = world_at(clarify());
    let before = world.brief();
    let script = Script::lend().unwrap();
    for _ in 0..2 {
        write_support::ir_step(&world, &script).unwrap();
    }
    assert_eq!(
        world.status().next,
        Some(Next::Merge {
            link: LinkId::new("lend", 3)
        })
    );
    next(&world.env(), &world.flow()).unwrap();
    let after = world.brief();
    assert_eq!(
        after.entry(id("R-3")).unwrap().text(),
        write_support::R3_TEXT
    );
    assert_eq!(after.entry(id("R-3")).unwrap().turns(), [5, 59]);
    assert_eq!(
        after.entry(id("R-15")).unwrap().text(),
        write_support::R15_TEXT
    );
    for e in before.entries() {
        if e.id() != id("R-3") {
            assert_eq!(
                after.entry(e.id()).map(|x| x.to_json()),
                Some(e.to_json()),
                "{}",
                e.id()
            );
        }
    }
    assert_eq!(
        world.status().next,
        Some(Next::Harmonise {
            link: LinkId::new("lend", 3)
        })
    );
}

// spec: FS-WRITE-09, FS-BRIEF-28, FS-APP-41
#[test]
fn fs_write_09_e01_confirmation_is_carried() {
    let world = world_at(domain());
    let record = record(&world);
    let confirmed = record.confirmed.unwrap();
    let current = world.brief().hash().unwrap();
    assert_eq!(confirmed.brief, readied().hash().unwrap());
    assert_eq!(
        confirmed.carried,
        [flow::Carried {
            from: confirmed.brief,
            to: current,
            link: LinkId::new("lend", 3),
            changed: vec![id("R-3"), id("R-15"), id("G-4")],
        }]
    );
    let brief = world.brief();
    let link = world.link(3);
    for e in ["R-3", "R-15", "G-4"] {
        assert!(
            brief
                .entry(id(e))
                .unwrap()
                .turns()
                .iter()
                .any(|t| (link.from..=link.last()).contains(t)),
            "{e}"
        );
    }
}

// spec: FS-BRIEF-28, FS-BRIEF-41, FS-APP-41
#[test]
fn fs_brief_41_e01_clarify_diff() {
    let world = world_at(domain());
    let changes = diff(&readied(), &world.brief(), &Frozen::default());
    for d in &changes {
        let want = match d.id.as_str() {
            "R-3" | "G-4" => State::Changed,
            "R-15" => State::Added,
            _ => State::Unchanged,
        };
        assert_eq!(d.state, want, "{}", d.id);
        assert_eq!(d.flag, None, "{}", d.id);
    }
    assert!(changes.iter().any(|d| d.id == "R-15"));
    let g4 = world.brief().entry(id("G-4")).unwrap().text().to_owned();
    assert_eq!(g4, write_support::G4_TEXT);
}

// spec: FS-BRIEF-28
#[test]
fn fs_brief_28_clarify_merge_changes_three_entries() {
    let world = world_at(domain());
    let changed: Vec<String> = diff(&readied(), &world.brief(), &Frozen::default())
        .into_iter()
        .filter(|d| d.state != State::Unchanged)
        .map(|d| d.id)
        .collect();
    let mut changed = changed;
    changed.sort();
    assert_eq!(changed, ["G-4", "R-15", "R-3"]);
    let questions: Vec<By> = world
        .link(3)
        .turns
        .iter()
        .filter(|t| matches!(t.body, TurnBody::Question(_)))
        .map(|t| t.by)
        .collect();
    assert_eq!(questions, [By::IrWriter, By::IrWriter, By::Harmonise]);
}

// spec: FS-APP-41
#[test]
fn fs_app_41_clarify_changes_exactly_three_entries() {
    let world = world_at(domain());
    let mut changed: Vec<String> = diff(&readied(), &world.brief(), &Frozen::default())
        .into_iter()
        .filter(|d| d.state != State::Unchanged)
        .map(|d| d.id)
        .collect();
    changed.sort();
    assert_eq!(changed, ["G-4", "R-15", "R-3"]);
    let carried = record(&world).confirmed.unwrap().carried;
    assert_eq!(carried.len(), 1);
    assert_eq!(carried[0].link, LinkId::new("lend", 3));
}

// spec: FS-WRITE-05, FS-WRITE-03
#[test]
fn fs_write_05_repeated_ask_is_dropped() {
    let world = world_at(domain());
    let log = run_log(&world);
    assert_eq!(log, Vec::<Value>::new());
    // The stage's run made the second pre-flight; its log is in the stage's machine folder.
    let stage_log: Vec<Value> =
        std::fs::read_to_string(domain().machine.path().join("runs/R1.jsonl"))
            .unwrap()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
    let dropped: Vec<&Value> = stage_log
        .iter()
        .filter(|l| l.to_string().contains("ask-dropped"))
        .collect();
    assert_eq!(dropped.len(), 1, "{stage_log:?}");
    assert!(dropped[0].to_string().contains("R-3"));
    assert!(dropped[0].to_string().contains("lend.3:57"));
    assert!(
        !world
            .root()
            .join(".sherpa/briefs/lend.4.clarify.yaml")
            .exists()
    );
}

// spec: FS-WRITE-03
#[test]
fn fs_write_03_no_ask_starts_writing() {
    let world = world_at(domain());
    assert_eq!(
        world.status().next,
        Some(Next::Write { kind: Kind::Domain })
    );
    assert_eq!(
        record(&world).writing.cleared,
        [world.brief().hash().unwrap()]
    );
}

// spec: FS-WRITE-12
#[test]
fn fs_write_12_e01_four_calls_in_order() {
    let world = world_at(domain());
    run_ir(&world, at_verify);
    let hash = world.brief().hash().unwrap().short(8);
    assert_eq!(
        calls_to(&world, "ir.write:"),
        ["domain", "port", "feature", "composition"].map(|k| format!("ir.write:lend:{hash}:{k}:1"))
    );
    let feature = captured(world.machine.path())
        .into_iter()
        .find(|c| c["label"] == format!("ir.write:lend:{hash}:feature:1"))
        .unwrap()
        .to_string();
    assert!(feature.contains(".sherpa/ir/lend.domain.yaml"));
    assert!(feature.contains(".sherpa/ir/lend.loan-store.yaml"));
    assert!(!feature.contains(".sherpa/ir/lend.app.yaml"));
}

// spec: FS-WRITE-13
#[test]
fn fs_write_13_written_file_is_canonical_and_recorded() {
    let root = verify().root.path();
    let text = std::fs::read_to_string(root.join(".sherpa/ir/lend.domain.yaml")).unwrap();
    let loaded = sherpa_ir::load::load(&text, ".sherpa/ir/lend.domain.yaml");
    assert!(loaded.file.is_some(), "{:?}", loaded.diagnostics);
    let data = write::record::working_data(root, "lend.domain").unwrap();
    assert_eq!(sherpa_text::to_yaml(&data).unwrap(), text);
    assert_eq!(data["status"], "draft");
    assert_eq!(data["version"], "0.1.0");
    let log = write::record::log_of(root, "lend.domain");
    assert_eq!(log.lines.len(), 1);
    let op = log.lines[0].as_ref().unwrap();
    assert_eq!(op.by, OpBy::Write);
    assert_eq!(op.from, None);
    assert_eq!(op.to, sherpa_ir::hash::data_hash(&data).unwrap());
}

// spec: FS-WRITE-02
#[test]
fn fs_write_02_writer_reads_the_brief_not_the_links() {
    let world = world_at(domain());
    next(&world.env(), &world.flow()).unwrap();
    let call = captured(world.machine.path())
        .into_iter()
        .find(|c| {
            c["label"]
                .as_str()
                .is_some_and(|l| l.starts_with("ir.write:lend:"))
        })
        .unwrap();
    let sources: Vec<String> = call
        .to_string()
        .match_indices("\"source\":\"")
        .map(|(i, _)| {
            let rest = &call.to_string()[i + 10..];
            rest[..rest.find('"').unwrap()].to_owned()
        })
        .collect();
    assert!(
        sources.contains(&".sherpa/briefs/lend.brief.yaml".to_owned()),
        "{sources:?}"
    );
    assert!(
        sources.iter().all(|s| !s.contains(".functional.")
            && !s.contains(".architecture.")
            && !s.contains(".clarify.")),
        "{sources:?}"
    );
}

// spec: FS-WRITE-31
#[test]
fn fs_write_31_e01_operations_by_role() {
    let root = verify().root.path();
    let snapshot = Snapshot::read(root).unwrap();
    for (kind, ir) in FILES {
        let lines: Vec<_> = snapshot.logs[ir]
            .lines
            .iter()
            .map(|l| l.as_ref().unwrap().clone())
            .collect();
        let bys: Vec<OpBy> = lines.iter().map(|o| o.by).collect();
        let want = if matches!(kind, "feature" | "composition") {
            vec![OpBy::Write, OpBy::Scenario]
        } else {
            vec![OpBy::Write]
        };
        assert_eq!(bys, want, "{ir}");
        for o in &lines {
            let role = if o.by == OpBy::Write {
                "irWriter"
            } else {
                "scenarioWriter"
            };
            assert_eq!(o.role.as_deref(), Some(role), "{ir}");
            assert_eq!(o.model.as_deref(), Some("m-big"), "{ir}");
        }
    }
    assert_eq!(sherpa_ir::integrity::replay(&snapshot), Vec::new());
    assert_eq!(sherpa_ir::integrity::check(&snapshot), Vec::new());
}

// spec: FS-WRITE-33
#[test]
fn fs_write_33_e01_matrix_export() {
    let world = world_at(verify());
    let brief = world.brief();
    let path = trace::export(world.root(), &world.flow(), &brief).unwrap();
    let text = std::fs::read_to_string(world.root().join(&path)).unwrap();
    let matrix: Value = serde_json::from_str(&text).unwrap();
    let r15 = matrix["entries"]["R-15"].as_array().unwrap();
    assert!(
        r15.iter().any(|e| e["ir"] == "lend.domain"
            && e["path"]
                .as_str()
                .unwrap()
                .starts_with("/lifecycles/0/transitions/")),
        "{r15:?}"
    );
    let other = world_at(verify());
    let again = trace::export(other.root(), &other.flow(), &other.brief()).unwrap();
    assert_eq!(
        std::fs::read(other.root().join(again)).unwrap(),
        text.as_bytes()
    );
}

// spec: FS-WRITE-35
#[test]
fn fs_write_35_rerun_writes_nothing() {
    // The project as it was before writing, with the call cache of a run that wrote: the same
    // inputs make no call and the same bytes.
    let world = from_stage_with(domain(), Box::new(|_| None), Settings::default());
    interview_support::copy_dir(
        &verify().machine.path().join("cache"),
        &world.machine.path().join("cache"),
    );
    run_ir(&world, at_verify);
    assert!(at_verify(&world.status()));
    assert!(world.calls().is_empty(), "{:?}", world.calls());
    let written = |root: &std::path::Path| {
        let mut files = files_under(root, &[".sherpa/ir", "strings"]);
        files.retain(|k, _| !k.contains("operations"));
        files
    };
    assert_eq!(written(world.root()), written(verify().root.path()));
}

// spec: FS-WRITE-32
#[test]
fn fs_write_32_e01_writing_under_failpoints() {
    let plain = world_at(confirmed());
    run_ir(&plain, at_verify);
    let killed = world_at(confirmed());
    killed.kill.every_site();
    run_ir(&killed, at_verify);
    assert_ne!(killed.kill.stopped(), Vec::new());
    let a = files_under(plain.root(), &[".sherpa", "strings"]);
    let b = files_under(killed.root(), &[".sherpa", "strings"]);
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    for (k, v) in &a {
        assert_eq!(Some(v), b.get(k), "{k}");
    }
    // G1's samples run side by side: the calls are compared as sets of labels with their counts.
    let sorted = |mut c: Vec<String>| {
        c.sort();
        c
    };
    assert_eq!(sorted(plain.calls()), sorted(killed.calls()));
}

// spec: FS-WRITE-32
#[test]
fn fs_write_32_operation_without_file_is_finished() {
    let world = world_at(domain());
    run_ir(&world, |st| {
        st.next
            == Some(Next::Write {
                kind: Kind::Feature,
            })
    });
    let line = std::fs::read_to_string(
        verify()
            .root
            .path()
            .join(".sherpa/ir/operations/lend.loans.jsonl"),
    )
    .unwrap()
    .lines()
    .next()
    .unwrap()
    .to_owned();
    let log = world.root().join(".sherpa/ir/operations/lend.loans.jsonl");
    std::fs::write(&log, format!("{line}\n")).unwrap();
    assert!(!world.root().join(".sherpa/ir/lend.loans.yaml").exists());
    next(&world.env(), &world.flow()).unwrap();
    let data = write::record::working_data(world.root(), "lend.loans").unwrap();
    let op = write::record::log_of(world.root(), "lend.loans");
    assert_eq!(op.lines.len(), 1);
    assert_eq!(
        op.lines[0].as_ref().unwrap().to,
        sherpa_ir::hash::data_hash(&data).unwrap()
    );
}

// spec: FS-WRITE-09
#[test]
fn fs_write_09_stop_before_carry_is_repaired() {
    let world = world_at(domain());
    let mut rec = record(&world);
    rec.confirmed.as_mut().unwrap().carried.clear();
    flow::write(world.root(), &rec).unwrap();
    // Before the repair the current hash is not confirmed: writing is refused.
    let refused = write::run(
        &world.env(),
        &world.flow(),
        &Next::Write { kind: Kind::Domain },
    );
    assert_eq!(
        refused.unwrap_err().rule().as_deref(),
        Some("write/brief-unconfirmed")
    );
    next(&world.env(), &world.flow()).unwrap();
    let rec = record(&world);
    assert_eq!(rec.confirmed.unwrap().carried.len(), 1);
}

// spec: FS-WRITE-09
#[test]
fn fs_write_09_unverified_link_is_not_carried() {
    let world = world_at(domain());
    let path = world.root().join(".sherpa/briefs/lend.brief.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    let r15 = format!(
        "  - id: R-15\n    statement: {}\n    turns:\n      - 60\n",
        write_support::R15_TEXT
    );
    assert!(text.contains(&r15), "{text}");
    let edited = text.replace(
        &r15,
        &format!(
            "  - id: R-15\n    statement: {}\n    turns:\n      - 5\n",
            write_support::R15_TEXT
        ),
    );
    std::fs::write(&path, edited).unwrap();
    let rec = record(&world);
    let brief = world.brief();
    assert!(!write::clarify::is_confirmed(world.root(), &rec, &brief).unwrap());
    let calls = world.calls().len();
    let err = next(&world.env(), &world.flow()).unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().as_deref(), Some("write/brief-unconfirmed"));
    assert_eq!(world.calls().len(), calls);
}

// spec: FS-WRITE-01
#[test]
fn fs_write_01_unconfirmed_brief_is_refused() {
    let world = write_support::ir_world();
    run(&world, "e01", at_packet(sherpa_brief::Phase::Architecture));
    let calls = world.calls().len();
    let err = write::run(
        &world.env(),
        &world.flow(),
        &Next::Write { kind: Kind::Domain },
    )
    .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().as_deref(), Some("write/brief-unconfirmed"));
    assert_eq!(world.calls().len(), calls);
    assert!(!world.root().join(".sherpa/ir").exists());
}

// spec: FS-WRITE-02
#[test]
fn fs_write_02_native_path_is_refused() {
    let world = world_at(domain());
    let log = format!(
        "sherpa: \"1.0\"\nrecord: decisions\nbrief: lend\nentries:\n  - id: D-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b40\n    title: Where the store lives\n    decision: The store is native/ios/LoanStore.swift, kept by hand.\n    source: spec\n    side: spec\n    flow: {}\n    author: Lend Developer <developer@lend.example>\n    at: 2027-01-04T10:00:00Z\n",
        world.flow()
    );
    let path = world
        .root()
        .join(sherpa_brief::write::decisions_path("lend"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, log).unwrap();
    let calls = world.calls().len();
    let err = next(&world.env(), &world.flow()).unwrap_err();
    assert_eq!(err.rule().as_deref(), Some("gen/person-context"), "{err:?}");
    assert_eq!(err.exit(), 5);
    assert_eq!(world.calls().len(), calls);
}

// spec: FS-WRITE-19
#[test]
fn fs_write_19_new_key_rows_are_written() {
    let root = verify().root.path();
    let csv = std::fs::read_to_string(root.join("strings/loans.csv")).unwrap();
    assert!(
        csv.lines()
            .any(|l| l == "dueIn,Due in {days} days,Scade tra {days} giorni")
    );
    let data = write::record::working_data(root, "lend.loans").unwrap();
    let asset = data["assets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["path"] == "strings/loans.csv")
        .unwrap();
    assert_eq!(
        asset["hash"],
        sherpa_base::Hash::of_bytes(csv.as_bytes()).to_string()
    );
    let world = world_at(verify());
    assert!(world.status().waiting.is_none());
}

// spec: FS-WRITE-19
#[test]
fn fs_write_19_existing_row_keeps_its_bytes() {
    let existing = "key,en,it\nclose,Close,Chiudi\n";
    let texts = serde_json::from_value(serde_json::json!({
        "close": {"en": "Shut", "it": "Serra"},
        "dueIn": {"en": "Due in {days} days", "it": "Scade tra {days} giorni"}
    }))
    .unwrap();
    let out = write::strings::with_rows(
        Some(existing),
        "en",
        &["close".to_owned(), "dueIn".to_owned()],
        &texts,
    )
    .unwrap();
    assert_eq!(
        out,
        "key,en,it\nclose,Close,Chiudi\ndueIn,Due in {days} days,Scade tra {days} giorni\n"
    );
}

// spec: FS-FLOW-16, FS-FLOW-12
#[test]
fn fs_flow_16_harmonise_question_blocks_writing() {
    let world = world_at(confirmed());
    run_ir(&world, |st| matches!(st.next, Some(Next::Harmonise { .. })));
    // Harmonise runs after the merge and asks about the new due-date entry.
    next(&world.env(), &world.flow()).unwrap();
    let st = world.status();
    let w = st.waiting.clone().unwrap();
    assert!(w.list.iter().any(|q| q.by == "harmonise"), "{:?}", w.list);
    // While it is open, `flow.next` writes no kind.
    let before = interview_support::snapshot(world.root());
    let calls = world.calls().len();
    let (ran, st) = next(&world.env(), &world.flow()).unwrap();
    assert_eq!(ran, Ran::Waits);
    assert_eq!(sherpa_engine::interview::exit_of(&st), 3);
    assert_eq!(world.calls().len(), calls);
    assert_eq!(calls_to(&world, "ir.write:").len(), 0);
    assert_eq!(interview_support::snapshot(world.root()), before);
}

// spec: FS-FLOW-16, FS-BRIEF-38
#[test]
fn fs_flow_16_amend_after_write_is_refused() {
    let world = world_at(confirmed());
    // The pre-flight clarification's call is the IR writer's first.
    let (ran, _) = next(&world.env(), &world.flow()).unwrap();
    assert_eq!(ran, Ran::Step(Next::Clarify));
    assert!(record(&world).ir_started);
    let e = sherpa_engine::interview::acts::amend(
        &world.env(),
        &world.flow(),
        &sherpa_engine::interview::acts::Amend {
            text: "Remind me at eight in the morning, not nine.".into(),
            about: vec![id("R-6")],
            packet: None,
            author: interview_support::AUTHOR.into(),
        },
    )
    .unwrap_err();
    assert_eq!(
        (e.exit(), e.rule().as_deref()),
        (5, Some("amend/after-write"))
    );
}
