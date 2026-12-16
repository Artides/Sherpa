//! Journeys through a composition (FS-SEM-59 to FS-SEM-61): its scenarios run over the composed
//! features, and its mutants are told apart by them.

use std::path::Path;

use serde_json::Value as Json;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_ir::model::composition::CompositionBody;
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_ir::report::join;

use crate::mutants::{Declaration, MutantResult, Outcome, Report, differ, findings};
use crate::program::JourneyProgram;
use crate::run::{Rewire, RunResult, run_journey};
use crate::scenarios::{Prepared, journey_drive};

/// A composition compiled with each composed feature, ready to run its journeys.
pub struct JourneyPrepared<'s> {
    /// The composition, with its providers.
    pub composition: Prepared<'s>,
    /// Each composed feature, by the composition's alias, in written order.
    pub features: Vec<(String, Prepared<'s>)>,
}

impl<'s> JourneyPrepared<'s> {
    /// Compiles the composition `entry` and each feature it composes; reads catalogues under
    /// `root`, when given. `None` when `entry` is not a composition.
    #[must_use]
    pub fn new(
        snapshot: &'s Snapshot,
        links: &'s Links<'s>,
        entry: &'s Entry,
        root: Option<&Path>,
    ) -> Option<Self> {
        let IrFile::Composition(doc) = &entry.ir else {
            return None;
        };
        let id = &entry.ir.header().id;
        let features = doc
            .body
            .features
            .iter()
            .filter_map(|f| {
                let provider = links.get(id, &f.feature)?.provider;
                Some((
                    f.feature.clone(),
                    Prepared::new(snapshot, links, provider, root),
                ))
            })
            .collect();
        Some(Self {
            composition: Prepared::new(snapshot, links, entry, root),
            features,
        })
    }

    /// The program journeys run on.
    #[must_use]
    pub fn program(&self) -> JourneyProgram<'_> {
        JourneyProgram {
            composition: self.composition.program(),
            features: self
                .features
                .iter()
                .map(|(alias, p)| (alias.clone(), p.program()))
                .collect(),
        }
    }
}

/// Runs every journey of `jp`, in order, with the composition changed by `rewire` when given.
#[must_use]
pub fn run_journeys(jp: &JourneyProgram<'_>, rewire: Option<&Rewire>) -> Vec<(String, RunResult)> {
    let Some(body) = jp.body() else {
        return Vec::new();
    };
    (0..body.scenarios.len())
        .filter_map(|i| journey_drive(body, i))
        .map(|d| (d.name.clone(), run_journey(jp, &d, rewire)))
        .collect()
}

/// Each failing journey as `ir/scenario/fails` on the composition (FS-SEM-59).
#[must_use]
pub fn failing(jp: &JourneyProgram<'_>) -> Vec<Diagnostic> {
    let path = &jp.composition.entry().path;
    run_journeys(jp, None)
        .into_iter()
        .enumerate()
        .filter_map(|(i, (id, r))| {
            let failure = r.failure?;
            Some(
                Diagnostic::error(RuleId::new("ir/scenario/fails"))
                    .at(path, None)
                    .pointer(join("/scenarios", i))
                    .with("scenario", id)
                    .with("kind", failure.kind)
                    .with("step", failure.step.to_string()),
            )
        })
        .collect()
}

/// A mutant of a composition (FS-SEM-61).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositionMutant {
    /// `<operator>:<element>`.
    pub id: String,
    /// The operator.
    pub operator: &'static str,
    /// The pointer of the element it changes.
    pub element: String,
    /// What it changes, in words.
    pub description: String,
    /// The change, as the runner applies it.
    pub rewire: Rewire,
}

/// The parameters of the entry `alias.Entry`, by name and type, sorted.
fn entry_params(jp: &JourneyProgram<'_>, to: &str) -> Option<Vec<(String, String)>> {
    let (alias, name) = to.split_once('.')?;
    let (_, prog) = jp.features.iter().find(|(a, _)| a == alias)?;
    let entry = prog
        .feature()?
        .navigation
        .entries
        .iter()
        .find(|e| e.meta.id == name)?;
    let mut params: Vec<(String, String)> = entry
        .params
        .iter()
        .map(|p| (p.meta.id.clone(), p.ty.clone()))
        .collect();
    params.sort();
    Some(params)
}

