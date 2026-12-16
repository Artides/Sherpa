//! A composition file (FS-IR-56…60).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::common::{Args, Meta};

/// The body of a composition file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CompositionBody {
    /// The app.
    pub app: App,
    /// The features composed.
    #[schemars(length(min = 1))]
    pub features: Vec<ComposedFeature>,
    /// Where the app starts.
    pub entry: AppEntry,
    /// Which instance of each port each feature gets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wiring: Vec<Wiring>,
    /// How features reach each other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub navigation: Vec<Link>,
    /// Journeys through the app (FS-IR-86).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<crate::model::feature::Scenario>,
}

/// The app (FS-IR-57).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct App {
    /// Its name as the person reads it.
    pub name: String,
    /// The targets it is built for.
    #[schemars(length(min = 1))]
    pub targets: Vec<String>,
    /// Its icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<Icon>,
    /// Its launch screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<Launch>,
}

/// The app's icon: `png` asset IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Icon {
    /// The full icon.
    pub flat: String,
    /// The foreground layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground: Option<String>,
    /// The one-colour form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monochrome: Option<String>,
}

/// The launch screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Launch {
    /// The path of a colour token.
    pub background: String,
    /// A `png` asset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
}

/// A composed feature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ComposedFeature {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The alias of a required feature file.
    pub feature: String,
}

/// Where the app starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppEntry {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// `alias.Entry`.
    pub to: String,
    /// The entry's params.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub with: Args,
}

/// A wiring of a port (FS-IR-59).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Wiring {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// The alias of a required port file.
    pub port: String,
    /// The features that get it.
    #[schemars(length(min = 1))]
    pub consumers: Vec<String>,
    /// How long one instance lives.
    pub scope: Scope,
}

/// How long a port instance lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// For the life of the app, shared.
    App,
    /// One per entry into each consumer.
    Feature,
}

/// A link from a feature's exit to a feature's entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// `alias.Exit`.
    pub from: String,
    /// `alias.Entry`.
    pub to: String,
    /// The entry's params, over the exit's params.
    #[serde(default, skip_serializing_if = "Args::is_empty")]
    pub with: Args,
}
