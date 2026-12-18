//! What every mapper shares: IDs, source references, hashes and the diagram's assembly.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};
use sherpa_base::hash::{Hash, Hashed, hash_of};
use sherpa_ir::project::Entry;

use crate::model::{
    Compartment, CompartmentKind, Diagram, DiagramDiagnostic, DiagramKind, Edge, EdgeEnd, EdgeKind,
    FileVersion, Group, Label, Member, Node, NodeKind, SourceRef, Stereotype, Subject, Tag,
};
use crate::path::{id_path, relative};

/// The purpose of a node's hash (FS-UML-05).
pub const NODE_PURPOSE: &str = "diagram-node/1";
/// The purpose of an edge's hash (FS-UML-05).
pub const EDGE_PURPOSE: &str = "diagram-edge/1";
/// The purpose of a diagram's hash (FS-UML-05).
pub const DIAGRAM_PURPOSE: &str = "diagram/1";

/// A value's members but its `hash`, as JSON.
fn without_hash<T: Serialize>(value: &T) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(mut m)) => {
            m.remove("hash");
            m
        }
        _ => Map::new(),
    }
}

#[derive(Serialize)]
#[serde(transparent)]
struct NodeValue(Map<String, Value>);
impl Hashed for NodeValue {
    const PURPOSE: &'static str = NODE_PURPOSE;
}

#[derive(Serialize)]
#[serde(transparent)]
struct EdgeValue(Map<String, Value>);
impl Hashed for EdgeValue {
    const PURPOSE: &'static str = EDGE_PURPOSE;
}

#[derive(Serialize)]
#[serde(transparent)]
struct DiagramValue(Map<String, Value>);
impl Hashed for DiagramValue {
    const PURPOSE: &'static str = DIAGRAM_PURPOSE;
}

/// Diagram values hold only strings, integers, booleans, lists and objects, so their canonical form
/// always exists; the empty-bytes hash stands for the impossible failure.
fn tagged<T: Hashed>(value: &T) -> Hash {
    hash_of(value).unwrap_or_else(|_| Hash::of_bytes(&[]))
}

/// The `diagram-node/1` value hash of a node's members but its hash.
#[must_use]
pub fn node_hash(node: &Node) -> Hash {
    tagged(&NodeValue(without_hash(node)))
}

/// The `diagram-edge/1` value hash of an edge's members but its hash.
#[must_use]
pub fn edge_hash(edge: &Edge) -> Hash {
    tagged(&EdgeValue(without_hash(edge)))
}

/// The `diagram/1` value hash of a diagram's members but its hash.
#[must_use]
pub fn diagram_hash(diagram: &Diagram) -> Hash {
    tagged(&DiagramValue(without_hash(diagram)))
}

/// The placeholder a node or edge carries until the diagram is finished.
fn blank() -> Hash {
    Hash::of_bytes(&[])
}

/// Where the element at `pointer` of `entry` is written: the JSON Pointer, the span of its value
/// and the span of its ID.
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

/// The node ID of the element at `pointer` of `entry`: `<ir>#<ID path>` (FS-UML-03).
#[must_use]
pub fn element_id(entry: &Entry, pointer: &str) -> String {
    format!("{}#{}", entry.ir.header().id, id_path(&entry.data, pointer))
}

/// The ID of the member at `pointer` of a node drawing the element at `node_pointer`: the node's ID,
/// `/`, and the member's ID path relative to the node's.
#[must_use]
pub fn member_id(entry: &Entry, node_pointer: &str, pointer: &str) -> String {
    let node = id_path(&entry.data, node_pointer);
    let path = id_path(&entry.data, pointer);
    format!("{}#{node}/{}", entry.ir.header().id, relative(&node, &path))
}

/// A tag.
#[must_use]
pub fn tag(name: &str, value: impl Into<String>) -> Tag {
    Tag {
        name: name.to_owned(),
        value: value.into(),
    }
}

/// A member of the node at `node_pointer`, written at `pointer`, with a name and a type.
#[must_use]
pub fn member(
    entry: &Entry,
    node_pointer: &str,
    pointer: &str,
    name: &str,
    ty: Option<&str>,
) -> Member {
    Member {
        id: member_id(entry, node_pointer, pointer),
        name: name.to_owned(),
        type_ref: ty.map(str::to_owned),
        params: Vec::new(),
        multiplicity: None,
        text: None,
        source: Some(source(entry, pointer)),
    }
}

/// A diagram being built.
pub struct Builder {
    id: String,
    kind: DiagramKind,
    title: String,
    subject: Subject,
    files: BTreeMap<String, Hash>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    groups: Vec<Group>,
    diagnostics: Vec<DiagramDiagnostic>,
}

impl Builder {
    /// A diagram of `kind` about `subject`, or about one of its elements.
    #[must_use]
    pub fn new(subject: Subject, kind: DiagramKind, title: String) -> Self {
        let mut id = format!("{}#{}", subject.name(), kind.word());
        if let Subject::Ir {
            element: Some(e), ..
        } = &subject
        {
            id.push('/');
            id.push_str(e);
        }
        Self {
            id,
            kind,
            title,
            subject,
            files: BTreeMap::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    /// A diagram of `kind` about the file `entry`, or about its element `element`.
    #[must_use]
    pub fn of(entry: &Entry, kind: DiagramKind, element: Option<&str>, title: String) -> Self {
        let header = entry.ir.header();
        let mut b = Self::new(
            Subject::Ir {
                ir: header.id.clone(),
                version: header.version.to_string(),
                element: element.map(str::to_owned),
            },
            kind,
            title,
        );
        b.uses(entry);
        b
    }

    /// The diagram's ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The ID of a node of this diagram with no element of its own.
    #[must_use]
    pub fn synthetic(&self, role: &str) -> String {
        format!("{}~{role}", self.id)
    }

    /// Records a file the diagram's spans point into, with its version.
    pub fn uses(&mut self, entry: &Entry) {
        self.files
            .insert(entry.path.clone(), Hash::of_bytes(entry.text.as_bytes()));
    }

    /// Whether a node of this ID exists.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.nodes.iter().any(|n| n.id == id)
    }

    /// Whether an edge of this ID exists.
    #[must_use]
    pub fn has_edge(&self, id: &str) -> bool {
        self.edges.iter().any(|e| e.id == id)
    }

    /// Adds a node.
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
        NodeHandle {
            node: self.nodes.last_mut(),
        }
    }

