//! `brief` cases on an amendment (12 FS-EVAL-08, FS-EVAL-11; CR-1 §8 from BR-3): the developer
//! makes the amendment the script plants, and the delta writer merges its link into the brief.
//! Scored by entry comparison:
//!
//! - `stable`: 1 when every entry no label names is byte-identical after the merge;
//! - `cites`: 1 when every entry the merge added or changed cites a turn of the amendment link, and
//!   every withdrawal names that link (0 when nothing changed);
//! - `replaced`: labels met, over labels; a label `present` on an entry is met when the entry
//!   changed and holds one of its words, a label `absent` when the entry was withdrawn.

use std::collections::{BTreeMap, BTreeSet};

use sherpa_brief::{Brief, EntryId};

use super::{stopped, the_flow};
use crate::eval::case::{Case, Expect};
use crate::eval::metric::{Metric, Value as MetricValue};
use crate::eval::run::{Copy, Developer, Harness, Measured};
use crate::flow;
use crate::interview::acts::{self, Amend};
use crate::interview::review;
use crate::interview::view::View;

fn load(h: &Harness<'_>, root: &std::path::Path) -> Result<Brief, String> {
    let loaded = sherpa_brief::load::load(root, h.material.brief(), h.context);
    match (loaded.brief, loaded.diagnostics.first()) {
        (Some(b), None) => Ok(b),
        (_, Some(d)) => Err(format!("the brief does not load: {}", d.rule)),
        (None, None) => Err("there is no brief".to_owned()),
    }
}

pub(super) fn run(
    h: &Harness<'_>,
    case: &Case,
    developer: &dyn Developer,
    copy: &Copy,
) -> Measured {
    let (text, about) = developer
        .amendment()
        .ok_or_else(|| "the script plants no amendment".to_owned())?;
    let env = copy.env(h);
    let root = copy.root.as_path();
    let id = the_flow(root)?;
    let before = load(h, root)?;
    acts::amend(
        &env,
        &id,
        &Amend {
            text,
            about,
            packet: None,
            author: h.material.author().to_owned(),
        },
    )
    .map_err(|e| stopped(&e))?;
    let record = flow::read(root, &id).map_err(|e| e.diagnostic().rule.to_string())?;
    let view = View::load(root, &record).map_err(|e| stopped(&e))?;
    let link = view
        .open()
        .cloned()
        .ok_or_else(|| "the amendment opened no link".to_owned())?;
    let n = review::through(&link);
    let after = review::write_brief(&env, &view, &link, Some(&before), n, false, None)
        .map_err(|e| stopped(&e))?
        .ok_or_else(|| "the delta writer reached its bound".to_owned())?;
    Ok(metrics(case, &before, &after, &link))
}

fn metrics(
    case: &Case,
    before: &Brief,
    after: &Brief,
    link: &sherpa_brief::Link,
) -> BTreeMap<Metric, MetricValue> {
    let labelled: BTreeSet<EntryId> = case
        .file
        .labels
        .iter()
        .filter_map(|l| l.matches.parse().ok())
        .collect();
    let json = |b: &Brief, id: EntryId| b.entry(id).map(|e| e.to_json());
    let stable = before
        .entries()
        .iter()
        .map(sherpa_brief::model::EntryView::id)
        .filter(|id| !labelled.contains(id))
        .all(|id| json(after, id) == json(before, id));
    let turns = link.from..=link.last();
    let changed: Vec<EntryId> = after
        .entries()
        .iter()
        .map(sherpa_brief::model::EntryView::id)
        .filter(|id| json(after, *id) != json(before, *id))
        .collect();
    let withdrawn: Vec<&sherpa_brief::model::Withdrawn> = after
        .withdrawn
        .iter()
        .filter(|w| !before.withdrawn.iter().any(|b| b.id == w.id))
        .collect();
    let cites = (!changed.is_empty() || !withdrawn.is_empty())
        && changed.iter().all(|id| {
            after
                .entry(*id)
                .is_some_and(|e| e.turns().iter().any(|t| turns.contains(t)))
        })
        && withdrawn.iter().all(|w| w.link == link.id);
    let met = case
        .file
        .labels
        .iter()
        .filter(|label| {
            let Ok(id) = label.matches.parse::<EntryId>() else {
                return false;
            };
            match label.expect {
                Expect::Present => {
                    changed.contains(&id) && after.entry(id).is_some_and(|e| label.worded(e.text()))
                }
                Expect::Absent => after.entry(id).is_none() && withdrawn.iter().any(|w| w.id == id),
            }
        })
        .count();
    let total = case.file.labels.len();
    BTreeMap::from([
        (Metric::Stable, MetricValue::flag(stable)),
        (Metric::Cites, MetricValue::flag(cites)),
        (
            Metric::Replaced,
            MetricValue::share(
                u64::try_from(met).unwrap_or(u64::MAX),
                u64::try_from(total).unwrap_or(u64::MAX),
            ),
        ),
    ])
}
