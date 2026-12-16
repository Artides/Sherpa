//! Checking a recipe whole before any step runs (FS-PACK-32, FS-PACK-34, FS-PACK-35): each
//! expression in the recipe place, each name bound once, each emit of the role's shape, each call
//! inlined with the caller's scope.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value as Json;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_expr::{Checked, Expected, ExprEnv, Scope, Ty};

use super::RoleResult;
use crate::Pack;
use crate::model::{self, Parse};

pub(super) type Res<T> = Result<T, Box<Diagnostic>>;

/// Where a step is: its JSON Pointer in the manifest, the name diagnostics use (its ID, else its
/// position such as `steps/3/each/steps/0`) and its recipe.
#[derive(Debug, Clone)]
pub(super) struct At {
    pub pointer: String,
    pub label: String,
    pub recipe: String,
}

impl At {
    /// A diagnostic of `rule` about this step.
    pub fn error(&self, rule: &'static str) -> Box<Diagnostic> {
        Box::new(
            Diagnostic::error(RuleId::new(rule))
                .pointer(self.pointer.clone())
                .with("step", self.label.clone())
                .with("recipe", self.recipe.clone()),
        )
    }
}

/// A checked step.
pub(super) struct Step<'p> {
    pub at: At,
    pub when: Option<Checked>,
    pub action: Action<'p>,
}

