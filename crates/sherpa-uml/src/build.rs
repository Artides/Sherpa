//! What every mapper shares: source references, hashes and the diagram's assembly.

use std::collections::BTreeMap;

use serde::Serialize;
use sherpa_base::hash::Hash;
use sherpa_base::to_canonical_bytes;
use sherpa_ir::project::Entry;

use crate::model::{
    Compartment, CompartmentKind, Diagram, DiagramDiagnostic, DiagramKind, Edge, EdgeEnd, EdgeKind,
    FileVersion, Group, Label, Member, Node, NodeKind, SourceRef, Stereotype, Subject, Tag,
};

/// The hash of a value's canonical JSON; values here are always canonical.
fn hash_value<T: Serialize>(value: &T) -> Hash {
    Hash::of_bytes(&to_canonical_bytes(value).unwrap_or_default())
}

/// The placeholder a node or edge carries until the diagram is finished.
fn blank() -> Hash {
    Hash::of_bytes(&[])
}

/// Where the element at `pointer` of `entry` is written.
#[must_use]
pub fn source(entry: &Entry, pointer: &str) -> SourceRef {
    let span = |p: &str| {
        entry
            .tree
            .as_ref()
            .and_then(|t| t.at_pointer(p))
            .map(|n| n.span)
    };
    SourceRef {
        file: entry.path.clone(),
        ir: entry.ir.header().id.clone(),
        element: pointer.to_owned(),
        span: span(pointer),
        name_span: span(&format!("{pointer}/id")),
    }
}

/// The node ID of an element.
#[must_use]
pub fn element_id(entry: &Entry, pointer: &str) -> String {
    format!("{}#{pointer}", entry.ir.header().id)
}

/// A tag.
#[must_use]
pub fn tag(name: &str, value: impl Into<String>) -> Tag {
    Tag {
        name: name.to_owned(),
        value: value.into(),
    }
}

/// A member with a name and a type.
#[must_use]
pub fn member(
    node: &str,
    path: &str,
    name: &str,
    ty: Option<&str>,
    source: Option<SourceRef>,
) -> Member {
    Member {
        id: format!("{node}{path}"),
        name: name.to_owned(),
        type_ref: ty.map(str::to_owned),
        params: Vec::new(),
        multiplicity: None,
        text: None,
        source,
    }
}

/// A diagram being built.
pub struct Builder<'e> {
    entry: &'e Entry,
    id: String,
    kind: DiagramKind,
    title: String,
    element: Option<String>,
    files: BTreeMap<String, Hash>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    groups: Vec<Group>,
    diagnostics: Vec<DiagramDiagnostic>,
}

impl<'e> Builder<'e> {
    /// A diagram of `kind` about `entry`, or about one of its elements.
    #[must_use]
    pub fn new(entry: &'e Entry, kind: DiagramKind, element: Option<&str>, title: String) -> Self {
        let mut id = format!("{}#{}", entry.ir.header().id, kind.word());
        if let Some(e) = element {
            id.push('/');
            id.push_str(e);
        }
        let mut files = BTreeMap::new();
        files.insert(entry.path.clone(), Hash::of_bytes(entry.text.as_bytes()));
        Self {
            entry,
            id,
            kind,
            title,
            element: element.map(str::to_owned),
            files,
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    /// The diagram's ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The subject file.
    #[must_use]
    pub const fn entry(&self) -> &'e Entry {
        self.entry
    }

    /// The ID of a synthetic node of this diagram.
    #[must_use]
    pub fn synthetic(&self, role: &str) -> String {
        format!("{}~{role}", self.id)
    }

    /// Records another file the diagram's spans point into.
    pub fn uses(&mut self, entry: &Entry) {
        self.files
            .insert(entry.path.clone(), Hash::of_bytes(entry.text.as_bytes()));
    }

    /// Whether a node of this ID exists.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.nodes.iter().any(|n| n.id == id)
    }

