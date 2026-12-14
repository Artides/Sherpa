//! I5's code editor, diff and flow B start against the real engine: `sherpa serve` of this repository on a copy of the
//! sample, prepared with `approvers.simulate` and Q-1 answered (plan 0.5, N-1), recorded model answers only. Under the
//! file-write audit, the only project files the IDE writes are the ones the person saved.
//!
//! A spawned engine has no recorded answer for the diff reader and no iOS destination for a build (F-10), so these flows
//! stop where the report says; the paths to `done` are in `code_flows.rs`, on scripts (decision 0004).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use ide_core::acts::{ActError, Acts};
use ide_core::code::{self, CodeMode, CodeStart, Desk, Editable, SaveError};
use serde_json::json;
use sherpa_client::Client;
use sherpa_testkit::{Audit, Sample};

const MODEL: &str = "generated/ios/Sources/NotesFeature/NoteEditModel.swift";
const TOKENS: &str = "generated/ios/Sources/NotesFeature/MotionTokens.swift";

struct Live {
    sample: Sample,
    client: Arc<Client>,
    acts: Acts,
    audit: Audit,
    desk: Desk,
    _data: tempfile::TempDir,
}

async fn live() -> Live {
    let sample = Sample::copy().unwrap();
    let client = sample.serve(0).expect("serve");
    client.hello("test", None).await.expect("hello");
    let key: PathBuf = sample.prepare(&client).await.expect("prepare the copy");
    let client = Arc::new(client);
    let audit = Audit::start(&sample.root(), &client);
    let acts = Acts::new(client.clone(), &sample.root(), Some(key));
    let data = tempfile::tempdir().unwrap();
    let desk = Desk::new(&sample.root(), data.path());
    Live { sample, client, acts, audit, desk, _data: data }
}

