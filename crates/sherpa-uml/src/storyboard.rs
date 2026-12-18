//! Storyboards: a feature's frames with its navigation as data (FS-UML-26), and a composition's
//! frames across its features, filled from its journeys, with the links between them (FS-UML-27).

use std::path::Path;

use serde::Serialize;
use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_ir::model::feature::FeatureBody;
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_sem::journeys::{JourneyPrepared, run_journeys};
use sherpa_sem::record::ViewEntry;
use sherpa_sem::run::RunResult;
use sherpa_sem::scenarios::Prepared;
use sherpa_sem::views::{Origin, storyboard};
use sherpa_sem::walks::{Walks, walks as compute_walks};

use crate::class::word;

/// One screen and state, with the view tree of the first record that reaches it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryFrame {
    /// The screen.
    pub screen: String,
    /// The state.
    pub state: String,
    /// The scenario, walk or journey and the step its tree comes from; none when unreached.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Origin>,
    /// Whether the tree comes from a journey of the composition (FS-UML-27).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub journey: bool,
    /// The view tree; none when unreached.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<Vec<ViewEntry>>,
}

impl StoryFrame {
    /// Whether no record reaches the pair.
    #[must_use]
    pub const fn unreached(&self) -> bool {
        self.from.is_none()
    }
}

/// A navigation entry and the screen it opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryData {
    /// The entry's ID.
    pub id: String,
    /// Its screen.
    pub screen: String,
}

/// A route from screen to screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteData {
    /// The route's ID.
    pub id: String,
    /// The screen it leaves.
    pub from: String,
    /// The screen it opens.
    pub to: String,
    /// `push`, `modal`, `back`, …
    pub kind: String,
}

/// An exit and the screen it leaves from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExitData {
    /// The exit's ID.
    pub id: String,
    /// The screen it leaves.
    pub from: String,
}

/// A feature's navigation as data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NavigationData {
    /// Its entries.
    pub entries: Vec<EntryData>,
    /// Its routes.
    pub routes: Vec<RouteData>,
    /// Its exits.
    pub exits: Vec<ExitData>,
}

/// The storyboard of a feature (FS-UML-26).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FeatureStoryboard {
    /// The IR ID.
    pub ir: String,
    /// Its version.
    pub version: String,
    /// One frame per screen and state, in written order.
    pub frames: Vec<StoryFrame>,
    /// Its navigation.
    pub navigation: NavigationData,
}

/// A screen of a composed feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreenRef {
    /// The composition's alias of the feature.
    pub feature: String,
    /// The screen.
    pub screen: String,
}

/// A navigation link of the composition, from screen to screen across features.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkData {
    /// The link's ID.
    pub id: String,
    /// The screen its exit leaves.
    pub from: ScreenRef,
    /// The screen its entry opens.
    pub to: ScreenRef,
}

/// A composed feature's frames.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComposedFrames {
    /// The composition's alias of the feature.
    pub alias: String,
    /// Its IR ID.
    pub ir: String,
    /// Its frames: its own, then pairs its runs leave unreached filled from the journeys.
    pub frames: Vec<StoryFrame>,
}

/// The storyboard of a composition (FS-UML-27).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompositionStoryboard {
    /// The IR ID.
    pub ir: String,
    /// Its version.
    pub version: String,
    /// Per composed feature, in the composition's order.
    pub features: Vec<ComposedFrames>,
    /// The screen the app opens on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<ScreenRef>,
    /// The navigation links between features.
    pub links: Vec<LinkData>,
}

/// A storyboard of either kind.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Storyboard {
    /// A feature's.
    Feature(FeatureStoryboard),
    /// A composition's.
    Composition(CompositionStoryboard),
}

fn navigation(body: &FeatureBody) -> NavigationData {
    let nav = &body.navigation;
    NavigationData {
        entries: nav
            .entries
            .iter()
            .map(|e| EntryData {
                id: e.meta.id.clone(),
                screen: e.screen.clone(),
            })
            .collect(),
        routes: nav
            .routes
            .iter()
            .map(|r| RouteData {
                id: r.meta.id.clone(),
                from: r.from.clone(),
                to: r.to.clone(),
                kind: word(&r.kind),
            })
            .collect(),
        exits: nav
            .exits
            .iter()
            .map(|x| ExitData {
                id: x.meta.id.clone(),
                from: x.from.clone(),
            })
            .collect(),
    }
}

/// The frames of the feature `entry`: from `walks` when given (a frozen version's stored walks),
/// else from the walks computed in memory.
fn frames(
    snapshot: &Snapshot,
    links: &Links<'_>,
    entry: &Entry,
    root: Option<&Path>,
    walks: Option<&Walks>,
) -> Vec<StoryFrame> {
    let prepared = Prepared::new(snapshot, links, entry, root);
    let prog = prepared.program();
    let computed;
    let walks = if walks.is_some() {
        walks
    } else {
        computed = compute_walks(&prog);
        computed.as_ref()
    };
    storyboard(&prog, walks)
        .into_iter()
        .map(|f| StoryFrame {
            screen: f.screen,
            state: f.state,
            from: f.from,
            journey: false,
            view: f.view,
        })
        .collect()
}

