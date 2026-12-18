//! Spec 15's acceptance tests on the reference app, Lend: the model, its IDs and hashes, D1–D11,
//! the exports and reviewed goldens (`SHERPA_BLESS=1` rewrites them), the reads, the outline, the
//! storyboards and the layout checks.
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sherpa_base::hash::Hash;
use sherpa_base::to_canonical_bytes;
use sherpa_brief::Brief;
use sherpa_brief::schema::Record;
use sherpa_ir::link::link;
use sherpa_ir::project::Snapshot;
use sherpa_ir::version::Version;
use sherpa_sem::scenarios::Prepared;
use sherpa_uml::model::{CompartmentKind, Diagram, DiagramKind, EdgeKind, NodeKind, Stereotype};
use sherpa_uml::storyboard::Storyboard;
use sherpa_uml::{
    Fetched, Format, Project, TraceInput, TraceUnit, UmlError, build, export, layout, rules,
};

/// A loaded project and its folder (a temporary one is kept alive with it).
struct Lend {
    snapshot: Snapshot,
    root: PathBuf,
    _dir: Option<tempfile::TempDir>,
}

impl Lend {
    /// The IR fixture, as written.
    fn fixture() -> Self {
        let root = sherpa_testkit::lend::fixture();
        Self {
            snapshot: Snapshot::read(&root).expect("the fixture reads"),
            root,
            _dir: None,
        }
    }

    /// Lend written by the engine into a temporary folder, with `edit` applied to each file.
    fn edited(edit: impl Fn(&str, &mut Value)) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        sherpa_testkit::lend::write_with(dir.path(), edit).expect("Lend writes");
        Self::at(dir)
    }

    fn at(dir: tempfile::TempDir) -> Self {
        let root = dir.path().to_owned();
        Self {
            snapshot: Snapshot::read(&root).expect("the copy reads"),
            root,
            _dir: Some(dir),
        }
    }

    fn with<R>(&self, briefs: &[TraceInput], f: impl FnOnce(&Project<'_>) -> R) -> R {
        let mut found = Vec::new();
        let links = link(&self.snapshot, &mut found);
        let project = Project {
            snapshot: &self.snapshot,
            links: &links,
            root: Some(&self.root),
            briefs,
        };
        f(&project)
    }

    fn diagram(&self, id: &str) -> Diagram {
        self.with(&[], |p| p.diagram(id, None, None)).expect(id)
    }

    /// Every diagram, the brief's trace included.
    fn all(&self) -> Vec<Diagram> {
        let briefs = [lend_brief()];
        self.with(&briefs, |p| {
            let ids: Vec<String> = p
                .list(None, None)
                .expect("lists")
                .diagrams
                .into_iter()
                .map(|r| r.id)
                .collect();
            ids.iter()
                .map(|id| p.diagram(id, None, None).expect("found"))
                .collect()
        })
    }
}

/// Lend's brief, from the brief fixture, as trace input with no units.
fn lend_brief() -> TraceInput {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../sherpa-brief/tests/fixtures/lend/.sherpa/briefs/lend.brief.yaml");
    let text = std::fs::read_to_string(path).expect("the brief reads");
    let read =
        sherpa_brief::load::read::<Brief>(&text, ".sherpa/briefs/lend.brief.yaml", Record::Brief);
    TraceInput::from_brief(&read.value.expect("a brief"))
}

fn node<'d>(d: &'d Diagram, id: &str) -> &'d sherpa_uml::model::Node {
    d.nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap_or_else(|| panic!("{}: no node {id}", d.id))
}

fn tag<'t>(tags: &'t [sherpa_uml::model::Tag], name: &str) -> Option<&'t str> {
    tags.iter()
        .find(|t| t.name == name)
        .map(|t| t.value.as_str())
}

/// Every key at every depth of a JSON value.
fn keys(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                out.insert(k.clone());
                keys(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| keys(x, out)),
        _ => {}
    }
}

// spec: FS-UML-01
#[test]
fn fs_uml_01_diagram_has_no_geometry() {
    let diagram_kinds = [
        "class",
        "state-machine",
        "activity",
        "sequence",
        "navigation",
        "component",
        "deployment",
        "package",
        "use-case",
        "trace",
    ];
    let node_kinds = [
        "class",
        "state",
        "initial",
        "final",
        "entry-point",
        "exit-point",
        "action",
        "decision",
        "activity-final",
        "flow-final",
        "lifeline",
        "component",
        "interface",
        "deployment-node",
        "artifact",
        "package",
        "note",
        "actor",
        "use-case",
        "requirement",
        "scenario",
    ];
    let edge_kinds = [
        "association",
        "composition",
        "dependency",
        "transition",
        "control-flow",
        "exception-flow",
        "message",
        "assembly",
        "delegation",
        "provides",
        "requires",
        "deployment",
        "anchor",
    ];
    let geometry = [
        "x",
        "y",
        "position",
        "positions",
        "width",
        "height",
        "size",
        "color",
        "colour",
        "route",
        "points",
        "font",
        "layout",
    ];
    for d in Lend::fixture().all() {
        let v = serde_json::to_value(&d).expect("json");
        let mut found = BTreeSet::new();
        keys(&v, &mut found);
        for g in geometry {
            assert!(!found.contains(g), "{}: {g}", d.id);
        }
        assert!(diagram_kinds.contains(&v["kind"].as_str().expect("kind")));
        for n in v["nodes"].as_array().expect("nodes") {
            assert!(
                node_kinds.contains(&n["kind"].as_str().expect("kind")),
                "{}",
                d.id
            );
        }
        for e in v["edges"].as_array().expect("edges") {
            assert!(
                edge_kinds.contains(&e["kind"].as_str().expect("kind")),
                "{}",
                d.id
            );
        }
    }
}

