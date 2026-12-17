//! Helpers for the G2 tests (07 FS-GATE-29…39): E01 at Verify, with the IR phase's authored
//! answers, every G2 judge answering "nothing found" unless a test says otherwise, and a driver
//! that runs the flow's steps. Nothing here reaches a model.

#![allow(dead_code, reason = "each test binary uses part of the helpers")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::sync::{Arc, OnceLock};

use serde_json::{Value, json};
use sherpa_engine::gate::records::{self, FindingsRecord};
use sherpa_engine::gate::{Gate, GateResult};
use sherpa_engine::interview::{InterviewError, Next, Ran, Settings, Status, next};
use sherpa_model::Request;
use sherpa_testkit::developer::Script;

use crate::interview_support::World;
use crate::write_support::{Stage, answerer, at_verify, e01_ir_answers, from_stage_with, stage};

static VERIFY: OnceLock<Stage> = OnceLock::new();

/// E01 at its first Verify step, kept once per test binary.
pub fn verify_stage() -> &'static Stage {
    VERIFY.get_or_init(|| stage(at_verify))
}

/// The answer of a G2 judge or the evaluator that found nothing.
pub fn nothing(label: &str) -> Option<Value> {
    let head = label.split(':').next().unwrap_or_default();
    Some(match head {
        "g2.fact" | "g2.rule" | "g2.coverage" | "g2.trace" => json!({}),
        "g2.probe" => json!({"predictions": []}),
        "g2.blind" => json!({"scenarios": []}),
        "g2.intent" => json!({"entries": []}),
        "g2.risk" => json!({"findings": []}),
        "gate.evaluate" => json!({"items": [], "verdict": "confident"}),
        _ => return None,
    })
}

/// What a test answers: its own answers first, by request.
pub type Over = Arc<dyn Fn(&Request) -> Option<Value> + Send + Sync>;

/// A test that answers nothing of its own.
pub fn none() -> Over {
    Arc::new(|_: &Request| None)
}

/// A world at Verify whose provider answers `over` first, then E01's authored answers, then
/// "nothing found" for every G2 judge.
pub fn world(over: Over, settings: Settings) -> World {
    let base = answerer(e01_ir_answers());
    from_stage_with(
        verify_stage(),
        Box::new(move |r: &Request| {
            over(r)
                .or_else(|| base(r))
                .or_else(|| nothing(r.label.as_str()))
        }),
        settings,
    )
}

/// A world at Verify answering `over` for labels starting with each prefix.
pub fn world_with(answers: Vec<(&'static str, Value)>, settings: Settings) -> World {
    world(
        Arc::new(move |r: &Request| {
            answers
                .iter()
                .find(|(p, _)| r.label.as_str().starts_with(p))
                .map(|(_, v)| v.clone())
        }),
        settings,
    )
}

/// The text of a request's messages.
pub fn text(r: &Request) -> String {
    serde_json::to_string(&r.prompt.messages).unwrap_or_default()
}

/// Runs `flow next` until the flow waits, reaches `stop`, or hands over to staging.
pub fn run_until(world: &World, stop: impl Fn(&Status) -> bool) -> Status {
    for _ in 0..200 {
        let st = world.status();
        if stop(&st) || st.waiting.is_some() || st.next == Some(Next::Stage) {
            return st;
        }
        match next(&world.env(), &world.flow()) {
            Ok((Ran::Waits | Ran::Elsewhere(_), st)) => return st,
            Ok(_) => {}
            Err(e) => panic!("{e:?} at {st:?}"),
        }
    }
    panic!("Verify did not settle: {:?}", world.status());
}

/// Runs the flow until it waits or stages; returns the error of the step that failed, if any.
pub fn try_run(world: &World) -> Result<Status, InterviewError> {
    for _ in 0..200 {
        let st = world.status();
        if st.waiting.is_some() || st.next == Some(Next::Stage) {
            return Ok(st);
        }
        next(&world.env(), &world.flow())?;
    }
    panic!("Verify did not settle: {:?}", world.status());
}

/// Whether G2 runs next on `ir`.
pub fn verifying(ir: &'static str) -> impl Fn(&Status) -> bool {
    move |st: &Status| st.next == Some(Next::Verify { ir: ir.to_owned() })
}

/// G2's findings record on `ir`.
pub fn findings(world: &World, ir: &str) -> FindingsRecord {
    records::read_findings(world.root(), Gate::G2, ir)
        .unwrap()
        .unwrap_or_else(|| panic!("no findings record for {ir}"))
}

/// G2's result on `ir` at its current hash.
pub fn result(world: &World, ir: &str) -> GateResult {
    sherpa_engine::gate::g2::results(world.root(), ir).unwrap()
}

/// The developer's keyed answer to E01's judge question (FS-APP-32).
pub fn keyed_judge_answer() -> String {
    Script::lend()
        .unwrap()
        .keyed
        .into_iter()
        .find(|k| k.about == ["LoanDetail"] && k.by == "judge")
        .unwrap()
        .answer
}

/// The probe's guess on `LoanDetail` while a mark is saving, until the draft says what happens.
pub fn guess_until_said() -> Over {
    Arc::new(|r: &Request| {
        let l = r.label.as_str();
        if l == "g2.probe:lend.loans:ios:yaml" && !text(r).contains("both buttons are off") {
            return Some(json!({
                "predictions": [],
                "guesses": [{"element": "LoanDetail", "why": "Whether the other button works while a mark is saving.", "blocking": false}]
            }));
        }
        None
    })
}

/// The reviser's patch that says what happens while saving.
pub fn saving_patch(key: &str) -> Value {
    json!({
        "operations": [{
            "file": "lend.loans",
            "op": "replace",
            "at": "screens/LoanDetail/machine/states/saving/description",
            "value": "The change is being stored; while it's saving, both buttons are off."
        }],
        "answers": [{"finding": key, "answer": "patch"}]
    })
}

pub fn combine(a: Over, b: Over) -> Over {
    Arc::new(move |r: &Request| a(r).or_else(|| b(r)))
}

pub fn by_prefix(answers: Vec<(&'static str, Value)>) -> Over {
    Arc::new(move |r: &Request| {
        answers
            .iter()
            .find(|(p, _)| r.label.as_str().starts_with(p))
            .map(|(_, v)| v.clone())
    })
}
