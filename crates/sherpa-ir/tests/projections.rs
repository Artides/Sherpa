//! test/projections.test.ts, moved (S7-R3, 0205): the graphs of every IR, the Markdown views and the ladder count.

mod support;

use serde_json::{Value, json};
use sherpa_ir::graph::{
    Edge, Graph, Node, graph_problems, ir_graph, project_dependencies, project_file, to_mermaid,
};
use sherpa_ir::markdown::{ladder_count, to_markdown, write_views};
use std::path::Path;
use std::rc::Rc;

fn example_root() -> std::path::PathBuf {
    support::repo().join("examples/notes")
}

fn example() -> Rc<sherpa_ir::workspace::Workspace> {
    sherpa_ir::load(&example_root()).unwrap()
}

fn text(v: &Option<Value>) -> String {
    v.as_ref()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

// ts: "projections.test.ts > projections > every IR of every kind renders to Mermaid with no orphan node and no unlabelled edge"
#[test]
fn every_ir_renders_to_mermaid() {
    let out = ir_graph(&example(), None).unwrap();
    assert_eq!(out["problems"], json!([]));
    let shown: Vec<String> = out["graphs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            format!(
                "{} {}",
                g["id"].as_str().unwrap(),
                g["diagram"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            "dependencies dependencies",
            "notes.app/wiring wiring",
            "notes.note-store/contract contract",
            "notes.note-store/machine statechart",
            "notes.domain/classes classes",
            "notes.domain/machine/NoteLifecycle statechart",
            "notes.feature/navigation navigation",
            "notes.feature/screen/NoteList statechart",
            "notes.feature/screen/NoteEdit statechart",
            "notes.feature/flow/listNotes flow",
            "notes.feature/flow/createNote flow",
            "notes.feature/flow/editNote flow",
            "notes.feature/flow/archiveNote flow",
        ]
    );
    for g in out["graphs"].as_array().unwrap() {
        let m = g["mermaid"].as_str().unwrap();
        let head = m.split('\n').next().unwrap();
        assert!(
            m.contains('\n')
                && [
                    "stateDiagram-v2",
                    "classDiagram",
                    "flowchart TD",
                    "flowchart LR"
                ]
                .contains(&head),
            "{m}"
        );
    }
}

// ts: "projections.test.ts > projections > draws the lifecycle of a note as a statechart"
#[test]
fn draws_the_note_lifecycle() {
    let ws = example();
    let graphs = project_file(&ws.file("notes.domain").unwrap()).unwrap();
    let graph = graphs.iter().find(|g| g.diagram == "statechart").unwrap();
    assert_eq!(
        to_mermaid(graph).unwrap(),
        [
            "stateDiagram-v2",
            "  draft: Draft",
            "  saved: Saved",
            "  archived: Archived",
            "  [*] --> draft: initial",
            "  draft --> saved: save",
            "  saved --> saved: save",
            "  saved --> archived: archive",
            "  archived --> [*]: final"
        ]
        .join("\n")
    );
}

// ts: "projections.test.ts > projections > shows the ladder as badges: the profile on the routes, L4 on the port"
#[test]
fn shows_the_ladder_as_badges() {
    let ws = example();
    let graphs = project_file(&ws.file("notes.feature").unwrap()).unwrap();
    let navigation = graphs.iter().find(|g| g.diagram == "navigation").unwrap();
    let motion: Vec<String> = navigation
        .edges
        .iter()
        .filter(|e| e.badges.contains(&Some(json!("motion"))))
        .map(|e| text(&e.label))
        .collect();
    assert_eq!(motion, ["newNote (push)", "existingNote (push)"]);
    assert!(
        to_mermaid(navigation)
            .unwrap()
            .contains("newNote (push) «motion»")
    );
    let dependencies = project_dependencies(&ws).unwrap();
    let badges = |id: &str| -> Vec<String> {
        dependencies
            .nodes
            .iter()
            .find(|n| text(&n.id) == id)
            .unwrap()
            .badges
            .iter()
            .map(text)
            .collect()
    };
    assert_eq!(badges("notes.note-store"), ["L4"]);
    assert_eq!(badges("notes.feature"), ["motion"]);
    let edges: Vec<String> = dependencies
        .edges
        .iter()
        .map(|e| format!("{} -> {}", text(&e.from), text(&e.to)))
        .collect();
    assert!(edges.contains(&"notes.feature -> notes.note-store".to_string()));
}

// ts: "projections.test.ts > projections > refuses a graph with an orphan node, an unlabelled edge or an edge to nowhere"
#[test]
fn refuses_a_bad_graph() {
    let s = |x: &str| Some(json!(x));
    let node = |id: &str, label: &str| Node {
        id: s(id),
        label: s(label),
        kind: s("step"),
        ports: None,
        badges: vec![],
    };
    let edge = |from: &str, to: &str, label: &str| Edge {
        from: s(from),
        to: s(to),
        label: s(label),
        kind: s("next"),
        badges: vec![],
    };
    let graph = Graph {
        id: "g".into(),
        title: s("g"),
        diagram: "flow",
        nodes: vec![node("a", "A"), node("b", "B"), node("c", "C")],
        edges: vec![edge("a", "b", " "), edge("a", "z", "x")],
    };
    assert_eq!(
        graph_problems(&graph).unwrap(),
        [
            "g: the edge a -> b has no label",
            "g: the edge a -> z has an end that is not a node",
            "g: the node c is an orphan"
        ]
    );
}

// ts: "projections.test.ts > projections > counts the elements on each rung of the ladder"
#[test]
fn counts_the_ladder() {
    let ws = example();
    let feature = ladder_count(&ws.file("notes.feature").unwrap());
    assert_eq!(feature[1..], [2, 0, 0, 0]);
    assert!(feature[0] > 100);
    let port = ladder_count(&ws.file("notes.note-store").unwrap());
    assert_eq!((port[0], port[4]), (0, 3));
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.ends_with(".sherpa/cache") {
            continue;
        }
        if e.file_type().unwrap().is_dir() {
            copy_tree(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

// ts: "projections.test.ts > projections > writes a Markdown view of every file, and the views in the repository are up to date"
#[test]
fn writes_the_views_and_they_are_up_to_date() {
    // The sample as it is in the repository: frozen.
    let dir = tempfile::tempdir().unwrap();
    copy_tree(&example_root(), dir.path());
    let (written, problems) = write_views(dir.path()).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        written,
        [
            ".sherpa/views/app.composition.md",
            ".sherpa/views/note-store.port.md",
            ".sherpa/views/notes.domain.md",
            ".sherpa/views/notes.feature.md",
            ".sherpa/views/dependencies.md"
        ]
    );
    for path in &written {
        assert_eq!(
            std::fs::read_to_string(dir.path().join(path)).unwrap(),
            std::fs::read_to_string(example_root().join(path)).unwrap(),
            "{path}"
        );
    }
    let view = to_markdown(&example().file("notes.feature").unwrap()).unwrap();
    let head = regex::Regex::new(
        r"^<!-- Generated by sherpa from \.sherpa/ir/notes\.feature\.yaml \(sha256:[0-9a-f]{64}\)\. Do not edit: change the IR\. -->",
    )
    .unwrap();
    assert!(head.is_match(&view));
    for heading in [
        "## Requires",
        "## Ladder",
        "## Use cases",
        "## Errors",
        "## Navigation",
        "## Screen: Note list (`NoteList`)",
        "## Texts",
        "## Scenarios",
        "## Non-functional requirements",
        "## Discretion",
        "## Assets",
    ] {
        assert!(view.contains(heading), "{heading}");
    }
    assert!(view.contains("| `ValidationFailed` |"));
    assert_eq!(view.matches("```mermaid").count(), 7);
}

// ts: "projections.test.ts > projections > loses nothing but prose: every value of every file is in its view, so the probe's second reading reads the same file (0059 §17)"
#[test]
fn loses_nothing_but_prose() {
    // The probe reads the YAML, then this view; a value missing here is read as missing, and the file is called ambiguous.
    const PROSE: [&str; 3] = ["title", "description", "rationale"];
    fn walk(v: &Value, path: &mut Vec<String>, view: &str, lost: &mut Vec<String>) {
        let shown = match v {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(sherpa_js::js_number(n.as_f64().unwrap())),
            _ => None,
        };
        if let Some(shown) = shown {
            let last = path
                .iter()
                .rev()
                .find(|p| !p.bytes().all(|b| b.is_ascii_digit()) || p.is_empty());
            if !last.is_some_and(|l| PROSE.contains(&l.as_str())) && !view.contains(&shown) {
                lost.push(format!("{}: {shown}", path.join(".")));
            }
            return;
        }
        match v {
            Value::Array(a) => {
                for (i, x) in a.iter().enumerate() {
                    path.push(i.to_string());
                    walk(x, path, view, lost);
                    path.pop();
                }
            }
            Value::Object(o) => {
                for (k, x) in o {
                    if path.is_empty() && ["requires", "frozen", "status"].contains(&k.as_str()) {
                        continue;
                    }
                    path.push(k.clone());
                    walk(x, path, view, lost);
                    path.pop();
                }
            }
            _ => {}
        }
    }
    let ws = example();
    for file in &ws.files {
        let view = to_markdown(file).unwrap().replace("\\|", "|");
        let mut lost = Vec::new();
        walk(file.data(), &mut Vec::new(), &view, &mut lost);
        assert!(lost.is_empty(), "{}: {lost:?}", file.id);
    }
    let feature = to_markdown(&ws.file("notes.feature").unwrap()).unwrap();
    let loading = regex::Regex::new(
        r"\| `loading` \| [^|]+ \| run listNotes, on success send notesLoaded, on failure send loadFailed \|",
    )
    .unwrap();
    assert!(loading.is_match(&feature));
    assert!(feature.contains("to the screen shown again"));
}