// spec: FS-UML-01
#[test]
fn fs_uml_01_transition_label_is_structured() {
    // `LoanLifecycle` has no guarded transition in the fixture; `AddLoan`'s machine has.
    let d = Lend::fixture().diagram("lend.loans#state/AddLoan");
    let e = d
        .edges
        .iter()
        .find(|e| e.label.as_ref().and_then(|l| l.guard.as_deref()) == Some("dueDays > 7"))
        .expect("a guarded transition");
    let label = e.label.as_ref().expect("a label");
    assert!(label.event.as_deref().is_some_and(|ev| !ev.contains('[')));
    assert_eq!(label.guard.as_deref(), Some("dueDays > 7"));
}

// spec: FS-UML-02
#[test]
fn fs_uml_02_lend_has_every_kind() {
    let kinds: BTreeSet<DiagramKind> = Lend::fixture().all().iter().map(|d| d.kind).collect();
    for k in [
        DiagramKind::Class,
        DiagramKind::StateMachine,
        DiagramKind::Activity,
        DiagramKind::Sequence,
        DiagramKind::Navigation,
        DiagramKind::Component,
        DiagramKind::Deployment,
        DiagramKind::Package,
        DiagramKind::UseCase,
        DiagramKind::Trace,
    ] {
        assert!(kinds.contains(&k), "{k:?}");
    }
}

// spec: FS-UML-02, FS-UML-19
#[test]
fn fs_uml_02_lend_diagram_list() {
    let lend = Lend::fixture();
    let briefs = [lend_brief()];
    let listing = lend.with(&briefs, |p| p.list(None, None)).expect("lists");
    assert_eq!(listing.problems.len(), 0);
    let mut text = String::new();
    for r in &listing.diagrams {
        let kind = serde_json::to_value(r.kind).expect("json");
        let kind = kind.as_str().expect("a word");
        writeln!(text, "{}\t{kind}\t{}", r.id, r.title).expect("writes");
    }
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/list.tsv");
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::write(&golden, &text).expect("writes");
    }
    assert_eq!(
        std::fs::read_to_string(&golden).expect("the reviewed list"),
        text
    );
    // The order of the table: domain files, ports, features, compositions, briefs.
    let first = |kind: DiagramKind| {
        listing
            .diagrams
            .iter()
            .position(|r| r.kind == kind)
            .expect("listed")
    };
    assert!(first(DiagramKind::Class) < first(DiagramKind::Navigation));
    assert!(first(DiagramKind::Navigation) < first(DiagramKind::Component));
    assert_eq!(
        listing.diagrams.last().map(|r| r.id.as_str()),
        Some("brief:lend#trace")
    );
    // A written scenario's sequence is listed; a walk's is not, but is served on request.
    assert!(
        listing
            .diagrams
            .iter()
            .all(|r| !r.id.contains("#sequence/walk"))
    );
}

// spec: FS-UML-02, FS-UML-19
#[test]
fn fs_uml_02_file_that_does_not_load_is_a_problem() {
    let lend = Lend::edited(|_, _| {});
    let path = lend.root.join(".sherpa/ir/lend.clock.yaml");
    std::fs::write(&path, "sherpa: \"1.0\"\nkind: port\nid: lend.clock\n").expect("writes");
    let broken = Lend {
        snapshot: Snapshot::read(&lend.root).expect("reads"),
        root: lend.root.clone(),
        _dir: None,
    };
    let listing = broken.with(&[], |p| p.list(None, None)).expect("lists");
    assert!(
        listing
            .diagrams
            .iter()
            .all(|r| !r.id.starts_with("lend.clock#"))
    );
    let problem = listing
        .problems
        .iter()
        .find(|p| p.ir == "lend.clock")
        .expect("a problem");
    assert_ne!(problem.diagnostics.len(), 0);
}

// spec: FS-UML-03
#[test]
fn fs_uml_03_ids_are_unique_and_edges_point_at_nodes() {
    for d in Lend::fixture().all() {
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
        for n in &d.nodes {
            assert!(
                n.id.starts_with(&format!("{}~", d.id)) || !n.id.contains('~'),
                "{}: {}",
                d.id,
                n.id
            );
        }
    }
}

/// Every node, edge and member ID of a diagram, with what it draws.
fn all_ids(d: &Diagram) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for n in &d.nodes {
        out.insert(n.id.clone(), n.name.clone());
        for c in &n.compartments {
            for m in &c.members {
                out.insert(m.id.clone(), m.name.clone());
            }
        }
    }
    for e in &d.edges {
        out.insert(e.id.clone(), format!("{:?}", e.kind));
    }
    out
}

// spec: FS-UML-03
#[test]
fn fs_uml_03_ids_survive_an_unrelated_insertion() {
    let original = Lend::fixture();
    let copy = Lend::edited(|id, data| {
        if id != "lend.domain" {
            return;
        }
        let types = data["types"].as_array_mut().expect("types");
        types.insert(
            0,
            json!({"value": {
                "id": "Note",
                "title": "Note",
                "description": "A short text.",
                "origin": [{"brief": "R-2"}],
                "fields": [{"id": "text", "title": "Text", "description": "The words.", "type": "string"}]
            }}),
        );
        let states = data["lifecycles"][0]["states"]
            .as_array_mut()
            .expect("states");
        states.insert(
            0,
            json!({"id": "planned", "title": "Planned", "description": "Not lent yet."}),
        );
    });
    for id in ["lend.domain#class", "lend.domain#state/LoanLifecycle"] {
        let before = all_ids(&original.diagram(id));
        let after = all_ids(&copy.diagram(id));
        for (k, v) in &before {
            assert_eq!(after.get(k), Some(v), "{id}: {k}");
        }
        assert!(after.len() > before.len(), "{id}: the insertion is drawn");
    }
}

// spec: FS-UML-03
#[test]
fn fs_uml_03_member_id_is_relative() {
    let d = Lend::fixture().diagram("lend.domain#class");
    let loan = node(&d, "lend.domain#/types/Loan");
    let friend = loan
        .compartments
        .iter()
        .flat_map(|c| &c.members)
        .find(|m| m.name == "friend")
        .expect("friend");
    assert_eq!(friend.id, "lend.domain#/types/Loan/fields/friend");
}

