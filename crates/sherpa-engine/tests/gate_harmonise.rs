//! G1 in harmonise mode after E01's clarify merge (07 FS-GATE-19, FS-GATE-26…28; 06 FS-WRITE-08,
//! FS-WRITE-09's verdict read), with scripted judges keyed by call label (FS-APP-43).

#![expect(clippy::unwrap_used, reason = "integration tests fail by panicking")]

mod gate_support;

use std::collections::BTreeSet;

use gate_support::{
    answer_in, brief_bytes, brief_hash, captured, config, context, e01_after_clarify, g1, id, ids,
    lend, link_id, load_clean, merge_answer, questions_by, rule, scripted,
};
use serde_json::{Value, json};
use sherpa_brief::model::By;
use sherpa_brief::{Brief, EntryId};
use sherpa_engine::gate::g1::{HarmoniseInputs, neighbours, permuted, uses_term};
use sherpa_engine::gate::records::{Clean, harmonise_clean, read_verdict};
use sherpa_engine::gate::{Gate, GateError, Status};
use sherpa_model::{Role, StopKind, Tier};

const R15: &str = "The user can push the due date later";
const G4: &str = "at most 365 days after it";

fn underspecified() -> Value {
    json!({"findings": [{
        "entry": "R-15",
        "against": "G-4",
        "kind": "underspecified",
        "quoteA": R15,
        "quoteB": G4,
        "why": "Pushing the date later does not say whether the year limit holds for the new date."
    }]})
}

fn inputs(from: &Brief) -> HarmoniseInputs<'_> {
    HarmoniseInputs {
        from: Some(from),
        reached: None,
    }
}

// spec: FS-GATE-28, FS-WRITE-08
#[test]
fn fs_gate_28_e01_harmonise_asks_then_is_clean() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let rules = vec![rule("g1.harmonise:lend:", "", underspecified())];
    let (runner, _) = scripted(machine.path(), config(""), rules);
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let gate = g1(dir.path(), &runner, &ids, &ctx);
    let first = gate
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    assert!(!first.clean);
    assert_eq!(first.result.status, Status::Waits);
    let asked = questions_by(dir.path(), 3, By::Harmonise);
    assert_eq!(asked.len(), 1);
    let q = &asked[0].1;
    assert_eq!(q.about, ["R-15", "G-4"]);
    let (brief, _) = load_clean(dir.path());
    let r15 = brief.entry(id("R-15")).unwrap().text().to_owned();
    let g4 = brief.entry(id("G-4")).unwrap().text().to_owned();
    assert!(q.text.contains(&r15) && q.text.contains(&g4));
    assert_eq!(q.options, [r15, g4]);

    // FS-APP-32: the scripted developer's answer, then the merge restates G-4 citing it.
    let turn = answer_in(
        dir.path(),
        3,
        "No. The year limit holds for a new date too.",
        None,
    );
    merge_answer(
        dir.path(),
        3,
        "G-4",
        "The due date, also a new one, is not before the lent date and at most 365 days after it.",
        turn,
    );
    let (runner, _) = scripted(machine.path(), config(""), Vec::new());
    let gate = g1(dir.path(), &runner, &ids, &ctx);
    let second = gate
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    assert!(second.clean);
    assert_eq!(second.result.status, Status::Pass);
    let hash = brief_hash(dir.path());
    assert_eq!(second.result.subject_hash, hash);
    let record = read_verdict(dir.path(), Gate::G1, "lend", &hash)
        .unwrap()
        .unwrap();
    assert_eq!(record.harmonise, Some(Clean::Clean));
    assert!(harmonise_clean(dir.path(), "lend", &hash));
    assert!(!harmonise_clean(
        dir.path(),
        "lend",
        &first.result.subject_hash
    ));
}

