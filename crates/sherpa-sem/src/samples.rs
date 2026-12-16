//! Candidate values, samples and invariant vectors (FS-SEM-23, FS-SEM-24).

use std::collections::{BTreeMap, BTreeSet};

use sherpa_expr::time::{instant_in_range, read_instant, read_span, span_in_range};
use sherpa_expr::{Literals, Primitive, RecordVal, Ty, Val};
use sherpa_ir::IrFile;
use sherpa_ir::check::{Compiled, lower_first};
use sherpa_ir::model::domain::TypeDef;
use sherpa_ir::report::join;

use crate::program::Program;
use crate::values::retype;

/// At most this many combinations are tried for one sample or one operation (FS-SEM-24).
pub const MAX_COMBINATIONS: usize = 5000;

/// Bounds above this are not used for strings and bytes (FS-SEM-23).
pub const MAX_LENGTH_BOUND: u64 = 100_000;

const MS: i128 = 1_000_000;

/// The bounds of `literals`: the integer literals by magnitude, ascending, each once.
#[must_use]
pub fn bounds(literals: &Literals) -> Vec<u64> {
    let set: BTreeSet<u64> = literals.ints.iter().copied().collect();
    set.into_iter().collect()
}

/// The pointer of a declared type in its file, and the member its fields sit under.
#[must_use]
pub fn type_pointer(index: usize, def: &TypeDef) -> Option<String> {
    let tag = match def {
        TypeDef::Entity(_) => "entity",
        TypeDef::Value(_) => "value",
        TypeDef::Enum(_) => return None,
    };
    Some(join(&join("/types", index), tag))
}

/// The types a file declares.
#[must_use]
pub fn declared<'f>(file: &Compiled<'f>) -> &'f [TypeDef] {
    match &file.typing.root().ir {
        IrFile::Domain(d) => &d.body.types,
        IrFile::Port(p) => &p.body.types,
        _ => &[],
    }
}

/// The literals of the invariants of the type at `index` of `file`.
#[must_use]
pub fn invariant_literals(file: &Compiled<'_>, index: usize, def: &TypeDef) -> Literals {
    let mut out = Literals::default();
    let Some(at) = type_pointer(index, def) else {
        return out;
    };
    for j in 0..def.invariants().len() {
        let p = join(&join(&join(&at, "invariants"), j), "expr");
        if let Some(c) = file.exprs.get(&p) {
            out.extend(c.literals());
        }
    }
    out
}

/// The first invariant of the type at `index` of `file` that `value` (named as `file` names it)
/// breaks, in written order; an invariant that fails to evaluate counts as broken.
#[must_use]
pub fn first_broken(
    file: &Compiled<'_>,
    index: usize,
    def: &TypeDef,
    value: &Val,
) -> Option<String> {
    let at = type_pointer(index, def)?;
    let vars = [(lower_first(&def.meta().id), value.clone())];
    def.invariants().iter().enumerate().find_map(|(j, inv)| {
        let p = join(&join(&join(&at, "invariants"), j), "expr");
        let holds = file
            .exprs
            .get(&p)
            .and_then(|c| file.env.eval(c, vars.iter().cloned()).ok())
            == Some(Val::Bool(true));
        (!holds).then(|| inv.meta.id.clone())
    })
}

/// A field's value as a candidate: an optional field's is an optional.
#[must_use]
pub fn field_value(record: &RecordVal, name: &str, ty: &Ty) -> Val {
    let present = record.fields.get(name).cloned();
    match ty {
        Ty::Optional(_) => Val::Optional(present.map(Box::new)),
        _ => present.unwrap_or(Val::Unit),
    }
}

/// `record` with its field `name` set from a candidate (an absent optional removes it).
#[must_use]
pub fn with_field(record: &RecordVal, name: &str, candidate: &Val) -> RecordVal {
    let mut out = record.clone();
    match candidate {
        Val::Optional(None) => {
            out.fields.remove(name);
        }
        Val::Optional(Some(inner)) => {
            out.fields.insert(name.to_owned(), (**inner).clone());
        }
        other => {
            out.fields.insert(name.to_owned(), other.clone());
        }
    }
    out
}

/// The combinations of `lists`, the first varying slowest, at most [`MAX_COMBINATIONS`].
pub fn combinations(lists: &[Vec<Val>]) -> impl Iterator<Item = Vec<&Val>> {
    let empty = lists.iter().any(Vec::is_empty);
    let mut index = vec![0usize; lists.len()];
    let mut done = empty;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        let out: Vec<&Val> = index.iter().zip(lists).map(|(&i, l)| &l[i]).collect();
        done = true;
        for k in (0..lists.len()).rev() {
            index[k] += 1;
            if index[k] < lists[k].len() {
                done = false;
                break;
            }
            index[k] = 0;
        }
        Some(out)
    })
    .take(MAX_COMBINATIONS)
}

fn push(out: &mut Vec<Val>, v: Val) {
    if !out.contains(&v) {
        out.push(v);
    }
}

/// Finds samples, once per declared type.
pub struct Sampler<'a, 'p> {
    prog: &'a Program<'p>,
    cache: BTreeMap<(String, String), Option<Val>>,
    busy: BTreeSet<(String, String)>,
}

impl<'a, 'p> Sampler<'a, 'p> {
    /// A sampler over the files of `prog`.
    #[must_use]
    pub const fn new(prog: &'a Program<'p>) -> Self {
        Self {
            prog,
            cache: BTreeMap::new(),
            busy: BTreeSet::new(),
        }
    }

    /// The program.
    #[must_use]
    pub const fn program(&self) -> &'a Program<'p> {
        self.prog
    }

