//! Drift (FS-GEN-17): a read that reports every unit or file not `current` or `person`, and exits
//! 1 when a person must act (`edited`, `missing`, `unknown`).

use sherpa_base::{Diagnostic, RuleId, Severity};
use sherpa_pack::model::Writer;

use super::plan::{Plan, State};

/// What drift found on one target.
#[derive(Debug, Default)]
pub struct Drift {
    /// One `gen/drift` per unit or file not `current` or `person`, and the plan's refusals.
    pub diagnostics: Vec<Diagnostic>,
    /// Whether a person must act: exit 1.
    pub blocking: bool,
}

fn report(path: &str, unit: Option<&str>, state: State, restorable: bool) -> Diagnostic {
    let severity_error = state.blocks();
    let mut d = if severity_error {
        Diagnostic::error(RuleId::new("gen/drift"))
    } else {
        Diagnostic::warning(RuleId::new("gen/drift"))
    };
    d = d
        .with("path", path.to_owned())
        .with("state", state.name())
        .with("restorable", if restorable { "yes" } else { "no" });
    if let Some(u) = unit {
        d = d.with("unit", u.to_owned());
    }
    d
}

/// The drift of a computed plan.
#[must_use]
pub fn drift(plan: &Plan) -> Drift {
    let mut out = Drift::default();
    if plan.refused() {
        out.diagnostics.extend(plan.diagnostics.iter().cloned());
        out.blocking = true;
        return out;
    }
    let lock = plan.lock.as_ref();
    for p in &plan.units {
        if matches!(p.state, State::Current | State::Person) {
            continue;
        }
        let validated = lock
            .and_then(|l| l.files.get(&p.unit.path))
            .is_some_and(|e| e.validated_under == p.key);
        let restorable = matches!(p.state, State::Edited | State::Missing)
            && validated
            && p.unit.decl.writer != Writer::Model;
        out.diagnostics
            .push(report(&p.unit.path, Some(&p.unit.id), p.state, restorable));
    }
    for s in &plan.removals {
        if s.state != State::Current {
            out.diagnostics.push(report(&s.path, None, s.state, false));
        }
    }
    for u in &plan.unknown {
        out.diagnostics.push(report(u, None, State::Unknown, false));
    }
    out.blocking = out
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error);
    out
}
