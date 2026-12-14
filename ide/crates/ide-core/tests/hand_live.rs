//! I6's hand code and drift against the real engine: `sherpa serve` of this repository on a copy of the sample, prepared
//! with `approvers.simulate` and Q-1 answered (plan 0.5, N-1). The acts that run the code's checks need a build the spawned
//! engine cannot run here (F-10); what is decided before the checks is proven here, the rest in `hand_flows.rs`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use ide_core::acts::{ActError, Acts};
use ide_core::code::{Desk, Editable};
use ide_core::hand::{self, HandAct};
use sherpa_testkit::Sample;

const MODEL: &str = "generated/ios/Sources/NotesFeature/NoteEditModel.swift";
const TOKENS: &str = "generated/ios/Sources/NotesFeature/MotionTokens.swift";

struct Live {
    _sample: Sample,
    acts: Acts,
    desk: Desk,
    _data: tempfile::TempDir,
}

async fn live() -> Live {
    let sample = Sample::copy().unwrap();
    let client = sample.serve(0).expect("serve");
    client.hello("test", None).await.expect("hello");
    let key: PathBuf = sample.prepare(&client).await.expect("prepare the copy");
    let acts = Acts::new(Arc::new(client), &sample.root(), Some(key));
    let data = tempfile::tempdir().unwrap();
    let desk = Desk::new(&sample.root(), data.path());
    Live { _sample: sample, acts, desk, _data: data }
}

fn roots() -> BTreeMap<String, String> {
    [("ios".to_string(), "generated/ios".to_string()), ("android".to_string(), "generated/android".to_string())].into()
}

impl Live {
    async fn edit(&self, path: &str, change: impl Fn(&str) -> String) {
        let open = self.acts.open_code(&self.desk, path, &roots(), None).await.unwrap();
        assert!(matches!(open.editable, Editable::Locked(_)));
        let unlocked = self.acts.unlock(&self.desk, &open).await.unwrap();
        self.desk.save(&unlocked, &change(&unlocked.text)).unwrap();
    }

    async fn tables(&self) -> Vec<hand::HandTable> {
        let drift = self.acts.drift(None).await.unwrap();
        let list = self.acts.hand_list().await.unwrap();
        hand::tables(&drift, &list, &roots(), hand::DEFAULT_CAP)
    }
}

fn failed(e: ActError) -> ide_core::flow::Failure {
    match e {
        ActError::Failed(f) => f,
        other => panic!("the engine's refusal expected, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edited_file_appears_in_its_targets_table_with_its_acts() {
    let l = live().await;
    let before = l.tables().await;
    assert!(before.iter().all(|t| t.rows.is_empty() && t.caps.is_empty()), "the sample keeps no hand code and has no drift");
    l.edit(MODEL, |t| t.replacen("      title = value\n", "      title = value\n      failure = \"\"\n", 1)).await;
    let tables = l.tables().await;
    let ios = tables.iter().find(|t| t.target == "ios").unwrap();
    let row = ios.rows.iter().find(|r| r.path == MODEL).expect("the edit is a row");
    assert_eq!(row.state, "edited");
    assert_eq!(row.unit.as_deref(), Some("notes.feature/screenModel/NoteEdit"));
    assert_eq!(row.acts(), vec![HandAct::Adopt, HandAct::Declare, HandAct::Restore]);
    // A copy has no cache, as a clean clone: the engine cannot restore a model unit (F-08).
    assert!(!row.restorable);
}

#[tokio::test(flavor = "multi_thread")]
async fn adopting_a_template_unit_is_refused() {
    let l = live().await;
    l.edit(TOKENS, |t| t.replacen("duration: 0.3)", "duration: 0.45)", 1)).await;
    let f = failed(l.acts.hand_adopt("ios", "Sources/NotesFeature/MotionTokens.swift", "unit", Some("pack-gap"), None).await.unwrap_err());
    assert!(f.message.contains("template"), "{f:?}");
    assert!(hand::explain(&f).is_some_and(|w| w.contains("IR or the pack")));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_reason_ir_gap_is_refused_with_the_pointer_to_a_code_flow() {
    let l = live().await;
    l.edit(MODEL, |t| t.replacen("      title = value\n", "      title = value\n      failure = \"\"\n", 1)).await;
    let f = failed(l.acts.hand_adopt("ios", "Sources/NotesFeature/NoteEditModel.swift", "unit", Some("ir-gap"), None).await.unwrap_err());
    assert!(f.message.contains("gap of the IR"), "{f:?}");
    assert!(hand::explain(&f).is_some_and(|w| w.contains("start a code flow")));
    // A unit with no reason is refused before anything is sent.
    let sent = l.acts.sent().len();
    assert!(matches!(
        l.acts.hand_adopt("ios", "Sources/NotesFeature/NoteEditModel.swift", "unit", None, None).await,
        Err(ActError::Refused(_))
    ));
    assert_eq!(l.acts.sent().len(), sent);
}

#[tokio::test(flavor = "multi_thread")]
async fn adopting_runs_the_codes_checks_which_need_a_build_here() {
    let l = live().await;
    l.edit(MODEL, |t| t.replacen("      title = value\n", "      title = value\n      failure = \"\"\n", 1)).await;
    let e = l.acts.hand_adopt("ios", "Sources/NotesFeature/NoteEditModel.swift", "unit", Some("platform-quirk"), None).await.unwrap_err();
    // The bytes must pass every check of their IR, build included: the spawned engine has no iOS destination (F-10).
    let f = failed(e);
    assert!(f.message.contains("destination") || f.message.contains("xcodebuild") || f.message.contains("build"), "{f:?}");
    assert!(l.acts.hand_list().await.unwrap().records.is_empty(), "nothing was adopted");
}

#[tokio::test(flavor = "multi_thread")]
async fn accepting_more_than_the_cap_is_refused_within_the_cap() {
    let l = live().await;
    let f = failed(l.acts.hand_cap("ios", "notes.feature").await.unwrap_err());
    assert!(f.message.contains("within the cap"), "{f:?}");
    assert!(hand::explain(&f).is_some());
}
