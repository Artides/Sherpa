//! Expression places (FS-IR-15, FS-IR-17; FS-EXPR-28…32, FS-EXPR-37): every CEL expression of a file is
//! checked against the names its place sees and the type its place expects, and its errors point into
//! the YAML scalar that holds it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use sherpa_base::Span;
use sherpa_expr::{
    Checked, Expected, ExprEnv, Record, Schema, Scope, Ty, TypeExpr, TypeName, TypePlace,
};
use sherpa_text::LineIndex;

use super::Checker;
use crate::link::Links;
use crate::model::IrFile;
use crate::model::common::{Args, Condition, Field};
use crate::model::composition::CompositionBody;
use crate::model::domain::{DomainBody, Lifecycle, TypeDef};
use crate::model::feature::{
    Accessibility, Conditions, Effect, FeatureBody, Node, Scenario, ScenarioStep, Screen, Start,
    Step, UseCase,
};
use crate::model::machine::Send;
use crate::model::port::{Operation, PortBody, PortDefault};
use crate::project::Entry;
use crate::report::join;

/// Checks every expression of the checker's file.
pub(super) fn check(c: &mut Checker<'_>) {
    walk(c);
}

/// Checks every expression of the checker's file and returns the file's environment, its typing and
/// each well-typed expression by the JSON Pointer of its scalar (the first compilation of a place that
/// is checked in several scopes).
pub(super) fn walk<'s>(c: &mut Checker<'s>) -> (ExprEnv, Typing<'s>, BTreeMap<String, Checked>) {
    let root = c.entry;
    let resolver = Typing {
        links: c.links,
        root,
        prefixes: prefixes(c.links, root),
    };
    let mut schema = resolver.schema(root);
    if let IrFile::Feature(f) = &root.ir {
        // FS-EXPR-30: `state` is an enum of the screen's states.
        for s in &f.body.screens {
            let states = s
                .machine
                .states
                .iter()
                .map(|st| st.meta.id.clone())
                .collect();
            schema.enums.insert(state_enum(&s.meta.id), states);
        }
    }
    let reserved: Vec<String> = root
        .ir
        .header()
        .requires
        .iter()
        .map(|r| r.alias.clone())
        .collect();
    // FS-IR-05: nothing is reported through a requirement that failed to link.
    let opaque = reserved.iter().filter(|a| c.failed(a)).cloned().collect();
    let mut places = Places {
        env: ExprEnv::new(schema),
        resolver,
        root,
        lines: LineIndex::new(&root.text),
        base: Scope {
            reserved,
            ..Scope::default()
        },
        opaque,
        compiled: BTreeMap::new(),
        c,
    };
    match &root.ir {
        IrFile::Domain(d) => places.domain(&d.body),
        IrFile::Port(p) => places.port(&p.body),
        IrFile::Feature(f) => places.feature(&f.body),
        IrFile::Composition(k) => places.composition(&k.body),
    }
    (places.env, places.resolver, places.compiled)
}

/// The enum of a screen's states, as a feature's expressions name it (FS-EXPR-30).
#[must_use]
pub fn state_enum(screen: &str) -> String {
    format!("{screen}.state")
}

/// The variable an invariant or a lifecycle guard names its value by (FS-EXPR-28): `Loan` → `loan`;
/// `domain.Loan` → `loan`.
#[must_use]
pub fn lower_first(name: &str) -> String {
    let name = name.rsplit('.').next().unwrap_or(name);
    let mut chars = name.chars();
    chars
        .next()
        .map_or_else(String::new, |f| f.to_lowercase().chain(chars).collect())
}

fn types_of(ir: &IrFile) -> &[TypeDef] {
    match ir {
        IrFile::Domain(d) => &d.body.types,
        IrFile::Port(p) => &p.body.types,
        _ => &[],
    }
}

fn bool_() -> Expected {
    Expected::Is(Ty::BOOL)
}

/// How the checked file names the types of each file it reaches: the shortest chain of aliases to it
/// (`""` for itself, `domain.` for its provider `domain`), the first in alias order among equals. A type
/// reached along two chains (`domain.Loan`, `store.domain.Loan`) is one type with one name.
fn prefixes(links: &Links<'_>, root: &Entry) -> BTreeMap<String, String> {
    let mut out = BTreeMap::from([(root.ir.header().id.clone(), String::new())]);
    let mut queue = VecDeque::from([(root.ir.header().id.clone(), String::new())]);
    while let Some((id, prefix)) = queue.pop_front() {
        for (alias, resolution) in links.of(&id).into_iter().flatten() {
            let provider = resolution.provider.ir.header().id.clone();
            if !out.contains_key(&provider) {
                let p = format!("{prefix}{alias}.");
                out.insert(provider.clone(), p.clone());
                queue.push_back((provider, p));
            }
        }
    }
    out
}

/// Resolves type texts written in a file (the owner) to types as one file (the root) names them, and
/// finds the provider elements the root names (`alias.Element`).
#[derive(Clone)]
pub struct Typing<'s> {
    links: &'s Links<'s>,
    root: &'s Entry,
    prefixes: BTreeMap<String, String>,
}

impl<'s> Typing<'s> {
    fn prefix(&self, owner: &Entry) -> Option<&str> {
        self.prefixes.get(&owner.ir.header().id).map(String::as_str)
    }

