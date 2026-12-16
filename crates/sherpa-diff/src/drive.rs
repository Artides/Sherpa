//! Drives a flow to its end through the CLI, acting for the person exactly as the crash-recovery harness does
//! (`test/resume.test.ts`, `advance`): every value an act needs (a packet hash, a question) is read from that engine's own
//! `flow status`, so each engine is fed only what it wrote itself.

use crate::case::Drive;
use crate::observe::Runner;
use anyhow::{Result, bail};
use serde_json::Value;
use std::collections::BTreeMap;

/// The evaluator's question (S2-06): the person says it is intended.
const INTENDED: &str = "yes: the harness means it";
/// A judge's question (S2-02): the person keeps the IR.
const KEEP: &str = "answered by the harness: the IR says what it means";

pub fn drive(run: &Runner, flow: &str, person: &Drive) -> Result<Vec<Value>> {
    let none = BTreeMap::new();
    let mut seen = Vec::new();
    let mut said = 0usize;
    let call = |words: Vec<String>, seen: &mut Vec<Value>| -> Result<Value> {
        let out = run.cli(&words, true, None, &none)?;
        if std::env::var_os("SHERPA_DIFF_TRACE").is_some() {
            let st = out.pointer("/stdout/json");
            let step = st
                .and_then(|v| v.get("step"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let wait = st
                .and_then(|v| v.pointer("/waiting/what"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let msg = st
                .and_then(|v| v.get("message"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            eprintln!("{} {} | {step} {wait} {msg}", out["exit"], words.join(" "));
        }
        seen.push(out.clone());
        Ok(out)
    };
    let w = |words: &[&str]| -> Vec<String> { words.iter().map(|s| s.to_string()).collect() };
    for _ in 0..person.limit {
        let status = call(w(&["flow", "status", flow, "--json"]), &mut seen)?;
        let st = status
            .pointer("/stdout/json")
            .cloned()
            .unwrap_or(Value::Null);
        if st.is_null() {
            return Ok(seen);
        }
        let text = |p: &str| {
            st.pointer(p)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        if text("/step") == "done" || text("/phase") == "done" {
            return Ok(seen);
        }
        let waiting = st.get("waiting").filter(|v| !v.is_null());
        let what = text("/waiting/what");
        let act = text("/waiting/act");
        let by = text("/waiting/questions/0/by");
        let packet = text("/waiting/packet");
        let question = text("/waiting/questions/0/id");
        let words = if waiting.is_none() || what == "unblock" {
            if st.get("next").is_none_or(Value::is_null) && waiting.is_none() {
                return Ok(seen);
            }
            w(&["flow", "next", flow, "--json"])
        } else if what == "confirm" {
            w(&["flow", "confirm", flow, &packet, "--json"])
        } else if what == "green-light" {
            w(&["flow", "green-light", flow, &packet, "--json"])
        } else if what == "answer" && act == "flow.answer" && by == "evaluator" {
            w(&[
                "flow",
                "answer",
                flow,
                INTENDED,
                "--question",
                &question,
                "--json",
            ])
        } else if act == "question.close" {
            w(&[
                "question",
                "close",
                &text("/waiting/subject"),
                &question,
                "--json",
            ])
        } else if act == "finding.decide" {
            let gate = text("/waiting/questions/0/gate");
            let artifact = text("/waiting/questions/0/artifact");
            w(&[
                "finding", "dismiss", &gate, &artifact, &question, "--reason", KEEP, "--json",
            ])
        } else if what == "answer" && act == "flow.answer" && !person.answers.is_empty() {
            let Some(answer) = person.answers.get(said) else {
                bail!(
                    "{flow} asks more than the {} answers given",
                    person.answers.len()
                );
            };
            said += 1;
            w(&["flow", "answer", flow, answer, "--json"])
        } else if what == "intent" && person.intent.is_some() {
            w(&[
                "flow",
                "intent",
                flow,
                person.intent.as_deref().unwrap_or_default(),
                "--json",
            ])
        } else {
            // A wait the person does not answer here: the case ends on it, as the engine left it.
            return Ok(seen);
        };
        let ran_next = words.get(1).map(String::as_str) == Some("next");
        let out = call(words, &mut seen)?;
        // An error, a usage error or a refusal (not a wait, 3): the case ends on it, as the engine left it.
        if matches!(out.get("exit").and_then(Value::as_i64), Some(1 | 2 | 5)) {
            return Ok(seen);
        }
        // `flow next` prints the flow's status after its step: one that is the status before it moved nothing, and the flow
        // rests where it is.
        if ran_next && out.pointer("/stdout/json") == Some(&st) {
            return Ok(seen);
        }
    }
    bail!("{flow} did not end within {} engine calls", person.limit)
}
