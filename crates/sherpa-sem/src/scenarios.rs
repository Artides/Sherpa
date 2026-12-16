//! Written scenarios (FS-SEM-18, FS-SEM-19): each runs on a fresh interpreter against its script.

use std::collections::BTreeMap;
use std::path::Path;

use sherpa_base::{Diagnostic, Severity};
use sherpa_ir::catalogue::Catalogue;
use sherpa_ir::check::{Compiled, Context, check, compile};
use sherpa_ir::link::Links;
use sherpa_ir::model::composition::CompositionBody;
use sherpa_ir::model::feature::{Answer, FeatureBody, Scenario, ScenarioStep, Start};
use sherpa_ir::project::{Entry, Snapshot};
use sherpa_ir::report::join;

use crate::program::{Program, catalogue_path, providers};
use crate::run::{
    Answered, Drive, DriveStart, DriveStep, RunResult, ScriptAnswer, ValueSource, run,
};

/// A file compiled with everything it reaches, ready to run.
pub struct Prepared<'s> {
    /// The root, compiled.
    pub root: Compiled<'s>,
    /// Its providers, compiled.
    pub files: BTreeMap<String, Compiled<'s>>,
    /// Its catalogue, read from the project.
    pub catalogue: Option<Catalogue>,
}

impl<'s> Prepared<'s> {
    /// Compiles `entry` and what it reaches; reads its catalogue under `root`, when given.
    #[must_use]
    pub fn new(
        snapshot: &'s Snapshot,
        links: &'s Links<'s>,
        entry: &'s Entry,
        root: Option<&Path>,
    ) -> Self {
        let catalogue = root
            .zip(catalogue_path(entry))
            .and_then(|(r, p)| std::fs::read_to_string(r.join(p)).ok())
            .map(|text| Catalogue::parse(&text));
        Self {
            root: compile(snapshot, links, entry),
            files: providers(snapshot, links, entry),
            catalogue,
        }
    }

    /// The program to run.
    #[must_use]
    pub fn program(&self) -> Program<'_> {
        Program {
            root: &self.root,
            files: &self.files,
            catalogue: self.catalogue.as_ref(),
        }
    }
}

/// The check errors of `id` and of every file it requires, transitively (FS-SEM-03). A file with any
/// does not run.
#[must_use]
pub fn blocking(
    snapshot: &Snapshot,
    links: &Links<'_>,
    id: &str,
    context: &Context,
) -> Vec<Diagnostic> {
    let mut reached = std::collections::BTreeSet::new();
    let mut queue = vec![id.to_owned()];
    while let Some(next) = queue.pop() {
        if !reached.insert(next.clone()) {
            continue;
        }
        for r in links.of(&next).into_iter().flat_map(BTreeMap::values) {
            queue.push(r.provider.ir.header().id.clone());
        }
    }
    let paths: std::collections::BTreeSet<String> = reached
        .iter()
        .filter_map(|i| snapshot.working.get(i).map(|e| e.path.clone()))
        .collect();
    check(snapshot, context)
        .into_iter()
        .filter(|d| {
            d.severity == Severity::Error && d.file.as_ref().is_some_and(|f| paths.contains(f))
        })
        .collect()
}

/// The drive of the written scenario `index` of a feature.
#[must_use]
pub fn drive(body: &FeatureBody, index: usize) -> Option<Drive<'_>> {
    body.scenarios
        .get(index)
        .map(|sc| scenario_drive(sc, index))
}

/// The drive of journey `index` of a composition (FS-SEM-59).
#[must_use]
pub fn journey_drive(body: &CompositionBody, index: usize) -> Option<Drive<'_>> {
    body.scenarios
        .get(index)
        .map(|sc| scenario_drive(sc, index))
}

/// The drive of `sc`, the scenario at `/scenarios/<index>` of its file.
fn scenario_drive(sc: &Scenario, index: usize) -> Drive<'_> {
    let at = join("/scenarios", index);
    let start = match &sc.start {
        Start::Entry(e) => DriveStart::Entry(e.clone()),
        Start::Screen(s) => DriveStart::Screen {
            id: s.id.clone(),
            with: s
                .with
                .keys()
                .map(|k| {
                    let p = join(&join(&join(&join(&at, "start"), "screen"), "with"), k);
                    (k.clone(), ValueSource::Expr(p))
                })
                .collect(),
        },
    };
    let answers = sc
        .ports
        .iter()
        .enumerate()
        .map(|(j, a)| {
            let pp = join(&join(&at, "ports"), j);
            ScriptAnswer {
                operation: a.operation.clone(),
                answer: match &a.answer {
                    Answer::Returns(_) => {
                        Answered::Returns(ValueSource::Expr(join(&join(&pp, "answer"), "returns")))
                    }
                    Answer::Fails(e) => Answered::Fails(e.clone()),
                },
                expect: (0..a.expect.len())
                    .map(|k| join(&join(&pp, "expect"), k))
                    .collect(),
            }
        })
        .collect();
    let steps = sc
        .steps
        .iter()
        .enumerate()
        .map(|(j, step)| {
            let sp = join(&join(&at, "steps"), j);
            match step {
                ScenarioStep::Send(send) => DriveStep::Send {
                    event: send.event.clone(),
                    with: send
                        .with
                        .keys()
                        .map(|k| {
                            (
                                k.clone(),
                                ValueSource::Expr(join(&join(&join(&sp, "send"), "with"), k)),
                            )
                        })
                        .collect(),
                },
                ScenarioStep::Expect(expect) => DriveStep::Expect { expect, at: sp },
                ScenarioStep::Back(_) => DriveStep::Back,
            }
        })
        .collect();
    Drive {
        name: sc.meta.id.clone(),
        at,
        start,
        steps,
        answers,
    }
}

/// Runs every written scenario of a feature program, in order.
#[must_use]
pub fn run_all(prog: &Program<'_>) -> Vec<(String, RunResult)> {
    let Some(body) = prog.feature() else {
        return Vec::new();
    };
    (0..body.scenarios.len())
        .filter_map(|i| drive(body, i))
        .map(|d| (d.name.clone(), run(prog, &d, None, false)))
        .collect()
}