    /// The root: the file whose names these are.
    #[must_use]
    pub const fn root(&self) -> &'s Entry {
        self.root
    }

    /// The type `text`, written in `owner` at a place of kind `place`, as the root names it.
    #[must_use]
    pub fn ty(&self, owner: &'s Entry, text: &str, place: TypePlace) -> Option<Ty> {
        self.of(owner, &TypeExpr::parse(text, place).ok()?)
    }

    /// The type `text`, written in the root.
    #[must_use]
    pub fn local(&self, text: &str, place: TypePlace) -> Option<Ty> {
        self.ty(self.root, text, place)
    }

    /// The provider file the root requires under `alias`.
    #[must_use]
    pub fn provider(&self, alias: &str) -> Option<&'s Entry> {
        Some(self.links.get(&self.root.ir.header().id, alias)?.provider)
    }

    /// The operation `alias.op` of a provider port, with the port's entry.
    #[must_use]
    pub fn operation(&self, text: &str) -> Option<(&'s Operation, &'s Entry)> {
        let (alias, name) = text.split_once('.')?;
        let provider = self.provider(alias)?;
        let IrFile::Port(port) = &provider.ir else {
            return None;
        };
        let op = port.body.operations.iter().find(|o| o.meta.id == name)?;
        Some((op, provider))
    }

    /// The lifecycle `alias.Lifecycle` of a provider domain, with its index and the domain's entry.
    #[must_use]
    pub fn lifecycle(&self, text: &str) -> Option<(usize, &'s Lifecycle, &'s Entry)> {
        let (alias, name) = text.split_once('.')?;
        let provider = self.provider(alias)?;
        let IrFile::Domain(domain) = &provider.ir else {
            return None;
        };
        let (i, lifecycle) = domain
            .body
            .lifecycles
            .iter()
            .enumerate()
            .find(|(_, l)| l.meta.id == name)?;
        Some((i, lifecycle, provider))
    }

    /// The declaration of the named type `text` written in the root (`Loan`, `domain.Loan`): its
    /// index among its file's types, the declaration and the declaring file's entry.
    #[must_use]
    pub fn declaration(&self, text: &str) -> Option<(usize, &'s TypeDef, &'s Entry)> {
        let (owner, name) = match text.split_once('.') {
            Some((alias, name)) => (self.provider(alias)?, name),
            None => (self.root, text),
        };
        let (i, def) = types_of(&owner.ir)
            .iter()
            .enumerate()
            .find(|(_, d)| d.meta().id == name)?;
        Some((i, def, owner))
    }

    fn of(&self, owner: &'s Entry, t: &TypeExpr) -> Option<Ty> {
        Some(match t {
            TypeExpr::Primitive(p) => Ty::Primitive(*p),
            TypeExpr::Unit => Ty::Unit,
            TypeExpr::List(item) => Ty::list(self.of(owner, item)?),
            TypeExpr::Map(k, v) => {
                Ty::Map(Box::new(self.of(owner, k)?), Box::new(self.of(owner, v)?))
            }
            TypeExpr::Optional(inner) => Ty::optional(self.of(owner, inner)?),
            TypeExpr::Named(TypeName { alias: None, name }) => {
                let def = types_of(&owner.ir).iter().find(|d| &d.meta().id == name)?;
                let qualified = format!("{}{name}", self.prefix(owner)?);
                match def {
                    TypeDef::Enum(_) => Ty::Enum(qualified),
                    _ => Ty::Record(qualified),
                }
            }
            TypeExpr::Named(TypeName {
                alias: Some(alias),
                name,
            }) => {
                let provider = self.links.get(&owner.ir.header().id, alias)?.provider;
                let bare = TypeExpr::Named(TypeName {
                    alias: None,
                    name: name.clone(),
                });
                return self.of(provider, &bare);
            }
        })
    }

    /// The records and enums of `root` and of every provider it reaches, by the names `root` uses.
    #[must_use]
    pub fn schema(&self, root: &'s Entry) -> Schema {
        let mut schema = Schema::default();
        let mut queue = VecDeque::from([root]);
        let mut seen = BTreeSet::new();
        while let Some(owner) = queue.pop_front() {
            let id = &owner.ir.header().id;
            if !seen.insert(id.clone()) {
                continue;
            }
            self.add(&mut schema, owner);
            queue.extend(
                self.links
                    .of(id)
                    .into_iter()
                    .flatten()
                    .map(|(_, r)| r.provider),
            );
        }
        schema
    }

    fn add(&self, schema: &mut Schema, owner: &'s Entry) {
        let Some(prefix) = self.prefix(owner) else {
            return;
        };
        for def in types_of(&owner.ir) {
            let name = format!("{prefix}{}", def.meta().id);
            if let TypeDef::Enum(e) = def {
                schema
                    .enums
                    .insert(name, e.values.iter().map(|v| v.id.clone()).collect());
            } else {
                let fields = def
                    .fields()
                    .iter()
                    .filter_map(|f| {
                        Some((f.meta.id.clone(), self.ty(owner, &f.ty, TypePlace::Value)?))
                    })
                    .collect();
                schema.records.insert(name, Record { fields });
            }
        }
    }
}

