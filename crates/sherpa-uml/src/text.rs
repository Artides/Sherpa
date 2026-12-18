//! Text exports of a diagram (plan §7.5): PlantUML for every kind; Mermaid for class, state and
//! sequence forms, the rest as a flowchart, with `lossy` saying what was flattened.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::Serialize;

use crate::model::{
    CompartmentKind, Diagram, DiagramKind, Edge, EdgeKind, Member, Node, NodeKind, Stereotype,
};

/// An export format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// PlantUML: every kind.
    Plantuml,
    /// Mermaid: class, state, navigation and sequence; the rest as a flowchart.
    Mermaid,
}

/// `ir.diagramText`: the diagram as text in `format`, with what the format could not say
/// (FS-UML-18).
#[must_use]
pub fn export(d: &Diagram, format: Format) -> Text {
    match format {
        Format::Plantuml => plantuml(d),
        Format::Mermaid => mermaid(d),
    }
}

/// A text export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    /// The text.
    pub text: String,
    /// What the format could not say.
    pub lossy: Vec<String>,
}

/// The short aliases of a diagram's nodes, in order: `n0`, `n1`, …
fn aliases(d: &Diagram) -> BTreeMap<&str, String> {
    d.nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), format!("n{i}")))
        .collect()
}

/// The nodes of each group; `None` holds the ungrouped ones.
fn by_group(d: &Diagram) -> BTreeMap<Option<&str>, Vec<&Node>> {
    let mut out: BTreeMap<Option<&str>, Vec<&Node>> = BTreeMap::new();
    for n in &d.nodes {
        out.entry(n.group.as_deref()).or_default().push(n);
    }
    out
}

/// A member as one line.
fn member_line(m: &Member) -> String {
    let mut out = m.name.clone();
    if !m.params.is_empty() || m.type_ref.is_some() && m.id.contains("/operations/") {
        let params: Vec<String> = m
            .params
            .iter()
            .map(|p| format!("{}: {}", p.name, p.type_ref))
            .collect();
        out = format!("{}({})", m.name, params.join(", "));
    }
    if let Some(t) = &m.type_ref {
        let _ = write!(out, " : {t}");
    }
    if let Some(t) = &m.text {
        let _ = write!(out, " {t}");
    }
    out
}

/// A state compartment's member as a line: an entry action or an ignored event with its reason.
fn state_line(kind: CompartmentKind, m: &Member) -> String {
    match kind {
        CompartmentKind::Internal => format!(
            "{} / ignored: {}",
            m.name,
            m.text.clone().unwrap_or_default()
        ),
        CompartmentKind::Entry => format!(
            "entry / {}",
            m.text.clone().unwrap_or_else(|| m.name.clone())
        ),
        _ => m.text.clone().unwrap_or_else(|| m.name.clone()),
    }
}

fn quoted(text: &str) -> String {
    text.replace('"', "'")
}

/// ` <<a>> <<b>>`.
fn stereo(list: &[Stereotype]) -> String {
    list.iter().fold(String::new(), |mut s, st| {
        let _ = write!(s, " <<{}>>", st.name());
        s
    })
}

fn edge_label(e: &Edge) -> String {
    let mut parts: Vec<String> = e
        .stereotypes
        .iter()
        .map(|s| format!("<<{}>>", s.name()))
        .collect();
    if let Some(l) = &e.label {
        let r = l.render();
        if !r.is_empty() {
            parts.push(r);
        }
    }
    if let Some(role) = &e.to.role {
        parts.push(role.clone());
    }
    parts.join(" ")
}

/// Whether an edge starts at the diagram's initial pseudostate.
fn from_initial(d: &Diagram, e: &Edge) -> bool {
    d.nodes
        .iter()
        .any(|n| n.id == e.from.node && n.kind == NodeKind::Initial)
}

/// A class in PlantUML.
fn plantuml_class(n: &Node, alias: &str) -> String {
    let keyword = if n.stereotypes.contains(&Stereotype::Enumeration) {
        "enum"
    } else if n.stereotypes.contains(&Stereotype::Interface) {
        "interface"
    } else {
        "class"
    };
    let mut s = format!(
        "{keyword} \"{}\" as {alias}{} {{\n",
        quoted(&n.name),
        stereo(&n.stereotypes)
    );
    for (i, c) in n.compartments.iter().enumerate() {
        if i > 0 {
            s.push_str("  --\n");
        }
        for m in &c.members {
            let _ = writeln!(s, "  {}", member_line(m));
        }
    }
    s.push_str("}\n");
    s
}