    /// Adds a node and gives its ID.
    pub fn node(&mut self, id: String, kind: NodeKind, name: &str) -> NodeHandle<'_> {
        self.nodes.push(Node {
            id,
            kind,
            name: name.to_owned(),
            title: None,
            stereotypes: Vec::new(),
            compartments: Vec::new(),
            tags: Vec::new(),
            group: None,
            source: None,
            hash: blank(),
        });
        let i = self.nodes.len() - 1;
        NodeHandle {
            node: &mut self.nodes[i],
        }
    }

    /// Adds an element's node, with its source and title.
    pub fn element(
        &mut self,
        entry: &Entry,
        pointer: &str,
        kind: NodeKind,
        name: &str,
        title: &str,
    ) -> NodeHandle<'_> {
        let id = element_id(entry, pointer);
        let src = source(entry, pointer);
        let h = self.node(id, kind, name);
        h.node.title = Some(title.to_owned());
        h.node.source = Some(src);
        h
    }

    /// Adds an edge.
    pub fn edge(
        &mut self,
        id: String,
        kind: EdgeKind,
        from: EdgeEnd,
        to: EdgeEnd,
    ) -> EdgeHandle<'_> {
        self.edges.push(Edge {
            id,
            kind,
            from,
            to,
            label: None,
            stereotypes: Vec::new(),
            tags: Vec::new(),
            order: None,
            source: None,
            hash: blank(),
        });
        let i = self.edges.len() - 1;
        EdgeHandle {
            edge: &mut self.edges[i],
        }
    }

    /// Adds an edge with a generated ID `<from>-><to>:<kind>:<cause>`.
    pub fn link(&mut self, kind: EdgeKind, from: &str, to: &str, cause: &str) -> EdgeHandle<'_> {
        let id = format!("{from}->{to}:{}:{cause}", edge_word(kind));
        self.edge(id, kind, EdgeEnd::at(from), EdgeEnd::at(to))
    }

    /// Adds a group.
    pub fn group(
        &mut self,
        id: &str,
        name: &str,
        stereotypes: Vec<Stereotype>,
        parent: Option<&str>,
    ) {
        if self.groups.iter().any(|g| g.id == id) {
            return;
        }
        self.groups.push(Group {
            id: id.to_owned(),
            name: name.to_owned(),
            stereotypes,
            parent: parent.map(str::to_owned),
        });
    }

    /// Attaches a diagnostic to a node or edge.
    pub fn diagnostic(&mut self, target: &str, rule: &str, params: BTreeMap<String, String>) {
        self.diagnostics.push(DiagramDiagnostic {
            target: target.to_owned(),
            rule: rule.to_owned(),
            params,
        });
    }

    /// The finished diagram, with every hash.
    #[must_use]
    pub fn finish(self) -> Diagram {
        let header = self.entry.ir.header();
        let nodes: Vec<Node> = self
            .nodes
            .into_iter()
            .map(|mut n| {
                n.hash = hash_value(&n);
                n
            })
            .collect();
        let edges: Vec<Edge> = self
            .edges
            .into_iter()
            .map(|mut e| {
                e.hash = hash_value(&e);
                e
            })
            .collect();
        let mut d = Diagram {
            id: self.id,
            kind: self.kind,
            title: self.title,
            subject: Subject {
                ir: header.id.clone(),
                version: header.version.to_string(),
                element: self.element,
            },
            source: self
                .files
                .into_iter()
                .map(|(file, hash)| FileVersion { file, hash })
                .collect(),
            nodes,
            edges,
            groups: self.groups,
            diagnostics: self.diagnostics,
            hash: blank(),
        };
        d.hash = hash_value(&d);
        d
    }
}

/// The word of an edge kind in a generated edge ID.
const fn edge_word(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::Association => "association",
        EdgeKind::Composition => "composition",
        EdgeKind::Dependency => "dependency",
        EdgeKind::Transition => "transition",
        EdgeKind::ControlFlow => "flow",
        EdgeKind::ExceptionFlow => "exception",
        EdgeKind::Message => "message",
        EdgeKind::Assembly => "assembly",
        EdgeKind::Delegation => "delegation",
        EdgeKind::Provides => "provides",
        EdgeKind::Requires => "requires",
        EdgeKind::Deployment => "deployment",
        EdgeKind::Anchor => "anchor",
    }
}

/// A node being built.
pub struct NodeHandle<'b> {
    node: &'b mut Node,
}

impl NodeHandle<'_> {
    /// Adds stereotypes.
    pub fn stereotypes(&mut self, s: &[Stereotype]) -> &mut Self {
        self.node.stereotypes.extend_from_slice(s);
        self
    }

    /// Adds a compartment when it has members.
    pub fn compartment(&mut self, kind: CompartmentKind, members: Vec<Member>) -> &mut Self {
        if !members.is_empty() {
            self.node.compartments.push(Compartment { kind, members });
        }
        self
    }

    /// Adds a tag.
    pub fn tag(&mut self, name: &str, value: impl Into<String>) -> &mut Self {
        self.node.tags.push(tag(name, value));
        self
    }

    /// Puts the node in a group.
    pub fn group(&mut self, group: &str) -> &mut Self {
        self.node.group = Some(group.to_owned());
        self
    }

    /// Sets its title.
    pub fn title(&mut self, title: &str) -> &mut Self {
        self.node.title = Some(title.to_owned());
        self
    }

    /// Sets its source.
    pub fn source(&mut self, source: SourceRef) -> &mut Self {
        self.node.source = Some(source);
        self
    }

    /// Its ID.
    #[must_use]
    pub fn id(&self) -> String {
        self.node.id.clone()
    }
}

/// An edge being built.
pub struct EdgeHandle<'b> {
    edge: &'b mut Edge,
}

impl EdgeHandle<'_> {
    /// Sets the label.
    pub fn label(&mut self, label: Label) -> &mut Self {
        self.edge.label = Some(label);
        self
    }

    /// Adds stereotypes.
    pub fn stereotypes(&mut self, s: &[Stereotype]) -> &mut Self {
        self.edge.stereotypes.extend_from_slice(s);
        self
    }

    /// Adds a tag.
    pub fn tag(&mut self, name: &str, value: impl Into<String>) -> &mut Self {
        self.edge.tags.push(tag(name, value));
        self
    }

    /// Sets the order.
    pub fn order(&mut self, n: u32) -> &mut Self {
        self.edge.order = Some(n);
        self
    }

    /// Sets the source.
    pub fn source(&mut self, source: SourceRef) -> &mut Self {
        self.edge.source = Some(source);
        self
    }

    /// Sets the target end.
    pub fn to_end(&mut self, end: EdgeEnd) -> &mut Self {
        self.edge.to = end;
        self
    }

    /// Sets the source end.
    pub fn from_end(&mut self, end: EdgeEnd) -> &mut Self {
        self.edge.from = end;
        self
    }
}
