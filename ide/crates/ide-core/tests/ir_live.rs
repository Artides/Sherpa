//! I4's IR view and edit against the real engine: `sherpa serve` of this repository on a copy of the sample, prepared with
//! `approvers.simulate` and Q-1 answered (plan 0.5, N-1), recorded model answers only. Every scenario runs under the
//! file-write audit: the IDE writes no file of the project.

use std::path::PathBuf;
use std::sync::Arc;

use ide_core::acts::{ActError, Acts};
use ide_core::flow::{self, History, Primary};
use ide_core::ir::{Door, EditOp, ElementEdit, IrDoc, RenameError, RenameNext, Shown};
use serde_json::{Value, json};
use sherpa_testkit::{Audit, Sample};

struct Live {
    sample: Sample,
    client: Arc<sherpa_client::Client>,
    acts: Acts,
    audit: Audit,
}

async fn live() -> Live {
    let sample = Sample::copy().unwrap();
    let client = sample.serve(0).expect("serve");
    client.hello("test", None).await.expect("hello");
    let key: PathBuf = sample.prepare(&client).await.expect("prepare the copy");
    let client = Arc::new(client);
    let audit = Audit::start(&sample.root(), &client);
    let acts = Acts::new(client.clone(), &sample.root(), Some(key));
    Live { sample, client, acts, audit }
}

impl Live {
    async fn assert_wrote_nothing(&self) {
        let unexplained = self.audit.unexplained().await;
        assert!(unexplained.is_empty(), "files changed that no call of the engine wrote: {unexplained:?}");
    }

    fn sent(&self, method: &str) -> usize {
        self.acts.sent().iter().filter(|s| s.method == method).count()
    }