// spec: FS-WRITE-08
#[test]
fn fs_write_08_e01_harmonise_asks_once() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let rules = vec![rule("g1.harmonise:lend:", "", underspecified())];
    let (runner, _) = scripted(machine.path(), config(""), rules);
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let out = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    assert_eq!(out.asked.len(), 1);
    let asked = questions_by(dir.path(), 3, By::Harmonise);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].1.about, ["R-15", "G-4"]);
    let turn = answer_in(
        dir.path(),
        3,
        "No. The year limit holds for a new date too.",
        None,
    );
    merge_answer(
        dir.path(),
        3,
        "G-4",
        "The due date, also a new one, is not before the lent date and at most 365 days after it.",
        turn,
    );
    let (brief, _) = load_clean(dir.path());
    assert!(brief.entry(id("G-4")).unwrap().turns().contains(&turn));
    let (runner, _) = scripted(machine.path(), config(""), Vec::new());
    let again = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    assert!(again.clean);
}

// spec: FS-WRITE-08, FS-GATE-28
#[test]
fn fs_write_08_finding_never_edits_the_brief() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let before = brief_bytes(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let rules = vec![rule("g1.harmonise:lend:", "", underspecified())];
    let (runner, _) = scripted(machine.path(), config(""), rules);
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    assert_eq!(brief_bytes(dir.path()), before);
}

// spec: FS-GATE-19
#[test]
fn fs_gate_19_harmonise_has_three_samples() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let cfg = config("roles:\n  harmoniseJudge: {samples: 1}\n");
    let (runner, calls) = scripted(machine.path(), cfg, Vec::new());
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let out = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    let hash8 = out.result.subject_hash.short(8);
    let mut labels: Vec<String> = calls
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with("g1.harmonise:"))
        .cloned()
        .collect();
    labels.sort();
    assert_eq!(
        labels,
        (1..=3)
            .map(|k| format!("g1.harmonise:lend:{hash8}#s{k}"))
            .collect::<Vec<_>>()
    );
}

// spec: FS-GATE-26
#[test]
fn fs_gate_26_writer_tier_is_refused() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let mut cfg = config("");
    // The loader refuses this configuration (FS-MODEL-06); the step checks again before calling.
    cfg.roles.entry(Role::HarmoniseJudge).or_default().tier = Some(Tier::Top);
    let (runner, calls) = scripted(machine.path(), cfg, Vec::new());
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let before = gate_support::snapshot(dir.path());
    let err = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap_err();
    let GateError::Stopped(stop) = &err else {
        panic!("not a stop: {err:?}");
    };
    assert_eq!(stop.kind, StopKind::JudgeSameModel);
    assert_eq!(stop.diagnostic.rule.as_str(), "model/judge-same-model");
    assert_eq!(err.exit(), 5);
    assert_eq!(calls.lock().unwrap().len(), 0);
    assert_eq!(gate_support::snapshot(dir.path()), before);
    // The configuration file itself is refused at load.
    let text = format!(
        "{}roles:\n  harmoniseJudge: {{tier: top}}\n",
        gate_support::BASE
    );
    let (loaded, diags) =
        sherpa_model::ModelConfig::load(&gate_support::yaml(&text), ".sherpa/config.yaml");
    assert!(loaded.is_none());
    assert!(
        diags
            .iter()
            .any(|d| d.rule.as_str() == "model/judge-same-model")
    );
}

// spec: FS-GATE-26
#[test]
fn fs_gate_26_unresolved_reference_goes_back() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let path = dir.path().join(".sherpa/briefs/lend.brief.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    let broken = text.replacen("    turns:\n      - 58\n", "    turns:\n      - 77\n", 1);
    assert_ne!(broken, text);
    std::fs::write(&path, broken).unwrap();
    let machine = tempfile::tempdir().unwrap();
    let (runner, calls) = scripted(machine.path(), config(""), Vec::new());
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let out = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    let first = &out.result.layers[0];
    assert_eq!(first.name, "references");
    assert_eq!(first.status, Status::Fail);
    assert!(
        out.result.layers[1..]
            .iter()
            .all(|l| l.status == Status::NotRun)
    );
    assert_eq!(calls.lock().unwrap().len(), 0);
    assert_eq!(out.asked.len(), 0);
    assert!(!out.clean);
}