    /// Adds the node of the element at `pointer` of `entry`, with its source and title.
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
        let mut h = self.node(id, kind, name);
        h.title(title).source(src);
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
        EdgeHandle {
            edge: self.edges.last_mut(),
        }
    }

    /// Adds an edge with a generated ID `<from>-><to>:<kind>:<cause>`.
    pub fn link(&mut self, kind: EdgeKind, from: &str, to: &str, cause: &str) -> EdgeHandle<'_> {
        let id = format!("{from}->{to}:{}:{cause}", kind.word());
        self.edge(id, kind, EdgeEnd::at(from), EdgeEnd::at(to))
    }

    /// Adds an edge with a generated ID unless one of that ID exists; `None` when it does.
    pub fn link_once(
        &mut self,
        kind: EdgeKind,
        from: &str,
        to: &str,
        cause: &str,
    ) -> Option<EdgeHandle<'_>> {
        let id = format!("{from}->{to}:{}:{cause}", kind.word());
        if self.has_edge(&id) {
            return None;
        }
        Some(self.edge(id, kind, EdgeEnd::at(from), EdgeEnd::at(to)))
    }

    /// Adds a group, once.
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
        let nodes: Vec<Node> = self
            .nodes
            .into_iter()
            .map(|mut n| {
                n.hash = node_hash(&n);
                n
            })
            .collect();
        let edges: Vec<Edge> = self
            .edges
            .into_iter()
            .map(|mut e| {
                e.hash = edge_hash(&e);
                e
            })
            .collect();
        let mut d = Diagram {
            id: self.id,
            kind: self.kind,
            title: self.title,
            subject: self.subject,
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
        d.hash = diagram_hash(&d);
        d
    }
}

/// A node being built.
pub struct NodeHandle<'b> {
    node: Option<&'b mut Node>,
}

impl NodeHandle<'_> {
    fn with(&mut self, f: impl FnOnce(&mut Node)) -> &mut Self {
        if let Some(n) = self.node.as_deref_mut() {
            f(n);
        }
        self
    }

    /// Adds stereotypes.
    pub fn stereotypes(&mut self, s: &[Stereotype]) -> &mut Self {
        self.with(|n| n.stereotypes.extend_from_slice(s))
    }

    /// Adds a compartment when it has members.
    pub fn compartment(&mut self, kind: CompartmentKind, members: Vec<Member>) -> &mut Self {
        if members.is_empty() {
            return self;
        }
        self.with(|n| n.compartments.push(Compartment { kind, members }))
    }

    /// Adds a tag.
    pub fn tag(&mut self, name: &str, value: impl Into<String>) -> &mut Self {
        let t = tag(name, value);
        self.with(|n| n.tags.push(t))
    }

    /// Puts the node in a group.
    pub fn group(&mut self, group: &str) -> &mut Self {
        self.with(|n| n.group = Some(group.to_owned()))
    }

    /// Sets its title.
    pub fn title(&mut self, title: &str) -> &mut Self {
        self.with(|n| n.title = Some(title.to_owned()))
    }

    /// Sets its source.
    pub fn source(&mut self, source: SourceRef) -> &mut Self {
        self.with(|n| n.source = Some(source))
    }

    /// Its ID.
    #[must_use]
    pub fn id(&self) -> String {
        self.node.as_ref().map_or_default(|n| n.id.clone())
    }
}

/// An edge being built.
pub struct EdgeHandle<'b> {
    edge: Option<&'b mut Edge>,
}

impl EdgeHandle<'_> {
    fn with(&mut self, f: impl FnOnce(&mut Edge)) -> &mut Self {
        if let Some(e) = self.edge.as_deref_mut() {
            f(e);
        }
        self
    }

    /// Sets the label.
    pub fn label(&mut self, label: Label) -> &mut Self {
        self.with(|e| e.label = Some(label))
    }

    /// Adds stereotypes.
    pub fn stereotypes(&mut self, s: &[Stereotype]) -> &mut Self {
        self.with(|e| e.stereotypes.extend_from_slice(s))
    }

    /// Adds a tag.
    pub fn tag(&mut self, name: &str, value: impl Into<String>) -> &mut Self {
        let t = tag(name, value);
        self.with(|e| e.tags.push(t))
    }

    /// Sets the order.
    pub fn order(&mut self, n: u32) -> &mut Self {
        self.with(|e| e.order = Some(n))
    }

    /// Sets the source.
    pub fn source(&mut self, source: SourceRef) -> &mut Self {
        self.with(|e| e.source = Some(source))
    }

    /// Attaches the start to a member of its node.
    pub fn from_member(&mut self, member: String) -> &mut Self {
        self.with(|e| e.from.member = Some(member))
    }
}
