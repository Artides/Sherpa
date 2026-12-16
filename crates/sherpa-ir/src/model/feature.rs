//! A feature file (FS-IR-39…55).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::common::{Args, Condition, Field, Meta, Origin};
use super::machine::{Machine, Send};

/// The body of a feature file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FeatureBody {
    /// Its use cases.
    #[schemars(length(min = 1))]
    pub use_cases: Vec<UseCase>,
    /// Its errors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<FeatureError>,
    /// Its screens.
    #[schemars(length(min = 1))]
    pub screens: Vec<Screen>,
    /// Entries, routes and exits.
    pub navigation: Navigation,
    /// Text keys and their catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strings: Option<Strings>,
    /// Its scenarios (written even when empty).
    pub scenarios: Vec<Scenario>,
    /// Requirements measured outside the IR.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub non_functional: Vec<NonFunctional>,
    /// Where an implementer may choose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discretion: Vec<Discretion>,
    /// Neutral hooks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<Hook>,
}

/// A use case (FS-IR-40).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UseCase {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its inputs.
    pub input: Vec<Field>,
    /// A type expression; `unit` for none.
    pub output: String,
    /// Feature errors it can end with.
    pub errors: Vec<String>,
    /// Promises of the caller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preconditions: Vec<Condition>,
    /// Promises of the use case.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub postconditions: Vec<Condition>,
    /// Its steps, in order.
    #[schemars(length(min = 1))]
    pub steps: Vec<Step>,
}

/// A step (FS-IR-41).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Ends with an error unless a condition holds or a value keeps its type's invariants.
    Check(CheckStep),
    /// Binds a name.
    Let(LetStep),
    /// Calls a port operation.
    Call(CallStep),
    /// Sends an event to a lifecycle.
    Apply(ApplyStep),
    /// Ends with a result.
    Return(ReturnStep),
}

impl Step {
    /// The step's kind, as the file writes it.
    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Check(_) => "check",
            Self::Let(_) => "let",
            Self::Call(_) => "call",
            Self::Apply(_) => "apply",
            Self::Return(_) => "return",
        }
    }

    /// The element keys of the step.
    #[must_use]
    pub const fn meta(&self) -> &Meta {
        match self {
            Self::Check(s) => &s.meta,
            Self::Let(s) => &s.meta,
            Self::Call(s) => &s.meta,
            Self::Apply(s) => &s.meta,
            Self::Return(s) => &s.meta,
        }
    }
}

/// A `check` step: `expr`, or `value` with `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(extend("oneOf" = [{"required": ["expr"]}, {"required": ["value", "type"]}]))]
pub struct CheckStep {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// A `bool` expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<String>,
    /// A value whose type's invariants must hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The type whose invariants are checked.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    /// The feature error it ends with otherwise.
    #[serde(rename = "else")]
    pub otherwise: String,
}

/// A `let` step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LetStep {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The name bound.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub ty: String,
    /// Its value.
    pub value: String,
}

/// A `call` step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CallStep {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// `alias.operation`.
    pub operation: String,
    /// Its inputs.
    #[serde(default)]
    pub with: Args,
    /// The name its result is bound to.
    #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<String>,
    /// Each error the operation raises, mapped to a feature error.
    pub errors: Args,
}

/// An `apply` step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyStep {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// `alias.Lifecycle`.
    pub machine: String,
    /// An event of the lifecycle.
    pub event: String,
    /// The value the event is applied to.
    pub to: String,
    /// The name the changed value is bound to.
    #[serde(rename = "as")]
    pub bind: String,
    /// The feature error it ends with when the lifecycle has no transition.
    #[serde(rename = "else")]
    pub otherwise: String,
}

/// A `return` step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnStep {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The result; absent for `unit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// A feature error (FS-IR-43).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FeatureError {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Field>,
    /// What the person can do about it.
    pub handling: Handling,
    /// What the person sees.
    pub outcome: Outcome,
}

/// What the person can do about an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Handling {
    /// Correct the input.
    Correct,
    /// Try the same action again.
    Retry,
    /// Only acknowledge.
    Acknowledge,
}

/// What the person sees of an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// Where it shows.
    pub surface: Surface,
    /// A text key.
    pub message: String,
}

/// Where an error shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// Beside the field.
    Field,
    /// A notice the person can dismiss.
    Notice,
    /// A message that blocks the screen.
    Blocking,
}

