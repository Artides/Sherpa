//! I2's live checks of the project model: `sherpa serve` of this repository on a copy of the sample, recorded model
//! answers, no platform tool. Plan, I2: "Proves" and "Negative tests".

use std::time::{Duration, Instant};

use ide_core::tree::{self, RowKind, TreeState};
use ide_core::{Connection, Session, SessionOptions, Settings, SigningState};
use sherpa_protocol::Signing;
use sherpa_testkit::Sample;

const LIMIT: Duration = Duration::from_secs(60);

fn options(sample: &Sample, settings: Settings) -> SessionOptions {
    SessionOptions {
        root: sample.root(),
        settings,
        repository: Some(sherpa_testkit::repository()),
        env: sample.env(),
        login_path: None,
        version: "test".into(),
    }
}

fn settings(watch: u32) -> Settings {
    Settings { watch_seconds: Some(watch), ..Default::default() }
}

async fn connected(session: &Session) -> std::sync::Arc<ide_core::Snapshot> {
    session
        .wait_for(LIMIT, |s| matches!(s.connection, Connection::Connected(_)) && !s.project.state.version.is_empty())
        .await
        .unwrap_or_else(|| panic!("not connected: {:?}", session.snapshot().connection))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sample_opens_with_its_tree_and_signing_says_why_it_is_off() {
    let sample = Sample::copy().unwrap();
    let session = Session::open(options(&sample, settings(30)));
    let snapshot = connected(&session).await;
    let Connection::Connected(c) = &snapshot.connection else { unreachable!() };
    assert_eq!(c.protocol, "1.1.0");
    // The repository's build when `dist/` is current, else its sources (plan 7.1).
    assert!(
        matches!(c.found_by, sherpa_client::Discovery::RepositorySources | sherpa_client::Discovery::RepositoryBuild),
        "{:?}",
        c.found_by
    );
    let project = &snapshot.project;
    assert!(project.has_sherpa);
    assert_eq!(project.state.irs.len(), 4);
    assert_eq!(project.generated.keys().collect::<Vec<_>>(), vec!["android", "ios"]);
    assert!(project.drift.is_empty(), "the sample is committed with no drift");
    assert!(project.needs_you() >= 1, "the brief's open question waits for the product owner");

    let rows = tree::rows(project, &TreeState::default());
    for key in ["brief:notes", "ir:notes.app", "ir:notes.feature", "ir:notes.note-store", "generated:ios", "generated:android"] {
        assert!(rows.iter().any(|r| r.key == key), "{key} in the tree");
    }
    let feature = rows.iter().find(|r| r.key == "ir:notes.feature").unwrap();
    assert_eq!(feature.detail.as_deref(), Some("0.2.0 · frozen"));

    // The sample has no approvers file (plan 5.3): signing is off, with the engine's reason.
    let key = sample.root().join("fixtures").join("recording.yaml");
    match project.signing(Signing::Local, Some(&key)) {
        SigningState::Disabled { reason } => assert!(reason.contains("there is no approvers file"), "{reason}"),
        SigningState::Enabled { .. } => panic!("signing must be off on the sample"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_made_in_a_terminal_appears_within_the_watch_interval() {
    let sample = Sample::copy().unwrap();
    let watch = 1;
    let session = Session::open(options(&sample, settings(watch)));
    let before = connected(&session).await;
    assert!(before.project.state.irs.iter().all(|i| !i.is_draft()));

    let (code, output) = sample.cli(&["ir", "bump", "notes.feature", "patch"]).unwrap();
    assert_eq!(code, 0, "{output}");
    let bumped = Instant::now();
    let after = session
        .wait_for(LIMIT, |s| s.project.state.irs.iter().any(|i| i.id == "notes.feature" && i.is_draft()))
        .await
        .expect("the draft appears");
    let took = bumped.elapsed();
    assert!(took <= Duration::from_secs(u64::from(watch) + 2), "seen after {took:?}, the watch interval is {watch} s");
    assert_eq!(after.last_change_by.as_deref(), Some("outside"));
    let rows = tree::rows(&after.project, &TreeState::default());
    let feature = rows.iter().find(|r| r.key == "ir:notes.feature").unwrap();
    assert_eq!(feature.detail.as_deref(), Some("0.2.1 · draft"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hand_edit_of_generated_code_shows_a_drift_mark() {
    let sample = Sample::copy().unwrap();
    // The engine's own check is every 30 s: the mark must come from the IDE's file notifications (F-05).
    let session = Session::open(options(&sample, settings(30)));
    connected(&session).await;
    let path = "generated/ios/App/Notes/NotesApp.swift";
    let file = sample.root().join(path);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text + "\n// a hand edit\n").unwrap();
    let edited = Instant::now();
    let snapshot = session.wait_for(LIMIT, |s| s.project.drift_of(path).is_some()).await.expect("drift is reported");
    assert!(edited.elapsed() < Duration::from_secs(5), "seen after {:?}", edited.elapsed());
    let entry = snapshot.project.drift_of(path).unwrap();
    assert_eq!(entry.state, "edited");
    assert!(entry.restorable);

    let mut state = TreeState::default();
    let rows = tree::rows(&snapshot.project, &state);
    let target = rows.iter().find(|r| r.key == "generated:ios").unwrap();
    assert_eq!(target.marks[0].word, "1 drifted");
    state.reveal(path);
    let rows = tree::rows(&snapshot.project, &state);
    let row = rows.iter().find(|r| r.key == format!("file:{path}")).unwrap();
    assert_eq!(row.marks[0].word, "edited");
    assert_eq!(row.marks[0].glyph, tree::Glyph::Warning);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_with_no_sherpa_folder_is_said_so() {
    let sample = Sample::copy().unwrap();
    let empty = tempfile::tempdir().unwrap();
    let mut options = options(&sample, settings(30));
    options.root = empty.path().to_path_buf();
    let session = Session::open(options);
    let snapshot = connected(&session).await;
    assert!(!snapshot.project.has_sherpa);
    let rows = tree::rows(&snapshot.project, &TreeState::default());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].kind, RowKind::Message);
    assert!(!empty.path().join(".sherpa").exists(), "opening a folder writes nothing");
}

#[tokio::test(flavor = "multi_thread")]
async fn no_engine_gives_instructions_not_a_crash() {
    let sample = Sample::copy().unwrap();
    let settings = Settings { node: Some("/nonexistent/node".into()), ..settings(30) };
    let session = Session::open(options(&sample, settings));
    let snapshot = session.wait_for(LIMIT, |s| matches!(s.connection, Connection::NotFound { .. })).await.expect("not found");
    let Connection::NotFound { message } = &snapshot.connection else { unreachable!() };
    assert!(message.contains("Node"), "{message}");

    let settings = Settings { engine_command: Some(vec!["/nonexistent/sherpa".into()]), ..Default::default() };
    let session = Session::open(options(&sample, settings));
    let snapshot = session.wait_for(LIMIT, |s| matches!(s.connection, Connection::NotFound { .. })).await.expect("not found");
    let Connection::NotFound { message } = &snapshot.connection else { unreachable!() };
    assert!(message.contains("could not be started") && message.contains("/nonexistent/sherpa"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_engine_that_exits_is_shown_with_its_errors_and_restarts_on_request() {
    let sample = Sample::copy().unwrap();
    let session = Session::open(options(&sample, settings(30)));
    connected(&session).await;
    session.client().expect("a connection").kill().await.unwrap();
    let snapshot = session.wait_for(LIMIT, |s| matches!(s.connection, Connection::Exited { .. })).await.expect("exited is shown");
    assert!(session.client().is_none());
    // The model stays as it was, to read while the engine is down.
    assert_eq!(snapshot.project.state.irs.len(), 4);
    // Nothing restarts on its own.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(matches!(session.snapshot().connection, Connection::Exited { .. }));
    session.restart();
    let revision = snapshot.revision;
    let again = session
        .wait_for(LIMIT, |s| s.revision > revision && matches!(s.connection, Connection::Connected(_)))
        .await
        .expect("connected again");
    assert_eq!(again.project.state.irs.len(), 4);

    // An engine that dies before it answers: its standard error is shown.
    let script = "process.stderr.write('the engine failed to load\\n'); process.exit(3)";
    let settings = Settings { engine_command: Some(vec!["node".into(), "-e".into(), script.into()]), ..Default::default() };
    let session = Session::open(options(&sample, settings));
    let snapshot = session.wait_for(LIMIT, |s| matches!(s.connection, Connection::Exited { .. })).await.expect("exited");
    let Connection::Exited { stderr, .. } = &snapshot.connection else { unreachable!() };
    assert!(stderr.iter().any(|l| l.contains("the engine failed to load")), "{stderr:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_engine_of_another_protocol_major_is_named() {
    let sample = Sample::copy().unwrap();
    // A stand-in engine that speaks protocol 2: it answers the handshake as `sherpa serve` does to a client of 1.x.
    let script = r#"
        const rl = require('readline').createInterface({ input: process.stdin });
        rl.on('line', (line) => {
          const m = JSON.parse(line);
          process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: m.id,
            error: { code: -32003, message: 'this server speaks protocol 2.0.0', data: { server: '2.0.0', exit: 2 } } }) + '\n');
        });
    "#;
    let settings = Settings { engine_command: Some(vec!["node".into(), "-e".into(), script.into()]), ..Default::default() };
    let session = Session::open(options(&sample, settings));
    let snapshot = session.wait_for(LIMIT, |s| matches!(s.connection, Connection::HelloFailed { .. })).await.expect("refused");
    let Connection::HelloFailed { server, message } = &snapshot.connection else { unreachable!() };
    assert_eq!(server.as_deref(), Some("2.0.0"), "{message}");
}
