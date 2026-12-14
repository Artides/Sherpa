//! I6's hand-code acts past the code's checks, against a scripted engine (decision 0004, F-10): adopting runs the build and
//! tests of the unit's IR, which a spawned engine cannot run on this machine. The script follows `src/core/hand/hand.ts`:
//! adopt as seed and as unit, an escalation of the contract with its three acts, the third Keep refused, the cap and
//! `hand.cap`. What the real engine decides before the checks is in `hand_live.rs`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ide_core::acts::{ActError, Acts};
use ide_core::hand::{self, HandAct, HandList, HandRecord};
use ide_core::model::DriftCheck;
use serde_json::{Value, json};
use sherpa_testkit::{FakeEngine, Reply};

const KEY: &str = "/keys/owner";
const IR: &str = "notes.feature";

#[derive(Default)]
struct Engine {
    records: BTreeMap<String, Value>,
    /// Files a person edited that no record keeps.
    edited: Vec<String>,
    capped: Option<usize>,
}

impl Engine {
    fn units(&self) -> usize {
        self.records.values().filter(|r| r["rung"] == "unit").count()
    }

    fn answer(&mut self, method: &str, p: &Value) -> Reply {
        let path = p["path"].as_str().unwrap_or_default().to_string();
        match method {
            "rpc.hello" => Reply::Result(FakeEngine::hello("local")),
            "hand.list" => Reply::Result(json!({"records": self.records.values().cloned().collect::<Vec<_>>(), "counts": {}})),
            "drift.check" => Reply::Result(json!({"ok": self.edited.is_empty(), "entries": self.edited.iter().map(|f| json!({
                "target": "ios", "path": format!("generated/ios/{f}"), "unit": format!("{IR}/{f}"), "state": "edited",
                "restorable": true, "message": "edited: the file is not what the engine wrote"})).collect::<Vec<_>>()})),
            "hand.adopt" => {
                if p["key"] != KEY {
                    return Reply::error(-32000, "no key", json!({"exit": 2}));
                }
                if p["rung"] == "unit" && p["reason"] == "ir-gap" {
                    return Reply::error(
                        -32000,
                        "refused: a gap of the IR is not kept as code: it goes back to the backport (rung 2), and the IR says what the code must do",
                        json!({"exit": 5}),
                    );
                }
                self.edited.retain(|f| *f != path);
                let record = json!({"target": "ios", "path": path, "unit": format!("{IR}/{path}"), "ir": IR, "rung": p["rung"],
                    "reason": p.get("reason").cloned().unwrap_or(Value::Null), "owner": p.get("owner").and_then(Value::as_str).unwrap_or("simulated-owner"),
                    "status": "current", "keeps": 0});
                self.records.insert(path, record.clone());
                Reply::Result(record)
            }
            "hand.decide" => {
                let Some(record) = self.records.get_mut(&path) else {
                    return Reply::error(-32000, "no escalation open", json!({"exit": 1}));
                };
                let choice = p["choice"].as_str().unwrap_or_default();
                if choice == "keep" && record["keeps"].as_u64() >= Some(2) {
                    return Reply::error(
                        -32000,
                        "refused: was kept twice; extract it into a hook or L4, or adopt it again as a seed (rung 3)",
                        json!({"exit": 5}),
                    );
                }
                match choice {
                    "keep" => {
                        record["keeps"] = json!(record["keeps"].as_u64().unwrap_or(0) + 1);
                        record["status"] = json!("current");
                        record.as_object_mut().unwrap().remove("escalation");
                        Reply::Result(json!({"choice": "keep", "record": record.clone(), "check": {"ok": true}}))
                    }
                    "accept" => {
                        self.records.remove(&path);
                        Reply::Result(json!({"choice": "accept", "check": {"ok": true}}))
                    }
                    _ => {
                        record["status"] = json!("current");
                        record.as_object_mut().unwrap().remove("escalation");
                        Reply::Result(json!({"choice": "adapt", "record": record.clone(), "check": {"ok": true}}))
                    }
                }
            }
            "hand.cap" => {
                let count = self.units();
                if count <= 2 {
                    return Reply::error(
                        -32000,
                        &format!("{IR} on ios keeps {count} unit(s), within the cap of 2: nothing to decide"),
                        json!({"exit": 1}),
                    );
                }
                self.capped = Some(count);
                Reply::Result(json!({"ir": IR, "target": "ios", "count": count, "by": "simulated-owner"}))
            }
            "file.read" => Reply::Result(
                json!({"path": path, "text": if path.contains("proposals") { "proposal\n" } else { "mine\n" }, "version": "sha256:x"}),
            ),
            other => Reply::error(-32601, &format!("not scripted: {other}"), json!({})),
        }
    }