    /// The sample of the record type `name`, as `file` names it.
    pub fn sample(&mut self, file: &Compiled<'_>, name: &str) -> Option<Val> {
        let (index, def, owner) = file.typing.declaration(name)?;
        let owner_id = owner.ir.header().id.clone();
        let own = self.sample_of(&owner_id, index, def)?;
        Some(retype(
            &own,
            &Ty::Record(name.to_owned()),
            file.env.schema(),
        ))
    }

    /// The sample of the type at `index` of the file `owner`, as that file names it.
    pub fn sample_of(&mut self, owner: &str, index: usize, def: &TypeDef) -> Option<Val> {
        let key = (owner.to_owned(), def.meta().id.clone());
        if let Some(found) = self.cache.get(&key) {
            return found.clone();
        }
        if !self.busy.insert(key.clone()) {
            return None;
        }
        let found = self.find_sample(owner, index, def);
        self.busy.remove(&key);
        self.cache.insert(key, found.clone());
        found
    }

    fn find_sample(&mut self, owner: &str, index: usize, def: &TypeDef) -> Option<Val> {
        let file = self.prog.file(owner)?;
        let literals = invariant_literals(file, index, def);
        let name = def.meta().id.clone();
        let fields = file.env.schema().records.get(&name)?.fields.clone();
        let lists: Vec<Vec<Val>> = fields
            .iter()
            .map(|(_, ty)| self.candidates(file, ty, &literals))
            .collect();
        let empty = RecordVal {
            ty: name,
            fields: BTreeMap::new(),
        };
        combinations(&lists).find_map(|combo| {
            let record = fields
                .iter()
                .zip(combo)
                .fold(empty.clone(), |r, ((f, _), v)| with_field(&r, f, v));
            let value = Val::Record(record);
            first_broken(file, index, def, &value)
                .is_none()
                .then_some(value)
        })
    }

    /// The candidate values of `ty`, as `file` names it, with bounds and literals from `literals`
    /// (FS-SEM-23).
    pub fn candidates(&mut self, file: &Compiled<'_>, ty: &Ty, literals: &Literals) -> Vec<Val> {
        let mut out = Vec::new();
        match ty {
            Ty::Primitive(p) => primitive(*p, literals, &mut out),
            Ty::Unit => out.push(Val::Unit),
            Ty::Enum(name) => {
                for v in file.env.schema().enums.get(name).into_iter().flatten() {
                    push(&mut out, Val::String(v.clone()));
                }
            }
            Ty::List(item) => {
                out.push(Val::List(Vec::new()));
                if let Some(first) = self.candidates(file, item, literals).into_iter().next() {
                    push(&mut out, Val::List(vec![first]));
                }
            }
            Ty::Map(..) => out.push(Val::Map(BTreeMap::new())),
            Ty::Optional(inner) => {
                out.push(Val::Optional(None));
                if let Some(first) = self.candidates(file, inner, literals).into_iter().next() {
                    push(&mut out, Val::Optional(Some(Box::new(first))));
                }
            }
            Ty::Record(name) => {
                if let Some(sample) = self.sample(file, name) {
                    out.push(sample);
                }
            }
        }
        out
    }
}

fn primitive(p: Primitive, literals: &Literals, out: &mut Vec<Val>) {
    let bounds = bounds(literals);
    let lengths = || {
        bounds
            .iter()
            .copied()
            .filter(|n| (1..=MAX_LENGTH_BOUND).contains(n))
            .filter_map(|n| usize::try_from(n).ok())
    };
    match p {
        Primitive::String => {
            for s in ["Sample", "", " ", "\u{a0}", "a"] {
                push(out, Val::String(s.to_owned()));
            }
            for n in lengths() {
                push(out, Val::String("a".repeat(n)));
                push(out, Val::String("a".repeat(n + 1)));
                push(out, Val::String("\u{1f600}".repeat(n)));
            }
        }
        Primitive::Int => {
            for i in [1, 0, -1] {
                push(out, Val::Int(i));
            }
            for n in &bounds {
                let n = i128::from(*n);
                for v in [n - 1, n, n + 1] {
                    if let Ok(v) = i64::try_from(v) {
                        push(out, Val::Int(v));
                    }
                }
            }
        }
        Primitive::Double => {
            for d in [1.5, 0.0, -1.5] {
                push(out, Val::Double(d));
            }
        }
        Primitive::Bool => {
            push(out, Val::Bool(true));
            push(out, Val::Bool(false));
        }
        Primitive::Bytes => {
            push(out, Val::Bytes(vec![1, 2, 3]));
            push(out, Val::Bytes(Vec::new()));
            for n in lengths() {
                push(out, Val::Bytes(vec![b'a'; n]));
                push(out, Val::Bytes(vec![b'a'; n + 1]));
            }
        }
        Primitive::Timestamp => {
            for t in [
                "2026-01-02T03:04:05Z",
                "1970-01-01T00:00:00Z",
                "2026-01-02T03:04:05.250Z",
            ] {
                if let Some(n) = read_instant(t) {
                    push(out, Val::Timestamp(n));
                }
            }
            for text in &literals.instants {
                if let Some(n) = read_instant(text) {
                    for v in [n, n - MS, n + MS] {
                        if instant_in_range(v) {
                            push(out, Val::Timestamp(v));
                        }
                    }
                }
            }
        }
        Primitive::Duration => {
            for t in ["90s", "0s", "-1s", "0.25s"] {
                if let Some(n) = read_span(t) {
                    push(out, Val::Duration(n));
                }
            }
            for text in &literals.durations {
                if let Some(n) = read_span(text) {
                    for v in [n, n - MS, n + MS] {
                        if span_in_range(v) {
                            push(out, Val::Duration(v));
                        }
                    }
                }
            }
        }
    }
}
