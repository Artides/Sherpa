//! The deterministic checks of a project snapshot (`docs/rewrite/spec/02-ir.md`). A check is a read:
//! it calls no model and writes nothing (FS-IR-83).

mod cache;
mod composition;
mod domain;
mod exprs;
mod feature;
mod header;
mod machine;
mod port;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use sherpa_base::Diagnostic;
use sherpa_expr::{TypeExpr, TypePlace};

pub use cache::{CACHE_DIR, Cached, check_cached, check_reading};
pub use exprs::{Typing, locate, lower_first, state_enum};

use crate::link::{Links, link};
use crate::model::IrFile;
use crate::model::common::{Field, Meta};
use crate::model::domain::TypeDef;
use crate::model::header::Pin;
use crate::names::{NameKind, find};
use crate::project::{Entry, Snapshot};
use crate::report::{Sink, join};

/// What the checks know about the project beyond its IR files. A set left `None` is not checked
/// against (the store that holds it is not part of this snapshot).
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// The project root, to read assets and catalogues.
    pub root: Option<PathBuf>,
    /// The entry IDs of the current brief (`R-n`, `A-n`).
    pub brief: Option<BTreeSet<String>>,
    /// The decision record IDs.
    pub decisions: Option<BTreeSet<String>>,
    /// The team rule IDs.
    pub rules: Option<BTreeSet<String>>,
    /// The targets of the project's configuration.
    pub targets: Option<BTreeSet<String>>,
    /// The implementer's context in estimated tokens (`limits.implementerContextTokens`, FS-IR-84).
    pub context_tokens: Option<u64>,
}

/// Checks every working file of `snapshot`. The diagnostics are sorted by file, then pointer, then rule.
#[must_use]
pub fn check(snapshot: &Snapshot, context: &Context) -> Vec<Diagnostic> {
    let mut out = snapshot.diagnostics.clone();
    let links = link(snapshot, &mut out);
    for entry in snapshot.working.values() {
        let mut checker = Checker::new(snapshot, &links, entry, context);
        checker.run();
        out.extend(checker.finish());
    }
    sort(&mut out);
    out
}

/// The expressions of one file, compiled in the scopes the checker gives their places.
pub struct Compiled<'s> {
    /// The file's expression environment: its records and enums and those of every provider it
    /// reaches, by the names the file uses.
    pub env: sherpa_expr::ExprEnv,
    /// How the file names types and provider elements.
    pub typing: exprs::Typing<'s>,
    /// Each well-typed expression, by the JSON Pointer of its scalar.
    pub exprs: BTreeMap<String, sherpa_expr::Checked>,
    /// The expression errors of the file (`ir/expr/type`, `ir/expr/invalid`, `ir/ids/shadow`).
    pub errors: Vec<Diagnostic>,
}

impl std::fmt::Debug for Compiled<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compiled")
            .field("exprs", &self.exprs.keys().collect::<Vec<_>>())
            .field("errors", &self.errors)
            .finish_non_exhaustive()
    }
}

static NO_CONTEXT: std::sync::LazyLock<Context> = std::sync::LazyLock::new(Context::default);

/// Compiles every expression of `entry`, whose requirements `links` resolves. `entry` need not be a
/// file of `snapshot` (a mutated copy of one is compiled the same way, under its ID).
#[must_use]
pub fn compile<'s>(snapshot: &'s Snapshot, links: &'s Links<'s>, entry: &'s Entry) -> Compiled<'s> {
    let mut checker = Checker::new(snapshot, links, entry, &NO_CONTEXT);
    let (env, typing, exprs) = exprs::walk(&mut checker);
    Compiled {
        env,
        typing,
        exprs,
        errors: checker.finish(),
    }
}

/// FS-IR-06: by file (its IR ID), then span start, then rule; duplicates removed.
fn sort(out: &mut Vec<Diagnostic>) {
    out.sort_by(|a, b| {
        let key = |d: &Diagnostic| {
            (
                d.file.clone(),
                d.span.map(|s| s.start.byte),
                d.rule.as_str().to_owned(),
                d.pointer.clone(),
            )
        };
        key(a).cmp(&key(b))
    });
    out.dedup();
}

/// The pins the engine writes when it links (FS-IR-66): per working draft, per alias, the pin its
/// resolution and the interfaces it names give. Frozen files keep theirs.
#[must_use]
pub fn expected_pins(
    snapshot: &Snapshot,
    context: &Context,
) -> BTreeMap<String, BTreeMap<String, Pin>> {
    let mut sink = Vec::new();
    let links = link(snapshot, &mut sink);
    let mut out = BTreeMap::new();
    for (id, entry) in &snapshot.working {
        if entry.ir.header().status == crate::model::Status::Frozen {
            continue;
        }
        let mut checker = Checker::new(snapshot, &links, entry, context);
        checker.run();
        out.insert(id.clone(), checker.pins);
    }
    out
}

