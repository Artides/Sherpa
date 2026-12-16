//! `interpreter/run.ts`: the reference semantics of a feature IR, running one scenario and recording every step.

use crate::js::*;
use crate::scopes::*;
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use sherpa_cel::Cel;
use sherpa_cel::irtype::{TypeExpr, parse_type};
use std::rc::Rc;

/// Why a run stopped: the scenario fails, or something the TypeScript engine throws through (an error that is not the
/// scenario's, or a known gap of the port).
pub enum Stop {
    Fail(String),
    Hard(String),
}

type R<T> = Result<T, Stop>;

fn fail<T>(message: String) -> R<T> {
    Err(Stop::Fail(message))
}

/// A CEL error as `eval` treats it: the scenario fails, unless it is a known gap of the port.
fn cel_err(message: String, what: impl FnOnce(String) -> String) -> Stop {
    if message.starts_with("gap(") {
        Stop::Hard(message)
    } else {
        Stop::Fail(what(message))
    }
}

fn hard(message: String) -> Stop {
    Stop::Hard(message)
}

/// `cel.evaluate` where the engine does not catch: any error goes through.
pub fn eval_raw(cel: &Cel, expr: &str, scope: &Scope, values: &Obj) -> Result<Json, String> {
    cel.evaluate(expr, &scope.0, values)
}

/// `cel.conforms(value, type)` where the value may be `undefined`.
pub fn conforms(cel: &Cel, value: Option<&Json>, ty: &str) -> Option<String> {
    match value {
        Some(v) => cel.conforms(v, ty),
        None => cel.conforms(&Json::Null, ty).map(|m| {
            if m.starts_with("the value is not a value of ") && m.ends_with(": null") {
                format!("{}: undefined", &m[..m.len() - 6])
            } else {
                m
            }
        }),
    }
}

struct Instance {
    screen: Json,
    params: Obj,
    state: String,
    fields: Obj,
}

enum Effect {
    Run {
        instance: usize,
        use_case: String,
        args: Obj,
        on_success: Option<String>,
        on_failure: Option<String>,
    },
    Navigate {
        instance: usize,
        route: Json,
        params: Obj,
        arrive: Option<(String, Obj)>,
    },
}

enum Outcome {
    Ok(Json),
    Err(String),
}

const MAX_DISPATCHES: usize = 1000;

/// A port call with no scripted answer, offered to whoever draws answers (the random walks).
pub struct DrawCall<'a> {
    pub r: &'a str,
    pub port: Rc<IrFile>,
    pub operation: &'a Json,
    pub args: &'a Obj,
    cel: &'a Cel,
    scope: &'a Scope,
}

impl DrawCall<'_> {
    /// Whether a result has the output's type and holds the postconditions; an error is a no, a known gap goes through.
    pub fn valid(&self, result: &Json) -> Result<bool, String> {
        let output = text(at(self.operation, "output"));
        if self.cel.conforms(result, &output).is_some() {
            return Ok(false);
        }
        let mut scope = self.scope.clone();
        scope.set("result", &output);
        let mut values = self.args.clone();
        values.insert("result".into(), result.clone());
        for post in arr(at(self.operation, "postconditions")) {
            match self
                .cel
                .evaluate(&text(at(post, "expr")), &scope.0, &values)
            {
                Ok(Json::Bool(true)) => {}
                Err(m) if m.starts_with("gap(") => return Err(m),
                _ => return Ok(false),
            }
        }
        Ok(true)
    }
}

/// Gives the answer to append to the scenario's script, or nothing.
pub type Draw = Box<dyn FnMut(&DrawCall) -> Result<Option<Json>, String>>;

/// The text of a catalog key with its arguments filled in.
pub type TextOf = Rc<dyn Fn(&Json, &Obj) -> Json>;

pub struct Interpreter {
    draw: Option<Draw>,
    /// Only for the view tests: with a text function, the tree of the screen on top is kept at every record.
    view_text: Option<TextOf>,
    /// `(step, screen, tree)` for every record of the last run, when `view_text` is set.
    pub trees: Vec<(Json, Json, Vec<Json>)>,
    ws: Rc<Workspace>,
    file: Rc<IrFile>,
    cel: Cel,
    instances: Vec<Instance>,
    stack: Vec<usize>,
    answers: std::collections::VecDeque<Json>,
    calls: Vec<Json>,
    dispatches: usize,
}