/// The scopes of a screen (FS-EXPR-30).
struct ScreenScopes {
    /// The parameters: what an initial value sees.
    params: Scope,
    /// `state`, parameters and fields: what a derived value sees.
    derived: Scope,
    /// Everything but event parameters: what an entry effect and a node see.
    full: Scope,
    /// `state`, fields and derived values: what a scenario's `expect` sees (FS-EXPR-32).
    expect: Scope,
}

struct Places<'a, 's> {
    c: &'a mut Checker<'s>,
    env: ExprEnv,
    resolver: Typing<'s>,
    root: &'s Entry,
    lines: LineIndex<'s>,
    base: Scope,
    /// Names whose type cannot be known: aliases that failed to link and bindings of their results.
    /// An expression that reads one is not checked (FS-IR-05).
    opaque: BTreeSet<String>,
    /// Every well-typed expression, by pointer: the first compilation of each place.
    compiled: BTreeMap<String, Checked>,
}

/// The identifiers an expression mentions, outside its string literals.
fn idents(source: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quote: Option<char> = None;
    let mut start: Option<usize> = None;
    let mut escaped = false;
    for (i, ch) in source.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        let word = ch.is_ascii_alphanumeric() || ch == '_';
        match (start, word) {
            (None, true) if !ch.is_ascii_digit() => start = Some(i),
            (Some(s), false) => {
                out.push(&source[s..i]);
                start = None;
            }
            _ => {}
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        }
    }
    if let Some(s) = start {
        out.push(&source[s..]);
    }
    out
}