/// One file's check.
pub(crate) struct Checker<'s> {
    pub(crate) snapshot: &'s Snapshot,
    pub(crate) links: &'s Links<'s>,
    pub(crate) entry: &'s Entry,
    pub(crate) context: &'s Context,
    out: Vec<Diagnostic>,
    /// The provider elements this file names, as `(alias, name)`.
    pub(crate) used: BTreeSet<(String, String)>,
    /// The pin each resolved requirement should carry, by alias (FS-IR-66).
    pub(crate) pins: BTreeMap<String, Pin>,
}

/// Why a reference did not resolve.
enum RefError {
    /// Through a requirement that failed to link: already reported (FS-IR-05).
    Silent,
    Unresolved,
    WrongKind,
    NotProvided,
}

impl<'s> Checker<'s> {
    fn new(
        snapshot: &'s Snapshot,
        links: &'s Links<'s>,
        entry: &'s Entry,
        context: &'s Context,
    ) -> Self {
        Self {
            snapshot,
            links,
            entry,
            context,
            out: Vec::new(),
            used: BTreeSet::new(),
            pins: BTreeMap::new(),
        }
    }

    fn run(&mut self) {
        header::check(self);
        match &self.entry.ir {
            IrFile::Domain(d) => domain::check(self, d),
            IrFile::Port(d) => port::check(self, d),
            IrFile::Feature(d) => feature::check(self, d),
            IrFile::Composition(d) => composition::check(self, d),
        }
        exprs::check(self);
        header::check_usage(self);
        header::size(self);
    }

    fn finish(self) -> Vec<Diagnostic> {
        self.out
    }