/// A node in PlantUML.
fn plantuml_node(d: &Diagram, n: &Node, alias: &str) -> String {
    let name = quoted(&n.name);
    let st = stereo(&n.stereotypes);
    match (d.kind, n.kind) {
        (DiagramKind::Class, _) => plantuml_class(n, alias),
        (DiagramKind::Sequence, _) => format!("participant \"{name}\" as {alias}\n"),
        (_, NodeKind::State | NodeKind::Final) => {
            let mut s = format!("state \"{name}\" as {alias}{st}\n");
            for c in &n.compartments {
                for m in &c.members {
                    let _ = writeln!(s, "{alias} : {}", state_line(c.kind, m));
                }
            }
            s
        }
        (DiagramKind::StateMachine | DiagramKind::Navigation, NodeKind::Initial) => String::new(),
        (DiagramKind::Navigation, NodeKind::EntryPoint) => {
            format!("state \"{name}\" as {alias} <<entryPoint>>\n")
        }
        (_, NodeKind::ExitPoint) => format!("state \"{name}\" as {alias} <<exitPoint>>\n"),
        (_, NodeKind::Component) => format!("component \"{name}\" as {alias}{st}\n"),
        (_, NodeKind::Interface) => format!("interface \"{name}\" as {alias}\n"),
        (_, NodeKind::DeploymentNode) => format!("node \"{name}\" as {alias}\n"),
        (_, NodeKind::Artifact) => format!("artifact \"{name}\" as {alias}\n"),
        (_, NodeKind::Package) => format!("package \"{name}\" as {alias} {{\n}}\n"),
        (_, NodeKind::Decision) => format!("hexagon \"{name}\" as {alias}\n"),
        (_, NodeKind::Actor) => format!("actor \"{name}\" as {alias}{st}\n"),
        (_, NodeKind::UseCase) => format!("usecase \"{name}\" as {alias}{st}\n"),
        (_, NodeKind::Requirement) => format!("rectangle \"{name}\" as {alias}{st}\n"),
        (
            _,
            NodeKind::Initial
            | NodeKind::ActivityFinal
            | NodeKind::FlowFinal
            | NodeKind::EntryPoint,
        ) => {
            format!("circle \"{name}\" as {alias}\n")
        }
        (_, NodeKind::Note) => {
            let lines: Vec<String> = n
                .compartments
                .iter()
                .flat_map(|c| c.members.iter().map(member_line))
                .collect();
            format!("note as {alias}\n{}\nend note\n", lines.join("\n"))
        }
        _ => format!("card \"{name}\" as {alias}{st}\n"),
    }
}

/// The arrow PlantUML draws for an edge.
const fn plantuml_arrow(d: DiagramKind, e: EdgeKind) -> &'static str {
    match (d, e) {
        (DiagramKind::Sequence, _) => "->",
        (_, EdgeKind::Composition) => "*--",
        (_, EdgeKind::Dependency | EdgeKind::Requires | EdgeKind::Delegation) => "..>",
        (_, EdgeKind::Provides) => "-",
        (_, EdgeKind::ExceptionFlow) => "-[dashed]->",
        _ => "-->",
    }
}

/// The edges in PlantUML.
fn plantuml_edges(d: &Diagram, names: &BTreeMap<&str, String>, out: &mut String) {
    let state_like = matches!(d.kind, DiagramKind::StateMachine | DiagramKind::Navigation);
    for e in &d.edges {
        let from = if state_like && from_initial(d, e) {
            "[*]".to_owned()
        } else {
            names.get(e.from.node.as_str()).cloned().unwrap_or_default()
        };
        let to = names.get(e.to.node.as_str()).cloned().unwrap_or_default();
        let arrow = plantuml_arrow(d.kind, e.kind);
        let mult =
            e.to.multiplicity
                .map_or_else(String::new, |m| format!(" \"{}\"", m.render()));
        let label = edge_label(e);
        if label.is_empty() {
            let _ = writeln!(out, "{from} {arrow}{mult} {to}");
        } else {
            let _ = writeln!(out, "{from} {arrow}{mult} {to} : {label}");
        }
    }
    if state_like {
        for n in d.nodes.iter().filter(|n| n.kind == NodeKind::Final) {
            let _ = writeln!(out, "{} --> [*]", names[n.id.as_str()]);
        }
    }
}