// spec: FS-UML-04
#[test]
fn fs_uml_04_every_span_lies_in_its_file() {
    let lend = Lend::fixture();
    let texts: BTreeMap<&str, &str> = lend
        .snapshot
        .working
        .values()
        .map(|e| (e.path.as_str(), e.text.as_str()))
        .collect();
    let check = |d: &Diagram, src: &sherpa_uml::model::SourceRef| {
        let text = texts.get(src.file.as_str()).expect("a known file");
        assert!(
            d.source.iter().any(|f| f.file == src.file),
            "{}: {} not in the file list",
            d.id,
            src.file
        );
        if let Some(span) = src.span {
            assert!(span.start.byte <= span.end.byte && span.end.byte <= text.len());
            if let Some(name) = src.name_span {
                assert!(span.start.byte <= name.start.byte && name.end.byte <= span.end.byte);
            }
        }
    };
    for d in lend.all() {
        for n in &d.nodes {
            n.source.iter().for_each(|s| check(&d, s));
            for c in &n.compartments {
                for m in &c.members {
                    m.source.iter().for_each(|s| check(&d, s));
                }
            }
        }
        for e in &d.edges {
            e.source.iter().for_each(|s| check(&d, s));
        }
    }
}

// spec: FS-UML-04
#[test]
fn fs_uml_04_imported_class_names_its_file() {
    let lend = Lend::fixture();
    let d = lend.diagram("lend.loan-store#class");
    for id in ["lend.loan-store", "lend.domain"] {
        let e = &lend.snapshot.working[id];
        let f = d
            .source
            .iter()
            .find(|f| f.file == e.path)
            .unwrap_or_else(|| panic!("{id} is listed"));
        assert_eq!(f.hash, Hash::of_bytes(e.text.as_bytes()));
    }
    assert!(d.nodes.iter().any(
        |n| n.id == "lend.domain#/types/Loan" && n.stereotypes.contains(&Stereotype::Imported)
    ));
}

// spec: FS-UML-05, FS-UML-19
#[test]
fn fs_uml_05_listing_and_lookup_agree_and_repeat() {
    let lend = Lend::fixture();
    let briefs = [lend_brief()];
    lend.with(&briefs, |p| {
        let refs = p.list(None, None).expect("lists").diagrams;
        assert_eq!(refs, p.list(None, None).expect("lists").diagrams);
        for r in &refs {
            let d = p.diagram(&r.id, None, None).expect("found");
            assert_eq!(d.hash, r.hash, "{}", r.id);
        }
    });
}

// spec: FS-UML-05
#[test]
fn fs_uml_05_edit_elsewhere_keeps_the_hash() {
    let plain = Lend::edited(|_, _| {});
    let edited = Lend::edited(|id, data| {
        if id == "lend.friends" {
            data["title"] = json!("Friends, retitled");
        }
    });
    assert_eq!(
        plain.diagram("lend.domain#class").hash,
        edited.diagram("lend.domain#class").hash
    );
    assert_ne!(
        plain.diagram("lend.friends#navigation").hash,
        edited.diagram("lend.friends#navigation").hash
    );
}

fn tagged_hash(purpose: &str, mut value: Value) -> Hash {
    value.as_object_mut().expect("an object").remove("hash");
    let bytes =
        to_canonical_bytes(&json!({"purpose": purpose, "value": value})).expect("canonical");
    Hash::of_bytes(&bytes)
}

// spec: FS-UML-05
#[test]
fn fs_uml_05_hashes_are_purpose_tagged() {
    let d = Lend::fixture().diagram("lend.loans#navigation");
    let v = serde_json::to_value(&d).expect("json");
    assert_eq!(tagged_hash("diagram/1", v.clone()), d.hash);
    for (n, nv) in d.nodes.iter().zip(v["nodes"].as_array().expect("nodes")) {
        assert_eq!(
            tagged_hash("diagram-node/1", nv.clone()),
            n.hash,
            "{}",
            n.id
        );
    }
    for (e, ev) in d.edges.iter().zip(v["edges"].as_array().expect("edges")) {
        assert_eq!(
            tagged_hash("diagram-edge/1", ev.clone()),
            e.hash,
            "{}",
            e.id
        );
    }
}

/// Every text a person reads in a diagram: names, titles, labels, tags, members.
fn words(d: &Diagram) -> Vec<String> {
    let mut out = vec![d.title.clone()];
    for n in &d.nodes {
        out.push(n.name.clone());
        out.extend(n.title.clone());
        out.extend(n.tags.iter().map(|t| t.value.clone()));
        for c in &n.compartments {
            for m in &c.members {
                out.push(m.name.clone());
                out.extend(m.type_ref.clone());
                out.extend(m.text.clone());
            }
        }
    }
    for e in &d.edges {
        out.extend(e.label.as_ref().map(sherpa_uml::model::Label::render));
        out.extend(e.tags.iter().map(|t| t.value.clone()));
    }
    out.extend(d.groups.iter().map(|g| g.name.clone()));
    out
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|w| w == word)
}

// spec: FS-UML-06
#[test]
fn fs_uml_06_only_deployment_names_targets() {
    let targets = ["ios", "android"];
    let platform = [
        "Swift", "Kotlin", "Xcode", "Gradle", "SwiftUI", "Compose", "UIKit", "Jetpack", "iOS",
        "Android",
    ];
    let mut deployment_names_targets = false;
    for d in Lend::fixture().all() {
        for w in words(&d) {
            for p in platform {
                assert!(!has_word(&w, p), "{}: {w:?} names {p}", d.id);
            }
            for t in targets {
                if has_word(&w, t) {
                    assert_eq!(d.kind, DiagramKind::Deployment, "{}: {w:?}", d.id);
                    deployment_names_targets = true;
                }
            }
            assert!(!w.to_lowercase().contains("sherpa"), "{}: {w:?}", d.id);
        }
    }
    assert!(deployment_names_targets);
}