// spec: FS-GATE-27
#[test]
fn fs_gate_27_neighbours_are_listed_by_program() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let (runner, _) = scripted(machine.path(), config(""), Vec::new());
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    let (brief, _) = load_clean(dir.path());
    let r15 = id("R-15");
    // Expected: the other results (its topic), and every entry sharing a domain term with it.
    let terms: Vec<&str> = brief
        .domain
        .terms
        .iter()
        .map(|t| t.term.as_str())
        .filter(|t| uses_term(brief.entry(r15).unwrap().text(), t))
        .collect();
    assert_ne!(terms.len(), 0);
    let expected: BTreeSet<EntryId> = brief
        .entries()
        .iter()
        .filter(|e| e.id() != r15)
        .filter(|e| e.id().section == r15.section || terms.iter().any(|t| uses_term(e.text(), t)))
        .map(sherpa_brief::model::EntryView::id)
        .collect();
    let listed: BTreeSet<EntryId> = neighbours(&brief, r15).into_iter().collect();
    assert_eq!(listed, expected);
    let prompt = captured(machine.path())
        .into_iter()
        .find(|c| {
            c["label"]
                .as_str()
                .is_some_and(|l| l.ends_with("#s1") && l.starts_with("g1.harmonise:"))
        })
        .unwrap();
    let text = prompt["messages"].to_string();
    let line = text
        .split("\\n")
        .find(|l| l.starts_with("R-15: "))
        .expect("R-15's neighbours are listed");
    let in_prompt: BTreeSet<EntryId> = line
        .trim_start_matches("R-15: ")
        .split(", ")
        .map(|s| s.trim_end_matches('"').parse().unwrap())
        .collect();
    assert_eq!(in_prompt, expected);
    assert!(text.contains("brief diff"));
    assert!(text.contains("R-15 added"));
    assert!(text.contains("R-3 changed"));
}

fn neighbour_lines(machine: &std::path::Path) -> Vec<String> {
    let mut prompts: Vec<Value> = captured(machine)
        .into_iter()
        .filter(|c| {
            c["label"]
                .as_str()
                .is_some_and(|l| l.starts_with("g1.harmonise:"))
        })
        .collect();
    prompts.sort_by_key(|p| p["label"].as_str().unwrap_or_default().to_owned());
    prompts
        .iter()
        .map(|p| {
            p["messages"]
                .to_string()
                .split("\\n")
                .find(|l| l.starts_with("R-15: "))
                .unwrap()
                .to_owned()
        })
        .collect()
}

// spec: FS-GATE-27
#[test]
fn fs_gate_27_order_differs_per_sample_and_is_stable() {
    let run = || {
        let dir = lend();
        let readied = e01_after_clarify(dir.path());
        let machine = tempfile::tempdir().unwrap();
        let (runner, _) = scripted(machine.path(), config(""), Vec::new());
        let ids = ids("2027-01-05T10:00:00Z");
        let ctx = context();
        g1(dir.path(), &runner, &ids, &ctx)
            .harmonise("lend", &link_id(3), &inputs(&readied))
            .unwrap();
        neighbour_lines(machine.path())
    };
    let one = run();
    assert_eq!(one.len(), 3);
    assert!(one[0] != one[1] || one[1] != one[2], "{one:#?}");
    assert_eq!(run(), one);
    let list: Vec<EntryId> = (1..=10).map(|n| id(&format!("R-{n}"))).collect();
    let h = sherpa_base::Hash::of_bytes(b"brief");
    assert_eq!(permuted(&list, h, 1), permuted(&list, h, 1));
    assert_ne!(permuted(&list, h, 1), permuted(&list, h, 2));
}

