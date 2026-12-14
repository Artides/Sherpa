//! A port of `scripts/ide-client.ts`'s `flowSequence` (the engine's minimal client): a flow driven by `flow.status`
//! alone, the order of the steps being the engine's (plan 3.5). It is the I1 acceptance check that the Rust client does
//! at least what the reference client does; the IDE's own flow driver, with every state of section 7, is `ide-core`'s (I3).
//!
//! One difference, on purpose: the reference answers a question with its default when the script has no answer; this
//! port has no default and stops instead (plan 3.6: no default is taken for a person).

use serde_json::Value;
use sherpa_protocol::methods::{FlowAnswer, FlowApprove, FlowIntent, FlowNext, FlowStart, FlowStatus};

use crate::{Client, ClientError};

pub struct FlowOptions<'a> {
    pub start: FlowStart,
    /// The path of the key file, on the engine's machine.
    pub key: String,
    /// The person's answer to a question, or `None` to stop and leave it to them.
    pub answer: &'a dyn Fn(&Value) -> Option<String>,
    /// The person's intent, when the flow asks for it.
    pub intent: Option<String>,
}

#[derive(Debug)]
pub struct FlowRun {
    pub flow: String,
    pub phase: String,
    pub phases: Vec<String>,
    /// The methods sent, in order, with their results.
    pub steps: Vec<(String, Value)>,
    /// What the flow waits for, when it stopped before `done`.
    pub waiting: Option<Value>,
    pub count: Value,
}

pub async fn flow_sequence(client: &Client, options: FlowOptions<'_>) -> Result<FlowRun, ClientError> {
    let mut steps = Vec::new();
    let mut phases: Vec<String> = Vec::new();
    let started = client.invoke(&options.start).await?;
    steps.push(("flow.start".to_string(), started.clone()));
    let id = started["id"].as_str().ok_or_else(|| ClientError::Protocol("flow.start gave no id".into()))?.to_string();
    for _ in 0..100 {
        let status = client.invoke(&FlowStatus { id: id.clone() }).await?;
        let phase = status["phase"].as_str().unwrap_or_default().to_string();
        if phases.last() != Some(&phase) {
            phases.push(phase.clone());
        }
        let stop = |waiting: Option<Value>, steps, phases| FlowRun {
            flow: id.clone(),
            phase: phase.clone(),
            phases,
            steps,
            waiting,
            count: status["count"].clone(),
        };
        if phase == "done" {
            return Ok(stop(None, steps, phases));
        }
        let waiting = &status["waiting"];
        if waiting.is_null() {
            let result = client.invoke(&FlowNext { id: id.clone(), ..Default::default() }).await?;
            steps.push(("flow.next".to_string(), result));
            continue;
        }
        match (waiting["what"].as_str(), waiting["act"].as_str()) {
            (Some("answer"), Some("flow.answer")) => {
                for question in waiting["questions"].as_array().into_iter().flatten() {
                    let Some(answer) = (options.answer)(question) else { return Ok(stop(Some(waiting.clone()), steps, phases)) };
                    let request = FlowAnswer { id: id.clone(), answer, question: question["id"].as_str().map(str::to_string), base: None };
                    steps.push(("flow.answer".to_string(), client.invoke(&request).await?));
                }
            }
            (Some("intent"), _) if options.intent.is_some() => {
                let request = FlowIntent {
                    id: id.clone(),
                    text: options.intent.clone().unwrap_or_default(),
                    key: Some(options.key.clone()),
                    ..Default::default()
                };
                steps.push(("flow.intent".to_string(), client.invoke(&request).await?));
            }
            (Some("approve"), _) => {
                let packet = waiting["packet"].as_str().ok_or_else(|| ClientError::Protocol("approve with no packet".into()))?.to_string();
                let request = FlowApprove { id: id.clone(), packet, key: Some(options.key.clone()), ..Default::default() };
                steps.push(("flow.approve".to_string(), client.invoke(&request).await?));
            }
            _ => return Ok(stop(Some(waiting.clone()), steps, phases)),
        }
    }
    Err(ClientError::Protocol(format!("{id} did not end in 100 steps")))
}