// spec: FS-UML-07
#[test]
fn fs_uml_07_class_diagram_of_the_domain() {
    let d = Lend::fixture().diagram("lend.domain#class");
    let loan = node(&d, "lend.domain#/types/Loan");
    assert_eq!(loan.kind, NodeKind::Class);
    assert_eq!(loan.stereotypes, vec![Stereotype::Entity]);
    let friend = d
        .edges
        .iter()
        .find(|e| e.to.role.as_deref() == Some("friend") && e.from.node == loan.id)
        .expect("Loan to Friend");
    assert_eq!(friend.kind, EdgeKind::Association);
    assert_eq!(friend.to.node, "lend.domain#/types/Friend");
    assert_eq!(
        friend.from.member.as_deref(),
        Some("lend.domain#/types/Loan/fields/friend")
    );
    assert_eq!(
        friend
            .to
            .multiplicity
            .map(sherpa_uml::model::Multiplicity::render)
            .as_deref(),
        Some("1")
    );
}

// spec: FS-UML-07
#[test]
fn fs_uml_07_invariant_is_a_constraint() {
    let d = Lend::fixture().diagram("lend.domain#class");
    let loan = node(&d, "lend.domain#/types/Loan");
    let constraints = loan
        .compartments
        .iter()
        .find(|c| c.kind == CompartmentKind::Constraints)
        .expect("constraints");
    let due = constraints
        .members
        .iter()
        .find(|m| m.name == "dueAfterLent")
        .expect("the G-4 invariant");
    assert_eq!(due.id, "lend.domain#/types/Loan/invariants/dueAfterLent");
    assert_eq!(
        due.text.as_deref(),
        Some(r#"loan.dueOn >= loan.lentOn && loan.dueOn - loan.lentOn <= duration("8760h")"#)
    );
}

// spec: FS-UML-08
#[test]
fn fs_uml_08_save_raises_its_timeout() {
    let d = Lend::fixture().diagram("lend.loan-store#class");
    let port = node(&d, "lend.loan-store#");
    assert!(port.stereotypes.contains(&Stereotype::Interface));
    let ops = port
        .compartments
        .iter()
        .find(|c| c.kind == CompartmentKind::Operations)
        .expect("operations");
    assert!(
        ops.members
            .iter()
            .any(|m| m.id == "lend.loan-store#/operations/saveLoan")
    );
    let raises = d
        .edges
        .iter()
        .find(|e| e.id == "lend.loan-store#/operations/saveLoan/raises/TimedOut")
        .expect("the raise");
    assert!(raises.stereotypes.contains(&Stereotype::Raises));
    assert_eq!(raises.to.node, "lend.loan-store#/errors/TimedOut");
    assert_eq!(
        raises.from.member.as_deref(),
        Some("lend.loan-store#/operations/saveLoan")
    );
    assert_eq!(tag(&raises.tags, "effect"), Some("unknown"));
}

// spec: FS-UML-09
#[test]
fn fs_uml_09_ignored_pair_is_internal() {
    let d = Lend::fixture().diagram("lend.domain#state/LoanLifecycle");
    let due = node(&d, "lend.domain#/lifecycles/LoanLifecycle/states/due");
    let internal = due
        .compartments
        .iter()
        .find(|c| c.kind == CompartmentKind::Internal)
        .expect("internal");
    let m = internal
        .members
        .iter()
        .find(|m| m.name == "reachDue")
        .expect("reachDue");
    assert_eq!(m.text.as_deref(), Some("A due loan stays due."));
    assert!(!d.edges.iter().any(|e| e.from.node == due.id
        && e.label.as_ref().and_then(|l| l.event.as_deref()) == Some("reachDue")));
}

// spec: FS-UML-09
#[test]
fn fs_uml_09_terminal_state_is_final() {
    let d = Lend::fixture().diagram("lend.domain#state/LoanLifecycle");
    for s in ["returned", "lost"] {
        let n = node(
            &d,
            &format!("lend.domain#/lifecycles/LoanLifecycle/states/{s}"),
        );
        assert_eq!(n.kind, NodeKind::Final, "{s}");
    }
    assert_eq!(
        node(&d, "lend.domain#/lifecycles/LoanLifecycle/states/lent").kind,
        NodeKind::State
    );
}

// spec: FS-UML-10
#[test]
fn fs_uml_10_call_is_in_the_port_partition() {
    let d = Lend::fixture().diagram("lend.loans#activity/lendThing");
    let call = node(&d, "lend.loans#/useCases/lendThing/steps/storeIt");
    assert_eq!(call.kind, NodeKind::Action);
    assert!(call.stereotypes.contains(&Stereotype::Call));
    assert_eq!(
        call.group.as_deref(),
        Some("lend.loans#activity/lendThing~partition/store")
    );
    let exceptions = d
        .edges
        .iter()
        .filter(|e| e.from.node == call.id && e.kind == EdgeKind::ExceptionFlow)
        .count();
    assert_eq!(exceptions, 2, "TimedOut and Unavailable");
}

// spec: FS-UML-11
#[test]
fn fs_uml_11_lifelines_follow_the_sequence_data() {
    let lend = Lend::fixture();
    let d = lend.diagram("lend.loans#sequence/lendOne");
    let mut found = Vec::new();
    let links = link(&lend.snapshot, &mut found);
    let entry = &lend.snapshot.working["lend.loans"];
    let prepared = Prepared::new(&lend.snapshot, &links, entry, Some(&lend.root));
    let s = sherpa_sem::views::sequence_of(&prepared.program(), "lendOne", None).expect("data");
    let lifelines: Vec<&str> = d.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(
        lifelines,
        s.lifelines.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert_eq!(d.edges.len(), s.messages.len());
    for (e, m) in d.edges.iter().zip(&s.messages) {
        assert_eq!(e.order, Some(u32::try_from(m.n).expect("small")));
        assert_eq!(e.from.node, format!("{}~{}", d.id, m.from));
        assert_eq!(e.to.node, format!("{}~{}", d.id, m.to));
        assert_eq!(tag(&e.tags, "step"), Some(m.step.to_string().as_str()));
    }
    assert_eq!(d.diagnostics.len(), 0);
}

// spec: FS-UML-11
#[test]
fn fs_uml_11_failure_is_attached() {
    let lend = Lend::edited(|id, data| {
        if id == "lend.loans" {
            let s = data["scenarios"]
                .as_array_mut()
                .expect("scenarios")
                .iter_mut()
                .find(|s| s["id"] == "lendOne")
                .expect("lendOne");
            // The third step expects the form; expect the detail instead.
            s["steps"][2]["expect"]["screen"] = json!("LoanDetail");
        }
    });
    let d = lend.diagram("lend.loans#sequence/lendOne");
    assert_eq!(d.diagnostics.len(), 1);
    let failure = &d.diagnostics[0];
    let step: usize = failure.params["step"].parse().expect("a step");
    assert_eq!(step, 3);
    for e in &d.edges {
        let s: usize = tag(&e.tags, "step")
            .expect("a step")
            .parse()
            .expect("a number");
        assert!(s <= step, "{} is of step {s}", e.id);
    }
    assert_eq!(failure.target, d.edges.last().expect("a message").id);
}

// spec: FS-UML-12
#[test]
fn fs_uml_12_modal_route_is_tagged() {
    let d = Lend::fixture().diagram("lend.loans#navigation");
    let open_new = d
        .edges
        .iter()
        .find(|e| e.id == "lend.loans#/navigation/routes/openNew")
        .expect("openNew");
    assert_eq!(open_new.kind, EdgeKind::Transition);
    assert_eq!(tag(&open_new.tags, "kind"), Some("modal"));
    assert_eq!(open_new.to.node, "lend.loans#/screens/AddLoan");
    let exit = node(&d, "lend.loans#/navigation/exits/openFriends");
    assert_eq!(exit.kind, NodeKind::ExitPoint);
    assert!(
        d.edges
            .iter()
            .any(|e| e.from.node == "lend.loans#/screens/LoanList" && e.to.node == exit.id)
    );
}

// spec: FS-UML-13
#[test]
fn fs_uml_13_shared_store_has_two_consumers() {
    let d = Lend::fixture().diagram("lend.app#component");
    let iface = node(&d, "lend.app#/wiring/oneStore");
    assert_eq!(iface.kind, NodeKind::Interface);
    let assemblies: Vec<_> = d
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Assembly && e.to.node == iface.id)
        .collect();
    assert_eq!(assemblies.len(), 2);
    let from: BTreeSet<&str> = assemblies.iter().map(|e| e.from.node.as_str()).collect();
    assert_eq!(
        from,
        BTreeSet::from([
            "lend.app#/features/loansFeature",
            "lend.app#/features/friendsFeature"
        ])
    );
    assert!(
        assemblies
            .iter()
            .all(|e| tag(&e.tags, "scope") == Some("app"))
    );
}

// spec: FS-UML-14
#[test]
fn fs_uml_14_missing_module_is_a_diagnostic() {
    let lend = Lend::edited(|id, data| {
        if id == "lend.contacts" {
            data["implementations"]
                .as_object_mut()
                .expect("implementations")
                .remove("android");
        }
    });
    let d = lend.diagram("lend.app#deployment");
    let android = "lend.app#deployment~target/android";
    let diag = d
        .diagnostics
        .iter()
        .find(|x| x.target == android)
        .expect("a diagnostic on android");
    assert_eq!(diag.rule, rules::PORT_NO_IMPLEMENTATION.as_str());
    assert_eq!(diag.params["port"], "contacts");
    assert!(
        !d.diagnostics
            .iter()
            .any(|x| x.target.ends_with("target/ios"))
    );
}

// spec: FS-UML-15
#[test]
fn fs_uml_15_every_requirement_is_an_import() {
    let lend = Lend::fixture();
    let d = lend.diagram("lend.app#package");
    let packages = d
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Package)
        .count();
    assert_eq!(packages, 8);
    let requirements: usize = lend
        .snapshot
        .working
        .values()
        .map(|e| e.ir.header().requires.len())
        .sum();
    let imports: Vec<_> = d
        .edges
        .iter()
        .filter(|e| e.stereotypes.contains(&Stereotype::Import))
        .collect();
    assert_eq!(imports.len(), requirements);
    for e in imports {
        assert!(tag(&e.tags, "alias").is_some() && tag(&e.tags, "range").is_some());
    }
    assert!(
        d.edges
            .iter()
            .any(|e| e.id == "lend.loans#/requires/domain")
    );
}

