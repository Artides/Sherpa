//! I3's flow A against the real engine: `sherpa serve` of this repository on a copy of the sample, recorded model answers
//! (`SHERPA_RECORDING`), signatures only by the copy's simulated owner (`approvers.simulate`), never in the sample itself.
//! The recording and the missing stand-in tools (F-10) bound how far a flow goes here; where it stops is asserted, so a
//! change of the engine that moves the stop is seen.

use std::path::PathBuf;
use std::sync::Arc;

use ide_core::acts::{ActError, Acts};
use ide_core::flow::{self, Approve, History, Primary};
use serde_json::{Value, json};
use sherpa_testkit::Sample;

/// The developer's side of the sample's interview (`fixtures/interview.yaml`): its request and its answers, one per line.
fn interview(sample: &Sample) -> (String, Vec<String>) {
    let text = std::fs::read_to_string(sample.root().join("fixtures/interview.yaml")).unwrap();
    let request = text.lines().find_map(|l| l.strip_prefix("request: ")).unwrap().to_string();
    let answers = text.lines().filter_map(|l| l.strip_prefix("  - ")).map(String::from).collect();
    (request, answers)
}

/// A copy with no brief, no IR and no records: a project before its first interview.
fn before_the_interview(sample: &Sample) {
    let sherpa = sample.root().join(".sherpa");
    for made in ["ir", "briefs", "approvals", "findings", "views", "reports", "tests", "changes", "operations", "runs"] {
        let _ = std::fs::remove_dir_all(sherpa.join(made));
    }
}