/// A screen (FS-IR-44).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// What it is opened with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Field>,
    /// Its state, assigned by transitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<ScreenField>,
    /// Values computed from the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub derived: Vec<Derived>,
    /// Its machine.
    pub machine: Machine,
    /// Its view.
    pub view: View,
}

/// A screen field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScreenField {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its type.
    #[serde(rename = "type")]
    pub ty: String,
    /// Its value when the screen opens.
    pub initial: String,
}

/// A derived value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Derived {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its type.
    #[serde(rename = "type")]
    pub ty: String,
    /// How it is computed.
    pub expr: String,
}

/// An effect a transition or a state entry asks for (FS-IR-45).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    /// Runs a use case.
    Run(RunEffect),
    /// Follows a route.
    Navigate(String),
    /// Leaves the feature through an exit (FS-IR-45).
    Exit(ExitEffect),
}

/// An `exit` effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExitEffect {
    /// An exit of the feature.
    pub id: String,
    /// Its params.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub with: Args,
}

/// A `run` effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunEffect {
    /// A use case of the feature.
    pub use_case: String,
    /// Its inputs.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub with: Args,
    /// The event its result is sent as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_success: Option<String>,
    /// The event its error is sent as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_failure: Option<String>,
}

/// A screen's view (FS-IR-46).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// A text key.
    pub title: String,
    /// Its nodes, in reading order.
    #[schemars(length(min = 1))]
    pub nodes: Vec<Node>,
}

/// A view node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Node {
    /// Text to read.
    Text(TextNode),
    /// Text to enter.
    Input(InputNode),
    /// Something to do.
    Action(ActionNode),
    /// One node per item of a list.
    List(ListNode),
    /// Nodes that belong together.
    Group(GroupNode),
    /// Work in progress.
    Progress(ProgressNode),
    /// A message.
    Message(MessageNode),
}

impl Node {
    /// The element keys of the node.
    #[must_use]
    pub const fn meta(&self) -> &Meta {
        match self {
            Self::Text(n) => &n.meta,
            Self::Input(n) => &n.meta,
            Self::Action(n) => &n.meta,
            Self::List(n) => &n.meta,
            Self::Group(n) => &n.meta,
            Self::Progress(n) => &n.meta,
            Self::Message(n) => &n.meta,
        }
    }

    /// The node's kind, as the file writes it.
    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Text(_) => "text",
            Self::Input(_) => "input",
            Self::Action(_) => "action",
            Self::List(_) => "list",
            Self::Group(_) => "group",
            Self::Progress(_) => "progress",
            Self::Message(_) => "message",
        }
    }

    /// The node's conditions; a progress node has only a visibility condition and its accessibility.
    #[must_use]
    pub const fn when(&self) -> Option<&Conditions> {
        match self {
            Self::Text(n) => Some(&n.when),
            Self::Input(n) => Some(&n.when),
            Self::Action(n) => Some(&n.when),
            Self::List(n) => Some(&n.when),
            Self::Group(n) => Some(&n.when),
            Self::Message(n) => Some(&n.when),
            Self::Progress(_) => None,
        }
    }

    /// The nodes inside it.
    #[must_use]
    pub fn children(&self) -> &[Self] {
        match self {
            Self::List(n) => &n.children,
            Self::Group(n) => &n.children,
            Self::Message(n) => &n.children,
            _ => &[],
        }
    }
    /// Its children, to change them.
    pub fn children_mut(&mut self) -> &mut [Self] {
        match self {
            Self::List(n) => &mut n.children,
            Self::Group(n) => &mut n.children,
            Self::Message(n) => &mut n.children,
            _ => &mut [],
        }
    }

    /// Its visibility condition, whatever its kind.
    #[must_use]
    pub const fn visible_when(&self) -> Option<&String> {
        match self {
            Self::Progress(n) => n.visible_when.as_ref(),
            Self::Text(n) => n.when.visible_when.as_ref(),
            Self::Input(n) => n.when.visible_when.as_ref(),
            Self::Action(n) => n.when.visible_when.as_ref(),
            Self::List(n) => n.when.visible_when.as_ref(),
            Self::Group(n) => n.when.visible_when.as_ref(),
            Self::Message(n) => n.when.visible_when.as_ref(),
        }
    }

    /// Its visibility condition, to change it.
    pub const fn visible_when_mut(&mut self) -> &mut Option<String> {
        match self {
            Self::Progress(n) => &mut n.visible_when,
            Self::Text(n) => &mut n.when.visible_when,
            Self::Input(n) => &mut n.when.visible_when,
            Self::Action(n) => &mut n.when.visible_when,
            Self::List(n) => &mut n.when.visible_when,
            Self::Group(n) => &mut n.when.visible_when,
            Self::Message(n) => &mut n.when.visible_when,
        }
    }

    /// Its enablement condition, to change it; `None` for a node that has none.
    pub const fn enabled_when_mut(&mut self) -> Option<&mut Option<String>> {
        match self {
            Self::Progress(_) => None,
            Self::Text(n) => Some(&mut n.when.enabled_when),
            Self::Input(n) => Some(&mut n.when.enabled_when),
            Self::Action(n) => Some(&mut n.when.enabled_when),
            Self::List(n) => Some(&mut n.when.enabled_when),
            Self::Group(n) => Some(&mut n.when.enabled_when),
            Self::Message(n) => Some(&mut n.when.enabled_when),
        }
    }
}