// spec: FS-UML-16
#[test]
fn fs_uml_16_friends_use_cases() {
    let d = Lend::fixture().diagram("lend.friends#use-case");
    let pick = "lend.friends#/useCases/pickContact";
    assert_eq!(node(&d, pick).kind, NodeKind::UseCase);
    let person = "lend.friends#use-case~person";
    assert!(
        d.edges
            .iter()
            .any(|e| e.from.node == person && e.to.node == pick)
    );
    let actors: Vec<_> = d
        .edges
        .iter()
        .filter(|e| e.from.node == pick && e.kind == EdgeKind::Association)
        .map(|e| node(&d, &e.to.node))
        .collect();
    assert_eq!(actors.len(), 1);
    assert_eq!(actors[0].kind, NodeKind::Actor);
    assert_eq!(actors[0].name, "The phone's contact picker");
    assert_eq!(tag(&actors[0].tags, "party"), Some("platform"));
    let actor_names: Vec<&str> = d
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Actor)
        .map(|n| n.name.as_str())
        .collect();
    assert!(!actor_names.contains(&"Lend team"), "{actor_names:?}");
}

// spec: FS-UML-16
#[test]
fn fs_uml_16_use_case_traces_its_entries() {
    let d = Lend::fixture().diagram("lend.loans#use-case");
    let r2 = "lend.loans#use-case~entry/R-2";
    assert_eq!(node(&d, r2).kind, NodeKind::Requirement);
    assert!(
        d.edges
            .iter()
            .any(|e| e.from.node == "lend.loans#/useCases/lendThing"
                && e.to.node == r2
                && e.stereotypes.contains(&Stereotype::Trace))
    );
}