impl<'s> Places<'_, 's> {
    /// A type written in the checked file.
    fn local(&self, text: &str, place: TypePlace) -> Option<Ty> {
        self.resolver.ty(self.root, text, place)
    }

    /// Fields of the checked file as variables; `None` when a type does not resolve (already reported).
    fn vars(&self, owner: &'s Entry, fields: &[Field]) -> Option<Vec<(String, Ty)>> {
        fields
            .iter()
            .map(|f| {
                Some((
                    f.meta.id.clone(),
                    self.resolver.ty(owner, &f.ty, TypePlace::Value)?,
                ))
            })
            .collect()
    }

    fn scope(&self, vars: impl IntoIterator<Item = (String, Ty)>) -> Scope {
        let mut scope = self.base.clone();
        scope.vars.extend(vars);
        scope
    }

    /// The location of `range` of `source`, the text of the scalar at `pointer` (FS-EXPR-37).
    fn span(&self, pointer: &str, source: &str, range: &std::ops::Range<usize>) -> Option<Span> {
        locate_in(self.root, &self.lines, pointer, source, range)
    }

    /// Checks the expression at `pointer`; returns its type when it is well typed.
    fn expr(
        &mut self,
        pointer: &str,
        source: &str,
        scope: &Scope,
        expected: &Expected,
    ) -> Option<Ty> {
        if idents(source)
            .iter()
            .any(|name| self.opaque.contains(*name))
        {
            return None;
        }
        match self.env.check(source, scope, expected) {
            Ok(checked) => {
                let ty = checked.ty.clone();
                self.compiled.entry(pointer.to_owned()).or_insert(checked);
                Some(ty)
            }
            Err(errors) => {
                for e in errors {
                    let rule = if e.wrong_type {
                        "ir/expr/type"
                    } else {
                        "ir/expr/invalid"
                    };
                    let span = self.span(pointer, source, &e.span);
                    let mut params: Vec<(&str, &str)> = vec![("kind", e.rule)];
                    params.extend(e.params.iter().map(|(k, v)| (*k, v.as_str())));
                    self.c.sink().error_in(rule, pointer, span, &params);
                }
                None
            }
        }
    }

    /// Checks the expression at `pointer` when its expected type resolved.
    fn expect(&mut self, pointer: &str, source: &str, scope: &Scope, ty: Option<Ty>) {
        if let Some(ty) = ty {
            self.expr(pointer, source, scope, &Expected::Is(ty));
        }
    }

    fn conditions(&mut self, pointer: &str, conditions: &[Condition], scope: &Scope) {
        for (i, cond) in conditions.iter().enumerate() {
            self.expr(
                &join(&join(pointer, i), "expr"),
                &cond.expr,
                scope,
                &bool_(),
            );
        }
    }

    /// FS-IR-17: reports `ir/ids/shadow` at `pointer` for each name an earlier one of the scope has.
    fn distinct<'n>(&mut self, pointer: &str, names: impl IntoIterator<Item = &'n str>) {
        let mut seen = BTreeSet::new();
        for name in names {
            if !seen.insert(name) {
                self.c.error("ir/ids/shadow", pointer, &[("name", name)]);
            }
        }
    }

    // --- Domain and port files (FS-EXPR-28) ---

    fn domain(&mut self, d: &DomainBody) {
        for (i, t) in d.types.iter().enumerate() {
            let tag = match t {
                TypeDef::Entity(_) => "entity",
                TypeDef::Value(_) => "value",
                TypeDef::Enum(_) => continue,
            };
            let id = &t.meta().id;
            let scope = self.scope([(lower_first(id), Ty::Record(id.clone()))]);
            self.conditions(
                &join(&join(&join("/types", i), tag), "invariants"),
                t.invariants(),
                &scope,
            );
        }
        for (i, l) in d.lifecycles.iter().enumerate() {
            let Some(subject) = self.local(&l.subject.ty, TypePlace::Value) else {
                continue;
            };
            let scope = self.scope([(lower_first(&l.subject.ty), subject)]);
            for (j, t) in l.machine.transitions.iter().enumerate() {
                if let Some(guard) = &t.guard {
                    let at = join(
                        &join(&join(&join("/lifecycles", i), "transitions"), j),
                        "guard",
                    );
                    self.expr(&at, guard, &scope, &bool_());
                }
            }
        }
    }

    fn port(&mut self, p: &PortBody) {
        for (i, op) in p.operations.iter().enumerate() {
            let at = join("/operations", i);
            let Some(inputs) = self.vars(self.root, &op.input) else {
                continue;
            };
            let scope = self.scope(inputs);
            self.conditions(&join(&at, "preconditions"), &op.preconditions, &scope);
            let Some(output) = self.local(&op.output, TypePlace::Output) else {
                continue;
            };
            let post = if output == Ty::Unit {
                scope
            } else {
                scope.with("result", output.clone())
            };
            self.conditions(&join(&at, "postconditions"), &op.postconditions, &post);
            if let Some(PortDefault::Returns(value)) = &op.default {
                let base = self.base.clone();
                self.expr(
                    &join(&join(&at, "default"), "returns"),
                    value,
                    &base,
                    &Expected::Is(output),
                );
            }
        }
    }

    // --- Feature files (FS-EXPR-29, FS-EXPR-30, FS-EXPR-32) ---

    fn feature(&mut self, body: &FeatureBody) {
        for (i, u) in body.use_cases.iter().enumerate() {
            self.use_case(&join("/useCases", i), u);
        }
        for (i, s) in body.screens.iter().enumerate() {
            self.screen(&join("/screens", i), s, body);
        }
        self.routes(body);
        for (i, sc) in body.scenarios.iter().enumerate() {
            self.scenario(&join("/scenarios", i), sc, body);
        }
    }

    fn operation(&self, text: &str) -> Option<(&'s Operation, &'s Entry)> {
        self.resolver.operation(text)
    }

    /// The subject type of the lifecycle `alias.Lifecycle` of a provider domain.
    fn subject(&self, text: &str) -> Option<Ty> {
        let (_, lifecycle, provider) = self.resolver.lifecycle(text)?;
        self.resolver
            .ty(provider, &lifecycle.subject.ty, TypePlace::Value)
    }

    fn use_case(&mut self, at: &str, u: &UseCase) {
        let outer = self.opaque.clone();
        self.use_case_steps(at, u);
        self.opaque = outer;
    }

    fn use_case_steps(&mut self, at: &str, u: &UseCase) {
        let Some(inputs) = self.vars(self.root, &u.input) else {
            return;
        };
        let mut names: BTreeSet<String> = inputs.iter().map(|(n, _)| n.clone()).collect();
        let mut scope = self.scope(inputs);
        self.conditions(&join(at, "preconditions"), &u.preconditions, &scope);
        let output = self.local(&u.output, TypePlace::Output);
        if let Some(out) = &output {
            let post = if *out == Ty::Unit {
                scope.clone()
            } else {
                scope.clone().with("result", out.clone())
            };
            self.conditions(&join(at, "postconditions"), &u.postconditions, &post);
        }
        let steps = join(at, "steps");
        for (i, step) in u.steps.iter().enumerate() {
            let sp = join(&steps, i);
            let bound: Option<(&str, Option<Ty>)> = match step {
                Step::Check(s) => {
                    let p = join(&sp, "check");
                    if let Some(e) = &s.expr {
                        self.expr(&join(&p, "expr"), e, &scope, &bool_());
                    }
                    if let (Some(v), Some(t)) = (&s.value, &s.ty) {
                        let t = self.local(t, TypePlace::Value);
                        self.expect(&join(&p, "value"), v, &scope, t);
                    }
                    None
                }
                Step::Let(s) => {
                    let t = self.local(&s.ty, TypePlace::Value);
                    self.expect(
                        &join(&join(&sp, "let"), "value"),
                        &s.value,
                        &scope,
                        t.clone(),
                    );
                    Some((&s.name, t))
                }
                Step::Call(s) => {
                    let p = join(&join(&sp, "call"), "with");
                    let found = self.operation(&s.operation);
                    if let Some((op, owner)) = &found {
                        for (k, v) in &s.with {
                            let t = op.input.iter().find(|f| &f.meta.id == k);
                            let t =
                                t.and_then(|f| self.resolver.ty(owner, &f.ty, TypePlace::Value));
                            self.expect(&join(&p, k), v, &scope, t);
                        }
                    }
                    s.bind.as_deref().map(|b| {
                        let out = found.and_then(|(op, owner)| {
                            self.resolver.ty(owner, &op.output, TypePlace::Output)
                        });
                        (b, out)
                    })
                }
                Step::Apply(s) => {
                    let subject = self.subject(&s.machine);
                    self.expect(
                        &join(&join(&sp, "apply"), "to"),
                        &s.to,
                        &scope,
                        subject.clone(),
                    );
                    Some((&s.bind, subject))
                }
                Step::Return(s) => {
                    if let Some(v) = &s.value {
                        self.expect(
                            &join(&join(&sp, "return"), "value"),
                            v,
                            &scope,
                            output.clone(),
                        );
                    }
                    None
                }
            };
            if let Some((name, ty)) = bound {
                // FS-IR-17: a binding never takes an input's or an earlier binding's name.
                if !names.insert(name.to_owned()) {
                    self.c.error("ir/ids/shadow", &sp, &[("name", name)]);
                } else if let Some(ty) = ty {
                    scope = scope.with(name, ty);
                } else {
                    self.opaque.insert(name.to_owned());
                }
            }
        }
    }

    fn screen_scopes(&self, s: &Screen) -> Option<ScreenScopes> {
        self.screen_scopes_of(self.root, s)
    }

    /// The scopes of a screen of `owner`, a feature file.
    fn screen_scopes_of(&self, owner: &'s Entry, s: &Screen) -> Option<ScreenScopes> {
        let params = self.vars(owner, &s.params)?;
        let ty = |text: &str| self.resolver.ty(owner, text, TypePlace::Value);
        let fields: Vec<(String, Ty)> = s
            .fields
            .iter()
            .map(|f| Some((f.meta.id.clone(), ty(&f.ty)?)))
            .collect::<Option<_>>()?;
        let derived: Vec<(String, Ty)> = s
            .derived
            .iter()
            .map(|d| Some((d.meta.id.clone(), ty(&d.ty)?)))
            .collect::<Option<_>>()?;
        let state = ("state".to_owned(), Ty::Enum(state_enum(&s.meta.id)));
        let with_state = || std::iter::once(state.clone());
        Some(ScreenScopes {
            params: self.scope(params.clone()),
            derived: self.scope(with_state().chain(params.clone()).chain(fields.clone())),
            full: self.scope(
                with_state()
                    .chain(params)
                    .chain(fields.clone())
                    .chain(derived.clone()),
            ),
            expect: self.scope(with_state().chain(fields).chain(derived)),
        })
    }

    /// The parameters of `event` of a screen's machine, as variables.
    fn event_params(&self, s: &Screen, event: &str) -> Option<Vec<(String, Ty)>> {
        let e = s.machine.events.iter().find(|e| e.meta.id == event)?;
        self.vars(self.root, &e.params)
    }

    /// Arguments that fill fields declared in the checked file: each value against its field's type.
    fn fill(&mut self, pointer: &str, args: &Args, fields: &[Field], scope: &Scope) {
        for (k, v) in args {
            let t = fields
                .iter()
                .find(|f| &f.meta.id == k)
                .and_then(|f| self.local(&f.ty, TypePlace::Value));
            self.expect(&join(pointer, k), v, scope, t);
        }
    }

    fn screen(&mut self, at: &str, s: &Screen, body: &FeatureBody) {
        let names = std::iter::once("state")
            .chain(s.params.iter().map(|p| p.meta.id.as_str()))
            .chain(s.fields.iter().map(|f| f.meta.id.as_str()))
            .chain(s.derived.iter().map(|d| d.meta.id.as_str()));
        self.distinct(at, names);
        let Some(scopes) = self.screen_scopes(s) else {
            return;
        };
        for (i, f) in s.fields.iter().enumerate() {
            let t = self.local(&f.ty, TypePlace::Value);
            self.expect(
                &join(&join(&join(at, "fields"), i), "initial"),
                &f.initial,
                &scopes.params,
                t,
            );
        }
        for (i, d) in s.derived.iter().enumerate() {
            let t = self.local(&d.ty, TypePlace::Value);
            self.expect(
                &join(&join(&join(at, "derived"), i), "expr"),
                &d.expr,
                &scopes.derived,
                t,
            );
        }
        let mp = join(at, "machine");
        for (i, t) in s.machine.transitions.iter().enumerate() {
            let tp = join(&join(&mp, "transitions"), i);
            let Some(event) = self.event_params(s, &t.event) else {
                continue;
            };
            let mut scope = scopes.full.clone();
            scope.vars.extend(event);
            if let Some(guard) = &t.guard {
                self.expr(&join(&tp, "guard"), guard, &scope, &bool_());
            }
            for (k, v) in &t.assign {
                let field = s.fields.iter().find(|f| &f.meta.id == k);
                let ty = field.and_then(|f| self.local(&f.ty, TypePlace::Value));
                self.expect(&join(&join(&tp, "assign"), k), v, &scope, ty);
            }
            self.effects(&join(&tp, "effects"), &t.effects, &scope, body);
        }
        for (i, st) in s.machine.states.iter().enumerate() {
            self.effects(
                &join(&join(&join(&mp, "states"), i), "entry"),
                &st.entry,
                &scopes.full,
                body,
            );
        }
        self.nodes(
            &join(&join(at, "view"), "nodes"),
            &s.view.nodes,
            &scopes.full,
            s,
        );
    }

    fn effects(&mut self, pointer: &str, effects: &[Effect], scope: &Scope, body: &FeatureBody) {
        for (j, e) in effects.iter().enumerate() {
            match e {
                Effect::Run(run) => {
                    if let Some(u) = body.use_cases.iter().find(|u| u.meta.id == run.use_case) {
                        self.fill(
                            &join(&join(&join(pointer, j), "run"), "with"),
                            &run.with,
                            &u.input,
                            scope,
                        );
                    }
                }
                Effect::Exit(exit) => {
                    if let Some(x) = body.navigation.exits.iter().find(|x| x.meta.id == exit.id) {
                        self.fill(
                            &join(&join(&join(pointer, j), "exit"), "with"),
                            &exit.with,
                            &x.params,
                            scope,
                        );
                    }
                }
                Effect::Navigate(_) => {}
            }
        }
    }

    fn send(&mut self, pointer: &str, send: &Send, s: &Screen, scope: &Scope) {
        self.send_as(self.root, pointer, send, s, scope);
    }

    /// Types a `send` to a screen of `owner`, a feature file.
    fn send_as(&mut self, owner: &'s Entry, pointer: &str, send: &Send, s: &Screen, scope: &Scope) {
        if let Some(e) = s.machine.events.iter().find(|e| e.meta.id == send.event) {
            for (k, v) in &send.with {
                let t = e
                    .params
                    .iter()
                    .find(|f| &f.meta.id == k)
                    .and_then(|f| self.resolver.ty(owner, &f.ty, TypePlace::Value));
                self.expect(&join(&join(pointer, "with"), k), v, scope, t);
            }
        }
    }

    fn when(&mut self, at: &str, when: &Conditions, scope: &Scope) {
        if let Some(v) = &when.visible_when {
            self.expr(&join(at, "visibleWhen"), v, scope, &bool_());
        }
        if let Some(e) = &when.enabled_when {
            self.expr(&join(at, "enabledWhen"), e, scope, &bool_());
        }
        if let Some(a) = &when.accessibility {
            self.accessibility(&join(at, "accessibility"), a, scope);
        }
    }

    fn accessibility(&mut self, at: &str, a: &Accessibility, scope: &Scope) {
        self.strings(&join(at, "labelArgs"), &a.label_args, scope);
    }

    fn strings(&mut self, pointer: &str, args: &Args, scope: &Scope) {
        for (k, v) in args {
            self.expr(&join(pointer, k), v, scope, &Expected::Is(Ty::STRING));
        }
    }

    fn nodes(&mut self, pointer: &str, nodes: &[Node], scope: &Scope, s: &Screen) {
        for (i, n) in nodes.iter().enumerate() {
            let at = join(&join(pointer, i), super::feature::node_tag(n));
            match n {
                Node::Text(t) => {
                    self.when(&at, &t.when, scope);
                    self.strings(&join(&at, "args"), &t.args, scope);
                    if let Some(v) = &t.value {
                        self.expr(&join(&at, "value"), v, scope, &Expected::Text);
                    }
                }
                Node::Input(t) => {
                    self.when(&at, &t.when, scope);
                    self.expr(
                        &join(&at, "value"),
                        &t.value,
                        scope,
                        &Expected::Is(Ty::STRING),
                    );
                    if let Some(e) = &t.error {
                        self.expr(&join(&join(&at, "error"), "when"), &e.when, scope, &bool_());
                    }
                    self.send(&join(&at, "send"), &t.send, s, scope);
                }
                Node::Action(a) => {
                    self.when(&at, &a.when, scope);
                    self.send(&join(&at, "send"), &a.send, s, scope);
                }
                Node::List(l) => {
                    self.when(&at, &l.when, scope);
                    let items = join(&at, "items");
                    let Some(Ty::List(item)) = self.expr(
                        &join(&items, "in"),
                        &l.items.source,
                        scope,
                        &Expected::AnyList,
                    ) else {
                        continue;
                    };
                    // FS-IR-17: the item variable takes no name the node already sees.
                    if scope.taken(&l.items.name) {
                        self.c
                            .error("ir/ids/shadow", &at, &[("name", &l.items.name)]);
                        continue;
                    }
                    let inner = scope.clone().with(l.items.name.clone(), *item);
                    self.expr(&join(&items, "key"), &l.items.key, &inner, &Expected::Key);
                    self.nodes(&join(&at, "children"), &l.children, &inner, s);
                }
                Node::Group(g) => {
                    self.when(&at, &g.when, scope);
                    self.nodes(&join(&at, "children"), &g.children, scope, s);
                }
                Node::Progress(p) => {
                    if let Some(v) = &p.visible_when {
                        self.expr(&join(&at, "visibleWhen"), v, scope, &bool_());
                    }
                    self.accessibility(&join(&at, "accessibility"), &p.accessibility, scope);
                }
                Node::Message(m) => {
                    self.when(&at, &m.when, scope);
                    self.strings(&join(&at, "args"), &m.args, scope);
                    self.nodes(&join(&at, "children"), &m.children, scope, s);
                }
            }
        }
    }

    /// Route parameters and `onArrive` arguments: in the scope of the transition of the screen left
    /// that asks for the route, with its event's parameters (FS-IR-15).
    fn routes(&mut self, body: &FeatureBody) {
        for (i, route) in body.navigation.routes.iter().enumerate() {
            let at = join("/navigation/routes", i);
            let Some(from) = body.screens.iter().find(|s| s.meta.id == route.from) else {
                continue;
            };
            let Some(scopes) = self.screen_scopes(from) else {
                continue;
            };
            let mut events: Vec<&str> = from
                .machine
                .transitions
                .iter()
                .filter(|t| {
                    t.effects
                        .iter()
                        .any(|e| matches!(e, Effect::Navigate(r) if *r == route.meta.id))
                })
                .map(|t| t.event.as_str())
                .collect();
            events.sort_unstable();
            events.dedup();
            let mut asked: Vec<Scope> = events
                .iter()
                .filter_map(|e| {
                    let mut scope = scopes.full.clone();
                    scope.vars.extend(self.event_params(from, e)?);
                    Some(scope)
                })
                .collect();
            if asked.is_empty() {
                asked.push(scopes.full.clone());
            }
            let to = body.screens.iter().find(|s| s.meta.id == route.to);
            for scope in &asked {
                if let Some(to) = to {
                    self.fill(&join(&at, "params"), &route.params, &to.params, scope);
                    if let Some(arrive) = &route.on_arrive {
                        self.send(&join(&at, "onArrive"), arrive, to, scope);
                    }
                }
            }
        }
    }

    /// The port answers of a scenario or a journey (FS-EXPR-32).
    fn answers(&mut self, at: &str, sc: &Scenario) {
        let base = self.base.clone();
        for (j, answer) in sc.ports.iter().enumerate() {
            let pp = join(&join(at, "ports"), j);
            let Some((op, owner)) = self.operation(&answer.operation) else {
                continue;
            };
            if let Some(inputs) = self.vars(owner, &op.input) {
                let scope = self.scope(inputs);
                for (k, cond) in answer.expect.iter().enumerate() {
                    self.expr(&join(&join(&pp, "expect"), k), cond, &scope, &bool_());
                }
            }
            if let crate::model::feature::Answer::Returns(value) = &answer.answer {
                let out = self.resolver.ty(owner, &op.output, TypePlace::Output);
                self.expect(&join(&join(&pp, "answer"), "returns"), value, &base, out);
            }
        }
    }

    fn scenario(&mut self, at: &str, sc: &Scenario, body: &FeatureBody) {
        let base = self.base.clone();
        let screen = |id: &str| body.screens.iter().find(|s| s.meta.id == id);
        let mut top = match &sc.start {
            Start::Screen(start) => {
                let s = screen(&start.id);
                if let Some(s) = s {
                    self.fill(
                        &join(&join(&join(at, "start"), "screen"), "with"),
                        &start.with,
                        &s.params,
                        &base,
                    );
                }
                s
            }
            Start::Entry(entry) => body
                .navigation
                .entries
                .iter()
                .find(|e| &e.meta.id == entry)
                .and_then(|e| screen(&e.screen)),
        };
        self.answers(at, sc);
        for (j, step) in sc.steps.iter().enumerate() {
            let sp = join(&join(at, "steps"), j);
            match step {
                ScenarioStep::Send(send) => {
                    // The event of the screen on top; else the one screen that has it.
                    let on_top =
                        top.filter(|s| s.machine.events.iter().any(|e| e.meta.id == send.event));
                    let mut having = body
                        .screens
                        .iter()
                        .filter(|s| s.machine.events.iter().any(|e| e.meta.id == send.event));
                    let owner = on_top.or_else(|| match (having.next(), having.next()) {
                        (Some(only), None) => Some(only),
                        _ => None,
                    });
                    let owner = owner.or_else(|| same_params(body, &send.event));
                    match owner {
                        Some(owner) => self.send(&join(&sp, "send"), send, owner, &base),
                        None if !send.with.is_empty() => {
                            self.c.sink().error_in(
                                "ir/scenario/send-screen",
                                &join(&sp, "send"),
                                None,
                                &[("event", send.event.as_str())],
                            );
                        }
                        None => {}
                    }
                }
                ScenarioStep::Expect(expect) => {
                    top = screen(&expect.screen).or(top);
                    if let (Some(cond), Some(s)) = (&expect.condition, screen(&expect.screen))
                        && let Some(scopes) = self.screen_scopes(s)
                    {
                        self.expr(
                            &join(&join(&sp, "expect"), "where"),
                            cond,
                            &scopes.expect,
                            &bool_(),
                        );
                    }
                }
                ScenarioStep::Back(_) => {}
            }
        }
    }

    // --- Composition files (FS-EXPR-31) ---

    /// The feature file of `alias.Element`, its body and the element's ID.
    fn composed(&self, text: &str) -> Option<(&'s Entry, &'s FeatureBody, String)> {
        let (alias, name) = text.split_once('.')?;
        let provider = self
            .resolver
            .links
            .get(&self.root.ir.header().id, alias)?
            .provider;
        let IrFile::Feature(f) = &provider.ir else {
            return None;
        };
        Some((provider, &f.body, name.to_owned()))
    }

    /// Fills the parameters of the feature entry `to` with `args`, read in `scope`.
    fn enter(&mut self, pointer: &str, to: &str, args: &Args, scope: &Scope) {
        let Some((owner, body, name)) = self.composed(to) else {
            return;
        };
        let Some(entry) = body.navigation.entries.iter().find(|e| e.meta.id == name) else {
            return;
        };
        for (k, v) in args {
            let field = entry.params.iter().find(|f| &f.meta.id == k);
            let t = field.and_then(|f| self.resolver.ty(owner, &f.ty, TypePlace::Value));
            self.expect(&join(pointer, k), v, scope, t);
        }
    }

    fn composition(&mut self, body: &CompositionBody) {
        let base = self.base.clone();
        self.enter("/entry/with", &body.entry.to, &body.entry.with, &base);
        for (i, link) in body.navigation.iter().enumerate() {
            let Some((owner, feature, name)) = self.composed(&link.from) else {
                continue;
            };
            let Some(exit) = feature.navigation.exits.iter().find(|x| x.meta.id == name) else {
                continue;
            };
            let Some(params) = self.vars(owner, &exit.params) else {
                continue;
            };
            let scope = self.scope(params);
            self.enter(
                &join(&join("/navigation", i), "with"),
                &link.to,
                &link.with,
                &scope,
            );
        }
        for (i, sc) in body.scenarios.iter().enumerate() {
            self.journey(&join("/scenarios", i), sc, body);
        }
    }

    /// The screen `alias.Screen` of a composed feature, with its file.
    fn composed_screen(&self, text: &str) -> Option<(&'s Entry, &'s Screen)> {
        let (owner, body, name) = self.composed(text)?;
        Some((owner, body.screens.iter().find(|s| s.meta.id == name)?))
    }

    /// A journey (FS-IR-86, FS-EXPR-31): its answers, `send` arguments and `expect` conditions.
    fn journey(&mut self, at: &str, sc: &Scenario, body: &CompositionBody) {
        let base = self.base.clone();
        let mut top: Option<(&'s Entry, &'s Screen)> =
            self.composed(&body.entry.to)
                .and_then(|(owner, feature, name)| {
                    let entry = feature
                        .navigation
                        .entries
                        .iter()
                        .find(|e| e.meta.id == name)?;
                    Some((
                        owner,
                        feature.screens.iter().find(|s| s.meta.id == entry.screen)?,
                    ))
                });
        let all: Vec<(&'s Entry, &'s Screen)> = body
            .features
            .iter()
            .filter_map(|f| self.composed(&format!("{}.", f.feature)))
            .flat_map(|(owner, feature, _)| feature.screens.iter().map(move |s| (owner, s)))
            .collect();
        self.answers(at, sc);
        for (j, step) in sc.steps.iter().enumerate() {
            let sp = join(&join(at, "steps"), j);
            match step {
                ScenarioStep::Send(send) => {
                    let has = |s: &Screen| s.machine.events.iter().any(|e| e.meta.id == send.event);
                    let on_top = top.filter(|(_, s)| has(s));
                    let having: Vec<_> = all.iter().copied().filter(|(_, s)| has(s)).collect();
                    let owner = on_top.or_else(|| (having.len() == 1).then(|| having[0]));
                    match owner {
                        Some((file, s)) => self.send_as(file, &join(&sp, "send"), send, s, &base),
                        None if !send.with.is_empty() => {
                            self.c.sink().error_in(
                                "ir/scenario/send-screen",
                                &join(&sp, "send"),
                                None,
                                &[("event", send.event.as_str())],
                            );
                        }
                        None => {}
                    }
                }
                ScenarioStep::Expect(expect) => {
                    let named = self.composed_screen(&expect.screen);
                    top = named.or(top);
                    if let (Some(cond), Some((owner, s))) = (&expect.condition, named)
                        && let Some(scopes) = self.screen_scopes_of(owner, s)
                    {
                        self.expr(
                            &join(&join(&sp, "expect"), "where"),
                            cond,
                            &scopes.expect,
                            &bool_(),
                        );
                    }
                }
                ScenarioStep::Back(_) => {}
            }
        }
    }
}