    fn escalate(&mut self, path: &str, keeps: u64) {
        let r = self.records.get_mut(path).expect("adopted");
        r["status"] = json!("escalated");
        r["keeps"] = json!(keeps);
        r["escalation"] = json!({"kind": "contract", "at": "2026-12-14T10:00:00Z", "stage": "test", "problems": ["NoteEdit: clears the notice"],
            "proposal": format!(".sherpa/units/ios/proposals/{path}"), "proposalPasses": true, "options": ["keep", "accept", "adapt"], "default": "accept"});
    }

    /// G4's stop on the cap: `handProblems` waits while units pass the cap and no owner accepted that many.
    fn g4_waits_on_cap(&self) -> bool {
        self.units() > 2 && self.capped.is_none_or(|c| c < self.units())
    }
}

struct Fixture {
    acts: Arc<Acts>,
    fake: FakeEngine,
    engine: Arc<Mutex<Engine>>,
    _dir: tempfile::TempDir,
}

async fn fixture(edited: &[&str]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let engine = Arc::new(Mutex::new(Engine { edited: edited.iter().map(|s| s.to_string()).collect(), ..Default::default() }));
    let e = engine.clone();
    let (client, fake) = FakeEngine::start(move |m, p| e.lock().unwrap().answer(m, p));
    client.hello("test", None).await.expect("hello");
    let acts = Arc::new(Acts::new(Arc::new(client), dir.path(), Some(PathBuf::from(KEY))));
    Fixture { acts, fake, engine, _dir: dir }
}

impl Fixture {
    async fn table(&self) -> hand::HandTable {
        let drift: DriftCheck = self.acts.drift(None).await.unwrap();
        let list: HandList = self.acts.hand_list().await.unwrap();
        let roots = [("ios".to_string(), "generated/ios".to_string())].into();
        hand::tables(&drift, &list, &roots, hand::DEFAULT_CAP).into_iter().find(|t| t.target == "ios").unwrap()
    }