// spec: FS-UML-17
#[test]
fn fs_uml_17_r2_is_traced_to_units() {
    // The units are what generation reports after E01; the caller fills them in.
    let mut brief = lend_brief();
    for target in ["ios", "android"] {
        brief.units.push(TraceUnit {
            ir: "lend.loans".into(),
            element: "/useCases/lendThing".into(),
            target: target.into(),
            unit: format!("loans/LendThing.{target}"),
        });
    }
    let briefs = [brief];
    let d = Lend::fixture()
        .with(&briefs, |p| p.diagram("brief:lend#trace", None, None))
        .expect("the trace diagram");
    let r2 = "brief:lend#trace~entry/R-2";
    let lend_thing = "lend.loans#/useCases/lendThing";
    let has = |from: &str, to: &str, s: Stereotype| {
        d.edges
            .iter()
            .any(|e| e.from.node == from && e.to.node == to && e.stereotypes.contains(&s))
    };
    assert!(has(lend_thing, r2, Stereotype::Trace));
    assert!(has(
        "lend.loans#/scenarios/lendOne",
        lend_thing,
        Stereotype::Verify
    ));
    let derived: Vec<_> = d
        .edges
        .iter()
        .filter(|e| e.to.node == lend_thing && e.stereotypes.contains(&Stereotype::Derive))
        .map(|e| node(&d, &e.from.node))
        .collect();
    assert_eq!(derived.len(), 2);
    assert!(derived.iter().all(|n| n.kind == NodeKind::Artifact));
}

// spec: FS-UML-17
#[test]
fn fs_uml_17_uncited_entry_is_marked() {
    let mut brief = lend_brief();
    brief.entries.push("R-99".into());
    let briefs = [brief];
    let d = Lend::fixture()
        .with(&briefs, |p| p.diagram("brief:lend#trace", None, None))
        .expect("the trace diagram");
    let r99 = "brief:lend#trace~entry/R-99";
    assert!(
        d.diagnostics
            .iter()
            .any(|x| x.target == r99 && x.rule == rules::TRACE_UNCITED_ENTRY.as_str())
    );
    let r2 = "brief:lend#trace~entry/R-2";
    assert!(!d.diagnostics.iter().any(|x| x.target == r2));
}

// spec: FS-UML-18
#[test]
fn fs_uml_18_golden_diagrams() {
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let bless = std::env::var_os("SHERPA_BLESS").is_some();
    let mut stale = Vec::new();
    for d in Lend::fixture().all() {
        let name = d.id.replace(['#', '/', ':'], ".");
        let json = serde_json::to_string_pretty(&d).expect("json") + "\n";
        let puml = export(&d, Format::Plantuml).text;
        let mmd = export(&d, Format::Mermaid).text;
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

// spec: FS-UML-18
#[test]
fn fs_uml_18_flowchart_says_lossy() {
    let d = Lend::fixture().diagram("lend.app#component");
    let mermaid = export(&d, Format::Mermaid);
    assert!(mermaid.text.contains("flowchart"));
    assert!(mermaid.lossy.iter().any(|l| l.contains("flowchart")));
    let plantuml = export(&d, Format::Plantuml);
    assert_eq!(plantuml.lossy.len(), 0);
    assert!(plantuml.text.contains(&d.title));
    assert_eq!(export(&d, Format::Plantuml), plantuml);
}

// spec: FS-UML-19
#[test]
fn fs_uml_19_known_hash_is_unchanged() {
    let lend = Lend::fixture();
    lend.with(&[], |p| {
        let listed = p
            .list(Some("lend.loans"), None)
            .expect("lists")
            .diagrams
            .into_iter()
            .find(|r| r.id == "lend.loans#navigation")
            .expect("listed");
        let answer = p
            .fetch("lend.loans#navigation", Some(&listed.hash), None)
            .expect("fetched");
        assert_eq!(
            answer,
            Fetched::Unchanged {
                unchanged: true,
                hash: listed.hash
            }
        );
        let wire = serde_json::to_value(&answer).expect("json");
        assert_eq!(
            wire,
            json!({"unchanged": true, "hash": listed.hash.to_string()})
        );
        let stale = Hash::of_bytes(b"old");
        assert!(matches!(
            p.fetch("lend.loans#navigation", Some(&stale), None),
            Ok(Fetched::Diagram(_))
        ));
    });
}

// spec: FS-UML-19
#[test]
fn fs_uml_19_unknown_diagram_is_usage() {
    let lend = Lend::fixture();
    lend.with(&[], |p| {
        for id in [
            "lend.loans#state/Nowhere",
            "lend.nothing#class",
            "nothing",
            "brief:none#trace",
        ] {
            let err = p.diagram(id, None, None).expect_err(id);
            assert_eq!(err, UmlError::UnknownDiagram(id.to_owned()));
            assert_eq!(err.rule(), rules::DIAGRAM_UNKNOWN);
            assert_eq!(err.exit_code(), 2);
        }
    });
}

// spec: FS-UML-02, FS-UML-19
#[test]
fn fs_uml_19_walk_sequence_is_served_on_request() {
    let lend = Lend::fixture();
    let d = lend
        .with(&[], |p| {
            p.diagram("lend.friends#sequence/walk01", None, None)
        })
        .expect("a walk's sequence");
    assert_eq!(d.kind, DiagramKind::Sequence);
    assert_ne!(d.edges.len(), 0);
}

/// Lend frozen, with `lend.loans` 0.2.0 drafted beside its frozen 0.1.0 (E04's state).
fn drafted() -> Lend {
    let dir = sherpa_testkit::lend::frozen().expect("Lend frozen");
    sherpa_testkit::lend::draft_version(
        dir.path(),
        "lend.loans",
        sherpa_ir::version::Level::Minor,
        |data| {
            data["screens"][2]["title"] = json!("Lend something");
        },
    )
    .expect("a draft");
    Lend::at(dir)
}

fn without_source(n: &sherpa_uml::model::Node) -> Hash {
    let mut n = n.clone();
    n.source = None;
    build::node_hash(&n)
}

// spec: FS-UML-20
#[test]
fn fs_uml_20_frozen_and_draft_share_ids() {
    let lend = drafted();
    let v010: Version = "0.1.0".parse().expect("a version");
    let (frozen, draft) = lend.with(&[], |p| {
        (
            p.diagram("lend.loans#navigation", Some(v010), None)
                .expect("frozen"),
            p.diagram("lend.loans#navigation", None, None)
                .expect("draft"),
        )
    });
    assert_eq!(frozen.id, draft.id);
    assert_ne!(frozen.subject, draft.subject);
    for screen in ["LoanList", "LoanDetail"] {
        let id = format!("lend.loans#/screens/{screen}");
        assert_eq!(
            without_source(node(&frozen, &id)),
            without_source(node(&draft, &id)),
            "{id}"
        );
    }
    let add = "lend.loans#/screens/AddLoan";
    assert_ne!(
        without_source(node(&frozen, add)),
        without_source(node(&draft, add))
    );
    let err = lend
        .with(&[], |p| {
            p.diagram(
                "lend.loans#navigation",
                Some("9.9.9".parse().expect("v")),
                None,
            )
        })
        .expect_err("no such version");
    assert_eq!(err.rule(), rules::IR_VERSION_UNKNOWN);
    assert_eq!(err.exit_code(), 2);
}

/// Every file under `root`, with its bytes.
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![root.to_owned()];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(&dir).expect("reads") {
            let e = e.expect("an entry");
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.insert(p.clone(), std::fs::read(&p).expect("reads"));
            }
        }
    }
    out
}

