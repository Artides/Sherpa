//! I7's storyboard against the real engine on a copy of the sample, and against a synthetic project of 10 features and 50
//! screens served through `FakeEngine` (plan I7: the engine cannot write 50 screens without models). The canvas is drawn
//! by the window; what is proven here is the model, the layout at the three levels and that a click reveals the right
//! element of the IR (its address resolves in the IR view's outline of the text the engine served).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use ide_canvas::{Camera, Level, Pt, Scene, Target};
use ide_core::acts::Acts;
use ide_core::yaml::Outline;
use serde_json::{Value, json};
use sherpa_testkit::{FakeEngine, Reply, Sample};

fn irs_of(state: &Value) -> Vec<(String, String, String)> {
    state["irs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["id"].as_str().unwrap().into(), i["kind"].as_str().unwrap().into(), i["path"].as_str().unwrap().into()))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sample_renders_at_three_levels_and_a_click_reveals_its_element() {
    let sample = Sample::copy().unwrap();
    let client = sample.serve(0).expect("serve");
    client.hello("test", None).await.expect("hello");
    let client = Arc::new(client);
    let state = client.send("workspace.state", json!({})).unwrap().answer().await.unwrap();
    let acts = Acts::new(client.clone(), &sample.root(), None::<PathBuf>);
    let irs = irs_of(&state);
    let story = acts.story(&irs).await.unwrap();
    assert!(story.problems.is_empty(), "{:?}", story.problems);
    assert_eq!(story.composition.as_deref(), Some("notes.app"));
    assert_eq!(story.app.as_deref(), Some("Notes"));
    let f = story.feature("notes.feature").unwrap();
    assert_eq!(f.screens.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["NoteList", "NoteEdit"]);
    assert_eq!(f.entries, vec!["NoteList"]);
    let list = f.screen("NoteList").unwrap();
    assert_eq!(list.states, vec!["loading", "loaded", "failed", "archiving"]);
    assert!(list.view.iter().any(|n| n.kind == "progress") && list.view.iter().any(|n| n.kind == "action" && n.depth == 1));
    let none = BTreeMap::new();
    let view = Pt::new(1200.0, 800.0);

    // App: one cluster, the start linked to it.
    let app = Scene::new(&story, Level::App, &none, None);
    assert_eq!(app.layout.clusters.len(), 1);
    assert_eq!(app.layout.app_links.len(), 1);
    assert!(app.layout.overlaps().is_empty());
    assert!(!app.shapes(&story, &Camera::fit(app.layout.bounds, view), view).is_empty());

    // Feature: the two routes to the editor are one link, "2 links"; the way back is its own.
    let feature = Scene::new(&story, Level::Feature("notes.feature".into()), &none, None);
    let labels: Vec<(&str, &str, &str)> = feature.layout.links.iter().map(|l| (l.from.as_str(), l.to.as_str(), l.label.as_str())).collect();
    assert_eq!(labels, vec![("NoteEdit", "NoteList", "Back to the list"), ("NoteList", "NoteEdit", "2 links")]);
    let edit = feature.screen_rect("notes.feature", "NoteEdit").unwrap();
    assert!(edit.x > feature.screen_rect("notes.feature", "NoteList").unwrap().right(), "the editor is in the next layer");

    // Screen: one large wireframe.
    let screen = Scene::new(&story, Level::Screen("notes.feature".into(), "NoteEdit".into()), &none, None);
    assert_eq!(screen.layout.screens.len(), 1);
    let shapes = screen.shapes(&story, &Camera::fit(screen.layout.bounds, view), view);
    assert!(shapes.iter().any(|s| matches!(s, ide_canvas::Shape::Text { text, .. } if text.contains("not the native render"))));
    let scenarios = acts.screen_scenarios("notes.feature", "NoteEdit").await.unwrap();
    assert!(!scenarios.is_empty());

    // Click-to-reveal: the target's address is an element of the IR the engine serves, on the right line.
    let doc = acts.ir_read("notes.feature").await.unwrap();
    let (text, outline) = (doc.text.clone(), doc.outline.clone());
    let Some(Target::Screen { address, .. }) = feature.hit(edit.center()) else { panic!("a screen is hit") };
    let element = outline.get(address).expect("the screen's address resolves");
    assert_eq!(text.lines().nth(element.line - 1).unwrap().trim(), "- id: NoteEdit");
    let link = feature.layout.links.iter().find(|l| l.label == "2 links").unwrap();
    let Some(Target::Link { address, routes, .. }) = feature.hit(link.label_at) else { panic!("a link is hit") };
    assert_eq!(routes, &vec!["newNote".to_string(), "existingNote".to_string()], "in the order of the IR");
    assert_eq!(text.lines().nth(outline.get(address).unwrap().line - 1).unwrap().trim(), format!("- id: {}", routes[0]));
    let comp = acts.ir_read("notes.app").await.unwrap().text;
    let Some(Target::Feature { address: Some(address), .. }) =
        app.hit(Pt::new(app.layout.clusters[0].rect.x + 4.0, app.layout.clusters[0].rect.y + 4.0))
    else {
        panic!()
    };
    assert!(Outline::parse(&comp).get(address).is_some(), "{address}");
}

/// A feature of `n` screens in YAML, chained with routes; `broken` adds a route to a screen that does not exist.
fn feature_yaml(f: usize, n: usize, broken: bool) -> String {
    let mut y = format!("sherpa: \"0.1\"\nkind: feature\nid: f{f}.feature\ntitle: Feature {f}\nscreens:\n");
    for s in 0..n {
        y += &format!(
            "  - id: S{s}\n    title: Screen {s}\n    viewState:\n      states:\n        - {{id: shown}}\n    view:\n      nodes:\n        - {{id: t, kind: text, text: title{s}}}\n        - {{id: go, kind: action, text: next, role: primary}}\n"
        );
    }
    y += "navigation:\n  entries:\n    - {id: main, screen: S0}\n  routes:\n";
    for s in 1..n {
        y += &format!(
            "    - {{id: r{s}, from: S{}, to: S{s}, kind: push, title: Next}}\n    - {{id: b{s}, from: S{s}, to: S{}, kind: back, title: Back}}\n",
            s - 1,
            s - 1
        );
    }
    if broken {
        y += "    - {id: lost, from: S0, to: Nowhere, kind: push}\n";
    }
    y
}

fn composition_yaml(features: usize, missing: bool) -> String {
    let mut y = "sherpa: \"0.1\"\nkind: composition\nid: big.app\napp: {name: Big}\nrequires:\n".to_string();
    for f in 0..features {
        y += &format!("  - {{ir: f{f}.feature, as: f{f}}}\n");
    }
    if missing {
        y += "  - {ir: gone.feature, as: gone}\n";
    }
    y += "features:\n";
    for f in 0..features {
        y += &format!("  - {{id: c{f}, feature: f{f}, title: Feature {f}}}\n");
    }
    if missing {
        y += "  - {id: cgone, feature: gone, title: Gone}\n";
    }
    y += "entry: {id: start, to: f0.main}\nnavigation:\n";
    for f in 1..features {
        y += &format!("  - {{id: n{f}, from: f{}.done, to: f{f}.main, title: Onward}}\n", f - 1);
    }
    y
}

async fn synthetic(missing: bool) -> (Acts, Vec<(String, String, String)>) {
    let mut files: BTreeMap<String, String> = (0..10).map(|f| (format!("f{f}.feature"), feature_yaml(f, 5, f == 3))).collect();
    files.insert("big.app".into(), composition_yaml(10, missing));
    // An eleventh feature with no screens, not composed.
    files.insert("empty.feature".into(), "kind: feature\nid: empty.feature\ntitle: Empty\nscreens: []\n".into());
    let irs: Vec<(String, String, String)> = files
        .keys()
        .map(|id| (id.clone(), if id.ends_with(".app") { "composition".into() } else { "feature".into() }, format!(".sherpa/ir/{id}.yaml")))
        .collect();
    let served = files.clone();
    let (client, _fake) = FakeEngine::start(move |m, p| match m {
        "rpc.hello" => Reply::Result(FakeEngine::hello("local")),
        "ir.read" => {
            let id = p["id"].as_str().unwrap_or_default();
            Reply::Result(
                json!({"id": id, "kind": "feature", "version": "0.1.0", "status": "draft", "path": format!(".sherpa/ir/{id}.yaml"), "text": served[id], "view": "yaml"}),
            )
        }
        "ir.check" => Reply::Result(json!({"ok": false, "files": [], "diagnostics": [
            {"file": ".sherpa/ir/f3.feature.yaml", "severity": "error", "ruleId": "ir/ref", "message": "navigation.routes.lost.to names no screen", "range": null}]})),
        other => Reply::error(-32601, &format!("not scripted: {other}"), json!({})),
    });
    client.hello("test", None).await.expect("hello");
    (Acts::new(Arc::new(client), std::path::Path::new("/fake"), None::<PathBuf>), irs)
}

#[tokio::test(flavor = "multi_thread")]
async fn ten_features_and_fifty_screens_lay_out_with_no_overlap_and_failures_are_said() {
    let (acts, irs) = synthetic(false).await;
    let story = acts.story(&irs).await.unwrap();
    assert_eq!(story.features.len(), 11);
    assert_eq!(story.screens(), 50);
    assert_eq!(story.features[0].ir, "f0.feature", "composed features first, in the composition's order");
    let app = Scene::new(&story, Level::App, &BTreeMap::new(), None);
    assert_eq!(app.layout.clusters.len(), 11);
    assert!(app.layout.overlaps().is_empty(), "{:?}", app.layout.overlaps());
    assert_eq!(app.layout.app_links.len(), 10, "the start and nine links between features");
    // The IR the engine's check fails still draws its five screens; what it cannot draw is said.
    assert_eq!(story.feature("f3.feature").unwrap().screens.len(), 5);
    assert!(story.problems.iter().any(|p| p.ir == "f3.feature" && p.message.contains("route lost")));
    assert!(story.problems.iter().any(|p| p.ir == "f3.feature" && p.message.contains("check fails")));
    // A feature with no screens: an empty cluster, said.
    assert!(story.problems.iter().any(|p| p.ir == "empty.feature" && p.message.contains("no screens")));
    // Filter by feature.
    let only = vec!["f1.feature".to_string(), "f2.feature".to_string()];
    let some = Scene::new(&story, Level::App, &BTreeMap::new(), Some(&only));
    assert_eq!((some.layout.clusters.len(), some.layout.screens.len()), (2, 10));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_composition_with_a_missing_feature_draws_the_rest_and_says_so() {
    let (acts, irs) = synthetic(true).await;
    let story = acts.story(&irs).await.unwrap();
    let gone = story.feature("gone.feature").expect("an empty cluster");
    assert!(gone.screens.is_empty() && gone.title.contains("missing"));
    assert!(story.problems.iter().any(|p| p.address.as_deref() == Some("features/cgone")));
    let app = Scene::new(&story, Level::App, &BTreeMap::new(), None);
    assert_eq!(app.layout.screens.len(), 50);
    assert!(app.layout.overlaps().is_empty());
}