/// The storyboard of the feature `entry` (FS-UML-26); `None` for any other file. `walks` are the
/// stored walks of a frozen version; without them the walks are computed in memory.
#[must_use]
pub fn feature(
    snapshot: &Snapshot,
    links: &Links<'_>,
    entry: &Entry,
    root: Option<&Path>,
    walks: Option<&Walks>,
) -> Option<FeatureStoryboard> {
    let IrFile::Feature(f) = &entry.ir else {
        return None;
    };
    Some(FeatureStoryboard {
        ir: f.header.id.clone(),
        version: f.header.version.to_string(),
        frames: frames(snapshot, links, entry, root, walks),
        navigation: navigation(&f.body),
    })
}

/// The screen `alias.entry` opens, when the feature and its entry exist.
fn entry_screen(features: &[(String, &FeatureBody)], to: &str) -> Option<ScreenRef> {
    let (alias, id) = to.split_once('.')?;
    let (_, body) = features.iter().find(|(a, _)| a == alias)?;
    let e = body.navigation.entries.iter().find(|e| e.meta.id == id)?;
    Some(ScreenRef {
        feature: alias.to_owned(),
        screen: e.screen.clone(),
    })
}

/// The screen the exit `alias.exit` leaves.
fn exit_screen(features: &[(String, &FeatureBody)], from: &str) -> Option<ScreenRef> {
    let (alias, id) = from.split_once('.')?;
    let (_, body) = features.iter().find(|(a, _)| a == alias)?;
    let x = body.navigation.exits.iter().find(|x| x.meta.id == id)?;
    Some(ScreenRef {
        feature: alias.to_owned(),
        screen: x.from.clone(),
    })
}

/// Fills each pair the features' own runs leave unreached with the view tree of the first record of
/// the journeys (in order, steps in order) whose top screen (`alias.Screen`) and state are that
/// pair, marked as coming from that journey and step (FS-UML-27).
pub fn fill(features: &mut [ComposedFrames], journeys: &[(String, RunResult)]) {
    for f in features {
        for frame in f.frames.iter_mut().filter(|fr| fr.unreached()) {
            let screen = format!("{}.{}", f.alias, frame.screen);
            let found = journeys.iter().find_map(|(journey, result)| {
                result.records.iter().find_map(|r| {
                    (r.screen.as_deref() == Some(screen.as_str())
                        && r.state.as_deref() == Some(frame.state.as_str()))
                    .then(|| (journey.clone(), r.step, r.view.clone()))
                })
            });
            if let Some((journey, step, view)) = found {
                frame.from = Some(Origin { run: journey, step });
                frame.journey = true;
                frame.view = Some(view);
            }
        }
    }
}

/// The storyboard of the composition `entry` (FS-UML-27); `None` for any other file.
#[must_use]
pub fn composition<'s>(
    snapshot: &'s Snapshot,
    links: &'s Links<'s>,
    entry: &'s Entry,
    root: Option<&Path>,
) -> Option<CompositionStoryboard> {
    let IrFile::Composition(c) = &entry.ir else {
        return None;
    };
    let id = &c.header.id;
    let mut bodies: Vec<(String, &FeatureBody)> = Vec::new();
    let mut features = Vec::new();
    for f in &c.body.features {
        let Some(provider) = links.get(id, &f.feature).map(|r| r.provider) else {
            continue;
        };
        let IrFile::Feature(doc) = &provider.ir else {
            continue;
        };
        bodies.push((f.feature.clone(), &doc.body));
        features.push(ComposedFrames {
            alias: f.feature.clone(),
            ir: doc.header.id.clone(),
            frames: frames(snapshot, links, provider, root, None),
        });
    }
    if features
        .iter()
        .any(|f| f.frames.iter().any(StoryFrame::unreached))
        && let Some(jp) = JourneyPrepared::new(snapshot, links, entry, root)
    {
        fill(&mut features, &run_journeys(&jp.program(), None));
    }
    Some(CompositionStoryboard {
        ir: id.clone(),
        version: c.header.version.to_string(),
        entry: entry_screen(&bodies, &c.body.entry.to),
        links: c
            .body
            .navigation
            .iter()
            .filter_map(|l| {
                Some(LinkData {
                    id: l.meta.id.clone(),
                    from: exit_screen(&bodies, &l.from)?,
                    to: entry_screen(&bodies, &l.to)?,
                })
            })
            .collect(),
        features,
    })
}