// spec: FS-UML-21
#[test]
fn fs_uml_21_reads_write_nothing() {
    // E04's state as the test kit makes it: a draft beside its frozen version.
    let lend = drafted();
    let before = tree(&lend.root);
    let briefs = [lend_brief()];
    lend.with(&briefs, |p| {
        for r in p.list(None, None).expect("lists").diagrams {
            let d = p.diagram(&r.id, None, None).expect("found");
            let _ = export(&d, Format::Plantuml);
            let _ = export(&d, Format::Mermaid);
        }
        for id in lend.snapshot.working.keys() {
            p.outline(id, None).expect("an outline");
            let _ = p.storyboard(id, None, None);
        }
    });
    assert!(tree(&lend.root) == before, "a read wrote");
}

// spec: FS-UML-22
#[test]
fn fs_uml_22_every_node_can_be_named_and_revealed() {
    for d in Lend::fixture().all() {
        for n in &d.nodes {
            assert!(!n.name.is_empty(), "{}: {}", d.id, n.id);
            if !n.id.contains('~') {
                let src = n
                    .source
                    .as_ref()
                    .unwrap_or_else(|| panic!("{}: {}", d.id, n.id));
                assert!(
                    src.span.is_some() && src.name_span.is_some(),
                    "{}: {}",
                    d.id,
                    n.id
                );
            }
        }
        let targets: BTreeSet<&str> = d
            .nodes
            .iter()
            .map(|n| n.id.as_str())
            .chain(d.edges.iter().map(|e| e.id.as_str()))
            .collect();
        for x in &d.diagnostics {
            assert!(
                targets.contains(x.target.as_str()),
                "{}: {}",
                d.id,
                x.target
            );
        }
    }
}

// spec: FS-UML-25
#[test]
fn fs_uml_25_outline_of_loans() {
    let lend = Lend::fixture();
    let (outline, machine) = lend.with(&[], |p| {
        (
            p.outline("lend.loans", None).expect("an outline"),
            p.diagram("lend.loans#state/LoanList", None, None)
                .expect("a diagram"),
        )
    });
    assert_eq!(outline.id, "lend.loans");
    assert_eq!(outline.kind, "feature");
    // The file's written order: its strings come before its scenarios.
    let order = [
        "use-case", "error", "screen", "entry", "route", "exit", "string", "scenario",
    ];
    let kinds: Vec<usize> = outline
        .elements
        .iter()
        .filter_map(|e| order.iter().position(|k| *k == e.kind))
        .collect();
    for (k, kind) in order.iter().enumerate() {
        assert!(kinds.contains(&k), "{kind}");
    }
    assert!(kinds.windows(2).all(|w| w[0] <= w[1]), "{kinds:?}");
    let list = outline
        .elements
        .iter()
        .find(|e| e.kind == "screen" && e.id == "LoanList")
        .expect("LoanList");
    assert_eq!(list.node, "lend.loans#/screens/LoanList");
    let states: Vec<&str> = list
        .children
        .iter()
        .filter(|c| c.kind == "state")
        .map(|c| c.node.as_str())
        .collect();
    let drawn: Vec<&str> = machine
        .nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::State | NodeKind::Final))
        .map(|n| n.id.as_str())
        .collect();
    assert_eq!(states, drawn);
    let lend_thing = outline
        .elements
        .iter()
        .find(|e| e.id == "lendThing")
        .expect("lendThing");
    assert!(
        lend_thing
            .children
            .iter()
            .any(|c| c.kind == "call" && c.node == "lend.loans#/useCases/lendThing/steps/storeIt")
    );
}