    pub(crate) fn sink(&mut self) -> Sink<'_> {
        Sink::new(&self.entry.path, self.entry.tree.as_ref(), &mut self.out)
    }

    pub(crate) fn error(&mut self, rule: &'static str, pointer: &str, params: &[(&str, &str)]) {
        self.sink().error(rule, pointer, params);
    }

    pub(crate) fn warning(&mut self, rule: &'static str, pointer: &str, params: &[(&str, &str)]) {
        self.sink().warning(rule, pointer, params);
    }

    /// Whether the requirement `alias` failed to link (FS-IR-05): nothing through it is reported again.
    pub(crate) fn failed(&self, alias: &str) -> bool {
        self.links.failed(&self.entry.ir.header().id, alias)
    }

    /// The provider file of `alias`, recording nothing.
    pub(crate) fn provider(&self, alias: &str) -> Option<&'s IrFile> {
        self.links
            .get(&self.entry.ir.header().id, alias)
            .map(|r| &r.provider.ir)
    }

    fn lookup(&mut self, text: &str, expected: NameKind) -> Result<(&'s IrFile, String), RefError> {
        let (alias, name) = text.split_once('.').ok_or(RefError::Unresolved)?;
        if self.links.failed(&self.entry.ir.header().id, alias) {
            return Err(RefError::Silent);
        }
        let provider = self.provider(alias).ok_or(RefError::Unresolved)?;
        let named = find(provider, name).ok_or(RefError::Unresolved)?;
        if named.kind != expected {
            return Err(RefError::WrongKind);
        }
        self.used.insert((alias.to_owned(), name.to_owned()));
        if !provider.header().provides.iter().any(|p| p == name) {
            return Err(RefError::NotProvided);
        }
        Ok((provider, name.to_owned()))
    }

    /// Resolves `alias.Name` to an element of kind `expected`, reporting at `pointer` when it does not.
    pub(crate) fn reference(
        &mut self,
        pointer: &str,
        text: &str,
        expected: NameKind,
    ) -> Option<(&'s IrFile, String)> {
        match self.lookup(text, expected) {
            Ok(found) => Some(found),
            Err(RefError::Silent) => None,
            Err(RefError::Unresolved | RefError::WrongKind) => {
                self.error(
                    "ir/ref/unresolved",
                    pointer,
                    &[("name", text), ("expected", expected.name())],
                );
                None
            }
            Err(RefError::NotProvided) => {
                self.error("ir/link/not-provided", pointer, &[("name", text)]);
                None
            }
        }
    }

    /// The type definitions of this file (domain and port files have them).
    pub(crate) fn own_types(&self) -> &'s [TypeDef] {
        match &self.entry.ir {
            IrFile::Domain(d) => &d.body.types,
            IrFile::Port(d) => &d.body.types,
            _ => &[],
        }
    }

    /// Checks a type expression in place (FS-IR-16): it parses and every named type resolves.
    pub(crate) fn type_expr(
        &mut self,
        pointer: &str,
        text: &str,
        place: TypePlace,
    ) -> Option<TypeExpr> {
        let parsed = match TypeExpr::parse(text, place) {
            Ok(t) => t,
            Err(e) => {
                self.error(
                    "ir/type/syntax",
                    pointer,
                    &[("kind", e.rule()), ("type", text)],
                );
                return None;
            }
        };
        for name in parsed.names() {
            match &name.alias {
                None => {
                    if !self.own_types().iter().any(|t| t.meta().id == name.name) {
                        self.error("ir/type/unknown", pointer, &[("type", &name.name)]);
                    }
                }
                Some(alias) => {
                    let full = format!("{alias}.{}", name.name);
                    match self.lookup(&full, NameKind::Type) {
                        Err(RefError::NotProvided) => {
                            self.error("ir/link/not-provided", pointer, &[("name", &full)]);
                        }
                        Ok(_) | Err(RefError::Silent) => {}
                        Err(_) => self.error("ir/type/unknown", pointer, &[("type", &full)]),
                    }
                }
            }
        }
        for key in parsed.named_keys() {
            if !self.is_enum(key) {
                self.error(
                    "ir/type/syntax",
                    pointer,
                    &[("kind", "expr/type-map-key"), ("type", text)],
                );
            }
        }
        Some(parsed)
    }

    /// Whether a named type is an enum, of this file or of a provider. An unresolved name counts as
    /// one: it is reported as unknown already.
    fn is_enum(&self, name: &sherpa_expr::TypeName) -> bool {
        let defs = match &name.alias {
            None => self.own_types(),
            Some(alias) => match self.provider(alias) {
                Some(IrFile::Domain(d)) => &d.body.types,
                Some(IrFile::Port(p)) => &p.body.types,
                _ => return true,
            },
        };
        defs.iter()
            .find(|d| d.meta().id == name.name)
            .is_none_or(|d| matches!(d, TypeDef::Enum(_)))
    }

    /// Checks the types of a list of fields at `pointer`, and their IDs' uniqueness.
    pub(crate) fn fields(&mut self, pointer: &str, fields: &[Field]) {
        self.unique(pointer, fields.iter().map(|f| &f.meta));
        for (i, f) in fields.iter().enumerate() {
            self.type_expr(&join(&join(pointer, i), "type"), &f.ty, TypePlace::Value);
        }
    }

    /// Reports `ir/ids/unique` at every element of a collection whose ID an earlier one has.
    pub(crate) fn unique<'m>(
        &mut self,
        pointer: &str,
        elements: impl IntoIterator<Item = &'m Meta>,
    ) {
        let mut seen = BTreeSet::new();
        for (i, m) in elements.into_iter().enumerate() {
            if !seen.insert(m.id.clone()) {
                self.error(
                    "ir/ids/unique",
                    &join(&join(pointer, i), "id"),
                    &[("id", &m.id)],
                );
            }
        }
    }

    /// Reports `ir/ids/unique` at every nameable element whose ID an earlier one of the file has.
    pub(crate) fn namespace(&mut self) {
        let mut seen = BTreeSet::new();
        for named in crate::names::nameables(&self.entry.ir) {
            if !seen.insert(named.id.clone()) {
                self.error(
                    "ir/ids/unique",
                    &join(&named.pointer, "id"),
                    &[("id", &named.id)],
                );
            }
        }
    }
}

/// Checks the names of a map of arguments against what it fills (FS-IR-18).
pub(crate) fn args<'k>(
    c: &mut Checker<'_>,
    pointer: &str,
    given: impl IntoIterator<Item = &'k String>,
    declared: &[&str],
) {
    let given: BTreeSet<&str> = given.into_iter().map(String::as_str).collect();
    for name in declared {
        if !given.contains(name) {
            c.error("ir/args/missing", pointer, &[("name", name)]);
        }
    }
    for name in given {
        if !declared.contains(&name) {
            c.error("ir/args/unknown", &join(pointer, name), &[("name", name)]);
        }
    }
}

/// Every `id` value of a file's data: what `appliesTo`, `scope`, ladder and variance entries may name.
pub(crate) fn feature_ids(data: &serde_json::Value) -> BTreeSet<String> {
    fn walk(v: &serde_json::Value, out: &mut BTreeSet<String>) {
        match v {
            serde_json::Value::Object(m) => {
                if let Some(serde_json::Value::String(id)) = m.get("id") {
                    out.insert(id.clone());
                }
                m.values().for_each(|c| walk(c, out));
            }
            serde_json::Value::Array(a) => a.iter().for_each(|c| walk(c, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    walk(data, &mut out);
    out
}
