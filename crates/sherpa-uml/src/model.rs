//! The diagram model (plan §7.3): typed nodes, edges and groups with stable IDs and no geometry;
//! layout is the client's.

use serde::Serialize;
use sherpa_base::Span;
use sherpa_base::hash::Hash;

/// What a diagram draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum DiagramKind {
    /// D1 and D2.
    Class,
    /// D3.
    StateMachine,
    /// D4.
    Activity,
    /// D5.
    Sequence,
    /// D6.
    Navigation,
    /// D7.
    Component,
    /// D8.
    Deployment,
    /// D9.
    Package,
    /// D10.
    UseCase,
    /// D11.
    Trace,
}

impl DiagramKind {
    /// The kind's word in a diagram ID.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::StateMachine => "state",
            Self::Activity => "activity",
            Self::Sequence => "sequence",
            Self::Navigation => "navigation",
            Self::Component => "component",
            Self::Deployment => "deployment",
            Self::Package => "package",
            Self::UseCase => "use-case",
            Self::Trace => "trace",
        }
    }
}

/// What a diagram is about: an element or the whole of an IR file at a version, or a brief.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Subject {
    /// An IR file, or one of its elements.
    Ir {
        /// The IR file.
        ir: String,
        /// Its version.
        version: String,
        /// The element, when the diagram draws one.
        #[serde(skip_serializing_if = "Option::is_none")]
        element: Option<String>,
    },
    /// A brief (D11).
    Brief {
        /// The brief's name.
        brief: String,
    },
}

impl Subject {
    /// The subject's name in a diagram ID: the IR ID, or `brief:<name>`.
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Ir { ir, .. } => ir.clone(),
            Self::Brief { brief } => format!("brief:{brief}"),
        }
    }
}

/// A file the diagram's spans point into, with its version (the hash of its bytes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileVersion {
    /// The project-relative path.
    pub file: String,
    /// The text's hash.
    pub hash: Hash,
}

/// A diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagram {
    /// `<subject>#<kind>[/<element>]` (FS-UML-03).
    pub id: String,
    /// What it draws.
    pub kind: DiagramKind,
    /// Its title.
    pub title: String,
    /// What it is about.
    pub subject: Subject,
    /// The files its spans point into.
    pub source: Vec<FileVersion>,
    /// The nodes.
    pub nodes: Vec<Node>,
    /// The edges.
    pub edges: Vec<Edge>,
    /// The groups.
    pub groups: Vec<Group>,
    /// The engine's diagnostics, attached to node or edge IDs.
    pub diagnostics: Vec<DiagramDiagnostic>,
    /// The hash of everything above.
    pub hash: Hash,
}

/// What a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum NodeKind {
    /// A class or interface.
    Class,
    /// A state.
    State,
    /// The initial pseudostate.
    Initial,
    /// A final state.
    Final,
    /// An entry point.
    EntryPoint,
    /// An exit point.
    ExitPoint,
    /// An action.
    Action,
    /// A decision.
    Decision,
    /// An activity final.
    ActivityFinal,
    /// A flow final.
    FlowFinal,
    /// A lifeline.
    Lifeline,
    /// A component.
    Component,
    /// A provided or required interface.
    Interface,
    /// A deployment node.
    DeploymentNode,
    /// An artifact.
    Artifact,
    /// A package.
    Package,
    /// A note.
    Note,
    /// An actor (D10).
    Actor,
    /// A use case (D10).
    UseCase,
    /// A brief statement (D10, D11).
    Requirement,
    /// A scenario (D11).
    Scenario,
}

/// A UML stereotype.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Stereotype {
    /// «entity».
    Entity,
    /// «value».
    Value,
    /// «enumeration».
    Enumeration,
    /// «error».
    Error,
    /// «signal».
    Signal,
    /// «interface».
    Interface,
    /// «raises».
    Raises,
    /// «navigation».
    Navigation,
    /// «subsystem».
    Subsystem,
    /// «component».
    Component,
    /// «navigates».
    Navigates,
    /// «import».
    Import,
    /// «imported».
    Imported,
    /// «call».
    Call,
    /// «send».
    Send,
    /// «trace».
    Trace,
    /// «verify».
    Verify,
    /// «derive».
    Derive,
}

impl Stereotype {
    /// Its name, as drawn between guillemets.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Entity => "entity",
            Self::Value => "value",
            Self::Enumeration => "enumeration",
            Self::Error => "error",
            Self::Signal => "signal",
            Self::Interface => "interface",
            Self::Raises => "raises",
            Self::Navigation => "navigation",
            Self::Subsystem => "subsystem",
            Self::Component => "component",
            Self::Navigates => "navigates",
            Self::Import => "import",
            Self::Imported => "imported",
            Self::Call => "call",
            Self::Send => "send",
            Self::Trace => "trace",
            Self::Verify => "verify",
            Self::Derive => "derive",
        }
    }
}

/// A tagged value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    /// `version`, `owner`, `scope`, `optional`, `effect`, `kind`, `range`, `alias`, `target`.
    pub name: String,
    /// Its value.
    pub value: String,
}

/// What a compartment holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum CompartmentKind {
    /// Attributes.
    Attributes,
    /// Operations.
    Operations,
    /// Enumeration literals.
    Literals,
    /// Constraints.
    Constraints,
    /// Entry actions.
    Entry,
    /// Internal transitions: ignored events with their reason.
    Internal,
    /// Notes.
    Notes,
}