/// The location of `range` of `source`, the text of the scalar at `pointer` of `entry` (FS-EXPR-37):
/// exact in a plain or simply quoted scalar, the whole scalar otherwise; `None` without a tree.
#[must_use]
pub fn locate(
    entry: &Entry,
    pointer: &str,
    source: &str,
    range: &std::ops::Range<usize>,
) -> Option<Span> {
    locate_in(entry, &LineIndex::new(&entry.text), pointer, source, range)
}

fn locate_in(
    entry: &Entry,
    lines: &LineIndex<'_>,
    pointer: &str,
    source: &str,
    range: &std::ops::Range<usize>,
) -> Option<Span> {
    let node = entry.tree.as_ref()?.at_pointer(pointer)?;
    let raw = entry.text.get(node.span.start.byte..node.span.end.byte)?;
    let quoted = raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')));
    let base = if raw == source {
        node.span.start.byte
    } else if quoted && raw.get(1..raw.len() - 1) == Some(source) {
        node.span.start.byte + 1
    } else {
        return Some(node.span);
    };
    Some(Span {
        start: lines.at(base + range.start),
        end: lines.at(base + range.end),
    })
}

/// The first screen that has `event`, when every screen that has it gives it the same
/// parameters (names and types): any of them types a `send` of it alike (FS-IR-50).
fn same_params<'b>(body: &'b FeatureBody, event: &str) -> Option<&'b Screen> {
    let mut having = body.screens.iter().filter_map(|s| {
        s.machine
            .events
            .iter()
            .find(|e| e.meta.id == event)
            .map(|e| (s, e))
    });
    let (first, ev) = having.next()?;
    let shape = |e: &crate::model::machine::Event| {
        e.params
            .iter()
            .map(|p| (p.meta.id.clone(), p.ty.clone()))
            .collect::<Vec<_>>()
    };
    let wanted = shape(ev);
    having.all(|(_, e)| shape(e) == wanted).then_some(first)
}