/// A checked action.
#[expect(
    clippy::large_enum_variant,
    reason = "a recipe's steps are checked once per run and never moved in bulk"
)]
pub(super) enum Action<'p> {
    Run {
        run: &'p model::Run,
        spreads: BTreeMap<usize, Checked>,
    },
    Read(&'p model::Read),
    Let(Vec<(String, Checked)>),
    Require {
        that: Checked,
        message: &'p str,
    },
    Each {
        list: Checked,
        name: String,
        steps: Vec<Step<'p>>,
    },
    Fact {
        kind: Checked,
        value: Checked,
    },
    Check(Vec<(String, Checked)>),
    Artifact {
        path: Checked,
        kind: Checked,
        checksum: Option<Checked>,
    },
    Files(&'p model::Files),
    Scan {
        scan: &'p model::Scan,
        literals: Checked,
    },
    Copy(&'p model::Copy),
    Remove(&'p model::Remove),
    Write(&'p model::Write),
    Call(Vec<Step<'p>>),
    Fail(&'p model::Fail),
}

/// What a name is bound to: a value of an IR type, or a `json` value.
enum Bound {
    Ty(Ty),
    Json,
}

/// The type a parser gives (FS-PACK-31).
fn parsed(parse: Parse) -> Bound {
    match parse {
        Parse::Text => Bound::Ty(Ty::STRING),
        Parse::Lines => Bound::Ty(Ty::list(Ty::STRING)),
        Parse::Regex => Bound::Ty(Ty::list(Ty::Map(
            Box::new(Ty::STRING),
            Box::new(Ty::STRING),
        ))),
        Parse::Json | Parse::Jsonl | Parse::Plist | Parse::Xml => Bound::Json,
    }
}

/// The fields a check recipe may emit, and their types (FS-PACK-35).
const CHECK_FIELDS: [&str; 5] = ["ok", "message", "value", "fingerprint", "expires"];

pub(super) struct Compiler<'p> {
    pack: &'p Pack,
    env: &'p ExprEnv,
    result: RoleResult,
    /// Every name bound so far in the recipe, its scope's names included (FS-PACK-32).
    bound: BTreeSet<String>,
    /// The recipes being compiled, outermost first: a call of one of them is a cycle.
    calls: Vec<String>,
}

impl<'p> Compiler<'p> {
    pub fn new(
        pack: &'p Pack,
        env: &'p ExprEnv,
        role: &str,
        reserved: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            pack,
            env,
            result: RoleResult::of(role),
            bound: reserved.into_iter().collect(),
            calls: Vec::new(),
        }
    }

    /// The checked steps of the recipe `id`, its bindings added to `scope`.
    pub fn recipe(&mut self, id: &str, scope: &mut Scope) -> Res<Vec<Step<'p>>> {
        let at = At {
            pointer: format!("/recipes/{id}"),
            label: String::new(),
            recipe: id.to_owned(),
        };
        let Some((pointer, recipe)) = super::recipe(self.pack, id) else {
            return Err(at.error("pack/unknown-recipe"));
        };
        if self.calls.iter().any(|c| c == id) {
            return Err(at.error("pack/recipe-cycle"));
        }
        self.calls.push(id.to_owned());
        let steps = self.steps(
            id,
            &format!("{pointer}/steps"),
            "steps",
            &recipe.steps,
            scope,
        );
        self.calls.pop();
        steps
    }

    fn steps(
        &mut self,
        recipe: &str,
        pointer: &str,
        label: &str,
        steps: &'p [model::Step],
        scope: &mut Scope,
    ) -> Res<Vec<Step<'p>>> {
        let mut out = Vec::with_capacity(steps.len());
        for (i, s) in steps.iter().enumerate() {
            let at = At {
                pointer: format!("{pointer}/{i}"),
                label: s.id.clone().unwrap_or_else(|| format!("{label}/{i}")),
                recipe: recipe.to_owned(),
            };
            out.push(self.step(at, s, scope)?);
        }
        Ok(out)
    }

    fn step(&mut self, at: At, s: &'p model::Step, scope: &mut Scope) -> Res<Step<'p>> {
        let when = match &s.when {
            Some(w) => Some(self.expr(&at, "when", w, scope, &Expected::Is(Ty::BOOL))?),
            None => None,
        };
        let actions = s.actions();
        let [action] = actions.as_slice() else {
            return Err(at.error("pack/step"));
        };
        let action = match *action {
            model::Action::Run(run) => self.run(&at, run, scope)?,
            model::Action::Read(r) => {
                let bound = if r.optional {
                    Bound::Json
                } else {
                    parsed(r.parse)
                };
                self.bind(&at, &r.name, bound, scope)?;
                Action::Read(r)
            }
            model::Action::Let(m) => self.let_(&at, m, scope)?,
            model::Action::Require(r) => Action::Require {
                that: self.expr(&at, "require/that", &r.that, scope, &Expected::Is(Ty::BOOL))?,
                message: &r.message,
            },
            model::Action::Each(e) => self.each(&at, e, scope)?,
            model::Action::Emit(m) => self.emit(&at, m, scope)?,
            model::Action::Files(f) => {
                self.bind(&at, &f.name, Bound::Ty(Ty::list(Ty::STRING)), scope)?;
                Action::Files(f)
            }
            model::Action::Scan(sc) => {
                let strings = Expected::Is(Ty::list(Ty::STRING));
                let literals = self.expr(&at, "scan/for", &sc.literals, scope, &strings)?;
                self.bind(&at, &sc.name, Bound::Ty(Ty::list(Ty::STRING)), scope)?;
                Action::Scan { scan: sc, literals }
            }
            model::Action::Copy(c) => Action::Copy(c),
            model::Action::Remove(r) => Action::Remove(r),
            model::Action::Write(w) => Action::Write(w),
            model::Action::Call(id) => Action::Call(self.recipe(id, scope)?),
            model::Action::Fail(f) => Action::Fail(f),
        };
        Ok(Step { at, when, action })
    }

    fn run(&mut self, at: &At, run: &'p model::Run, scope: &mut Scope) -> Res<Action<'p>> {
        let mut spreads = BTreeMap::new();
        for (i, arg) in run.args.iter().enumerate() {
            if let model::Arg::Spread { spread } = arg {
                let strings = Expected::Is(Ty::list(Ty::STRING));
                let field = format!("run/args/{i}/spread");
                spreads.insert(i, self.expr(at, &field, spread, scope, &strings)?);
            }
        }
        if let Some(c) = &run.capture {
            self.bind(at, &c.name, parsed(c.parse), scope)?;
        }
        Ok(Action::Run { run, spreads })
    }

    /// `let`: every value of the step sees the names bound before it; then all are bound.
    fn let_(
        &mut self,
        at: &At,
        m: &'p BTreeMap<String, String>,
        scope: &mut Scope,
    ) -> Res<Action<'p>> {
        let mut values = Vec::with_capacity(m.len());
        for (name, text) in m {
            let checked = self.expr(at, &format!("let/{name}"), text, scope, &Expected::Any)?;
            values.push((name.clone(), checked));
        }
        for (name, checked) in &values {
            let bound = if checked.dynamic {
                Bound::Json
            } else {
                Bound::Ty(checked.ty.clone())
            };
            self.bind(at, name, bound, scope)?;
        }
        Ok(Action::Let(values))
    }

    /// `each`: the item and the names its steps bind are seen only inside it.
    fn each(&mut self, at: &At, e: &'p model::Each, scope: &Scope) -> Res<Action<'p>> {
        let list = self.expr(at, "each/in", &e.list, scope, &Expected::AnyList)?;
        let item = match (&list.ty, list.dynamic) {
            (Ty::List(item), false) => Bound::Ty((**item).clone()),
            _ => Bound::Json,
        };
        let mut inner = scope.clone();
        self.bind(at, &e.name, item, &mut inner)?;
        let steps = self.steps(
            &at.recipe,
            &format!("{}/each/steps", at.pointer),
            &format!("{}/each/steps", at.label),
            &e.steps,
            &mut inner,
        )?;
        Ok(Action::Each {
            list,
            name: e.name.clone(),
            steps,
        })
    }

    /// `emit`, of the shape of the recipe's role (FS-PACK-35).
    fn emit(&self, at: &At, m: &'p BTreeMap<String, Json>, scope: &Scope) -> Res<Action<'p>> {
        let text = |field: &str, v: &Json, ty: Ty| match v {
            Json::String(t) => self.expr(at, &format!("emit/{field}"), t, scope, &Expected::Is(ty)),
            _ => Err(at.error("recipe/result").with_field(field)),
        };
        match &self.result {
            RoleResult::Facts { .. } => {
                let (Some(kind), Some(value), 2) = (m.get("kind"), m.get("value"), m.len()) else {
                    return Err(at.error("recipe/result").with_field("kind, value"));
                };
                Ok(Action::Fact {
                    kind: text("kind", kind, Ty::STRING)?,
                    value: text("value", value, Ty::STRING)?,
                })
            }
            RoleResult::Check(_) => {
                let mut fields = Vec::with_capacity(m.len());
                for (field, v) in m {
                    if !CHECK_FIELDS.contains(&field.as_str()) {
                        return Err(at.error("recipe/result").with_field(field));
                    }
                    let ty = if field == "ok" { Ty::BOOL } else { Ty::STRING };
                    fields.push((field.clone(), text(field, v, ty)?));
                }
                Ok(Action::Check(fields))
            }
            RoleResult::Package { .. } => {
                let (Some(Json::Object(a)), 1) = (m.get("artifact"), m.len()) else {
                    return Err(at.error("recipe/result").with_field("artifact"));
                };
                if let Some(k) = a
                    .keys()
                    .find(|k| !matches!(k.as_str(), "path" | "kind" | "checksum"))
                {
                    return Err(at
                        .error("recipe/result")
                        .with_field(&format!("artifact/{k}")));
                }
                let field = |name: &str| {
                    a.get(name)
                        .map(|v| text(&format!("artifact/{name}"), v, Ty::STRING))
                };
                let missing = || at.error("recipe/result").with_field("artifact");
                Ok(Action::Artifact {
                    path: field("path").ok_or_else(missing)??,
                    kind: field("kind").ok_or_else(missing)??,
                    checksum: field("checksum").transpose()?,
                })
            }
            RoleResult::Output | RoleResult::Nothing => {
                Err(at.error("recipe/result").with_field("emit"))
            }
        }
    }

    fn bind(&mut self, at: &At, name: &str, bound: Bound, scope: &mut Scope) -> Res<()> {
        if !self.bound.insert(name.to_owned()) {
            return Err(Box::new(
                at.error("pack/expr")
                    .with("kind", "bound-twice")
                    .with("name", name),
            ));
        }
        match bound {
            Bound::Ty(ty) => scope.vars.push((name.to_owned(), ty)),
            Bound::Json => scope.dynamic.push(name.to_owned()),
        }
        Ok(())
    }

    fn expr(
        &self,
        at: &At,
        field: &str,
        text: &str,
        scope: &Scope,
        expected: &Expected,
    ) -> Res<Checked> {
        self.env.check(text, scope, expected).map_err(|errors| {
            let kind = errors.first().map_or("expr/type", |e| e.rule);
            let mut d = at
                .error("pack/expr")
                .with("kind", kind)
                .with("expression", text);
            d.pointer = Some(format!("{}/{field}", at.pointer));
            Box::new(d)
        })
    }
}

/// A diagnostic with the field it is about.
trait WithField {
    fn with_field(self, field: &str) -> Box<Diagnostic>;
}

impl WithField for Box<Diagnostic> {
    fn with_field(self, field: &str) -> Box<Diagnostic> {
        Box::new(self.with("field", field))
    }
}
