//! A port file (FS-IR-29…38).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::common::{Condition, Field, Fielded, Meta};
use super::domain::TypeDef;
use super::machine::Protocol;

/// The body of a port file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PortBody {
    /// Who writes the modules.
    pub owner: Owner,
    /// A hook with a contract: a target may have no module.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// The module of each target.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub implementations: BTreeMap<Target, Implementation>,
    /// Types of the port's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<TypeDef>,
    /// Its operations.
    #[schemars(length(min = 1))]
    pub operations: Vec<Operation>,
    /// Its errors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<Fielded>,
    /// Events it pushes to its users.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Fielded>,
    /// When each operation may be called.
    pub protocol: Protocol,
    /// Platform capabilities it needs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<CapabilityUse>,
    /// Data it uses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data: Vec<DataUse>,
}

/// A target name, such as `ios`.
pub type Target = String;

/// Who owns a port's modules (FS-IR-30).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Owner {
    /// The kind of owner.
    pub party: Party,
    /// The person, team or vendor.
    #[schemars(regex(pattern = r"^[^\r\n]+$"))]
    pub name: String,
}

/// The kind of owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Party {
    /// People of this project.
    Us,
    /// A vendor's SDK or service.
    ThirdParty,
    /// The operating system's own service.
    Platform,
}

/// A target's module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Implementation {
    /// A path under `native/<target>/`.
    pub module: String,
}

/// An operation (FS-IR-31).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    /// Element keys.
    #[serde(flatten)]
    pub meta: Meta,
    /// Its inputs.
    pub input: Vec<Field>,
    /// A type expression; `unit` for none.
    pub output: String,
    /// The errors it raises and what each leaves.
    pub raises: Vec<Raise>,
    /// Promises of the caller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preconditions: Vec<Condition>,
    /// Promises of the operation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub postconditions: Vec<Condition>,
    /// How long it may take.
    pub timing: Timing,
    /// Which thread calls and completes.
    pub threading: Threading,
    /// The answer of an optional port without a module.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<PortDefault>,
}

/// An error an operation raises, with what a call ending with it leaves (FS-IR-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Raise {
    /// An error of the port.
    pub error: String,
    /// What it leaves behind.
    pub effect: FailureEffect,
}

/// What a failed call leaves behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum FailureEffect {
    /// Nothing changed.
    None,
    /// Some of the work happened.
    Partial,
    /// The caller cannot know.
    Unknown,
}

/// Timing of an operation (FS-IR-33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    /// Whether the caller waits.
    pub mode: TimingMode,
    /// How long the port waits before giving up.
    #[schemars(range(min = 1))]
    pub timeout_ms: u32,
    /// The error a timeout ends with.
    pub on_timeout: String,
}

/// Whether the caller waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum TimingMode {
    /// The call suspends until an answer.
    Suspending,
    /// The call answers at once.
    Immediate,
}

/// Threads of a call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Threading {
    /// Where it may be called.
    pub call: CallThread,
    /// Where it completes.
    pub completion: CompletionThread,
}

/// Where an operation may be called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum CallThread {
    /// Any thread.
    Any,
    /// The main thread only.
    Main,
}

/// Where an operation completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum CompletionThread {
    /// The caller's thread.
    Caller,
    /// The main thread.
    Main,
}

/// The default answer of an optional port's operation (FS-IR-35).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PortDefault {
    /// A constant of the output type.
    Returns(String),
    /// An error the operation raises.
    Fails(String),
}

/// A capability the port needs (FS-IR-37).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityUse {
    /// The capability.
    pub capability: Capability,
    /// The text the person is shown, by language.
    #[schemars(length(min = 1))]
    pub purpose: BTreeMap<String, String>,
    /// Whether the app cannot work without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

/// The closed neutral set of capabilities.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum Capability {
    #[serde(rename = "motion")]
    #[allow(missing_docs)]
    Motion,
    #[serde(rename = "location")]
    #[allow(missing_docs)]
    Location,
    #[serde(rename = "camera")]
    #[allow(missing_docs)]
    Camera,
    #[serde(rename = "microphone")]
    #[allow(missing_docs)]
    Microphone,
    #[serde(rename = "photos")]
    #[allow(missing_docs)]
    Photos,
    #[serde(rename = "contacts")]
    #[allow(missing_docs)]
    Contacts,
    #[serde(rename = "calendar")]
    #[allow(missing_docs)]
    Calendar,
    #[serde(rename = "health")]
    #[allow(missing_docs)]
    Health,
    #[serde(rename = "notifications")]
    #[allow(missing_docs)]
    Notifications,
    #[serde(rename = "network")]
    #[allow(missing_docs)]
    Network,
    #[serde(rename = "local-network")]
    #[allow(missing_docs)]
    LocalNetwork,
    #[serde(rename = "bluetooth")]
    #[allow(missing_docs)]
    Bluetooth,
    #[serde(rename = "biometrics")]
    #[allow(missing_docs)]
    Biometrics,
    #[serde(rename = "speech")]
    #[allow(missing_docs)]
    Speech,
    #[serde(rename = "background.fetch")]
    #[allow(missing_docs)]
    BackgroundFetch,
    #[serde(rename = "background.processing")]
    #[allow(missing_docs)]
    BackgroundProcessing,
    #[serde(rename = "background.location")]
    #[allow(missing_docs)]
    BackgroundLocation,
    #[serde(rename = "background.audio")]
    #[allow(missing_docs)]
    BackgroundAudio,
    #[serde(rename = "background.after-restart")]
    #[allow(missing_docs)]
    BackgroundAfterRestart,
}

/// A use of data (FS-IR-37).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DataUse {
    /// The kind of data.
    pub kind: DataKind,
    /// Whether it leaves the device.
    pub leaves: bool,
    /// Whether it is linked to the person.
    pub linked: bool,
    /// Whether it is used for tracking.
    pub tracking: bool,
}

/// The closed neutral set of data kinds.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[allow(missing_docs)]
pub enum DataKind {
    #[serde(rename = "name")]
    Name,
    #[serde(rename = "email")]
    Email,
    #[serde(rename = "phone")]
    Phone,
    #[serde(rename = "address")]
    Address,
    #[serde(rename = "location.precise")]
    LocationPrecise,
    #[serde(rename = "location.coarse")]
    LocationCoarse,
    #[serde(rename = "health")]
    Health,
    #[serde(rename = "fitness")]
    Fitness,
    #[serde(rename = "financial")]
    Financial,
    #[serde(rename = "contacts")]
    Contacts,
    #[serde(rename = "user-content")]
    UserContent,
    #[serde(rename = "photos")]
    Photos,
    #[serde(rename = "audio")]
    Audio,
    #[serde(rename = "browsing")]
    Browsing,
    #[serde(rename = "search")]
    Search,
    #[serde(rename = "identifiers.user")]
    IdentifiersUser,
    #[serde(rename = "identifiers.device")]
    IdentifiersDevice,
    #[serde(rename = "purchases")]
    Purchases,
    #[serde(rename = "usage")]
    Usage,
    #[serde(rename = "diagnostics")]
    Diagnostics,
    #[serde(rename = "other")]
    Other,
}