/// PlantUML text of a diagram.
#[must_use]
pub fn plantuml(d: &Diagram) -> Text {
    let names = aliases(d);
    let mut out = String::from("@startuml\n");
    let _ = writeln!(out, "title {}", d.title);
    let mut lossy = Vec::new();
    if d.kind == DiagramKind::Activity {
        lossy.push("activity drawn as a description diagram".to_owned());
    }
    let grouped = by_group(d);
    for g in &d.groups {
        let inner: String = grouped
            .get(&Some(g.id.as_str()))
            .map_or_else(String::new, |ns| {
                ns.iter()
                    .map(|n| plantuml_node(d, n, &names[n.id.as_str()]))
                    .collect()
            });
        let st = stereo(&g.stereotypes);
        let deployed = names
            .get(g.id.as_str())
            .filter(|_| d.kind == DiagramKind::Deployment);
        let keyword = match d.kind {
            DiagramKind::Deployment => "node",
            DiagramKind::UseCase | DiagramKind::Trace => "rectangle",
            _ => "package",
        };
        match deployed {
            Some(alias) => {
                let _ = write!(
                    out,
                    "{keyword} \"{}\" as {alias}{st} {{\n{inner}}}\n",
                    quoted(&g.name)
                );
            }
            None => {
                let _ = write!(out, "{keyword} \"{}\"{st} {{\n{inner}}}\n", quoted(&g.name));
            }
        }
    }
    for n in grouped.get(&None).into_iter().flatten() {
        if d.kind == DiagramKind::Deployment && d.groups.iter().any(|g| g.id == n.id) {
            continue;
        }
        out.push_str(&plantuml_node(d, n, &names[n.id.as_str()]));
    }
    plantuml_edges(d, &names, &mut out);
    for (i, diag) in d.diagnostics.iter().enumerate() {
        let _ = writeln!(out, "note as diag{i}\n{}\nend note", diag.rule);
    }
    out.push_str("@enduml\n");
    Text { text: out, lossy }
}

/// Mermaid's escape for a label in quotes.
fn mermaid_label(text: &str) -> String {
    text.replace('"', "#quot;")
}

fn mermaid_class(
    d: &Diagram,
    names: &BTreeMap<&str, String>,
    out: &mut String,
    lossy: &mut Vec<String>,
) {
    out.push_str("classDiagram\n");
    for n in &d.nodes {
        let a = &names[n.id.as_str()];
        let _ = writeln!(out, "  class {a}[\"{}\"]", mermaid_label(&n.name));
        if let Some(s) = n.stereotypes.first() {
            let _ = writeln!(out, "  <<{}>> {a}", s.name());
        }
        for c in &n.compartments {
            for m in &c.members {
                let _ = writeln!(out, "  {a} : {}", member_line(m).replace(['<', '>'], "~"));
            }
        }
        if n.stereotypes.len() > 1 {
            lossy.push(format!("{}: only the first stereotype", n.name));
        }
    }
    for e in &d.edges {
        let arrow = match e.kind {
            EdgeKind::Composition => "*--",
            EdgeKind::Dependency => "..>",
            _ => "-->",
        };
        let mult =
            e.to.multiplicity
                .map_or_else(String::new, |m| format!(" \"{}\"", m.render()));
        let label = edge_label(e).replace('<', "‹").replace('>', "›");
        let (from, to) = (&names[e.from.node.as_str()], &names[e.to.node.as_str()]);
        let _ = writeln!(out, "  {from} {arrow}{mult} {to} : {label}");
    }
    let generic = d
        .nodes
        .iter()
        .flat_map(|n| &n.compartments)
        .flat_map(|c| &c.members);
    if generic
        .into_iter()
        .any(|m| m.type_ref.as_deref().is_some_and(|t| t.contains('<')))
    {
        lossy.push("generic types written with ~".to_owned());
    }
}