impl Interpreter {
    pub fn new(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> Interpreter {
        Interpreter {
            draw: None,
            view_text: None,
            trees: Vec::new(),
            ws: ws.clone(),
            file: file.clone(),
            cel: Cel::new(ws.resolver(file)),
            instances: Vec::new(),
            stack: Vec::new(),
            answers: Default::default(),
            calls: Vec::new(),
            dispatches: 0,
        }
    }

    /// An interpreter that asks `draw` for an answer when the scenario has none left.
    pub fn with_draw(ws: &Rc<Workspace>, file: &Rc<IrFile>, draw: Draw) -> Interpreter {
        let mut it = Interpreter::new(ws, file);
        it.draw = Some(draw);
        it
    }

    /// An interpreter that keeps the accessibility tree of the screen on top at every record (`observe`, views.ts).
    pub fn with_views(ws: &Rc<Workspace>, file: &Rc<IrFile>, text: TextOf) -> Interpreter {
        let mut it = Interpreter::new(ws, file);
        it.view_text = Some(text);
        it
    }

    fn feature(&self) -> &Json {
        self.file.data()
    }

    fn eval(&self, expr: Option<&Json>, scope: &Scope, values: &Obj, what: &str) -> R<Json> {
        let e = text(expr);
        self.cel
            .evaluate(&e, &scope.0, values)
            .map_err(|m| cel_err(m, |m| format!("{what}: {e}: {m}")))
    }

    fn eval_map(&self, map: Option<&Json>, scope: &Scope, values: &Obj, what: &str) -> R<Obj> {
        let mut out = Obj::new();
        for (name, expr) in entries(map) {
            let v = self.eval(Some(expr), scope, values, &format!("{what}.{name}"))?;
            out.insert(name.clone(), v);
        }
        Ok(out)
    }

    fn must_conform(&self, value: Option<&Json>, ty: Option<&Json>, what: &str) -> R<()> {
        match conforms(&self.cel, value, &text(ty)) {
            Some(p) => fail(format!("{what}: {p}")),
            None => Ok(()),
        }
    }

    fn screen(&self, id: &str) -> R<Json> {
        match arr(at(self.feature(), "screens"))
            .iter()
            .find(|s| is(at(s, "id"), id))
        {
            Some(s) => Ok(s.clone()),
            None => fail(format!("there is no screen {id}")),
        }
    }

    fn base_values(&self, n: usize) -> Obj {
        let inst = &self.instances[n];
        let mut base = Obj::new();
        base.insert("state".into(), Json::String(inst.state.clone()));
        spread(&spread(&base, &inst.params), &inst.fields)
    }

    fn values(&self, n: usize) -> R<Obj> {
        Ok(spread(&self.base_values(n), &self.derived(n)?))
    }

    fn derived(&self, n: usize) -> R<Obj> {
        let screen = &self.instances[n].screen;
        let scope = screen_scope(screen, false);
        let base = self.base_values(n);
        let mut out = Obj::new();
        for field in arr(get(at(screen, "viewState"), "derived")) {
            let what = format!("derived field {}", text(at(field, "id")));
            let value = self.eval(at(field, "expr"), &scope, &base, &what)?;
            self.must_conform(Some(&value), at(field, "type"), &what)?;
            out.insert(text(at(field, "id")), value);
        }
        Ok(out)
    }

    fn open(&mut self, screen_id: &str, params: Obj) -> R<()> {
        let screen = self.screen(screen_id)?;
        let declared = arr(at(&screen, "params")).to_vec();
        for param in &declared {
            let pid = text(at(param, "id"));
            if !params.contains_key(&pid) {
                return fail(format!(
                    "the screen {screen_id} is opened without the parameter {pid}"
                ));
            }
            self.must_conform(
                params.get(&pid),
                at(param, "type"),
                &format!("parameter {pid} of {screen_id}"),
            )?;
        }
        for name in params.keys() {
            if !declared.iter().any(|p| is(at(p, "id"), name)) {
                return fail(format!("the screen {screen_id} has no parameter {name}"));
            }
        }
        let view_state = at(&screen, "viewState").cloned().unwrap_or(Json::Null);
        let param_scope = field_scope(Some(&Json::Array(declared)));
        let mut fields = Obj::new();
        for field in arr(at(&view_state, "fields")) {
            let fid = text(at(field, "id"));
            let what = format!("initial value of {fid}");
            let v = self.eval(at(field, "initial"), &param_scope, &params, &what)?;
            fields.insert(fid.clone(), v);
            self.must_conform(fields.get(&fid), at(field, "type"), &what)?;
        }
        self.instances.push(Instance {
            screen,
            params,
            state: text(at(&view_state, "initial")),
            fields,
        });
        let n = self.instances.len() - 1;
        self.stack.push(n);
        let effects = self.entry_effects(n)?;
        self.perform(effects)
    }

    fn entry_effects(&self, n: usize) -> R<Vec<Effect>> {
        let inst = &self.instances[n];
        let state = arr(get(at(&inst.screen, "viewState"), "states"))
            .iter()
            .find(|s| is(at(s, "id"), &inst.state))
            .cloned();
        let scope = screen_scope(&inst.screen, true);
        let values = self.values(n)?;
        self.resolve_effects(
            n,
            state.as_ref().and_then(|s| at(s, "entry")),
            &scope,
            &values,
        )
    }

    fn resolve_effects(
        &self,
        n: usize,
        effects: Option<&Json>,
        scope: &Scope,
        values: &Obj,
    ) -> R<Vec<Effect>> {
        let mut out = Vec::new();
        for effect in arr(effects) {
            if has(Some(effect), "run") {
                let run = text(at(effect, "run"));
                out.push(Effect::Run {
                    instance: n,
                    args: self.eval_map(
                        at(effect, "with"),
                        scope,
                        values,
                        &format!("arguments of {run}"),
                    )?,
                    use_case: run,
                    on_success: at(effect, "onSuccess")
                        .filter(|v| truthy(Some(v)))
                        .map(|v| text(Some(v))),
                    on_failure: at(effect, "onFailure")
                        .filter(|v| truthy(Some(v)))
                        .map(|v| text(Some(v))),
                });
                continue;
            }
            let nav = at(effect, "navigate");
            let Some(route) = arr(get(at(self.feature(), "navigation"), "routes"))
                .iter()
                .find(|r| at(r, "id") == nav)
                .cloned()
            else {
                return fail(format!("there is no route {}", text(nav)));
            };
            let here = at(&self.instances[n].screen, "id");
            if at(&route, "from") != here {
                return fail(format!(
                    "the route {} does not start at {}",
                    text(at(&route, "id")),
                    text(here)
                ));
            }
            let rid = text(at(&route, "id"));
            let params = self.eval_map(
                at(&route, "params"),
                scope,
                values,
                &format!("parameters of the route {rid}"),
            )?;
            let arrive = match at(&route, "onArrive").filter(|v| truthy(Some(v))) {
                Some(a) => {
                    let event = text(at(a, "event"));
                    let args = self.eval_map(
                        at(a, "with"),
                        scope,
                        values,
                        &format!("arguments of {event}"),
                    )?;
                    Some((event, args))
                }
                None => None,
            };
            out.push(Effect::Navigate {
                instance: n,
                route,
                params,
                arrive,
            });
        }
        Ok(out)
    }

    fn perform(&mut self, effects: Vec<Effect>) -> R<()> {
        for effect in effects {
            match effect {
                Effect::Run {
                    instance,
                    use_case,
                    args,
                    on_success,
                    on_failure,
                } => match self.run_use_case(&use_case, &args)? {
                    Outcome::Ok(v) => {
                        if let Some(e) = on_success {
                            let mut a = Obj::new();
                            a.insert("result".into(), v);
                            self.dispatch(instance, &e, a)?;
                        }
                    }
                    Outcome::Err(error) => {
                        if let Some(e) = on_failure {
                            let mut a = Obj::new();
                            a.insert("error".into(), Json::String(error));
                            self.dispatch(instance, &e, a)?;
                        }
                    }
                },
                Effect::Navigate {
                    instance,
                    route,
                    params,
                    arrive,
                } => {
                    if is(at(&route, "kind"), "push") {
                        self.open(&text(at(&route, "to")), params)?;
                    } else {
                        if self.stack.last() != Some(&instance) {
                            return fail(format!(
                                "the route {} goes back from a screen that is not on top",
                                text(at(&route, "id"))
                            ));
                        }
                        self.stack.pop();
                        let Some(&below) = self.stack.last() else {
                            continue;
                        };
                        let below_id = at(&self.instances[below].screen, "id").cloned();
                        if below_id.as_ref() != at(&route, "to") {
                            return fail(format!(
                                "the route {} goes back to {}, but {} is below",
                                text(at(&route, "id")),
                                text(at(&route, "to")),
                                text(below_id.as_ref())
                            ));
                        }
                        if let Some((event, args)) = arrive {
                            self.dispatch(below, &event, args)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn dispatch(&mut self, n: usize, event_id: &str, args: Obj) -> R<()> {
        self.dispatches += 1;
        if self.dispatches > MAX_DISPATCHES {
            return fail(format!(
                "more than {MAX_DISPATCHES} events in one scenario: the machines do not settle"
            ));
        }
        let screen = self.instances[n].screen.clone();
        let machine = at(&screen, "viewState");
        let Some(event) = event_of(machine, event_id) else {
            return fail(format!(
                "the screen {} has no event {event_id}",
                text(at(&screen, "id"))
            ));
        };
        let params = arr(at(event, "params")).to_vec();
        for param in &params {
            let pid = text(at(param, "id"));
            if !args.contains_key(&pid) {
                return fail(format!(
                    "the event {event_id} is sent without the parameter {pid}"
                ));
            }
            self.must_conform(
                args.get(&pid),
                at(param, "type"),
                &format!("parameter {pid} of {event_id}"),
            )?;
        }
        for name in args.keys() {
            if !params.iter().any(|p| is(at(p, "id"), name)) {
                return fail(format!("the event {event_id} has no parameter {name}"));
            }
        }
        let state = self.instances[n].state.clone();
        if is_terminal(machine, &state) {
            return Ok(());
        }
        let scope = screen_scope(&screen, true).merged(&field_scope(Some(&Json::Array(params))));
        let values = spread(&self.values(n)?, &args);
        let candidates: Vec<&Json> = arr(get(machine, "transitions"))
            .iter()
            .filter(|t| is(at(t, "event"), event_id) && leaves(t, &state))
            .collect();
        let mut transition = None;
        for t in &candidates {
            match at(t, "guard") {
                None => {
                    transition = Some((*t).clone());
                    break;
                }
                Some(g) => {
                    if self.eval(
                        Some(g),
                        &scope,
                        &values,
                        &format!("guard of {}", text(at(t, "id"))),
                    )? == Json::Bool(true)
                    {
                        transition = Some((*t).clone());
                        break;
                    }
                }
            }
        }
        let Some(transition) = transition else {
            if candidates.is_empty() && !is_ignored(machine, &state, event_id) {
                return fail(format!(
                    "the screen {} neither handles nor ignores {event_id} in the state {state}",
                    text(at(&screen, "id"))
                ));
            }
            return Ok(());
        };
        let tid = text(at(&transition, "id"));
        let assigned = self.eval_map(
            at(&transition, "assign"),
            &scope,
            &values,
            &format!("assignment of {tid}"),
        )?;
        let mut effects = self.resolve_effects(n, at(&transition, "effects"), &scope, &values)?;
        for (name, value) in &assigned {
            let Some(field) = arr(get(machine, "fields"))
                .iter()
                .find(|f| is(at(f, "id"), name))
            else {
                return fail(format!("{tid} assigns {name}, which is not a field"));
            };
            self.must_conform(
                Some(value),
                at(field, "type"),
                &format!("{tid} assigns {name}"),
            )?;
            self.instances[n].fields.insert(name.clone(), value.clone());
        }
        let to = text(at(&transition, "to"));
        let changed = to != state;
        self.instances[n].state = to;
        if changed {
            effects.extend(self.entry_effects(n)?);
        }
        self.perform(effects)
    }

    fn operation(&self, r: &str) -> R<(Rc<IrFile>, Json)> {
        let (alias, name) = split_ref(r);
        let port = alias.and_then(|a| self.ws.provider(&self.file, &a));
        let op = port.as_ref().and_then(|p| {
            arr(p.get("operations"))
                .iter()
                .find(|o| is(at(o, "id"), &name))
                .cloned()
        });
        match (port, op) {
            (Some(p), Some(o)) => Ok((p, o)),
            _ => fail(format!("there is no operation {r}")),
        }
    }

    fn call_port(&mut self, r: &str, args: Obj, errors: Option<&Json>) -> R<Outcome> {
        let (port, operation) = self.operation(r)?;
        let cel = Cel::new(self.ws.resolver(&port));
        let scope = field_scope(at(&operation, "input"));
        let check = |expr: Option<&Json>, s: &Scope, v: &Obj, what: &str| -> R<Json> {
            let e = text(expr);
            cel.evaluate(&e, &s.0, v)
                .map_err(|m| cel_err(m, |m| format!("{what}: {e}: {m}")))
        };
        for input in arr(at(&operation, "input")) {
            let iid = text(at(input, "id"));
            if let Some(p) = conforms(&cel, args.get(&iid), &text(at(input, "type"))) {
                return fail(format!("argument {iid} of {r}: {p}"));
            }
        }
        for pre in arr(at(&operation, "preconditions")) {
            let pid = text(at(pre, "id"));
            if check(
                at(pre, "expr"),
                &scope,
                &args,
                &format!("precondition {pid} of {r}"),
            )? != Json::Bool(true)
            {
                return fail(format!("{r} is called against its precondition {pid}"));
            }
        }
        let mut answer = self.answers.pop_front();
        if answer.is_none()
            && let Some(mut draw) = self.draw.take()
        {
            let call = DrawCall {
                r,
                port: port.clone(),
                operation: &operation,
                args: &args,
                cel: &cel,
                scope: &scope,
            };
            let drawn = draw(&call);
            self.draw = Some(draw);
            answer = drawn.map_err(hard)?;
        }
        let Some(answer) = answer else {
            return fail(format!("{r} is called and the scenario has no answer left"));
        };
        if !is(at(&answer, "operation"), r) {
            return fail(format!(
                "{r} is called, but the next answer of the scenario is for {}",
                text(at(&answer, "operation"))
            ));
        }
        for expr in arr(at(&answer, "expect")) {
            if check(Some(expr), &scope, &args, &format!("expectation on {r}"))? != Json::Bool(true)
            {
                return fail(format!(
                    "{r} is called with arguments that do not satisfy {}",
                    text(Some(expr))
                ));
            }
        }
        if let Some(error) = at(&answer, "fails") {
            let err = text(Some(error));
            if !arr(at(&operation, "errors")).iter().any(|e| e == error) {
                return fail(format!("{r} cannot fail with {err}"));
            }
            let Some(mapped) = get(errors, &err).filter(|v| !v.is_null()) else {
                return fail(format!("the call of {r} does not map the error {err}"));
            };
            self.calls
                .push(json!({"operation": r, "args": args, "fails": error}));
            return Ok(Outcome::Err(text(Some(mapped))));
        }
        let result = check(
            at(&answer, "returns"),
            &Scope::default(),
            &Obj::new(),
            &format!("answer of {r}"),
        )?;
        if let Some(p) = conforms(&cel, Some(&result), &text(at(&operation, "output"))) {
            return fail(format!("answer of {r}: {p}"));
        }
        let mut post_scope = scope.clone();
        post_scope.set("result", &text(at(&operation, "output")));
        let mut post_values = args.clone();
        post_values.insert("result".into(), result.clone());
        for post in arr(at(&operation, "postconditions")) {
            let pid = text(at(post, "id"));
            if check(
                at(post, "expr"),
                &post_scope,
                &post_values,
                &format!("postcondition {pid} of {r}"),
            )? != Json::Bool(true)
            {
                return fail(format!("the answer of {r} breaks its postcondition {pid}"));
            }
        }
        self.calls
            .push(json!({"operation": r, "args": args, "returns": result}));
        Ok(Outcome::Ok(result))
    }

    fn invariants_hold(&self, value: &Json, type_ref: &str) -> R<bool> {
        if self.cel.conforms(value, type_ref).is_some() {
            return Ok(false);
        }
        let Some(TypeExpr::Named { alias, name }) = parse_type(type_ref) else {
            return Ok(true);
        };
        let Some((def, owner)) = self.ws.type_def(&self.file, alias.as_deref(), &name) else {
            return fail(format!("unknown type {type_ref}"));
        };
        let cel = Cel::new(self.ws.resolver(&owner));
        let did = text(at(&def, "id"));
        let var = subject_name(&did);
        let scope = Scope::of(&[(&var, &did)]);
        let mut values = Obj::new();
        values.insert(var.clone(), value.clone());
        for inv in arr(at(&def, "invariants")) {
            let r = cel
                .evaluate(&text(at(inv, "expr")), &scope.0, &values)
                .map_err(|m| {
                    cel_err(m, |m| {
                        format!("invariant {} of {did}: {m}", text(at(inv, "id")))
                    })
                })?;
            if r != Json::Bool(true) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn machine_of(&self, r: &str) -> (Option<Rc<IrFile>>, Option<Json>) {
        let (alias, name) = split_ref(r);
        let owner = match &alias {
            Some(a) => self.ws.provider(&self.file, a),
            None => Some(self.file.clone()),
        };
        let machine = owner.as_ref().and_then(|o| {
            arr(o.get("stateMachines"))
                .iter()
                .find(|m| is(at(m, "id"), &name))
                .cloned()
        });
        (owner, machine)
    }

    fn apply_machine(&self, r: &str, event_id: &str, entity: &Json, what: &str) -> R<Outcome> {
        let (owner, machine) = self.machine_of(r);
        let (Some(owner), Some(machine)) = (owner, machine) else {
            return fail(format!("there is no state machine {r}"));
        };
        let subject = at(&machine, "subject");
        let subject_type = text(get(subject, "type"));
        let cel = Cel::new(self.ws.resolver(&owner));
        if let Some(p) = cel.conforms(entity, &subject_type) {
            return fail(format!("{what}: {p}"));
        }
        let field = text(get(subject, "field"));
        let state = text(at(entity, &field));
        if is_terminal(Some(&machine), &state) {
            return Ok(Outcome::Err(String::new()));
        }
        let var = subject_name(&subject_type);
        let scope = Scope::of(&[(&var, &subject_type)]);
        let mut values = Obj::new();
        values.insert(var.clone(), entity.clone());
        let mut found = None;
        for t in arr(at(&machine, "transitions")) {
            if !(is(at(t, "event"), event_id) && leaves(t, &state)) {
                continue;
            }
            let ok = match at(t, "guard") {
                None => true,
                // Not caught in the engine: an error here leaves the run.
                Some(g) => {
                    eval_raw(&cel, &text(Some(g)), &scope, &values).map_err(hard)?
                        == Json::Bool(true)
                }
            };
            if ok {
                found = Some(t.clone());
                break;
            }
        }
        let Some(t) = found else {
            return Ok(Outcome::Err(String::new()));
        };
        let mut out = match entity {
            Json::Object(o) => o.clone(),
            _ => Obj::new(),
        };
        out.insert(field, at(&t, "to").cloned().unwrap_or(Json::Null));
        Ok(Outcome::Ok(Json::Object(out)))
    }

    fn run_use_case(&mut self, id: &str, args: &Obj) -> R<Outcome> {
        let Some(use_case) = arr(at(self.feature(), "useCases"))
            .iter()
            .find(|u| is(at(u, "id"), id))
            .cloned()
        else {
            return fail(format!("there is no use case {id}"));
        };
        let mut scope = field_scope(at(&use_case, "input"));
        let mut values = Obj::new();
        for input in arr(at(&use_case, "input")) {
            let iid = text(at(input, "id"));
            if !args.contains_key(&iid) {
                return fail(format!("{id} is run without the input {iid}"));
            }
            self.must_conform(
                args.get(&iid),
                at(input, "type"),
                &format!("input {iid} of {id}"),
            )?;
            values.insert(iid.clone(), args[&iid].clone());
        }
        let input_scope = scope.clone();
        let input_values = values.clone();
        for pre in arr(at(&use_case, "preconditions")) {
            let pid = text(at(pre, "id"));
            if self.eval(
                at(pre, "expr"),
                &scope,
                &values,
                &format!("precondition {pid} of {id}"),
            )? != Json::Bool(true)
            {
                return fail(format!("{id} is run against its precondition {pid}"));
            }
        }
        let declared = arr(at(&use_case, "errors")).to_vec();
        let end = |error: &str, step: &Json| -> R<Outcome> {
            if !declared.iter().any(|e| is(Some(e), error)) {
                return fail(format!(
                    "the step {} of {id} ends with {error}, which the use case does not declare",
                    text(at(step, "id"))
                ));
            }
            Ok(Outcome::Err(error.to_string()))
        };
        for step in arr(at(&use_case, "steps")) {
            let what = format!("step {} of {id}", text(at(step, "id")));
            if truthy(at(step, "check")) {
                let check = at(step, "check");
                let holds = if get(check, "expr").is_some() {
                    self.eval(get(check, "expr"), &scope, &values, &what)? == Json::Bool(true)
                } else {
                    let v = self.eval(get(check, "value"), &scope, &values, &what)?;
                    self.invariants_hold(&v, &text(get(check, "type")))?
                };
                if !holds {
                    return end(&text(get(check, "else")), step);
                }
            } else if truthy(at(step, "let")) {
                let b = at(step, "let");
                let value = self.eval(get(b, "value"), &scope, &values, &what)?;
                self.must_conform(Some(&value), get(b, "type"), &what)?;
                let name = text(get(b, "name"));
                scope.set(&name, &text(get(b, "type")));
                values.insert(name, value);
            } else if truthy(at(step, "call")) {
                let call = at(step, "call");
                let op = text(get(call, "operation"));
                let with_args = self.eval_map(get(call, "with"), &scope, &values, &what)?;
                match self.call_port(&op, with_args, get(call, "errors"))? {
                    Outcome::Err(e) => return end(&e, step),
                    Outcome::Ok(v) => {
                        if truthy(get(call, "as")) {
                            let name = text(get(call, "as"));
                            scope.set(&name, &self.port_output(&op)?);
                            values.insert(name, v);
                        }
                    }
                }
            } else if truthy(at(step, "apply")) {
                let apply = at(step, "apply");
                let entity = self.eval(get(apply, "to"), &scope, &values, &what)?;
                let machine = text(get(apply, "machine"));
                match self.apply_machine(&machine, &text(get(apply, "event")), &entity, &what)? {
                    Outcome::Err(_) => return end(&text(get(apply, "else")), step),
                    Outcome::Ok(v) => {
                        let name = text(get(apply, "as"));
                        scope.set(&name, &self.machine_subject(&machine));
                        values.insert(name, v);
                    }
                }
            } else if at(step, "return").is_some() {
                let result = self.eval(at(step, "return"), &scope, &values, &what)?;
                self.must_conform(
                    Some(&result),
                    at(&use_case, "output"),
                    &format!("result of {id}"),
                )?;
                let mut post_scope = input_scope.clone();
                post_scope.set("result", &text(at(&use_case, "output")));
                let mut post_values = input_values.clone();
                post_values.insert("result".into(), result.clone());
                for post in arr(at(&use_case, "postconditions")) {
                    let pid = text(at(post, "id"));
                    if self.eval(
                        at(post, "expr"),
                        &post_scope,
                        &post_values,
                        &format!("postcondition {pid} of {id}"),
                    )? != Json::Bool(true)
                    {
                        return fail(format!("{id} ends against its postcondition {pid}"));
                    }
                }
                return Ok(Outcome::Ok(result));
            }
        }
        fail(format!("{id} ends without a result"))
    }

    fn port_output(&self, r: &str) -> R<String> {
        let (alias, _) = split_ref(r);
        let (_, op) = self.operation(r)?;
        Ok(qualify(
            &self.ws,
            &self.file,
            alias.as_deref(),
            &text(at(&op, "output")),
        ))
    }

    fn machine_subject(&self, r: &str) -> String {
        let (alias, _) = split_ref(r);
        let (_, machine) = self.machine_of(r);
        let ty = text(machine.as_ref().and_then(|m| get(at(m, "subject"), "type")));
        match alias {
            Some(a) => format!("{a}.{ty}"),
            None => ty,
        }
    }

    /// The IDs of the visible nodes of a screen, in document order.
    fn visible_nodes(&self, n: usize) -> R<Vec<String>> {
        let screen = &self.instances[n].screen;
        let scope = screen_scope(screen, true);
        let values = self.values(n)?;
        let mut visible = Vec::new();
        self.visit(
            get(at(screen, "view"), "nodes"),
            &scope,
            &values,
            &Scope::default(),
            &[Obj::new()],
            &mut visible,
        )?;
        Ok(visible)
    }

    fn visit(
        &self,
        nodes: Option<&Json>,
        scope: &Scope,
        values: &Obj,
        item_scope: &Scope,
        items: &[Obj],
        out: &mut Vec<String>,
    ) -> R<()> {
        for node in arr(nodes) {
            let mut contexts = Vec::new();
            for item in items {
                let keep = match at(node, "visibleWhen") {
                    None => true,
                    Some(w) => {
                        let v = self.eval(
                            Some(w),
                            &scope.merged(item_scope),
                            &spread(values, item),
                            &format!("visibleWhen of {}", text(at(node, "id"))),
                        )?;
                        v == Json::Bool(true)
                    }
                };
                if keep {
                    contexts.push(item.clone());
                }
            }
            if contexts.is_empty() {
                continue;
            }
            out.push(text(at(node, "id")));
            if !truthy(at(node, "children")) {
                continue;
            }
            if is(at(node, "kind"), "list") {
                let its = at(node, "items");
                let as_name = text(get(its, "as"));
                let mut inner = Vec::new();
                for context in &contexts {
                    let list = self.eval(
                        get(its, "in"),
                        &scope.merged(item_scope),
                        &spread(values, context),
                        &format!("items of {}", text(at(node, "id"))),
                    )?;
                    for item in arr(Some(&list)) {
                        let mut c = context.clone();
                        c.insert(as_name.clone(), item.clone());
                        inner.push(c);
                    }
                }
                let mut s = item_scope.clone();
                s.set(&as_name, "dyn");
                self.visit(at(node, "children"), scope, values, &s, &inner, out)?;
            } else {
                self.visit(
                    at(node, "children"),
                    scope,
                    values,
                    item_scope,
                    &contexts,
                    out,
                )?;
            }
        }
        Ok(())
    }

    /// `accessibilityTree`: every visible node in reading order, one entry per item under a list.
    fn accessibility_tree(&self, n: usize, t: &TextOf) -> R<Vec<Json>> {
        let screen = &self.instances[n].screen;
        let scope = screen_scope(screen, true);
        let values = self.values(n)?;
        let mut out = Vec::new();
        self.tree_visit(
            get(at(screen, "view"), "nodes"),
            &scope,
            &values,
            &Scope::default(),
            &Obj::new(),
            None,
            t,
            &mut out,
        )?;
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn tree_visit(
        &self,
        nodes: Option<&Json>,
        scope: &Scope,
        values: &Obj,
        item_scope: &Scope,
        context: &Obj,
        item: Option<&str>,
        t: &TextOf,
        out: &mut Vec<Json>,
    ) -> R<()> {
        for node in arr(nodes) {
            let s = scope.merged(item_scope);
            let v = spread(values, context);
            let id = text(at(node, "id"));
            if let Some(w) = at(node, "visibleWhen")
                && self.eval(Some(w), &s, &v, &format!("visibleWhen of {id}"))? != Json::Bool(true)
            {
                continue;
            }
            let kind = at(node, "kind");
            let kind_is = |k: &str| is(kind, k);
            let mut entry = Obj::new();
            if let Some(x) = at(node, "id") {
                entry.insert("id".into(), x.clone());
            }
            if let Some(i) = item {
                entry.insert("item".into(), Json::String(i.to_string()));
            }
            if let Some(x) = kind {
                entry.insert("kind".into(), x.clone());
            }
            if truthy(at(node, "role")) {
                entry.insert(
                    "role".into(),
                    at(node, "role").cloned().unwrap_or(Json::Null),
                );
            }
            let a11y = at(node, "accessibility");
            if truthy(get(a11y, "label")) {
                let args =
                    self.eval_map(get(a11y, "labelArgs"), &s, &v, &format!("label of {id}"))?;
                entry.insert(
                    "label".into(),
                    t(get(a11y, "label").unwrap_or(&Json::Null), &args),
                );
            } else if truthy(at(node, "text")) && !kind_is("list") && !kind_is("group") {
                let args = self.eval_map(at(node, "args"), &s, &v, &format!("text of {id}"))?;
                entry.insert(
                    "label".into(),
                    t(at(node, "text").unwrap_or(&Json::Null), &args),
                );
            } else if kind_is("text") && at(node, "value").is_some() {
                let value = self.eval(at(node, "value"), &s, &v, &format!("value of {id}"))?;
                let label = match value {
                    Json::String(x) => x,
                    other => sherpa_js::stringify(&other),
                };
                entry.insert("label".into(), Json::String(label));
            }
            if kind_is("action") || kind_is("input") {
                let enabled = match at(node, "enabledWhen") {
                    None => true,
                    Some(w) => {
                        self.eval(Some(w), &s, &v, &format!("enabledWhen of {id}"))?
                            == Json::Bool(true)
                    }
                };
                entry.insert("enabled".into(), Json::Bool(enabled));
            }
            out.push(Json::Object(entry));
            if !truthy(at(node, "children")) {
                continue;
            }
            if kind_is("list") {
                let items = at(node, "items");
                let as_name = text(get(items, "as"));
                let list = self.eval(get(items, "in"), &s, &v, &format!("items of {id}"))?;
                for each in arr(Some(&list)) {
                    let mut inner = context.clone();
                    inner.insert(as_name.clone(), each.clone());
                    let mut ks = s.clone();
                    ks.set(&as_name, "dyn");
                    let mut kv = v.clone();
                    kv.insert(as_name.clone(), each.clone());
                    let key = self.eval(get(items, "key"), &ks, &kv, &format!("key of {id}"))?;
                    let key = match key {
                        Json::String(x) => x,
                        other => sherpa_js::stringify(&other),
                    };
                    let mut is2 = item_scope.clone();
                    is2.set(&as_name, "dyn");
                    self.tree_visit(
                        at(node, "children"),
                        scope,
                        values,
                        &is2,
                        &inner,
                        Some(&key),
                        t,
                        out,
                    )?;
                }
            } else {
                self.tree_visit(
                    at(node, "children"),
                    scope,
                    values,
                    item_scope,
                    context,
                    item,
                    t,
                    out,
                )?;
            }
        }
        Ok(())
    }

    fn record(&mut self, step: usize, action: Json) -> R<Json> {
        let Some(&top) = self.stack.last() else {
            return fail("no screen is open".into());
        };
        let inst = &self.instances[top];
        let stack: Vec<Json> = self
            .stack
            .iter()
            .map(|&n| {
                at(&self.instances[n].screen, "id")
                    .cloned()
                    .unwrap_or(Json::Null)
            })
            .collect();
        let screen = at(&inst.screen, "id").cloned().unwrap_or(Json::Null);
        let state = inst.state.clone();
        let view_state = Json::Object(inst.fields.clone());
        let derived = Json::Object(self.derived(top)?);
        let visible = self.visible_nodes(top)?;
        let calls = std::mem::take(&mut self.calls);
        if let Some(t) = self.view_text.clone() {
            let tree = self.accessibility_tree(top, &t)?;
            self.trees.push((json!(step), screen.clone(), tree));
        }
        Ok(json!({
            "step": step,
            "action": action,
            "stack": stack,
            "screen": screen,
            "state": state,
            "viewState": view_state,
            "derived": derived,
            "visible": visible,
            "calls": calls,
        }))
    }

    /// Runs one scenario: `{id, ok, failure?, records}`, or an error the engine throws through.
    pub fn run(&mut self, scenario: &Json) -> Result<Json, String> {
        let mut records: Vec<Json> = Vec::new();
        let mut at_step: i64 = -1;
        self.stack.clear();
        self.instances.clear();
        self.calls.clear();
        self.dispatches = 0;
        self.trees.clear();
        self.answers = arr(at(scenario, "ports")).iter().cloned().collect();
        let outcome = self.steps(scenario, &mut records, &mut at_step);
        let id = at(scenario, "id").cloned().unwrap_or(Json::Null);
        match outcome {
            Ok(()) => Ok(json!({"id": id, "ok": true, "records": records})),
            Err(Stop::Fail(m)) => Ok(
                json!({"id": id, "ok": false, "failure": {"step": at_step, "message": m}, "records": records}),
            ),
            Err(Stop::Hard(m)) => Err(m),
        }
    }

    fn steps(&mut self, scenario: &Json, records: &mut Vec<Json>, at_step: &mut i64) -> R<()> {
        let start = at(scenario, "start");
        let entry_ref = get(start, "entry");
        let entry = match entry_ref {
            Some(e) => arr(get(at(self.feature(), "navigation"), "entries"))
                .iter()
                .find(|x| at(x, "id") == Some(e))
                .cloned(),
            None => None,
        };
        if entry_ref.is_some() && entry.is_none() {
            return fail(format!("there is no entry {}", text(entry_ref)));
        }
        let screen_id = match &entry {
            Some(e) => at(e, "screen").cloned(),
            None => get(start, "screen").cloned(),
        };
        let params = self.eval_map(get(start, "with"), &Scope::default(), &Obj::new(), "start")?;
        self.open(&text(screen_id.as_ref()), params.clone())?;
        let r = self.record(
            0,
            json!({"kind": "start", "screen": screen_id, "params": params}),
        )?;
        records.push(r);

        let steps = arr(at(scenario, "steps")).to_vec();
        for (n, step) in steps.iter().enumerate() {
            *at_step = n as i64;
            let Some(&top) = self.stack.last() else {
                return fail("no screen is open".into());
            };
            if let Some(send) = at(step, "send") {
                let scope = screen_scope(&self.instances[top].screen, true);
                let values = self.values(top)?;
                let args = self.eval_map(
                    at(step, "with"),
                    &scope,
                    &values,
                    &format!("arguments of {}", text(Some(send))),
                )?;
                self.dispatch(top, &text(Some(send)), args.clone())?;
                let r = self.record(n + 1, json!({"kind": "send", "event": send, "args": args}))?;
                records.push(r);
                continue;
            }
            let expect = at(step, "expect");
            let record = self.record(n + 1, json!({"kind": "expect"}))?;
            let screen = text(at(&record, "screen"));
            if at(&record, "screen") != get(expect, "screen") {
                return fail(format!(
                    "the screen on top is {screen}, expected {}",
                    text(get(expect, "screen"))
                ));
            }
            let state = text(at(&record, "state"));
            if !is(get(expect, "state"), &state) {
                return fail(format!(
                    "the state of {screen} is {state}, expected {}",
                    text(get(expect, "state"))
                ));
            }
            let scope = screen_scope(&self.instances[top].screen, true);
            for expr in arr(get(expect, "where")) {
                let values = self.values(top)?;
                if self.eval(Some(expr), &scope, &values, "expectation")? != Json::Bool(true) {
                    return fail(format!("{} does not hold", text(Some(expr))));
                }
            }
            let visible = arr(at(&record, "visible")).to_vec();
            for node in arr(get(expect, "visible")) {
                if !visible.iter().any(|v| v == node) {
                    return fail(format!("the node {} is not visible", text(Some(node))));
                }
            }
            for node in arr(get(expect, "hidden")) {
                if visible.iter().any(|v| v == node) {
                    return fail(format!("the node {} is visible", text(Some(node))));
                }
            }
            records.push(record);
        }
        *at_step = -1;
        if let Some(first) = self.answers.front() {
            return fail(format!(
                "{} answer(s) of the scenario were never used, the first for {}",
                self.answers.len(),
                text(at(first, "operation"))
            ));
        }
        Ok(())
    }
}

/// A type reference of a provider, as a file that requires it under an alias names it.
pub fn qualify(ws: &Workspace, file: &IrFile, alias: Option<&str>, r: &str) -> String {
    let Some(alias) = alias.filter(|a| !a.is_empty()) else {
        return r.to_string();
    };
    let Some(provider) = ws.provider(file, alias) else {
        return r.to_string();
    };
    fn rewrite(ws: &Workspace, file: &IrFile, provider: &IrFile, alias: &str, t: &str) -> String {
        match parse_type(t) {
            Some(TypeExpr::List(_)) => {
                let units: Vec<u16> = t.encode_utf16().collect();
                let inner = String::from_utf16_lossy(&units[5..units.len() - 1]);
                format!("list<{}>", rewrite(ws, file, provider, alias, &inner))
            }
            Some(TypeExpr::Named { alias: None, name }) => format!("{alias}.{name}"),
            Some(TypeExpr::Named {
                alias: Some(a),
                name,
            }) => {
                let target = ws
                    .requirement(provider, &a)
                    .and_then(|r| at(r, "ir"))
                    .cloned();
                let mine = arr(file.get("requires"))
                    .iter()
                    .find(|r| at(r, "ir") == target.as_ref());
                match mine {
                    Some(m) => format!("{}.{name}", text(at(m, "as"))),
                    None => t.to_string(),
                }
            }
            _ => t.to_string(),
        }
    }
    rewrite(ws, file, &provider, alias, r)
}

/// `runScenarios`.
pub fn run_scenarios(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> Result<Vec<Json>, String> {
    arr(file.get("scenarios"))
        .iter()
        .map(|s| Interpreter::new(ws, file).run(s))
        .collect()
}