// spec: FS-UML-26
#[test]
fn fs_uml_26_frames_and_routes() {
    let dir = sherpa_testkit::lend::frozen().expect("Lend frozen");
    let lend = Lend::at(dir);
    let stored =
        std::fs::read_to_string(lend.root.join(".sherpa/tests/lend.loans/0.1.0/walks.json"))
            .expect("stored walks");
    let walks: sherpa_sem::walks::Walks = serde_json::from_str(&stored).expect("walks");
    let (board, computed) = lend.with(&[], |p| {
        (
            p.storyboard("lend.loans", None, Some(&walks))
                .expect("a storyboard"),
            p.storyboard("lend.loans", None, None)
                .expect("a storyboard"),
        )
    });
    let Storyboard::Feature(board) = board else {
        panic!("a feature's storyboard");
    };
    let mut found = Vec::new();
    let links = link(&lend.snapshot, &mut found);
    let entry = &lend.snapshot.working["lend.loans"];
    let prepared = Prepared::new(&lend.snapshot, &links, entry, Some(&lend.root));
    let expected = sherpa_sem::views::storyboard(&prepared.program(), Some(&walks));
    assert_eq!(board.frames.len(), expected.len());
    for (a, b) in board.frames.iter().zip(&expected) {
        assert_eq!(
            (&a.screen, &a.state, &a.from, &a.view),
            (&b.screen, &b.state, &b.from, &b.view)
        );
        assert!(!a.journey);
    }
    assert!(board.navigation.routes.iter().any(|r| r.id == "openNew"
        && r.from == "LoanList"
        && r.to == "AddLoan"
        && r.kind == "modal"));
    assert_eq!(computed, Storyboard::Feature(board));
}

// spec: FS-UML-27
#[test]
fn fs_uml_27_link_crosses_features() {
    let board = Lend::fixture()
        .with(&[], |p| p.storyboard("lend.app", None, None))
        .expect("a storyboard");
    let Storyboard::Composition(board) = board else {
        panic!("a composition's storyboard");
    };
    let aliases: Vec<&str> = board.features.iter().map(|f| f.alias.as_str()).collect();
    assert_eq!(aliases, ["loans", "friends"]);
    assert!(board.features.iter().all(|f| !f.frames.is_empty()));
    let to_friends = board
        .links
        .iter()
        .find(|l| l.id == "toFriends")
        .expect("toFriends");
    assert_eq!(
        (
            to_friends.from.feature.as_str(),
            to_friends.from.screen.as_str()
        ),
        ("loans", "LoanList")
    );
    assert_eq!(
        (
            to_friends.to.feature.as_str(),
            to_friends.to.screen.as_str()
        ),
        ("friends", "FriendList")
    );
    let entry = board.entry.as_ref().expect("an entry");
    assert_eq!(
        (entry.feature.as_str(), entry.screen.as_str()),
        ("loans", "LoanList")
    );
}

// spec: FS-UML-27
#[test]
fn fs_uml_27_journey_fills_an_unreached_pair() {
    // Lend's walks reach every pair a journey reaches, so the precondition (the feature's own runs
    // leave `friends.FriendList` in `ready` unreached) is set on the composed frames directly.
    let lend = Lend::fixture();
    let mut found = Vec::new();
    let links = link(&lend.snapshot, &mut found);
    let app = &lend.snapshot.working["lend.app"];
    let board = sherpa_uml::storyboard::composition(&lend.snapshot, &links, app, Some(&lend.root))
        .expect("a composition");
    let mut features = board.features;
    let friends = features
        .iter_mut()
        .find(|f| f.alias == "friends")
        .expect("friends");
    let frame = friends
        .frames
        .iter_mut()
        .find(|f| f.screen == "FriendList" && f.state == "ready")
        .expect("the pair");
    frame.from = None;
    frame.view = None;
    let jp =
        sherpa_sem::journeys::JourneyPrepared::new(&lend.snapshot, &links, app, Some(&lend.root))
            .expect("journeys");
    let runs = sherpa_sem::journeys::run_journeys(&jp.program(), None);
    sherpa_uml::storyboard::fill(&mut features, &runs);
    let frame = features
        .iter()
        .flat_map(|f| f.frames.iter().map(move |fr| (f.alias.as_str(), fr)))
        .find(|(a, f)| *a == "friends" && f.screen == "FriendList" && f.state == "ready")
        .map(|(_, f)| f)
        .expect("the pair");
    assert!(frame.journey);
    let from = frame.from.as_ref().expect("filled");
    assert_eq!(from.run, "friendsAndBack");
    let record = runs[0]
        .1
        .records
        .iter()
        .find(|r| {
            r.screen.as_deref() == Some("friends.FriendList") && r.state.as_deref() == Some("ready")
        })
        .expect("the journey reaches it");
    assert_eq!(from.step, record.step);
    assert_eq!(frame.view.as_ref(), Some(&record.view));
    // Pairs the feature reaches stay its own.
    let filled = features
        .iter()
        .flat_map(|f| &f.frames)
        .filter(|f| f.journey)
        .count();
    assert_eq!(filled, 1);
}

// spec: FS-UML-29
#[test]
fn fs_uml_29_orphan_positions_are_listed() {
    // The rename itself is E05's; here a kept ID the diagram no longer has stands for it.
    let d = Lend::fixture().diagram("lend.loans#navigation");
    let kept = [
        "lend.loans#/screens/LoanList",
        "lend.loans#/screens/LoanOverview",
    ];
    assert_eq!(
        layout::orphans(&d, kept),
        ["lend.loans#/screens/LoanOverview"]
    );
}

// spec: FS-UML-30
#[test]
fn fs_uml_30_unknown_node_is_refused() {
    let d = Lend::fixture().diagram("lend.loans#navigation");
    let hash = d.hash;
    assert!(layout::check_positions(&d, ["lend.loans#/screens/LoanList"]).is_ok());
    let err = layout::check_positions(
        &d,
        [
            "lend.loans#/screens/LoanList",
            "lend.loans#/screens/Nowhere",
        ],
    )
    .expect_err("refused");
    assert_eq!(err.rule(), rules::DIAGRAM_UNKNOWN_NODE);
    assert_eq!(err.exit_code(), 2);
    assert_eq!(
        err,
        UmlError::UnknownNode {
            diagram: "lend.loans#navigation".into(),
            nodes: vec!["lend.loans#/screens/Nowhere".into()],
        }
    );
    assert_eq!(d.hash, hash);
}