async fn connect(sample: &Sample) -> (Arc<sherpa_client::Client>, PathBuf) {
    let client = sample.serve(0).expect("serve");
    client.hello("test", None).await.expect("hello");
    let simulated = client.call("approvers.simulate", json!({})).await.expect("a simulated owner on the copy");
    let key = PathBuf::from(simulated["key"].as_str().unwrap());
    (Arc::new(client), key)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_app_from_the_interview_signs_the_brief_and_stops_where_the_platform_tools_are_needed() {
    let sample = Sample::copy().unwrap();
    before_the_interview(&sample);
    let (request, mut answers) = interview(&sample);
    let (client, key) = connect(&sample).await;
    let acts = Acts::new(client.clone(), &sample.root(), Some(key.clone()));
    let started = acts.start(json!({"mode": "create", "brief": "notes", "request": request})).await.expect("start");
    let id = started["id"].as_str().unwrap().to_string();
    let mut phases = Vec::new();
    let mut signed = Vec::new();
    let mut history = History::default();
    let mut asked = 0;
    let stop = loop {
        let o = acts.observe(&id).await.expect("status");
        assert!(o.version.is_some(), "the record's version is read with the status");
        if phases.last() != Some(&o.status.phase) {
            phases.push(o.status.phase.clone());
        }
        match flow::primary(&o.status) {
            Primary::RunNext { .. } => match acts.next(&o, None, None).await {
                Ok(_) => history.clear(),
                Err(ActError::Failed(f)) => {
                    history.push(f);
                    if history.failures.len() == 2 {
                        break (o, history.clone());
                    }
                }
                Err(e) => panic!("{e}"),
            },
            Primary::Answer { questions } => {
                asked += 1;
                assert_eq!(questions[0].by, "interviewer");
                acts.answer(&o, &questions[0].id, &answers.remove(0)).await.expect("answer");
            }
            Primary::Approve { what, packet } => {
                let mut shown = acts.packet(&o, None).await.expect("packet");
                assert_eq!(shown.hash, packet, "gate.packet's hash is the one the flow waits on");
                assert!(shown.text.contains("Open questions (1)"), "{}", shown.text);
                assert!(shown.cannot_sign(Some(&packet)).is_some());
                shown.read_to_end = true;
                acts.approve(&o, &shown).await.expect("signed by the simulated owner");
                signed.push(what);
            }
            other => panic!("unexpected {other:?} at {}", o.status.phase),
        }
    };
    assert_eq!(asked, 8, "every interviewer question was shown and answered by the person's words");
    assert_eq!(signed, vec![Approve::Brief]);
    assert_eq!(phases, vec!["interview", "g1", "ir", "g2"]);
    // The Result is prepared in a copy that builds each target: without the platform tools (F-10) it fails, twice the same,
    // and the panel says the flow is stalled, with the engine's words.
    let (o, history) = stop;
    assert_eq!(o.status.next.as_deref(), Some("result-packet"));
    let view = flow::view(&o.status, Some(&history), None);
    let stalled = view.stalled.expect("a stall");
    assert!(stalled.contains("destination"), "{stalled}");
    // The cost and the count are read for the panel.
    let cost = acts.cost(&id).await.unwrap();
    let count = acts.count(&id).await.unwrap();
    assert_eq!(cost.people.decisions, count.decisions);
    // Every signing act carried the key as a path; no answer carried one.
    for s in acts.sent() {
        let has_key = s.params.get("key").is_some();
        assert_eq!(has_key, s.method == "flow.approve" || s.method == "flow.start", "{}: {}", s.method, s.params);
        if has_key {
            assert_eq!(s.params["key"], json!(key.to_string_lossy()));
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_base_the_ide_reads_is_the_engines_and_a_terminal_act_makes_it_stale() {
    let sample = Sample::copy().unwrap();
    before_the_interview(&sample);
    let (request, answers) = interview(&sample);
    let (client, key) = connect(&sample).await;
    let acts = Acts::new(client.clone(), &sample.root(), Some(key));
    let id = acts.start(json!({"mode": "create", "brief": "notes", "request": request})).await.unwrap()["id"].as_str().unwrap().to_string();
    let o = acts.observe(&id).await.unwrap();
    acts.next(&o, None, None).await.expect("the version the IDE computed is the engine's: the write was accepted");
    let o = acts.observe(&id).await.unwrap();
    let Primary::Answer { questions } = flow::primary(&o.status) else { panic!("{:?}", o.status) };
    // The terminal answers first (a second window would do the same).
    let (code, out) = sample.cli(&["flow", "answer", &id, &answers[0], "--question", &questions[0].id]).unwrap();
    assert_eq!(code, 0, "{out}");
    // In the interview the answer goes to the transcript, not the record, so the base still matches (F-15): the engine
    // refuses because the flow no longer waits, and the IDE says the flow moved.
    let err = acts.answer(&o, &questions[0].id, "my words in the IDE").await.expect_err("stale");
    assert!(matches!(&err, ActError::Moved(m) if m.contains("does not wait for an answer")), "{err:?}");
    // The record moves with the next machine step: an act based on the old version is then refused with -32001.
    let moved = acts.observe(&id).await.unwrap();
    acts.next(&moved, None, None).await.unwrap();
    let err = acts.next(&moved, None, None).await.expect_err("stale base");
    let ActError::Conflict(c) = &err else { panic!("{err:?}") };
    assert_eq!(c.artifact, id);
    assert_eq!(Some(c.base.as_str()), moved.version.as_deref());
    assert_ne!(c.live, Some(c.base.clone()));
    // Not retried: the IDE's words were sent once.
    let again = acts.observe(&id).await.unwrap();
    assert_eq!(acts.sent().iter().filter(|s| s.method == "flow.answer").count(), 1);
    let _ = again;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_typed_intent_on_the_frozen_feature_stalls_when_the_scenario_writer_adds_nothing() {
    // The recording's scenario writer proposes the sample's own scenarios, which the engine refuses as already there; the
    // flow then asks to revise a draft that does not exist, every time (follow-up F-14). The IDE shows a stall, not a loop.
    let sample = Sample::copy().unwrap();
    let (client, key) = connect(&sample).await;
    let acts = Acts::new(client, &sample.root(), Some(key.clone()));
    let started = acts
        .start(json!({"mode": "spec", "ir": "notes.feature", "intent": "An archived note can be looked at later.", "key": key.to_string_lossy()}))
        .await
        .expect("the intent is signed at the start");
    let id = started["id"].as_str().unwrap().to_string();
    let mut history = History::default();
    for _ in 0..6 {
        let o = acts.observe(&id).await.unwrap();
        assert!(o.status.waiting.is_none());
        if let Err(e) = acts.next(&o, None, None).await {
            history.push(e.failure().cloned().expect("an engine failure"));
        }
        if let Some(why) = history.stalled(&o.status) {
            assert!(why.contains("no draft of notes.feature to revise"), "{why}");
            return;
        }
    }
    panic!("no stall seen: {:?}", history.failures);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hash_that_is_not_waiting_packet_never_reaches_the_engine_and_the_engine_refuses_it_too() {
    let sample = Sample::copy().unwrap();
    before_the_interview(&sample);
    let (request, answers) = interview(&sample);
    let (client, key) = connect(&sample).await;
    let acts = Acts::new(client.clone(), &sample.root(), Some(key.clone()));
    let id = acts.start(json!({"mode": "create", "brief": "notes", "request": request})).await.unwrap()["id"].as_str().unwrap().to_string();
    let mut answers = answers.into_iter();
    let o = loop {
        let o = acts.observe(&id).await.unwrap();
        match flow::primary(&o.status) {
            Primary::RunNext { .. } => {
                acts.next(&o, None, None).await.unwrap();
            }
            Primary::Answer { questions } => {
                acts.answer(&o, &questions[0].id, &answers.next().unwrap()).await.unwrap();
            }
            Primary::Approve { .. } => break o,
            other => panic!("{other:?}"),
        }
    };
    let mut shown = acts.packet(&o, None).await.unwrap();
    shown.read_to_end = true;
    shown.hash = "sha256:0000".into();
    assert!(matches!(acts.approve(&o, &shown).await, Err(ActError::Refused(_))));
    assert!(acts.sent().iter().all(|s| s.method != "flow.approve"));
    // Forced past the IDE, the engine refuses it as well, and the flow still waits on its packet.
    let forced = client.call("flow.approve", json!({"id": id, "packet": "sha256:0000", "key": key.to_string_lossy()})).await;
    assert!(forced.is_err(), "{forced:?}");
    let after: Value = client.call("flow.status", json!({"id": id})).await.unwrap();
    assert_eq!(after["waiting"]["approve"], "brief");
}