/// A compartment of a node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compartment {
    /// What it holds.
    pub kind: CompartmentKind,
    /// Its members.
    pub members: Vec<Member>,
}

/// A parameter of an operation member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Param {
    /// Its name.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub type_ref: String,
}

/// A member of a compartment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    /// The node's ID, `/`, and the member's ID path relative to the node.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its type.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_ref: Option<String>,
    /// Its parameters (an operation).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Param>,
    /// Its multiplicity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiplicity: Option<Multiplicity>,
    /// Its text: an expression, a reason.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Where it is written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceRef>,
}

/// A node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    /// `<irId>#<ID path>`, or `<diagramId>~<role>` for a node with no element of its own.
    pub id: String,
    /// What it is.
    pub kind: NodeKind,
    /// Its name.
    pub name: String,
    /// Its title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Its stereotypes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stereotypes: Vec<Stereotype>,
    /// Its compartments.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub compartments: Vec<Compartment>,
    /// Its tagged values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
    /// The group it is drawn in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Where it is written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceRef>,
    /// The hash of the members above.
    pub hash: Hash,
}

/// What an edge is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum EdgeKind {
    /// An association.
    Association,
    /// A composition.
    Composition,
    /// A dependency.
    Dependency,
    /// A state or navigation transition.
    Transition,
    /// A control flow.
    ControlFlow,
    /// An exception flow.
    ExceptionFlow,
    /// A message.
    Message,
    /// An assembly connector.
    Assembly,
    /// A delegation.
    Delegation,
    /// A provided-interface realisation.
    Provides,
    /// A required-interface use.
    Requires,
    /// A deployment.
    Deployment,
    /// A note's anchor.
    Anchor,
}

impl EdgeKind {
    /// The kind's word, as on the wire and in a generated edge ID.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Association => "association",
            Self::Composition => "composition",
            Self::Dependency => "dependency",
            Self::Transition => "transition",
            Self::ControlFlow => "control-flow",
            Self::ExceptionFlow => "exception-flow",
            Self::Message => "message",
            Self::Assembly => "assembly",
            Self::Delegation => "delegation",
            Self::Provides => "provides",
            Self::Requires => "requires",
            Self::Deployment => "deployment",
            Self::Anchor => "anchor",
        }
    }
}

/// An end of an edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeEnd {
    /// The node.
    pub node: String,
    /// The member it attaches to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member: Option<String>,
    /// Its role name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Its multiplicity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiplicity: Option<Multiplicity>,
    /// Whether it can be navigated to.
    pub navigable: bool,
}

impl EdgeEnd {
    /// A plain end at `node`.
    #[must_use]
    pub fn at(node: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            member: None,
            role: None,
            multiplicity: None,
            navigable: true,
        }
    }
}

/// An edge's label, in parts a client can style and speak.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    /// The event.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// The guard.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard: Option<String>,
    /// The effects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    /// Any other text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Label {
    /// A label of plain text.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            ..Self::default()
        }
    }

    /// `event [guard] / effect text`, as UML writes it.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        if let Some(e) = &self.event {
            out.push_str(e);
        }
        if let Some(g) = &self.guard {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push('[');
            out.push_str(g);
            out.push(']');
        }
        if let Some(e) = &self.effect {
            out.push_str(" / ");
            out.push_str(e);
        }
        if let Some(t) = &self.text {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(t);
        }
        out.trim().to_owned()
    }
}

/// An edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    /// The node-ID form of the element it draws, else `<from>-><to>:<kind>:<cause>`.
    pub id: String,
    /// What it is.
    pub kind: EdgeKind,
    /// Where it starts.
    pub from: EdgeEnd,
    /// Where it ends.
    pub to: EdgeEnd,
    /// Its label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<Label>,
    /// Its stereotypes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stereotypes: Vec<Stereotype>,
    /// Its tagged values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
    /// Its order, for messages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// Where it is written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceRef>,
    /// The hash of the members above.
    pub hash: Hash,
}

/// A group of nodes: a package frame, a partition, a subsystem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// Its ID.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its stereotypes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stereotypes: Vec<Stereotype>,
    /// The group it is drawn in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

/// A multiplicity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Multiplicity {
    /// The lower bound.
    pub lower: u32,
    /// The upper bound; none is `*`.
    pub upper: Option<u32>,
}

impl Multiplicity {
    /// `1`, `0..1`, `0..*`.
    #[must_use]
    pub fn render(self) -> String {
        match (self.lower, self.upper) {
            (l, Some(u)) if l == u => l.to_string(),
            (l, Some(u)) => format!("{l}..{u}"),
            (l, None) => format!("{l}..*"),
        }
    }
}

/// Where an element is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    /// The project-relative path.
    pub file: String,
    /// The IR ID.
    pub ir: String,
    /// The element's JSON Pointer.
    pub element: String,
    /// Its span in the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    /// The span of its ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_span: Option<Span>,
}

/// A diagnostic attached to a node or an edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramDiagnostic {
    /// The node or edge.
    pub target: String,
    /// The rule.
    pub rule: String,
    /// Its parameters.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub params: std::collections::BTreeMap<String, String>,
}