fn roots() -> BTreeMap<String, String> {
    [("ios".to_string(), "generated/ios".to_string()), ("android".to_string(), "generated/android".to_string())].into()
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(root).output().expect("git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

impl Live {
    /// Opens, unlocks and saves an edit of a generated file, as the person does in the editor.
    async fn edit(&self, path: &str, change: impl Fn(&str) -> String) -> String {
        let open = self.acts.open_code(&self.desk, path, &roots(), None).await.expect("open");
        assert!(matches!(open.editable, Editable::Locked(_)), "{:?}", open.editable);
        assert!(!open.writable(), "read-only until unlocked");
        let unlocked = self.acts.unlock(&self.desk, &open).await.expect("unlock");
        assert!(unlocked.snapshot.as_ref().is_some_and(|s| s.is_engines()), "the sample's code is the engine's bytes");
        let text = change(&unlocked.text);
        assert_ne!(text, unlocked.text, "the edit changes the file");
        self.desk.save(&unlocked, &text).expect("save");
        text
    }

    /// The project files that changed with no call of the engine naming them: in these tests, only what the person saved.
    async fn unexplained(&self) -> Vec<String> {
        self.audit.unexplained().await
    }
}

fn model_edit(text: &str) -> String {
    text.replacen("      title = value\n", "      title = value\n      failure = \"\"\n", 1)
}

fn token_edit(text: &str) -> String {
    text.replacen("duration: 0.3)", "duration: 0.45)", 1)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hand_edit_is_saved_first_then_starts_flow_b_with_the_diff_shown() {
    let l = live().await;
    let saved = l.edit(MODEL, model_edit).await;
    let shown = l.desk.diff("ios");
    assert_eq!(ide_editor::diff::files_of(&shown.text), vec!["Sources/NotesFeature/NoteEditModel.swift"]);
    assert!(shown.text.contains("+      failure = \"\"\n"), "{}", shown.text);
    let start = CodeStart { target: "ios".into(), intent: None, mode: CodeMode::InPlace };
    let started = l.acts.start_code_flow(&l.desk, "generated/ios", &shown, &start).await.expect("flow.start");
    let id = started["id"].as_str().unwrap().to_string();

    // The diff sent is the diff shown, byte for byte, and the edit was on disk before flow.start.
    let sent = l.acts.sent().into_iter().find(|s| s.method == "flow.start").unwrap();
    assert_eq!(sent.params["diff"].as_str().unwrap().as_bytes(), shown.text.as_bytes());
    assert_eq!(std::fs::read_to_string(l.sample.root().join(MODEL)).unwrap(), saved);

    let observed = l.acts.observe(&id).await.unwrap();
    assert_eq!((observed.status.flow.as_deref(), observed.status.phase.as_str()), (Some("B"), "diff"));
    assert_eq!(observed.status.next.as_deref(), Some("read"), "the diff reader comes next");
    assert_eq!(observed.status.change["files"], json!(["Sources/NotesFeature/NoteEditModel.swift"]));

    // The files of the open code flow are read-only in the editor until its Result (decision 0002).
    let flows = l.acts.code_flow_files().await.unwrap();
    assert_eq!(flows.get(&id).map(|(t, f)| (t.as_str(), f.len())), Some(("ios", 1)));
    let again = l.acts.open_code(&l.desk, MODEL, &roots(), Some(&id)).await.unwrap();
    assert!(matches!(again.editable, Editable::Never(ref w) if w.contains(&id)));

    // The reader is a model call the sample's recording does not hold (F-10): the step fails and says so.
    let failed = l.acts.next(&observed, None, None).await.expect_err("no recorded reader");
    assert!(failed.to_string().contains("recording has no answer"), "{failed}");

    assert_eq!(l.unexplained().await, vec![MODEL.to_string()], "the IDE wrote only the person's save");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_value_edit_takes_the_token_route_with_no_behavior() {
    let l = live().await;
    l.edit(TOKENS, token_edit).await;
    let open = l.acts.open_code(&l.desk, TOKENS, &roots(), None).await.unwrap();
    assert!(matches!(open.editable, Editable::Locked(ref u) if !u.hand_acts), "a template unit: no hand-code acts (0003)");
    let shown = l.desk.diff("ios");
    let start = CodeStart { target: "ios".into(), intent: None, mode: CodeMode::InPlace };
    let id = l.acts.start_code_flow(&l.desk, "generated/ios", &shown, &start).await.unwrap()["id"].as_str().unwrap().to_string();
    let s = l.acts.observe(&id).await.unwrap().status;
    assert_eq!(s.change["route"], json!("token"));
    assert_eq!(s.change["ladder"][0], json!({"rung": "token", "outcome": "taken"}));
    assert_eq!(s.change["token"]["file"], json!(".sherpa/tokens/motion.tokens.json"));
    // No intent, no Behavior: straight to the Result packet.
    assert_eq!((s.phase.as_str(), s.next.as_deref()), ("g2", Some("result-packet")));
    assert!(s.waiting.is_none());
    assert!(!code::asks_fate(&s), "a token edit has no fate to choose");
    // The Result's preparation builds the code, which a spawned engine cannot do here (F-10): not run.
    assert_eq!(l.unexplained().await, vec![TOKENS.to_string()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn discard_restores_the_engines_bytes_after_naming_the_files() {
    let l = live().await;
    let engine = std::fs::read_to_string(l.sample.root().join(MODEL)).unwrap();
    l.edit(MODEL, model_edit).await;
    let drift = l.acts.drift(Some("ios")).await.unwrap();
    let names = code::discard_names(&drift, &l.desk, "ios");
    // A copy holds no cache, as a clean clone: the engine cannot put a model unit's bytes back (F-08), the IDE's snapshot can.
    assert_eq!(names, vec![code::Discarded { path: MODEL.into(), back: code::Back::FromSnapshot }], "{drift:?}");
    let out = l.acts.discard(&l.desk, "ios", &names).await.expect("drift.restore");
    assert_eq!(out["fromSnapshot"], json!([MODEL]), "{out}");
    assert_eq!(std::fs::read_to_string(l.sample.root().join(MODEL)).unwrap(), engine, "the engine's bytes are back");
    assert!(l.desk.snapshots.list("ios").is_empty(), "the snapshot of a restored file goes");
    assert!(l.desk.diff("ios").is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn declare_marks_the_edit_in_progress_and_the_engine_refuses_it_on_a_template_unit() {
    let l = live().await;
    l.edit(MODEL, model_edit).await;
    let declared = l.acts.declare("ios", "Sources/NotesFeature/NoteEditModel.swift", Some("trying a fix")).await.expect("declare");
    assert_eq!(declared["state"], json!("in-change"), "{declared}");
    let plan = l.acts.plan("ios").await.unwrap();
    assert_eq!(plan.unit("Sources/NotesFeature/NoteEditModel.swift").unwrap().state, "in-change");

    l.edit(TOKENS, token_edit).await;
    let refused = l.acts.declare("ios", "Sources/NotesFeature/MotionTokens.swift", None).await.expect_err("a template unit");
    assert!(matches!(refused, ActError::Failed(ref f) if f.message.contains("template")), "{refused}");
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_a_file_that_moved_on_disk_and_never_writes_the_engines_files() {
    let l = live().await;
    let open = l.acts.open_code(&l.desk, MODEL, &roots(), None).await.unwrap();
    let unlocked = l.acts.unlock(&l.desk, &open).await.unwrap();
    // A terminal changes the file after the editor read it.
    std::fs::write(l.sample.root().join(MODEL), format!("{}// terminal\n", unlocked.text)).unwrap();
    assert!(matches!(l.desk.save(&unlocked, "mine"), Err(SaveError::Moved { .. })));
    let record = l.acts.open_code(&l.desk, ".sherpa/ir/notes.feature.yaml", &roots(), None).await.unwrap();
    assert!(matches!(l.desk.save(&record, "x"), Err(SaveError::NotEditable(_))));
    let lock = l.acts.open_code(&l.desk, "generated/ios/sherpa.lock.json", &roots(), None).await.unwrap();
    assert!(matches!(lock.editable, Editable::Never(_)));
    assert!(l.acts.unlock(&l.desk, &lock).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn worktree_mode_is_refused_with_other_changes_and_its_flow_is_driven_through_a_second_connection() {
    let l = live().await;
    let root = l.sample.root();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "-A"]);
    git(&root, &["-c", "user.email=ide@test", "-c", "user.name=ide", "commit", "-qm", "the copy"]);
    l.edit(MODEL, model_edit).await;
    // Another uncommitted change in the target's folder: the worktree starts from HEAD, so it is refused with the reason.
    let other = root.join("generated/ios/Sources/NotesFeature/Strings.swift");
    let before = std::fs::read_to_string(&other).unwrap();
    std::fs::write(&other, format!("{before}// another edit\n")).unwrap();
    let shown = l.desk.diff("ios");
    let dir = root.parent().unwrap().join("worktree");
    let start = CodeStart {
        target: "ios".into(),
        intent: Some("A new title clears the failure notice.".into()),
        mode: CodeMode::Worktree(dir.clone()),
    };
    let refused = l.acts.start_code_flow(&l.desk, "generated/ios", &shown, &start).await.expect_err("other changes");
    assert!(matches!(refused, ActError::Refused(ref w) if w.contains("Strings.swift")), "{refused}");
    assert!(!l.acts.sent().iter().any(|s| s.method == "flow.start"), "nothing sent");
    std::fs::write(&other, before).unwrap();

    let started = l.acts.start_code_flow(&l.desk, "generated/ios", &shown, &start).await.expect("worktree flow");
    let id = started["id"].as_str().unwrap().to_string();
    assert!(dir.join("generated/ios/Sources/NotesFeature/NoteEditModel.swift").is_file(), "the worktree exists");
    let applied = std::fs::read_to_string(dir.join(MODEL)).unwrap();
    assert!(applied.contains("      failure = \"\"\n"), "the engine applied the diff in the worktree");

    // The flow lives in the worktree: a second engine on that folder, a second connection (rule 3.13).
    let mut spawn = l.sample.spawn(0).unwrap();
    spawn.root = dir.clone();
    let second = Arc::new(Client::spawn(&spawn).expect("second serve"));
    second.hello("test", None).await.expect("hello");
    let acts = Acts::new(second.clone(), &dir, None);
    let s = acts.observe(&id).await.expect("the flow, from the worktree's engine");
    assert_eq!((s.status.phase.as_str(), s.status.next.as_deref()), ("diff", Some("read")));
    drop(acts);
    if let Ok(second) = Arc::try_unwrap(second) {
        second.shutdown().await.ok();
    }
    let _ = &l.client;
}
