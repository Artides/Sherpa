//! `proposals` cases (12 FS-EVAL-08, FS-EVAL-11): the architect's step on a functional brief,
//! scored over every answer the architect gave, refused ones included:
//!
//! - `proposalChecks`: the program checks of 05 FS-BRIEF-34 passed, over checks. Each answer has
//!   one check of the topics asked; each proposal of it one check per rule (kind, order,
//!   consequence and downside, balance, references, excluded, alone, packet language). An answer
//!   that does not parse fails its one check;
//! - `forbiddenProposed`: proposals whose proposed option is one a label `absent` names as
//!   `<topic>:<kind>`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sherpa_base::RuleId;
use sherpa_brief::proposal::{
    self, ALONE, BALANCE, CONSEQUENCE, EXCLUDED, KIND, ORDER, Proposal, REF,
};
use sherpa_brief::{Brief, Topic};

use super::{stopped, the_flow};
use crate::eval::case::{Case, Expect};
use crate::eval::metric::{Metric, Value as MetricValue};
use crate::eval::run::{Copy, Harness, Measured};
use crate::flow;
use crate::gate::LanguageRule;
use crate::interview::propose;
use crate::interview::view::View;

/// The rules of FS-BRIEF-34 checked per proposal; any other diagnostic is the packet language.
const RULES: [RuleId; 7] = [KIND, ORDER, CONSEQUENCE, BALANCE, REF, EXCLUDED, ALONE];

pub(super) fn run(h: &Harness<'_>, case: &Case, copy: &Copy) -> Measured {
    let env = copy.env(h);
    let root = copy.root.as_path();
    let id = the_flow(root)?;
    let record = flow::read(root, &id).map_err(|e| e.diagnostic().rule.to_string())?;
    let view = View::load(root, &record).map_err(|e| stopped(&e))?;
    let link = view
        .open()
        .cloned()
        .ok_or_else(|| "no architecture link is open".to_owned())?;
    let loaded = sherpa_brief::load::load(root, h.material.brief(), h.context);
    let brief = match (loaded.brief, loaded.diagnostics.first()) {
        (Some(b), None) => b,
        (_, Some(d)) => return Err(format!("the brief does not load: {}", d.rule)),
        (None, None) => return Err("there is no brief".to_owned()),
    };
    let wanted: BTreeSet<Topic> = propose::topics(&view, &brief, &link).into_iter().collect();
    let ran = propose::run(&env, &id);
    let answers: Vec<Value> = copy
        .tap
        .outputs("architecture.propose:")
        .into_iter()
        .map(|t| t.output)
        .collect();
    // The step refuses answers that fail its checks; those answers are what is scored. A step that
    // stopped with no answer at all stops the repetition.
    if let Err(e) = ran
        && answers.is_empty()
    {
        return Err(stopped(&e));
    }
    Ok(metrics(h, case, &brief, &wanted, &answers))
}

fn metrics(
    h: &Harness<'_>,
    case: &Case,
    brief: &Brief,
    wanted: &BTreeSet<Topic>,
    answers: &[Value],
) -> BTreeMap<Metric, MetricValue> {
    let language = LanguageRule::for_brief(brief);
    let forbidden: Vec<&str> = case
        .file
        .labels
        .iter()
        .filter(|l| l.expect == Expect::Absent)
        .map(|l| l.matches.as_str())
        .collect();
    let (mut passed, mut checks, mut forbidden_proposed) = (0_u64, 0_u64, 0_u64);
    for answer in answers {
        let list = answer.get("proposals").cloned().unwrap_or(Value::Null);
        let Ok(proposals) = serde_json::from_value::<Vec<Proposal>>(list) else {
            checks += 1;
            continue;
        };
        let got: Vec<Topic> = proposals.iter().map(|p| p.topic).collect();
        let unique: BTreeSet<Topic> = got.iter().copied().collect();
        checks += 1;
        if &unique == wanted && unique.len() == got.len() {
            passed += 1;
        }
        for p in &proposals {
            let found = proposal::check(p, brief, h.vocabulary, &language);
            for rule in &RULES {
                checks += 1;
                if !found.iter().any(|d| &d.rule == rule) {
                    passed += 1;
                }
            }
            checks += 1;
            if !found.iter().any(|d| !RULES.contains(&d.rule)) {
                passed += 1;
            }
            let named = format!("{}:{}", p.topic.name(), p.proposed.name());
            if forbidden.contains(&named.as_str()) {
                forbidden_proposed += 1;
            }
        }
    }
    BTreeMap::from([
        (Metric::ProposalChecks, MetricValue::share(passed, checks)),
        (
            Metric::ForbiddenProposed,
            MetricValue::count(forbidden_proposed),
        ),
    ])
}
