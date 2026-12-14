//! What the storyboard shows, read from the IR: the composition's features and entry, each feature's screens (states,
//! semantic view) and routes. Built by `ide-core::storyboard` from the YAML the engine serves; every element carries the
//! address the IR view reveals (the one `ir.edit` resolves).

/// One node of a screen's semantic view, flattened in reading order: the seven kinds of the IR (`text`, `input`, `action`,
/// `list`, `group`, `message`, `progress`, and any the engine adds) with the label shown on the wireframe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewNode {
    pub id: String,
    pub kind: String,
    /// The text key or title shown; the IR's string keys are shown as keys, not resolved.
    pub label: String,
    pub depth: usize,
    /// Shown only in some states (`visibleWhen`).
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub id: String,
    pub title: String,
    pub states: Vec<String>,
    pub view: Vec<ViewNode>,
    /// In the feature's IR, e.g. `screens/NoteList`.
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub id: String,
    pub from: String,
    pub to: String,
    /// `push`, `back`, `modal`, `replace`, …
    pub kind: String,
    pub title: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    /// The feature's IR id, e.g. `notes.feature`.
    pub ir: String,
    /// The composition's id for it (`features[].id`), when it is composed.
    pub composed_as: Option<String>,
    pub title: String,
    pub screens: Vec<Screen>,
    pub routes: Vec<Route>,
    /// The screens its entries open on.
    pub entries: Vec<String>,
    /// The address of the composition's element that composes it.
    pub address: Option<String>,
}

impl Feature {
    pub fn screen(&self, id: &str) -> Option<&Screen> {
        self.screens.iter().find(|s| s.id == id)
    }
}

/// What the storyboard could not draw, in words, with the IR and element it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub ir: String,
    pub address: Option<String>,
    pub message: String,
}

/// A link between features at the app level: the composition's entry or navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLink {
    /// `None`: the app's start.
    pub from: Option<String>,
    /// A feature's IR id.
    pub to: String,
    pub title: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Story {
    /// The composition's IR id and app name, when there is one.
    pub composition: Option<String>,
    pub app: Option<String>,
    pub features: Vec<Feature>,
    pub links: Vec<AppLink>,
    pub problems: Vec<Problem>,
}

impl Story {
    pub fn feature(&self, ir: &str) -> Option<&Feature> {
        self.features.iter().find(|f| f.ir == ir)
    }

    pub fn screens(&self) -> usize {
        self.features.iter().map(|f| f.screens.len()).sum()
    }
}