fn mermaid_state(
    d: &Diagram,
    names: &BTreeMap<&str, String>,
    out: &mut String,
    lossy: &mut Vec<String>,
) {
    out.push_str("stateDiagram-v2\n");
    for n in d.nodes.iter().filter(|n| n.kind != NodeKind::Initial) {
        let a = &names[n.id.as_str()];
        let _ = writeln!(out, "  state \"{}\" as {a}", mermaid_label(&n.name));
        for c in &n.compartments {
            for m in &c.members {
                let _ = writeln!(
                    out,
                    "  {a} : {}",
                    mermaid_label(&state_line(c.kind, m)).replace(':', "#colon;")
                );
            }
        }
        if n.kind == NodeKind::Final {
            let _ = writeln!(out, "  {a} --> [*]");
        }
    }
    for e in &d.edges {
        let from = if from_initial(d, e) {
            "[*]".to_owned()
        } else {
            names[e.from.node.as_str()].clone()
        };
        let to = &names[e.to.node.as_str()];
        let label = edge_label(e).replace(':', "#colon;");
        if label.is_empty() {
            let _ = writeln!(out, "  {from} --> {to}");
        } else {
            let _ = writeln!(out, "  {from} --> {to} : {label}");
        }
    }
    if d.kind == DiagramKind::Navigation {
        lossy.push("entry and exit points drawn as states".to_owned());
    }
}

fn mermaid_sequence(d: &Diagram, names: &BTreeMap<&str, String>, out: &mut String) {
    out.push_str("sequenceDiagram\n");
    for n in &d.nodes {
        let _ = writeln!(out, "  participant {} as {}", names[n.id.as_str()], n.name);
    }
    for e in &d.edges {
        let label = edge_label(e).replace(';', "#59;");
        let _ = writeln!(
            out,
            "  {}->>{}: {label}",
            names[e.from.node.as_str()],
            names[e.to.node.as_str()]
        );
    }
    let first = names.values().next().cloned().unwrap_or_default();
    for diag in &d.diagnostics {
        let _ = writeln!(out, "  Note over {first}: {}", diag.rule);
    }
}

fn mermaid_flowchart(d: &Diagram, names: &BTreeMap<&str, String>, out: &mut String) {
    out.push_str("flowchart TB\n");
    let grouped = by_group(d);
    let node_line = |n: &Node, out: &mut String| {
        let st = n.stereotypes.iter().fold(String::new(), |mut s, x| {
            let _ = write!(s, "«{}» ", x.name());
            s
        });
        let _ = writeln!(
            out,
            "  {}[\"{st}{}\"]",
            names[n.id.as_str()],
            mermaid_label(&n.name)
        );
    };
    for (i, g) in d.groups.iter().enumerate() {
        let _ = writeln!(out, "  subgraph g{i}[\"{}\"]", mermaid_label(&g.name));
        for n in grouped.get(&Some(g.id.as_str())).into_iter().flatten() {
            node_line(n, out);
        }
        out.push_str("  end\n");
    }
    for n in grouped.get(&None).into_iter().flatten() {
        node_line(n, out);
    }
    for e in &d.edges {
        let (Some(from), Some(to)) = (
            names.get(e.from.node.as_str()),
            names.get(e.to.node.as_str()),
        ) else {
            continue;
        };
        let dashed = matches!(
            e.kind,
            EdgeKind::Dependency | EdgeKind::ExceptionFlow | EdgeKind::Requires
        );
        let arrow = if dashed { "-.->" } else { "-->" };
        let label = edge_label(e);
        if label.is_empty() {
            let _ = writeln!(out, "  {from} {arrow} {to}");
        } else {
            let _ = writeln!(out, "  {from} {arrow}|\"{}\"| {to}", mermaid_label(&label));
        }
    }
}

/// Mermaid text of a diagram.
#[must_use]
pub fn mermaid(d: &Diagram) -> Text {
    let names = aliases(d);
    let mut lossy = Vec::new();
    let mut out = String::new();
    let _ = writeln!(out, "---\ntitle: {}\n---", mermaid_label(&d.title));
    match d.kind {
        DiagramKind::Class => mermaid_class(d, &names, &mut out, &mut lossy),
        DiagramKind::StateMachine | DiagramKind::Navigation => {
            mermaid_state(d, &names, &mut out, &mut lossy);
        }
        DiagramKind::Sequence => mermaid_sequence(d, &names, &mut out),
        other => {
            lossy.push(format!("{} drawn as a flowchart", other.word()));
            mermaid_flowchart(d, &names, &mut out);
        }
    }
    Text { text: out, lossy }
}