/// The first entry of a composed feature, features then entries in written order, other than `to`
/// and taking the same parameters.
fn other_entry(jp: &JourneyProgram<'_>, to: &str) -> Option<String> {
    let wanted = entry_params(jp, to)?;
    jp.features.iter().find_map(|(alias, prog)| {
        prog.feature()?.navigation.entries.iter().find_map(|e| {
            let name = format!("{alias}.{}", e.meta.id);
            (name != to && entry_params(jp, &name).as_ref() == Some(&wanted)).then_some(name)
        })
    })
}

/// The mutants of the composition of `jp`, in the order of FS-SEM-61.
#[must_use]
pub fn mutants(jp: &JourneyProgram<'_>) -> Vec<CompositionMutant> {
    let Some(body) = jp.body() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(to) = other_entry(jp, &body.entry.to) {
        out.push(CompositionMutant {
            id: format!("retargetEntry:{}", body.entry.meta.id),
            operator: "retargetEntry",
            element: "/entry".to_owned(),
            description: format!("the app starts at {to} instead of {}", body.entry.to),
            rewire: Rewire::RetargetEntry(to),
        });
    }
    for (i, link) in body.navigation.iter().enumerate() {
        let element = join("/navigation", i);
        let id = &link.meta.id;
        out.push(CompositionMutant {
            id: format!("dropLink:{id}"),
            operator: "dropLink",
            element: element.clone(),
            description: format!("{} leads nowhere", link.from),
            rewire: Rewire::DropLink(id.clone()),
        });
        if let Some(to) = other_entry(jp, &link.to) {
            out.push(CompositionMutant {
                id: format!("retargetLink:{id}"),
                operator: "retargetLink",
                element,
                description: format!("{} leads to {to} instead of {}", link.from, link.to),
                rewire: Rewire::RetargetLink(id.clone(), to),
            });
        }
    }
    out
}

/// The element a mutant changes, as written, in `body`.
fn element_content(body: &CompositionBody, element: &str) -> Option<Json> {
    serde_json::to_value(body).ok()?.pointer(element).cloned()
}

/// The mutation report of the composition of `jp` (FS-SEM-61): each mutant killed when a journey
/// fails or records differ; declarations are listed unrefuted.
#[must_use]
pub fn report(
    jp: &JourneyProgram<'_>,
    previous: Option<&CompositionBody>,
    declarations: &[Declaration],
    threshold: f64,
) -> (Report, Vec<Diagnostic>) {
    let entry = jp.composition.entry();
    let header = entry.ir.header();
    let version = header.version.to_string();
    let original = run_journeys(jp, None);
    let all = mutants(jp);
    let verdicts = crate::par::map(&all, |m| {
        let theirs = run_journeys(jp, Some(&m.rewire));
        original
            .iter()
            .zip(&theirs)
            .any(|((_, a), (_, b))| !b.passed() || differ(a, b))
    });
    let mut results = Vec::new();
    for (m, killed) in all.into_iter().zip(verdicts) {
        let changed = previous.is_none_or(|b| {
            jp.body().and_then(|now| element_content(now, &m.element))
                != element_content(b, &m.element)
        });
        let outcome = if killed {
            Outcome::Killed
        } else {
            declarations
                .iter()
                .find(|d| d.mutant == m.id && d.version == version)
                .map_or(
                    Outcome::Survived {
                        counterexample: None,
                    },
                    |d| Outcome::Equivalent {
                        reason: d.reason.clone(),
                        by: d.by.clone(),
                    },
                )
        };
        results.push(MutantResult {
            id: m.id,
            operator: m.operator.to_owned(),
            element: m.element,
            description: m.description,
            changed,
            outcome,
        });
    }
    let killed = results
        .iter()
        .filter(|r| r.outcome == Outcome::Killed)
        .count();
    let countable = results
        .iter()
        .filter(|r| matches!(r.outcome, Outcome::Killed | Outcome::Survived { .. }))
        .count();
    #[expect(
        clippy::cast_precision_loss,
        reason = "mutant counts are far below 2^52"
    )]
    let score = if countable == 0 {
        1.0
    } else {
        killed as f64 / countable as f64
    };
    let diagnostics = findings(&entry.path, &results, score, threshold);
    let report = Report {
        ir: header.id.clone(),
        version,
        mutants: results,
        score,
        threshold,
    };
    (report, diagnostics)
}
