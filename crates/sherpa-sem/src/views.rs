//! What a feature looks like and how a run unfolds: the storyboard (FS-SEM-44) and sequence data
//! (FS-SEM-47, FS-SEM-48). Both are computed on request and write nothing.

use serde::{Deserialize, Serialize};

use crate::program::Program;
use crate::record::{Failure, Message, Record, ViewEntry};
use crate::run::{Drive, run};
use crate::scenarios::run_all;
use crate::walks::{Walks, drive as walk_drive};

/// Where a storyboard tree comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    /// The scenario or walk.
    pub run: String,
    /// The step of its record.
    pub step: usize,
}

/// One screen and state of the storyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    /// The screen.
    pub screen: String,
    /// The state.
    pub state: String,
    /// Where its tree comes from; none when no record reaches the pair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Origin>,
    /// The view tree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<Vec<ViewEntry>>,
}

/// The storyboard of a feature program: one frame per screen and state, in written order, from the
/// written scenarios' records and then the walks' (FS-SEM-44).
#[must_use]
pub fn storyboard(prog: &Program<'_>, walks: Option<&Walks>) -> Vec<Frame> {
    let Some(body) = prog.feature() else {
        return Vec::new();
    };
    let mut runs: Vec<(String, Vec<Record>)> = run_all(prog)
        .into_iter()
        .map(|(id, r)| (id, r.records))
        .collect();
    runs.extend(
        walks
            .map_or(&[][..], |w| w.walks.as_slice())
            .iter()
            .map(|w| (w.id.clone(), w.records.clone())),
    );
    let mut frames = Vec::new();
    for screen in &body.screens {
        for state in &screen.machine.states {
            let found = runs.iter().find_map(|(id, records)| {
                records.iter().find_map(|r| {
                    (r.screen.as_deref() == Some(screen.meta.id.as_str())
                        && r.state.as_deref() == Some(state.meta.id.as_str()))
                    .then(|| (id.clone(), r.step, r.view.clone()))
                })
            });
            frames.push(Frame {
                screen: screen.meta.id.clone(),
                state: state.meta.id.clone(),
                from: found.as_ref().map(|(id, step, _)| Origin {
                    run: id.clone(),
                    step: *step,
                }),
                view: found.map(|(_, _, view)| view),
            });
        }
    }
    frames
}

/// The sequence data of one run (FS-SEM-47, FS-SEM-48).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sequence {
    /// The scenario or walk.
    pub run: String,
    /// The lifelines: `person`, then in the order of their first message.
    pub lifelines: Vec<String>,
    /// The messages, in the order they happen.
    pub messages: Vec<Message>,
    /// The failure the messages stop at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

/// The sequence data of a drive.
#[must_use]
pub fn sequence(prog: &Program<'_>, drive: &Drive<'_>) -> Sequence {
    let result = run(prog, drive, None, true);
    let mut lifelines = vec!["person".to_owned()];
    for m in &result.messages {
        for line in [&m.from, &m.to] {
            if !lifelines.contains(line) {
                lifelines.push(line.clone());
            }
        }
    }
    Sequence {
        run: drive.name.clone(),
        lifelines,
        messages: result.messages,
        failure: result.failure,
    }
}

/// The sequence data of a written scenario or a stored walk of a feature, by ID.
#[must_use]
pub fn sequence_of(prog: &Program<'_>, id: &str, walks: Option<&Walks>) -> Option<Sequence> {
    let body = prog.feature()?;
    if let Some(i) = body.scenarios.iter().position(|s| s.meta.id == id) {
        return crate::scenarios::drive(body, i).map(|d| sequence(prog, &d));
    }
    let walk = walks?.walks.iter().find(|w| w.id == id)?;
    walk_drive(prog, walk).map(|d| sequence(prog, &d))
}
