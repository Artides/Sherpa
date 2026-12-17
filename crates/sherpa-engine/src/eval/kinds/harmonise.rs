//! `harmonise` cases (12 FS-EVAL-08, FS-EVAL-11, FS-EVAL-34): G1 in harmonise mode after the flow's
//! last clarify merge, on the seeded material and on the sound material. A label `present` names
//! two entry IDs; a question harmonise asked matches it when its `about` is exactly that pair.
//!
//! - `recall`: labels `present` matched by a question on the seeded material, over them;
//! - `falseQuestions`: the questions asked on the sound material.

use std::collections::{BTreeMap, BTreeSet};

use sherpa_brief::model::{LinkKind, TurnBody};

use super::{stopped, the_flow};
use crate::eval::case::{Case, Expect};
use crate::eval::metric::{Metric, Value as MetricValue};
use crate::eval::run::{Copies, Copy, Harness, Measured, read_link};
use crate::flow;
use crate::gate::g1::{G1, HarmoniseInputs};
use crate::interview::view::View;
use crate::write::clarify::readied;

/// The `about` sets of the questions one harmonise pass asked on `copy`.
fn asked(h: &Harness<'_>, copy: &Copy) -> Result<Vec<BTreeSet<String>>, String> {
    let env = copy.env(h);
    let root = copy.root.as_path();
    let id = the_flow(root)?;
    let record = flow::read(root, &id).map_err(|e| e.diagnostic().rule.to_string())?;
    let from = readied(root, &record).map_err(|e| stopped(&e))?;
    let view = View::load(root, &record).map_err(|e| stopped(&e))?;
    let link = view
        .flow_links()
        .filter(|l| l.kind == LinkKind::Clarify)
        .last()
        .cloned()
        .ok_or_else(|| "the material has no clarify link".to_owned())?;
    let mut keep = BTreeSet::new();
    if let Some(c) = &record.confirmed {
        keep.insert(c.brief);
        keep.extend(c.carried.iter().map(|c| c.to));
    }
    let g1 = G1 {
        root,
        runner: env.runner,
        ids: env.ids,
        context: h.context,
        keep,
    };
    let outcome = g1
        .harmonise(
            h.material.brief(),
            &link.id,
            &HarmoniseInputs {
                from: from.as_ref(),
                reached: None,
            },
        )
        .map_err(|e| format!("{e}"))?;
    let after = read_link(root, h.material.brief(), &link.id)?;
    Ok(outcome
        .asked
        .iter()
        .filter_map(|n| after.turn(*n))
        .filter_map(|t| match &t.body {
            TurnBody::Question(q) => Some(q.about.iter().cloned().collect()),
            _ => None,
        })
        .collect())
}

pub(super) fn run(h: &Harness<'_>, case: &Case, copies: &Copies) -> Measured {
    let seeded = asked(h, &copies.seeded)?;
    let present: Vec<BTreeSet<String>> = case
        .file
        .labels
        .iter()
        .filter(|l| l.expect == Expect::Present)
        .map(|l| {
            l.matches
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .collect();
    let found = present.iter().filter(|p| seeded.contains(p)).count();
    let n = |x: usize| u64::try_from(x).unwrap_or(u64::MAX);
    let mut out = BTreeMap::from([(
        Metric::Recall,
        MetricValue::share(n(found), n(present.len())),
    )]);
    if let Some(sound) = &copies.sound {
        let questions = asked(h, sound)?;
        out.insert(
            Metric::FalseQuestions,
            MetricValue::count(n(questions.len())),
        );
    }
    Ok(out)
}
