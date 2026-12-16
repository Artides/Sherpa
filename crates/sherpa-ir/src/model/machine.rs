//! State machines (FS-IR-19…24): domain lifecycles, port protocols and screen machines share one form.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::common::{Args, Field, Meta};
use super::feature::Effect;

/// A state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// No transition leaves it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub terminal: bool,
    /// Effects asked for on entering it (screens only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entry: Vec<Effect>,
}

/// An event a machine handles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// What it carries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Field>,
}

/// A transition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The states it leaves from.
    #[schemars(length(min = 1))]
    pub from: Vec<String>,
    /// The event that fires it.
    pub event: String,
    /// The state it enters.
    pub to: String,
    /// A `bool` expression; the last transition of a group has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<String>,
    /// New values of screen fields (screens only).
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub assign: Args,
    /// Effects asked for (screens only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
}

/// Pairs of states and events deliberately not handled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Ignored {
    /// The states.
    #[schemars(length(min = 1))]
    pub states: Vec<String>,
    /// The events.
    #[schemars(length(min = 1))]
    pub events: Vec<String>,
    /// Why they are not handled.
    pub rationale: String,
}

/// A machine with its own events: a lifecycle's or a screen's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    /// The state it starts in.
    pub initial: String,
    /// Its states.
    #[schemars(length(min = 1))]
    pub states: Vec<State>,
    /// Its events.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
    /// Its transitions.
    pub transitions: Vec<Transition>,
    /// Pairs not handled, on purpose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<Ignored>,
}

/// A port's protocol: a machine whose events are the port's operations and pushed events (FS-IR-36).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Protocol {
    /// The state it starts in.
    pub initial: String,
    /// Its states.
    #[schemars(length(min = 1))]
    pub states: Vec<State>,
    /// Its transitions.
    pub transitions: Vec<Transition>,
    /// Pairs not handled, on purpose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<Ignored>,
}

/// A send of an event with its arguments: a view node's or a scenario step's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Send {
    /// The event.
    pub event: String,
    /// Its params.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub with: Args,
}