    /// Opens the next minor version of the frozen feature, as "Open next version…" does, and reads the draft.
    async fn draft(&self) -> IrDoc {
        let frozen = self.acts.ir_read("notes.feature").await.unwrap();
        self.acts.ir_bump(&frozen, "minor").await.expect("bump");
        self.acts.ir_read("notes.feature").await.unwrap()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_harness_answers_q1_on_the_copy() {
    let l = live().await;
    let state = l.client.call("workspace.state", json!({})).await.unwrap();
    let brief = state["briefs"].as_array().unwrap().iter().find(|b| b["id"] == "notes").unwrap().clone();
    assert!(!brief["openQuestions"].as_array().unwrap().iter().any(|q| q["id"] == "Q-1"), "{brief}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frozen_file_is_read_only_and_ir_edit_on_it_surfaces_the_refusal() {
    let l = live().await;
    let doc = l.acts.ir_read("notes.feature").await.unwrap();
    assert_eq!(doc.read.status, "frozen");
    assert!(!doc.editable());
    assert_eq!(doc.strip().door, Door::OpenNextVersion);
    // The edit is not offered...
    assert!(ElementEdit::open(&doc, "screens/NoteList").is_none());
    // ...and refused before sending when forced through the IDE.
    let op = EditOp::Replace { at: "screens/NoteList/title".into(), yaml: "All notes".into() };
    assert!(matches!(l.acts.ir_edit(&doc, std::slice::from_ref(&op)).await, Err(ActError::Refused(_))));
    assert_eq!(l.sent("ir.edit"), 0);
    // Forced past the IDE, the engine refuses it too, with its own words.
    let forced = l
        .client
        .call("ir.edit", json!({"id": "notes.feature", "operations": [op.to_json(&doc.read.path)], "base": doc.read.file_version}))
        .await
        .unwrap_err();
    assert!(forced.to_string().contains("open a new version first"), "{forced}");
    // The older frozen versions are read from their copies (F-16).
    let old = l.acts.ir_show(&doc, &Shown::Frozen("0.1.0".into())).await.unwrap();
    assert!(old.text.contains("version: 0.1.0"));
    assert_eq!(old.strip().door, Door::BackToWorking);
    assert!(!old.editable());
    let md = l.acts.ir_markdown("notes.feature").await.unwrap();
    assert!(md.contains("\n# Notes\n"), "the Markdown view");
    l.assert_wrote_nothing().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn bump_shows_the_impact_report_and_an_element_edit_becomes_ir_edit_operations_that_replay() {
    let l = live().await;
    let frozen = l.acts.ir_read("notes.feature").await.unwrap();
    let bumped = l.acts.ir_bump(&frozen, "minor").await.expect("bump");
    assert_eq!(bumped.version, "0.3.0");
    let lines = bumped.lines();
    assert_eq!(lines[0], "notes.feature 0.2.0 → 0.3.0 (minor)");
    assert!(lines.iter().any(|l| l.starts_with("Requires it: notes.app 0.2.0 (frozen): back to G2")), "{lines:?}");
    assert!(bumped.report_text.as_deref().is_some_and(|t| t.contains("dependents")), "the report is read: {:?}", bumped.report);

    let draft = l.acts.ir_read("notes.feature").await.unwrap();
    assert!(draft.editable());
    assert_eq!(draft.strip().door, Door::EditElement);
    let mut edit = ElementEdit::open(&draft, "screens/NoteList/viewState/states/loaded").expect("an element of the draft");
    assert_eq!(edit.text, "{id: loaded, title: Loaded, description: The notes are shown.}");
    edit.text = "{id: loaded, title: Shown, description: The notes are shown.}".into();
    let outcome = l.acts.ir_edit(&draft, &edit.operations().unwrap()).await.expect("ir.edit");
    assert_eq!((outcome.applied, outcome.ok), (1, true), "{outcome:?}");
    assert!(outcome.refused.is_empty() && outcome.diagnostics.is_empty(), "{outcome:?}");
    // The engine wrote the file, and recorded the edit: the draft still replays.
    let after = l.acts.ir_read("notes.feature").await.unwrap();
    assert_ne!(after.read.file_version, draft.read.file_version);
    // The engine writes the value back in its own style (block, not the flow form typed): what it holds is the edit.
    assert_eq!(
        after.outline.text_of("screens/NoteList/viewState/states/loaded").unwrap(),
        "id: loaded\ntitle: Shown\ndescription: The notes are shown."
    );
    let replay = l.acts.ir_replay(Some("notes.feature")).await.unwrap();
    assert_eq!(replay["ok"], true, "{replay}");
    // ir.check ran after the applied edit (plan 7.5).
    let methods: Vec<String> = l.acts.sent().into_iter().map(|s| s.method).collect();
    let at = methods.iter().position(|m| m == "ir.edit").unwrap();
    assert_eq!(methods[at + 1], "ir.check");
    // Each write carried the version of the file it was read from.
    let edits: Vec<Value> = l.acts.sent().into_iter().filter(|s| s.method == "ir.edit").map(|s| s.params).collect();
    assert_eq!(edits[0]["base"], json!(draft.read.file_version));
    assert!(l.audit.engine_wrote().contains(".sherpa/ir/notes.feature.yaml"));
    l.assert_wrote_nothing().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_refused_by_the_schema_changes_nothing_and_leaves_the_buffer_as_typed() {
    let l = live().await;
    let draft = l.draft().await;
    let mut edit = ElementEdit::open(&draft, "screens/NoteList/viewState/states/loaded").unwrap();
    edit.text = "{id: loaded, title: Shown, colour: blue, description: The notes are shown.}".into();
    let typed = edit.text.clone();
    let outcome = l.acts.ir_edit(&draft, &edit.operations().unwrap()).await.expect("answered");
    assert_eq!((outcome.applied, outcome.ok), (0, false));
    assert!(outcome.refused.iter().any(|r| r.contains("colour")), "{outcome:?}");
    assert_eq!(edit.text, typed, "the buffer keeps what the person typed");
    let again = l.acts.ir_read("notes.feature").await.unwrap();
    assert_eq!(again.read.file_version, draft.read.file_version, "nothing was written");
    l.assert_wrote_nothing().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stale_base_on_ir_edit_surfaces_both_versions_and_is_not_retried() {
    let l = live().await;
    let draft = l.draft().await;
    // The terminal edits the draft after the view read it.
    let ops = l.sample.root().join("..").join("ops.yaml");
    std::fs::write(&ops, "- op: replace\n  at: screens/NoteList/title\n  yaml: All notes\n").unwrap();
    let (code, out) = l.sample.cli(&["ir", "edit", "notes.feature", ops.to_str().unwrap()]).unwrap();
    assert_eq!(code, 0, "{out}");
    let mut edit = ElementEdit::open(&draft, "screens/NoteList/viewState/states/loaded").unwrap();
    edit.text = "{id: loaded, title: Shown, description: The notes are shown.}".into();
    match l.acts.ir_edit(&draft, &edit.operations().unwrap()).await {
        Err(ActError::Conflict(c)) => {
            assert_eq!(Some(c.base), draft.read.file_version);
            assert!(c.live.is_some_and(|v| Some(v) != draft.read.file_version));
        }
        other => panic!("expected -32001, got {other:?}"),
    }
    assert_eq!(l.sent("ir.edit"), 1, "not retried");
    // Reading again shows the terminal's edit; the person redoes theirs on it.
    let again = l.acts.ir_read("notes.feature").await.unwrap();
    assert_eq!(again.outline.text_of("screens/NoteList/title").unwrap(), "All notes");
}

#[tokio::test(flavor = "multi_thread")]
async fn rename_applies_and_lists_what_changed() {
    let l = live().await;
    let draft = l.draft().await;
    let preview = l.acts.ir_refs("notes.feature", "listNotes").await.unwrap().preview();
    assert!(!preview.changes.is_empty() && preview.frozen.is_empty(), "{preview:?}");
    let renamed = l.acts.ir_rename(&draft, "listNotes", "listAll").await.expect("renamed");
    assert_eq!((renamed.from.as_str(), renamed.to.as_str()), ("listNotes", "listAll"));
    assert!(renamed.files.contains(&".sherpa/ir/notes.feature.yaml".to_string()), "{renamed:?}");
    assert!(renamed.changed.len() >= preview.changes.len().min(1));
    let after = l.acts.ir_read("notes.feature").await.unwrap();
    assert!(after.outline.get("useCases/listAll").is_some());
    assert_eq!(l.acts.ir_replay(Some("notes.feature")).await.unwrap()["ok"], true);
    l.assert_wrote_nothing().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_rename_rule_the_engine_gives_shows_its_own_message_and_next_act() {
    let l = live().await;
    let draft = l.draft().await;
    let refused = |r: Result<_, RenameError>| match r {
        Err(RenameError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    };
    let frozen_domain = l.acts.ir_read("notes.domain").await.unwrap();
    let cases = [
        (refused(l.acts.ir_rename(&frozen_domain, "Note", "Item").await), "rename/frozen", RenameNext::OpenNextVersion),
        (refused(l.acts.ir_rename(&draft, "createNote", "editNote").await), "rename/collision", RenameNext::ChooseAnotherName),
        (refused(l.acts.ir_rename(&draft, "createNote", "bad name").await), "rename/name", RenameNext::ChooseAnotherName),
        (refused(l.acts.ir_rename(&draft, "loadFailed", "loadBroke").await), "rename/not-element", RenameNext::EditElement),
        (refused(l.acts.ir_rename(&draft, "NoteList", "AllNotes").await), "rename/breaks", RenameNext::ChooseAnotherName),
    ];
    for (r, rule, next) in &cases {
        assert_eq!((r.rule.as_str(), r.next), (*rule, *next), "{r:?}");
        assert!(r.engine.contains(rule), "the engine's words are kept: {r:?}");
    }
    // A frozen file that uses the element blocks a rename in its provider's draft.
    let domain = l.acts.ir_read("notes.domain").await.unwrap();
    l.acts.ir_bump(&domain, "major").await.unwrap();
    let domain = l.acts.ir_read("notes.domain").await.unwrap();
    let r = refused(l.acts.ir_rename(&domain, "Note", "Item").await);
    assert_eq!((r.rule.as_str(), r.next), ("rename/frozen-dependent", RenameNext::KeepTheName));
    l.assert_wrote_nothing().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn graphs_vectors_views_and_findings_are_read_for_the_view() {
    let l = live().await;
    let doc = l.acts.ir_read("notes.feature").await.unwrap();
    let graphs = l.acts.ir_graph("notes.feature").await.unwrap();
    let nav = graphs.iter().find(|g| g.diagram == "navigation").expect("a navigation graph");
    assert!(nav.nodes.iter().any(|(id, _)| id == "NoteList"));
    assert!(nav.edges.iter().any(|e| e.from == "NoteList" && e.to == "NoteEdit"), "{:?}", nav.edges);
    assert!(l.acts.ir_vectors("notes.feature").await.unwrap().is_object() || l.acts.ir_vectors("notes.feature").await.unwrap().is_array());
    assert!(l.acts.ir_views("notes.feature").await.unwrap()["scenarios"].is_array());
    let findings = l.acts.ir_findings("notes.feature").await.unwrap();
    assert!(!findings.is_empty());
    assert!(findings.iter().all(|f| f.line(&doc) >= 1));
    // A decision needs the person's reason: nothing is sent without it.
    let before = l.acts.sent().len();
    assert!(matches!(l.acts.finding_decide(&doc, &findings[0].id, "dismiss", " ").await, Err(ActError::Refused(_))));
    assert_eq!(l.acts.sent().len(), before);
    l.assert_wrote_nothing().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_flow_from_an_edit_starts_at_g2_and_stops_where_the_recording_or_the_tools_end() {
    let l = live().await;
    let draft = l.draft().await;
    let mut edit = ElementEdit::open(&draft, "screens/NoteList/viewState/states/loaded").unwrap();
    edit.text = "{id: loaded, title: Shown, description: The notes are shown.}".into();
    l.acts.ir_edit(&draft, &edit.operations().unwrap()).await.unwrap();
    let draft = l.acts.ir_read("notes.feature").await.unwrap();
    let started = l.acts.start_from_edit(&draft).await.expect("flow.start");
    let id = started["id"].as_str().unwrap().to_string();
    let start = l.acts.sent().into_iter().find(|s| s.method == "flow.start").unwrap();
    assert_eq!(start.params["mode"], "spec");
    assert_eq!(start.params["ir"], "notes.feature");
    assert!(start.params.get("intent").is_none(), "an edit flow carries no intent");
    let mut phases = Vec::new();
    let mut history = History::default();
    let mut signed = 0;
    let stop = loop {
        let o = l.acts.observe(&id).await.unwrap();
        if phases.last() != Some(&o.status.phase) {
            phases.push(o.status.phase.clone());
        }
        match flow::primary(&o.status) {
            Primary::RunNext { .. } => match l.acts.next(&o, None, None).await {
                Ok(_) => history.clear(),
                Err(ActError::Failed(f)) => {
                    history.push(f);
                    if history.failures.len() == 2 {
                        break format!("stall: {}", history.failures[1].message);
                    }
                }
                Err(e) => panic!("{e}"),
            },
            Primary::Approve { packet, .. } => {
                let mut shown = l.acts.packet(&o, None).await.expect("packet");
                assert_eq!(shown.hash, packet);
                shown.read_to_end = true;
                l.acts.approve(&o, &shown).await.expect("signed");
                signed += 1;
            }
            Primary::Done => break "done".into(),
            other => break format!("waits: {other:?}"),
        }
    };
    eprintln!("edit flow {id}: entry {:?}, phases {phases:?}, signed {signed}, stop {stop}", started["entry"]);
    assert_eq!(phases.first().map(String::as_str), Some("g2"), "an edit flow starts at the IR freeze: {phases:?}");
    assert!(signed <= 1, "one signature at most: {signed}");
    // Without the platform tools the Result cannot be prepared (F-10): where it stops is asserted, so a move is seen.
    assert!(stop.starts_with("stall") || stop == "done", "{stop}");
    l.assert_wrote_nothing().await;
}
