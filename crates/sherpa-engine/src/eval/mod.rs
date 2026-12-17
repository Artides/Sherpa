//! G0, the evaluation gate on the engine's own process (`docs/rewrite/spec/12-eval.md`).
//!
//! - [`case`]: a case file of material, labels and floors of one kind, its schema and its hash;
//! - [`suite`]: the engine's cases, built in, and the project's own;
//! - [`run`]: a case's repetitions, each in fresh copies of its material with its own runner, the
//!   reference app, its scripted developer and the provider of the run behind traits, so a test
//!   gives stand-ins and the real run (M11) the configured provider;
//! - [`kinds`]: what runs for each kind and its scoring, a program over labels and outputs;
//! - [`metric`] and [`score`]: metrics, means with Wilson intervals, floors and pass^k;
//! - [`group`]: the fingerprint, the baseline record, `eval.check` and the G0 bind;
//! - [`report`]: a run of the suite and its result record.
//!
//! No real model is called by anything here unless a person commands it ([`run::Harness::real`]);
//! the default bind of a runner stays [`sherpa_model::Unmeasured`].

pub mod case;
pub mod group;
pub mod kinds;
pub mod metric;
pub mod report;
pub mod run;
pub mod score;
pub mod suite;

pub use case::{Case, CaseFile, Kind, Point};
pub use metric::Metric;
pub use run::{CaseError, Harness};
pub use score::{CaseResult, Outcome};
