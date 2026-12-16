//! A file's vectors (FS-SEM-22…26, FS-SEM-39): what its machines, types, operations and scenarios
//! do, computed by the interpreter.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use sherpa_base::{Diagnostic, RuleId};
use sherpa_expr::{Literals, RecordVal, Ty, TypePlace, Val, to_wire};
use sherpa_ir::IrFile;
use sherpa_ir::check::Compiled;
use sherpa_ir::hash::content_hash;
use sherpa_ir::model::domain::TypeDef;
use sherpa_ir::model::machine::{Ignored, State, Transition};
use sherpa_ir::model::port::{Operation, PortDefault};
use sherpa_ir::report::join;

use crate::program::Program;
use crate::record::{Failure, Record};
use crate::samples::{
    Sampler, combinations, declared, field_value, first_broken, invariant_literals, with_field,
};
use crate::scenarios::run_all;
use crate::values::retype;

/// The version of everything this crate computes into a stored oracle (FS-SEM-42).
pub const ORACLE_VERSION: &str = "1.0.0";

/// A record field's string candidates longer than this are left out of contract cases (FS-SEM-25).
pub const MAX_CASE_STRING: usize = 200;

/// At most this many valid values of a record input are tried in contract cases (FS-SEM-25).
pub const MAX_RECORD_VALUES: usize = 500;

/// A file's vectors (FS-SEM-39).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vectors {
    /// The oracle version that computed them.
    pub oracle: String,
    /// The IR ID.
    pub ir: String,
    /// The IR version.
    pub version: String,
    /// The IR's content hash.
    pub hash: String,
    /// Each scenario's records (a feature).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<ScenarioVector>,
    /// Every pair of each machine (a domain or a port).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<MachineVector>,
    /// The sample of each declared entity and value type.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<SampleVector>,
    /// The invariant vectors of each type with invariants.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<InvariantVector>,
    /// The contract cases (a port).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<ContractCase>,
}

/// A scenario's records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioVector {
    /// The scenario.
    pub id: String,
    /// Its records.
    pub records: Vec<Record>,
    /// Its failure, when it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

/// A pair of a machine and its outcomes (FS-SEM-22).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineVector {
    /// The lifecycle's ID, or `protocol`.
    pub machine: String,
    /// The state.
    pub state: String,
    /// The event.
    pub event: String,
    /// The candidate transitions, in order.
    pub outcomes: Vec<Candidate>,
}

/// A candidate transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// The transition.
    pub transition: String,
    /// Its guard's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<String>,
    /// Its target.
    pub to: String,
}

/// A type's sample (FS-SEM-24).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleVector {
    /// The type.
    #[serde(rename = "type")]
    pub ty: String,
    /// The sample, in wire form.
    pub value: Json,
}

/// An invariant vector (FS-SEM-24).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvariantVector {
    /// The type.
    #[serde(rename = "type")]
    pub ty: String,
    /// The field changed from the sample; none for the sample itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The value, in wire form.
    pub value: Json,
    /// The first invariant it breaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breaks: Option<String>,
}

/// A contract case (FS-SEM-25).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractCase {
    /// `<operation>-<n>` or `in-order`.
    pub id: String,
    /// Its calls, in order.
    pub calls: Vec<CaseCall>,
}

/// One call of a contract case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseCall {
    /// The operation.
    pub operation: String,
    /// Its arguments, by input, in wire form.
    pub with: Map<String, Json>,
}

impl Vectors {
    /// The vector outputs (FS-SEM-26): everything but the header and the samples.
    #[must_use]
    pub fn outputs(&self) -> Json {
        serde_json::json!({
            "scenarios": self.scenarios,
            "machines": self.machines,
            "invariants": self.invariants,
            "cases": self.cases,
        })
    }
}

/// Each written scenario's records, reporting each failing one as `ir/scenario/fails` (FS-SEM-19).
fn scenario_vectors(prog: &Program<'_>, diagnostics: &mut Vec<Diagnostic>) -> Vec<ScenarioVector> {
    let path = &prog.entry().path;
    let mut out = Vec::new();
    for (i, (id, r)) in run_all(prog).into_iter().enumerate() {
        if let Some(failure) = &r.failure {
            diagnostics.push(
                Diagnostic::error(RuleId::new("ir/scenario/fails"))
                    .at(path, None)
                    .pointer(join("/scenarios", i))
                    .with("scenario", id.clone())
                    .with("kind", failure.kind.clone())
                    .with("step", failure.step.to_string()),
            );
        }
        out.push(ScenarioVector {
            id,
            records: r.records,
            failure: r.failure,
        });
    }
    out
}