// spec: FS-GATE-28
#[test]
fn fs_gate_28_no_cap_on_passes() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let pairs = [
        ("R-15", "R-3"),
        ("R-15", "G-4"),
        ("R-3", "G-4"),
        ("R-15", "R-1"),
        ("R-3", "R-1"),
    ];
    let mut passes = 0;
    for (i, (a, b)) in pairs.iter().enumerate() {
        let (brief, _) = load_clean(dir.path());
        let qa = brief.entry(id(a)).unwrap().text().to_owned();
        let qb = brief.entry(id(b)).unwrap().text().to_owned();
        let found = json!({"findings": [{
            "entry": a, "against": b, "kind": "conflict",
            "quoteA": qa, "quoteB": qb, "why": "They do not fit."
        }]});
        let (runner, _) = scripted(
            machine.path(),
            config(""),
            vec![rule("g1.harmonise:", "", found)],
        );
        let out = g1(dir.path(), &runner, &ids, &ctx)
            .harmonise("lend", &link_id(3), &inputs(&readied))
            .unwrap();
        passes += 1;
        assert!(!out.clean);
        assert_eq!(out.result.exit(), 3, "pass {i} waits for the person");
        assert_eq!(out.asked.len(), 1);
        let turn = answer_in(dir.path(), 3, &format!("The first one holds ({i})."), None);
        let text = format!(
            "{} Settled in pass {i}.",
            load_clean(dir.path()).0.entry(id("G-4")).unwrap().text()
        );
        merge_answer(dir.path(), 3, "G-4", &text, turn);
    }
    let (runner, _) = scripted(machine.path(), config(""), Vec::new());
    let last = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    passes += 1;
    assert!(last.clean);
    assert_eq!(passes, 6);
}

// spec: FS-GATE-26
#[test]
fn harmonise_program_checks_ask_about_criteria_and_terms() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    // A second limit on G-4's metric that cannot hold with it, and a changed term R-15 uses.
    let (mut brief, _) = load_clean(dir.path());
    let mut g6 = brief.guardrails[3].clone();
    g6.id = id("G-6");
    g6.statement = "The due date is at least 400 days after the lent date.".into();
    g6.criterion.operator = sherpa_brief::model::Operator::AtLeast;
    g6.criterion.value = serde_json::Number::from(400);
    g6.turns = vec![58];
    g6.link = link_id(3);
    g6.added = link_id(3);
    brief.guardrails.push(g6);
    let term = brief
        .domain
        .terms
        .iter_mut()
        .find(|t| t.term == "due date")
        .unwrap();
    term.definition =
        "The day the friend should give the thing back, which the user may push later.".into();
    term.turns.push(58);
    sherpa_brief::write::write_brief(dir.path(), &brief).unwrap();
    let machine = tempfile::tempdir().unwrap();
    let (runner, _) = scripted(machine.path(), config(""), Vec::new());
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let out = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise("lend", &link_id(3), &inputs(&readied))
        .unwrap();
    let keys: Vec<String> = out.result.findings().map(|f| f.key.to_string()).collect();
    assert!(keys.contains(&"g1.criteria:G-4~G-6".to_owned()), "{keys:?}");
    assert!(
        keys.contains(&"g1.term:R-15:due date".to_owned()),
        "{keys:?}"
    );
    assert_eq!(out.result.layer("criteria").unwrap().status, Status::Waits);
    assert_eq!(out.result.layer("terms").unwrap().status, Status::Waits);
    assert_eq!(questions_by(dir.path(), 3, By::Harmonise).len(), keys.len());
}

/// Layer 4 lists the changed or added entries no draft element reaches; it asks nothing.
// spec: FS-GATE-26
#[test]
fn harmonise_reach_marks_unreached_entries() {
    let dir = lend();
    let readied = e01_after_clarify(dir.path());
    let machine = tempfile::tempdir().unwrap();
    let (runner, _) = scripted(machine.path(), config(""), Vec::new());
    let ids = ids("2027-01-05T10:00:00Z");
    let ctx = context();
    let reached: BTreeSet<EntryId> = [id("R-3"), id("G-4")].into();
    let out = g1(dir.path(), &runner, &ids, &ctx)
        .harmonise(
            "lend",
            &link_id(3),
            &HarmoniseInputs {
                from: Some(&readied),
                reached: Some(&reached),
            },
        )
        .unwrap();
    assert_eq!(out.unreached, [id("R-15")]);
    assert_eq!(out.result.layer("reach").unwrap().status, Status::Pass);
    assert!(out.clean);
}