    fn record(&self, path: &str) -> HandRecord {
        serde_json::from_value(self.engine.lock().unwrap().records[path].clone()).unwrap()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn adopt_as_seed_and_as_unit_then_the_rows_say_person() {
    let f = fixture(&["Sources/A.swift", "Sources/B.swift"]).await;
    let t = f.table().await;
    assert!(t.rows.iter().all(|r| r.state == "edited" && r.acts().contains(&HandAct::Adopt)));
    f.acts.hand_adopt("ios", "Sources/A.swift", "seed", None, None).await.unwrap();
    f.acts.hand_adopt("ios", "Sources/B.swift", "unit", Some("platform-quirk"), Some("simulated-owner")).await.unwrap();
    let sent: Vec<Value> = f.fake.log.lock().unwrap().iter().filter(|(m, _)| m == "hand.adopt").map(|(_, p)| p.clone()).collect();
    assert_eq!(sent[0], json!({"target": "ios", "path": "Sources/A.swift", "rung": "seed", "key": KEY}), "a seed carries no reason");
    assert_eq!(sent[1]["reason"], "platform-quirk");
    assert_eq!(sent[1]["owner"], "simulated-owner");
    let t = f.table().await;
    let rows: Vec<(&str, &str, Option<&str>)> = t.rows.iter().map(|r| (r.path.as_str(), r.state.as_str(), r.rung.as_deref())).collect();
    assert_eq!(
        rows,
        vec![("generated/ios/Sources/A.swift", "person", Some("seed")), ("generated/ios/Sources/B.swift", "person", Some("unit"))]
    );
    assert_eq!(t.caps[0].words(), "notes.feature keeps 1 of 2 units of code people write on ios.");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_escalation_shows_three_acts_and_each_does_what_the_engine_says() {
    for (choice, after) in [("keep", Some("current")), ("accept", None), ("adapt", Some("current"))] {
        let f = fixture(&["Sources/A.swift"]).await;
        f.acts.hand_adopt("ios", "Sources/A.swift", "unit", Some("pack-gap"), None).await.unwrap();
        f.engine.lock().unwrap().escalate("Sources/A.swift", 0);
        let t = f.table().await;
        let row = &t.rows[0];
        assert_eq!((row.state.as_str(), row.acts()), ("escalated", vec![HandAct::Decide]));
        let record = row.record.clone().unwrap();
        assert!(hand::DECIDE.iter().all(|(c, _, _)| hand::decide_refusal(&record, c).is_none()), "all three offered");
        // The proposal's diff beside the person's code.
        let diff = f.acts.proposal_diff(&row.path, &record).await.unwrap().unwrap();
        assert!(diff.contains("-mine") && diff.contains("+proposal"), "{diff}");
        f.acts.hand_decide(&record, choice).await.unwrap();
        let status = f.engine.lock().unwrap().records.get("Sources/A.swift").map(|r| r["status"].as_str().unwrap().to_string());
        assert_eq!(status.as_deref(), after, "{choice}");
        let sent = f.fake.log.lock().unwrap().iter().rev().find(|(m, _)| m == "hand.decide").unwrap().1.clone();
        assert_eq!(sent, json!({"target": "ios", "path": "Sources/A.swift", "choice": choice, "key": KEY}));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_third_keep_is_refused_before_it_is_sent() {
    let f = fixture(&["Sources/A.swift"]).await;
    f.acts.hand_adopt("ios", "Sources/A.swift", "unit", Some("pack-gap"), None).await.unwrap();
    f.engine.lock().unwrap().escalate("Sources/A.swift", 2);
    let record = f.record("Sources/A.swift");
    let before = f.fake.methods().len();
    match f.acts.hand_decide(&record, "keep").await {
        Err(ActError::Refused(why)) => assert!(why.contains("hook or L4"), "{why}"),
        other => panic!("refused expected: {other:?}"),
    }
    assert_eq!(f.fake.methods().len(), before, "nothing sent");
    // The other two stay offered.
    assert!(f.acts.hand_decide(&record, "adapt").await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cap_blocks_and_hand_cap_lifts_it() {
    let files = ["Sources/A.swift", "Sources/B.swift", "Sources/C.swift"];
    let f = fixture(&files).await;
    for (i, file) in files.iter().enumerate() {
        f.acts.hand_adopt("ios", file, "unit", Some("pack-gap"), None).await.unwrap();
        if i == 1 {
            // Within the cap: nothing to accept, and the engine says so.
            let e = f.acts.hand_cap("ios", IR).await.unwrap_err();
            let ActError::Failed(failure) = e else { panic!() };
            assert!(hand::explain(&failure).is_some_and(|w| w.contains("within the cap")));
        }
    }
    let mut t = f.table().await;
    assert!(t.caps[0].over() && f.engine.lock().unwrap().g4_waits_on_cap());
    assert!(t.caps[0].words().contains("over the cap of 2") && t.caps[0].words().contains("G4"));
    let answer = f.acts.hand_cap("ios", IR).await.unwrap();
    t.accept(&answer);
    assert!(!t.caps[0].over() && !f.engine.lock().unwrap().g4_waits_on_cap());
    assert_eq!(
        t.caps[0].words(),
        "notes.feature keeps 3 units of code people write on ios, over the cap of 2: accepted by simulated-owner."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ir_gap_is_explained_as_a_code_flow() {
    let f = fixture(&["Sources/A.swift"]).await;
    let ActError::Failed(failure) = f.acts.hand_adopt("ios", "Sources/A.swift", "unit", Some("ir-gap"), None).await.unwrap_err() else {
        panic!()
    };
    assert!(hand::explain(&failure).unwrap().contains("start a code flow"));
    assert_eq!(f.table().await.rows[0].state, "edited", "nothing kept");
}