/// Computes the vectors of the root of `prog`, a checked domain, port or feature file, with the
/// diagnostics found on the way (`sem/no-sample`, `sem/no-contract-case`, `ir/port/optional-default`).
/// A feature with a failing scenario has no vectors: each failing scenario is reported as
/// `ir/scenario/fails` (FS-SEM-19).
#[must_use]
pub fn vectors(prog: &Program<'_>) -> (Option<Vectors>, Vec<Diagnostic>) {
    let entry = prog.entry();
    let header = entry.ir.header();
    let mut diagnostics = Vec::new();
    let mut out = Vectors {
        oracle: ORACLE_VERSION.to_owned(),
        ir: header.id.clone(),
        version: header.version.to_string(),
        hash: content_hash(&entry.data).map_or_else(|_| String::new(), |h| h.to_string()),
        scenarios: Vec::new(),
        machines: Vec::new(),
        samples: Vec::new(),
        invariants: Vec::new(),
        cases: Vec::new(),
    };
    match &entry.ir {
        IrFile::Feature(_) => {
            out.scenarios = scenario_vectors(prog, &mut diagnostics);
            if out.scenarios.iter().any(|s| s.failure.is_some()) {
                return (None, diagnostics);
            }
        }
        IrFile::Domain(d) => {
            for l in &d.body.lifecycles {
                let events: Vec<&str> = l
                    .machine
                    .events
                    .iter()
                    .map(|e| e.meta.id.as_str())
                    .collect();
                machine_vectors(
                    &l.meta.id,
                    &l.machine.states,
                    &events,
                    &l.machine.transitions,
                    &l.machine.ignored,
                    &mut out.machines,
                );
            }
        }
        IrFile::Port(p) => {
            let events: Vec<&str> = p
                .body
                .operations
                .iter()
                .map(|o| o.meta.id.as_str())
                .chain(p.body.events.iter().map(|e| e.meta.id.as_str()))
                .collect();
            let protocol = &p.body.protocol;
            machine_vectors(
                "protocol",
                &protocol.states,
                &events,
                &protocol.transitions,
                &protocol.ignored,
                &mut out.machines,
            );
        }
        IrFile::Composition(_) => {}
    }
    let mut sampler = Sampler::new(prog);
    types(prog.root, &mut sampler, &mut out, &mut diagnostics);
    if let IrFile::Port(p) = &entry.ir {
        let mut cases = Cases {
            file: prog.root,
            sampler: &mut sampler,
            out: Vec::new(),
            diagnostics: &mut diagnostics,
        };
        for (i, op) in p.body.operations.iter().enumerate() {
            cases.operation(i, op, p.body.optional);
        }
        out.cases = cases.out;
        let firsts: Vec<CaseCall> = p
            .body
            .operations
            .iter()
            .filter_map(|op| {
                let id = format!("{}-1", op.meta.id);
                out.cases
                    .iter()
                    .find(|c| c.id == id)?
                    .calls
                    .first()
                    .cloned()
            })
            .collect();
        if p.body.operations.len() > 1 && !firsts.is_empty() {
            out.cases.push(ContractCase {
                id: "in-order".to_owned(),
                calls: firsts,
            });
        }
    }
    (Some(out), diagnostics)
}

/// Every pair of one machine, in written order (FS-SEM-22).
fn machine_vectors(
    machine: &str,
    states: &[State],
    events: &[&str],
    transitions: &[Transition],
    ignored: &[Ignored],
    out: &mut Vec<MachineVector>,
) {
    for state in states {
        let s = state.meta.id.as_str();
        for &event in events {
            let skip = state.terminal
                || ignored.iter().any(|g| {
                    g.states.iter().any(|x| x == s) && g.events.iter().any(|x| x == event)
                });
            let outcomes = if skip {
                Vec::new()
            } else {
                transitions
                    .iter()
                    .filter(|t| t.event == event && t.from.iter().any(|f| f == s))
                    .map(|t| Candidate {
                        transition: t.meta.id.clone(),
                        guard: t.guard.clone(),
                        to: t.to.clone(),
                    })
                    .collect()
            };
            out.push(MachineVector {
                machine: machine.to_owned(),
                state: s.to_owned(),
                event: event.to_owned(),
                outcomes,
            });
        }
    }
}