/// What every node may say about being seen and used.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
    /// Shown only while this holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_when: Option<String>,
    /// Usable only while this holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled_when: Option<String>,
    /// What assistive technology says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessibility: Option<Accessibility>,
}

/// Accessibility of a node.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Accessibility {
    /// A text key read instead of the visible text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The label's placeholders.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub label_args: Args,
    /// A text key of a hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Whether a change is announced.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub announce: bool,
}

/// A `text` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TextNode {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// A text key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Its placeholders.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub args: Args,
    /// A computed `string` instead of a key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Visibility, use and accessibility.
    #[serde(flatten)]
    pub when: Conditions,
}

/// An `input` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InputNode {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The label's text key.
    pub text: String,
    /// The `string` shown.
    pub value: String,
    /// One line or several.
    pub lines: Lines,
    /// The event a change sends; its one param is `value`.
    pub send: Send,
    /// An error shown at the input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<InputError>,
    /// Visibility, use and accessibility.
    #[serde(flatten)]
    pub when: Conditions,
}

/// One line or several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Lines {
    /// One line.
    Single,
    /// Several lines.
    Multiple,
}

/// An error shown at an input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InputError {
    /// When it shows.
    pub when: String,
    /// Its text key.
    pub text: String,
}

/// An `action` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActionNode {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its text key.
    pub text: String,
    /// What kind of action it is.
    pub role: Role,
    /// The event it sends.
    pub send: Send,
    /// Visibility, use and accessibility.
    #[serde(flatten)]
    pub when: Conditions,
}

/// The kind of an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// The main action.
    Primary,
    /// Another action.
    Secondary,
    /// An action that removes or loses something.
    Destructive,
    /// An action that moves somewhere.
    Navigation,
}

/// A `list` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListNode {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// What it lists.
    pub items: Items,
    /// The nodes of each item.
    #[schemars(length(min = 1))]
    pub children: Vec<Node>,
    /// Visibility, use and accessibility.
    #[serde(flatten)]
    pub when: Conditions,
}

/// What a list node lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Items {
    /// A list expression.
    #[serde(rename = "in")]
    pub source: String,
    /// The item's variable.
    #[serde(rename = "as")]
    pub name: String,
    /// An expression over the item that identifies it.
    pub key: String,
}

/// A `group` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupNode {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its nodes.
    #[schemars(length(min = 1))]
    pub children: Vec<Node>,
    /// Visibility, use and accessibility.
    #[serde(flatten)]
    pub when: Conditions,
}

/// A `progress` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProgressNode {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Shown only while this holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_when: Option<String>,
    /// What assistive technology says (a label is required).
    pub accessibility: Accessibility,
}

/// A `message` node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MessageNode {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its text key.
    pub text: String,
    /// Its placeholders.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub args: Args,
    /// How serious it is.
    pub severity: Severity,
    /// Nodes inside it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    /// Visibility, use and accessibility.
    #[serde(flatten)]
    pub when: Conditions,
}

/// How serious a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// Information.
    Info,
    /// An error.
    Error,
}

/// Entries, routes and exits (FS-IR-47).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Navigation {
    /// Where the feature can be entered.
    #[schemars(length(min = 1))]
    pub entries: Vec<Entry>,
    /// Moves between its screens.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<Route>,
    /// Where it hands over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exits: Vec<Exit>,
}

/// An entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The screen it opens.
    pub screen: String,
    /// The params it takes: the screen's.
    pub params: Vec<Field>,
}

/// A route.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The screen it starts at.
    pub from: String,
    /// The screen it leads to.
    pub to: String,
    /// How it moves.
    pub kind: RouteKind,
    /// The target's params (push and modal).
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub params: Args,
    /// The event sent to the screen shown again (back).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_arrive: Option<Send>,
}

