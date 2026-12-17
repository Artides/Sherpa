//! What runs for each kind of case, and its program scoring (12 FS-EVAL-08, FS-EVAL-11). This
//! milestone runs the kinds of CR-1's cases: `interview`, `brief`, `proposals`, `clarify` and
//! `harmonise`; the others are `not-run` until the steps they exercise exist.

mod brief;
mod clarify;
mod harmonise;
mod interview;
mod proposals;
pub mod verifier;

use sherpa_base::RecordId;

use super::case::{Case, Kind};
use super::run::{Copies, Developer, Harness, Measured};
use crate::flow;
use crate::interview::InterviewError;

/// Whether this milestone runs cases of `kind`.
#[must_use]
pub const fn runs(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Interview | Kind::Brief | Kind::Proposals | Kind::Clarify | Kind::Harmonise
    )
}

/// Runs one repetition of `case` on `copies`.
///
/// # Errors
///
/// Why the repetition stopped, which fails it (FS-EVAL-18).
pub fn run(h: &Harness<'_>, case: &Case, developer: &dyn Developer, copies: &Copies) -> Measured {
    match case.kind() {
        Kind::Interview => interview::run(h, case, developer, &copies.seeded),
        Kind::Brief => brief::run(h, case, developer, &copies.seeded),
        Kind::Proposals => proposals::run(h, case, &copies.seeded),
        Kind::Clarify => clarify::run(h, case, &copies.seeded),
        Kind::Harmonise => harmonise::run(h, case, copies),
        other => Err(format!("the kind {} does not run here", other.name())),
    }
}

/// The one flow of a copy.
fn the_flow(root: &std::path::Path) -> Result<RecordId, String> {
    match flow::all(root).as_slice() {
        [one] => Ok(one.id),
        all => Err(format!("the material holds {} flows, not one", all.len())),
    }
}

/// Why an engine step stopped, in words.
fn stopped(e: &InterviewError) -> String {
    e.rule()
        .map_or_else(|| e.to_string(), |rule| format!("{e} ({rule})"))
}