/// Samples and invariant vectors of the types `file` declares (FS-SEM-24).
fn types(
    file: &Compiled<'_>,
    sampler: &mut Sampler<'_, '_>,
    out: &mut Vectors,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let entry = file.typing.root();
    let id = entry.ir.header().id.clone();
    let schema = file.env.schema();
    for (index, def) in declared(file).iter().enumerate() {
        if matches!(def, TypeDef::Enum(_)) {
            continue;
        }
        let name = def.meta().id.clone();
        let ty = Ty::Record(name.clone());
        let Some(sample) = sampler.sample_of(&id, index, def) else {
            diagnostics.push(
                Diagnostic::error(RuleId::new("sem/no-sample"))
                    .at(entry.path.clone(), None)
                    .pointer(join("/types", index))
                    .with("type", name),
            );
            continue;
        };
        let Ok(wire) = to_wire(&sample, &ty, schema) else {
            continue;
        };
        out.samples.push(SampleVector {
            ty: name.clone(),
            value: wire.clone(),
        });
        if def.invariants().is_empty() {
            continue;
        }
        out.invariants.push(InvariantVector {
            ty: name.clone(),
            field: None,
            value: wire,
            breaks: None,
        });
        let Val::Record(base) = &sample else { continue };
        let literals = invariant_literals(file, index, def);
        let fields = schema
            .records
            .get(&name)
            .map_or_else(Vec::new, |r| r.fields.clone());
        for (field, fty) in &fields {
            let current = field_value(base, field, fty);
            for candidate in sampler.candidates(file, fty, &literals) {
                if candidate == current {
                    continue;
                }
                let variant = Val::Record(with_field(base, field, &candidate));
                let Ok(value) = to_wire(&variant, &ty, schema) else {
                    continue;
                };
                out.invariants.push(InvariantVector {
                    ty: name.clone(),
                    field: Some(field.clone()),
                    value,
                    breaks: first_broken(file, index, def, &variant),
                });
            }
        }
    }
}

/// Contract cases of a port's operations (FS-SEM-25).
struct Cases<'c, 'a, 'p> {
    file: &'c Compiled<'c>,
    sampler: &'c mut Sampler<'a, 'p>,
    out: Vec<ContractCase>,
    diagnostics: &'c mut Vec<Diagnostic>,
}

fn too_long(v: &Val) -> bool {
    matches!(v, Val::String(s) if s.chars().count() > MAX_CASE_STRING)
}