/// How a route moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum RouteKind {
    /// The target goes on top; the person can go back.
    Push,
    /// The target is presented over the current screen until a back closes it.
    Modal,
    /// The top screen closes.
    Back,
}

/// An exit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Exit {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The screen it leaves from.
    pub from: String,
    /// What it hands over.
    pub params: Vec<Field>,
}

/// Text keys and their catalog (FS-IR-49).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Strings {
    /// The BCP 47 tag of the source language.
    pub language: String,
    /// The ID of a `strings` asset.
    pub catalog: String,
    /// The keys.
    pub keys: Vec<TextKey>,
}

/// A text key: no title, its words are in the catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TextKey {
    /// The key.
    #[schemars(regex(pattern = r"^[A-Za-z][A-Za-z0-9]*$"))]
    pub id: String,
    /// What the text is for.
    #[schemars(regex(pattern = r"^[^\r\n]+$"), length(max = 240))]
    pub description: String,
    /// Its placeholders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// Where it comes from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub origin: Vec<Origin>,
}

/// A scenario (FS-IR-50).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Use cases and feature errors it exercises.
    #[schemars(length(min = 1))]
    pub covers: Vec<String>,
    /// Where it starts.
    pub start: Start,
    /// Port answers, in the order calls happen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<PortAnswer>,
    /// What the person does and what is seen.
    #[schemars(length(min = 1))]
    pub steps: Vec<ScenarioStep>,
}

/// Where a scenario starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Start {
    /// At an entry.
    Entry(String),
    /// At a screen opened with params.
    Screen(ScreenStart),
}

/// A start at a screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScreenStart {
    /// The screen.
    pub id: String,
    /// Its params.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub with: Args,
}

/// A port's answer in a scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PortAnswer {
    /// `alias.operation`.
    pub operation: String,
    /// What the call's inputs must satisfy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expect: Vec<String>,
    /// The answer.
    pub answer: Answer,
}

/// An answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    /// A constant of the output type.
    Returns(String),
    /// An error the operation raises.
    Fails(String),
}

/// A scenario step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ScenarioStep {
    /// The person sends an event.
    Send(Send),
    /// What must be seen.
    Expect(Expect),
    /// The person's system back, in a journey only (FS-IR-86).
    Back(Back),
}

/// A `back` step: no keys.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Back {}

/// What must be seen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Expect {
    /// The screen on top.
    pub screen: String,
    /// Its state.
    pub state: String,
    /// A `bool` over its fields and derived values.
    #[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// Nodes shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visible: Vec<String>,
    /// Nodes not shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
}

/// A non-functional requirement (FS-IR-53).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NonFunctional {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// How it is measured.
    pub criterion: Criterion,
}

/// A measurable criterion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    /// What is measured.
    pub metric: String,
    /// How it compares.
    pub operator: Operator,
    /// The bound.
    pub value: serde_json::Number,
    /// The unit.
    pub unit: String,
    /// Elements it applies to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applies_to: Vec<String>,
}

/// A comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[allow(missing_docs)]
pub enum Operator {
    #[serde(rename = "<")]
    Lt,
    #[serde(rename = "<=")]
    Le,
    #[serde(rename = "==")]
    Eq,
    #[serde(rename = ">=")]
    Ge,
    #[serde(rename = ">")]
    Gt,
}

/// A zone where an implementer may choose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Discretion {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Elements of the file.
    #[schemars(length(min = 1))]
    pub scope: Vec<String>,
    /// What bounds the choice.
    #[schemars(length(min = 1))]
    pub bounds: Vec<String>,
}

/// A neutral hook (FS-IR-54).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Hook {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Where it attaches.
    pub at: HookAt,
    /// What it is for.
    pub purpose: HookPurpose,
    /// Why the IR cannot say it.
    pub reason: String,
}

/// Where a hook attaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum HookAt {
    /// A node of a screen.
    Node(NodeRef),
    /// A moment of a screen.
    Moment(MomentRef),
}

/// A node of a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NodeRef {
    /// The screen.
    pub screen: String,
    /// The node.
    pub node: String,
}

/// A moment of a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MomentRef {
    /// The screen.
    pub screen: String,
    /// The moment.
    pub on: Moment,
}

/// A moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum Moment {
    Appear,
    Disappear,
    Foreground,
    Background,
}

/// What a hook is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum HookPurpose {
    Visual,
    Animation,
    Accessibility,
    Performance,
}
