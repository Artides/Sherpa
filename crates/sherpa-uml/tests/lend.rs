//! The diagrams of the reference app: every kind, stable IDs, reproducible hashes, and reviewed
//! golden texts (`SHERPA_BLESS=1` rewrites them).
#![expect(
    clippy::expect_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use sherpa_ir::link::link;
use sherpa_ir::project::Snapshot;
use sherpa_uml::model::{DiagramKind, NodeKind};
use sherpa_uml::{diagram, diagrams_of, list};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherpa-ir/tests/fixtures/lend")
}

fn all() -> Vec<sherpa_uml::Diagram> {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    snapshot
        .working
        .keys()
        .flat_map(|id| diagrams_of(&snapshot, &links, id, Some(&root())))
        .collect()
}

#[test]
fn lend_has_every_kind() {
    let kinds: BTreeSet<DiagramKind> = all().iter().map(|d| d.kind).collect();
    for k in [
        DiagramKind::Class,
        DiagramKind::StateMachine,
        DiagramKind::Activity,
        DiagramKind::Sequence,
        DiagramKind::Navigation,
        DiagramKind::Component,
        DiagramKind::Deployment,
        DiagramKind::Package,
    ] {
        assert!(kinds.contains(&k), "{k:?}");
    }
}

#[test]
fn ids_are_unique_and_edges_point_at_nodes() {
    for d in all() {
        let nodes: BTreeSet<&str> = d.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(nodes.len(), d.nodes.len(), "{}: node IDs", d.id);
        let edges: BTreeSet<&str> = d.edges.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(edges.len(), d.edges.len(), "{}: edge IDs", d.id);
        for e in &d.edges {
            assert!(
                nodes.contains(e.from.node.as_str()),
                "{}: {} from",
                d.id,
                e.id
            );
            assert!(nodes.contains(e.to.node.as_str()), "{}: {} to", d.id, e.id);
        }
        for n in d.nodes.iter().filter(|n| n.kind != NodeKind::Initial) {
            if let Some(src) = &n.source {
                assert!(
                    src.span.is_some() || src.element.is_empty(),
                    "{}: {} has a span",
                    d.id,
                    n.id
                );
            }
        }
    }
}

#[test]
fn class_diagram_of_the_domain() {
    let d = all()
        .into_iter()
        .find(|d| d.id == "lend.domain#class")
        .expect("D1");
    let loan = d.nodes.iter().find(|n| n.name == "Loan").expect("Loan");
    assert_eq!(loan.id, "lend.domain#/types/0/entity");
    let friend = d
        .edges
        .iter()
        .find(|e| e.to.role.as_deref() == Some("friend") && e.from.node == loan.id)
        .expect("Loan to Friend");
    assert_eq!(friend.kind, sherpa_uml::model::EdgeKind::Association);
    assert_eq!(
        friend
            .to
            .multiplicity
            .map(sherpa_uml::model::Multiplicity::render)
            .as_deref(),
        Some("1")
    );
}

#[test]
fn listing_and_lookup_agree_and_repeat() {
    let snapshot = Snapshot::read(&root()).expect("the fixture reads");
    let mut found = Vec::new();
    let links = link(&snapshot, &mut found);
    let refs = list(&snapshot, &links, None, Some(&root()));
    assert_eq!(refs, list(&snapshot, &links, None, Some(&root())));
    for r in &refs {
        let d = diagram(&snapshot, &links, &r.id, Some(&root())).expect("found");
        assert_eq!(d.hash, r.hash, "{}", r.id);
    }
}

#[test]
fn golden_diagrams() {
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let bless = std::env::var_os("SHERPA_BLESS").is_some();
    let mut stale = Vec::new();
    for d in all() {
        let name = d.id.replace(['#', '/'], ".");
        let json = serde_json::to_string_pretty(&d).expect("json") + "\n";
        let puml = sherpa_uml::text::plantuml(&d).text;
        let mmd = sherpa_uml::text::mermaid(&d).text;
        for (ext, text) in [("json", json), ("puml", puml), ("mmd", mmd)] {
            let path = golden.join(format!("{name}.{ext}"));
            if bless {
                std::fs::create_dir_all(&golden).expect("a folder");
                std::fs::write(&path, &text).expect("writes");
            } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                stale.push(path.display().to_string());
            }
        }
    }
    assert!(
        stale.is_empty(),
        "diagrams differ from the reviewed goldens: {stale:?}"
    );
}