impl Cases<'_, '_, '_> {
    fn literals(&self, at: &str, op: &Operation) -> Literals {
        let mut out = Literals::default();
        for (member, n) in [
            ("preconditions", op.preconditions.len()),
            ("postconditions", op.postconditions.len()),
        ] {
            for j in 0..n {
                let p = join(&join(&join(at, member), j), "expr");
                if let Some(c) = self.file.exprs.get(&p) {
                    out.extend(c.literals());
                }
            }
        }
        out
    }

    /// The values tried for one input.
    fn input_values(&mut self, ty: &Ty, literals: &Literals) -> Vec<Val> {
        let Ty::Record(name) = ty else {
            return self.sampler.candidates(self.file, ty, literals);
        };
        let Some((index, def, owner)) = self.file.typing.declaration(name) else {
            return Vec::new();
        };
        let Some(owner_file) = self.sampler.program().file(&owner.ir.header().id) else {
            return Vec::new();
        };
        let schema = self.file.env.schema();
        let Some(record) = schema.records.get(name) else {
            return Vec::new();
        };
        let fields = record.fields.clone();
        let lists: Vec<Vec<Val>> = fields
            .iter()
            .map(|(_, t)| {
                let mut c = self.sampler.candidates(self.file, t, literals);
                c.retain(|v| !too_long(v));
                c
            })
            .collect();
        let empty = RecordVal {
            ty: name.clone(),
            fields: std::collections::BTreeMap::new(),
        };
        let own = Ty::Record(def.meta().id.clone());
        combinations(&lists)
            .map(|combo| {
                let r = fields
                    .iter()
                    .zip(combo)
                    .fold(empty.clone(), |r, ((f, _), v)| with_field(&r, f, v));
                Val::Record(r)
            })
            .filter(|v| {
                let theirs = retype(v, &own, owner_file.env.schema());
                first_broken(owner_file, index, def, &theirs).is_none()
            })
            .take(MAX_RECORD_VALUES)
            .collect()
    }

    fn holds_all(&self, base: &str, n: usize, vars: &[(String, Val)]) -> bool {
        (0..n).all(|j| {
            let p = join(&join(base, j), "expr");
            self.file
                .exprs
                .get(&p)
                .and_then(|c| self.file.env.eval(c, vars.iter().cloned()).ok())
                == Some(Val::Bool(true))
        })
    }

    fn operation(&mut self, index: usize, op: &Operation, optional: bool) {
        let at = join("/operations", index);
        let literals = self.literals(&at, op);
        let mut types = Vec::new();
        for f in &op.input {
            match self.file.typing.local(&f.ty, TypePlace::Value) {
                Some(t) => types.push(t),
                None => return,
            }
        }
        let lists: Vec<Vec<Val>> = types
            .iter()
            .map(|t| self.input_values(t, &literals))
            .collect();
        let pre = join(&at, "preconditions");
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut kept: Vec<Vec<(String, Val)>> = Vec::new();
        for combo in combinations(&lists) {
            let args: Vec<(String, Val)> = op
                .input
                .iter()
                .zip(combo)
                .map(|(f, v)| (f.meta.id.clone(), v.clone()))
                .collect();
            if !self.holds_all(&pre, op.preconditions.len(), &args) {
                continue;
            }
            let keys = novelty_keys(&args);
            let fresh = keys.iter().any(|k| !seen.contains(k));
            if kept.is_empty() || fresh {
                seen.extend(keys);
                kept.push(args);
            }
        }
        if kept.is_empty() {
            self.diagnostics.push(
                Diagnostic::error(RuleId::new("sem/no-contract-case"))
                    .at(self.file.typing.root().path.clone(), None)
                    .pointer(at)
                    .with("operation", op.meta.id.clone()),
            );
            return;
        }
        if optional {
            self.check_default(&at, op, &kept);
        }
        let schema = self.file.env.schema();
        for (n, args) in kept.iter().enumerate() {
            let mut with = Map::new();
            for ((name, value), ty) in args.iter().zip(&types) {
                if let Ok(w) = to_wire(value, ty, schema) {
                    with.insert(name.clone(), w);
                }
            }
            self.out.push(ContractCase {
                id: format!("{}-{}", op.meta.id, n + 1),
                calls: vec![CaseCall {
                    operation: op.meta.id.clone(),
                    with,
                }],
            });
        }
    }

    /// An optional port's default answer keeps the postconditions on every case (FS-SEM-25).
    fn check_default(&mut self, at: &str, op: &Operation, kept: &[Vec<(String, Val)>]) {
        let Some(PortDefault::Returns(_)) = &op.default else {
            return;
        };
        let p = join(&join(at, "default"), "returns");
        let Some(value) = self
            .file
            .exprs
            .get(&p)
            .and_then(|c| self.file.env.eval(c, std::iter::empty()).ok())
        else {
            return;
        };
        let post = join(at, "postconditions");
        let unit = op.output == "unit";
        let breaks = kept.iter().any(|args| {
            let mut vars = args.clone();
            if !unit {
                vars.push(("result".to_owned(), value.clone()));
            }
            !self.holds_all(&post, op.postconditions.len(), &vars)
        });
        if breaks {
            self.diagnostics.push(
                Diagnostic::error(RuleId::new("ir/port/optional-default"))
                    .at(self.file.typing.root().path.clone(), None)
                    .pointer(p)
                    .with("reason", "breaks a postcondition"),
            );
        }
    }
}

/// What a kept call brings: each input value and each field value of a record input.
fn novelty_keys(args: &[(String, Val)]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, value) in args {
        if let Val::Record(r) = value {
            for (f, v) in &r.fields {
                out.push(format!("{name}.{f}={v:?}"));
            }
        } else {
            out.push(format!("{name}={value:?}"));
        }
    }
    out
}
