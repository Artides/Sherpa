//! `ir/checks.ts`: layer 1 of G2, everything a program can check of an IR file.

use crate::interp::{qualify, run_scenarios};
use crate::js::*;
use crate::link::{ir_hash, link_file, provided_kind};
use crate::provenance::check_provenance;
use crate::scopes::*;
use crate::version::check_version;
use crate::workspace::{IrFile, Workspace};
use serde_json::Value as Json;
use sherpa_cel::irtype::{TypeExpr, parse_type};
use sherpa_cel::{Cel, CheckResult};
use std::rc::Rc;

type R<T> = Result<T, String>;

const PLATFORM_NAMES: [&str; 26] = [
    "SwiftUI",
    "UIKit",
    "UIView\\w*",
    "NSObject",
    "UserDefaults",
    "CoreData",
    "SwiftData",
    "URLSession",
    "Combine",
    "NavigationStack",
    "Jetpack",
    "Compose",
    "Activity",
    "Fragment",
    "ViewModel",
    "SharedPreferences",
    "DataStore",
    "Room",
    "Retrofit",
    "LiveData",
    "Kotlin",
    "Swift",
    "iOS",
    "Android",
    "Xcode",
    "Gradle",
];

const HOOK_PLATFORM_WORDS: [&str; 19] = [
    "swiftui",
    "uikit",
    "appkit",
    "ios",
    "ipados",
    "macos",
    "watchos",
    "xcode",
    "swift",
    "objc",
    "android",
    "androidx",
    "jetpack",
    "compose",
    "composable",
    "kotlin",
    "gradle",
    "activity",
    "fragment",
];

const DEFAULT_CONTEXT_TOKENS: f64 = 40000.0;

fn element_kind(key: &str) -> Option<&'static str> {
    Some(match key {
        "types" => "type",
        "fields" => "field",
        "stateMachines" | "stateMachine" => "stateMachine",
        "states" => "state",
        "transitions" => "transition",
        "useCases" => "useCase",
        "steps" => "step",
        "screens" => "screen",
        "nodes" | "children" => "node",
        "routes" => "route",
        "entries" => "entry",
        "exits" => "exit",
        "operations" => "operation",
        "wiring" => "wiring",
        _ => return None,
    })
}

/// A declared field or parameter: its ID and its type, either of which may be missing.
#[derive(Clone)]
struct Field {
    id: Option<Json>,
    ty: Option<String>,
}

fn fields_of(list: Option<&Json>) -> Vec<Field> {
    arr(list)
        .iter()
        .map(|f| Field {
            id: at(f, "id").cloned(),
            ty: at(f, "type").map(|t| text(Some(t))),
        })
        .collect()
}

fn fields_scope(fields: &[Field]) -> Scope {
    let mut s = Scope::default();
    for f in fields {
        s.set(&text(f.id.as_ref()), f.ty.as_deref().unwrap_or("undefined"));
    }
    s
}

struct Check {
    ws: Rc<Workspace>,
    file: Rc<IrFile>,
    out: Vec<Diagnostic>,
    cel: Cel,
    used: Vec<(String, Vec<String>)>,
}

impl Check {
    fn new(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> Check {
        Check {
            ws: ws.clone(),
            file: file.clone(),
            out: Vec::new(),
            cel: Cel::new(ws.resolver(file)),
            used: Vec::new(),
        }
    }

    fn data(&self) -> Json {
        self.file.data().clone()
    }

    fn add(&mut self, path: &[Part], rule: &str, message: String) {
        self.out.push(self.file.source.finding(path, rule, message));
    }

    fn add_as(&mut self, path: &[Part], rule: &str, message: String, severity: &'static str) {
        self.out
            .push(self.file.source.finding_as(path, rule, message, severity));
    }

    fn use_(&mut self, alias: Option<&str>, name: &str) {
        let Some(alias) = alias.filter(|a| !a.is_empty()) else {
            return;
        };
        match self.used.iter_mut().find(|(a, _)| a == alias) {
            Some((_, set)) => {
                if !set.iter().any(|n| n == name) {
                    set.push(name.to_string());
                }
            }
            None => self.used.push((alias.to_string(), vec![name.to_string()])),
        }
    }

    fn type_(&mut self, path: &[Part], r: Option<&Json>) {
        let Some(Json::String(r)) = r else { return };
        let Some(parsed) = parse_type(r) else {
            return self.add(path, "type/syntax", format!("{r} is not a type"));
        };
        let mut stack = vec![parsed];
        let mut named = Vec::new();
        while let Some(t) = stack.pop() {
            match t {
                TypeExpr::List(item) => stack.push(*item),
                TypeExpr::Map(key, value) => {
                    stack.push(*value);
                    stack.push(*key);
                }
                TypeExpr::Named { alias, name } => named.push((alias, name)),
                _ => {}
            }
        }
        for (alias, name) in named {
            self.use_(alias.as_deref(), &name);
            if self
                .ws
                .type_def(&self.file, alias.as_deref(), &name)
                .is_none()
            {
                self.add(path, "type/unknown", format!("there is no type {r}"));
            }
        }
    }

    fn expr(&mut self, path: &[Part], expr: Option<&Json>, scope: &Scope, expected: Option<&str>) {
        let Some(Json::String(e)) = expr else { return };
        let problem = match expected {
            Some(t) => self.cel.expects(e, &scope.0, t),
            None => match self.cel.check(e, &scope.0) {
                CheckResult::Ok(_) => None,
                CheckResult::Err(m) => Some(m),
            },
        };
        if let Some(p) = problem {
            self.add(path, "cel/type", format!("{e}: {p}"));
        }
    }

    fn args(
        &mut self,
        path: &[Part],
        map: Option<&Json>,
        scope: &Scope,
        declared: &[Field],
        what: &str,
    ) {
        let given = map.filter(|m| !m.is_null());
        for field in declared {
            let id = text(field.id.as_ref());
            if !has(given, &id) {
                self.add(path, "args/missing", format!("{what} lacks {id}"));
            } else {
                self.expr(
                    &with(path, &[k(&id)]),
                    get(given, &id),
                    scope,
                    field.ty.as_deref(),
                );
            }
        }
        for (name, _) in entries(given) {
            if !declared.iter().any(|f| is(f.id.as_ref(), name)) {
                self.add(
                    &with(path, &[k(name)]),
                    "args/unknown",
                    format!("{what} has no {name}"),
                );
            }
        }
    }

    fn fields(&mut self, path: &[Part], fields: Option<&Json>) {
        for (n, f) in arr(fields).iter().enumerate() {
            self.type_(&with(path, &[i(n), k("type")]), at(f, "type"));
        }
    }

    fn constraints(&mut self, path: &[Part], list: Option<&Json>, scope: &Scope) {
        for (n, c) in arr(list).iter().enumerate() {
            self.expr(
                &with(path, &[i(n), k("expr")]),
                at(c, "expr"),
                scope,
                Some("bool"),
            );
        }
    }
}

fn sorted_join(mut list: Vec<Option<String>>) -> String {
    list.sort_by(|a, b| match (a, b) {
        (Some(x), Some(y)) => sherpa_js::compare_utf16(x, y),
        (None, None) => std::cmp::Ordering::Equal,
        (None, _) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Less,
    });
    list.into_iter()
        .map(|x| x.unwrap_or_default())
        .collect::<Vec<_>>()
        .join(",")
}

// ---------------------------------------------------------------------------------------------
// State machines

fn check_machine(c: &mut Check, machine: &Json, path: &[Part], pure: bool) {
    let m = Some(machine);
    let states = ids(at(machine, "states"));
    let events = ids(at(machine, "events"));
    let has_state = |s: Option<&Json>| {
        states
            .iter()
            .any(|x| x.as_deref() == s.and_then(Json::as_str) && s.is_some_and(Json::is_string))
    };
    let has_event = |e: Option<&Json>| {
        events
            .iter()
            .any(|x| x.as_deref() == e.and_then(Json::as_str) && e.is_some_and(Json::is_string))
    };
    let transitions = arr(at(machine, "transitions")).to_vec();
    let terminal: Vec<String> = arr(at(machine, "states"))
        .iter()
        .filter(|s| at(s, "terminal") == Some(&Json::Bool(true)))
        .map(|s| text(at(s, "id")))
        .collect();
    let initial = at(machine, "initial");
    if !has_state(initial) {
        c.add(
            &with(path, &[k("initial")]),
            "machine/unknown-state",
            format!("the initial state {} is not a state", text(initial)),
        );
    }
    for (n, t) in transitions.iter().enumerate() {
        let here = with(path, &[k("transitions"), i(n)]);
        let tid = text(at(t, "id"));
        let froms: Vec<Option<Json>> = match at(t, "from") {
            Some(Json::Array(a)) => a.iter().map(|x| Some(x.clone())).collect(),
            other => vec![other.cloned()],
        };
        for from in &froms {
            if !has_state(from.as_ref()) {
                c.add(
                    &with(&here, &[k("from")]),
                    "machine/unknown-state",
                    format!("{tid} leaves {}, which is not a state", text(from.as_ref())),
                );
            }
            if from
                .as_ref()
                .and_then(Json::as_str)
                .is_some_and(|f| terminal.iter().any(|x| x == f))
            {
                c.add(
                    &with(&here, &[k("from")]),
                    "machine/terminal",
                    format!("{tid} leaves the terminal state {}", text(from.as_ref())),
                );
            }
        }
        if !has_state(at(t, "to")) {
            c.add(
                &with(&here, &[k("to")]),
                "machine/unknown-state",
                format!("{tid} goes to {}, which is not a state", text(at(t, "to"))),
            );
        }
        if !has_event(at(t, "event")) {
            c.add(
                &with(&here, &[k("event")]),
                "machine/unknown-event",
                format!(
                    "{tid} is for {}, which is not an event",
                    text(at(t, "event"))
                ),
            );
        }
        if pure && (truthy(at(t, "assign")) || truthy(at(t, "effects"))) {
            c.add(
                &here,
                "machine/pure",
                format!("{tid} assigns or has effects; only the machine of a screen may"),
            );
        }
    }
    for (n, s) in arr(at(machine, "states")).iter().enumerate() {
        if pure && truthy(at(s, "entry")) {
            c.add(
                &with(path, &[k("states"), i(n), k("entry")]),
                "machine/pure",
                format!(
                    "{} has entry effects; only the machine of a screen may",
                    text(at(s, "id"))
                ),
            );
        }
    }
    for (n, ig) in arr(at(machine, "ignored")).iter().enumerate() {
        for (j, s) in arr(at(ig, "states")).iter().enumerate() {
            if !has_state(Some(s)) {
                c.add(
                    &with(path, &[k("ignored"), i(n), k("states"), i(j)]),
                    "machine/unknown-state",
                    format!("{} is not a state", text(Some(s))),
                );
            }
        }
        for (j, e) in arr(at(ig, "events")).iter().enumerate() {
            if !has_event(Some(e)) {
                c.add(
                    &with(path, &[k("ignored"), i(n), k("events"), i(j)]),
                    "machine/unknown-event",
                    format!("{} is not an event", text(Some(e))),
                );
            }
        }
    }

    let name = match at(machine, "id") {
        None | Some(Json::Null) => "the machine".to_string(),
        other => text(other),
    };
    for state in &states {
        let st = state.clone().unwrap_or_else(|| "undefined".into());
        if state.as_ref().is_some_and(|s| terminal.contains(s)) {
            continue;
        }
        for event in &events {
            let ev = event.clone().unwrap_or_else(|| "undefined".into());
            let group: Vec<usize> = transitions
                .iter()
                .enumerate()
                .filter(|(_, t)| match (event, state) {
                    (Some(e), Some(s)) => is(at(t, "event"), e) && leaves(t, s),
                    _ => false,
                })
                .map(|(n, _)| n)
                .collect();
            let ignored = match (state, event) {
                (Some(s), Some(e)) => is_ignored(m, s, e),
                _ => false,
            };
            if group.is_empty() && !ignored {
                c.add(
                    path,
                    "machine/total",
                    format!("{name} neither handles nor ignores {ev} in the state {st}"),
                );
            } else if !group.is_empty() && ignored {
                c.add(
                    path,
                    "machine/total",
                    format!("{name} both handles and ignores {ev} in the state {st}"),
                );
            }
            for (gi, &n) in group.iter().enumerate() {
                let t = &transitions[n];
                let last = gi == group.len() - 1;
                let here = with(path, &[k("transitions"), i(n)]);
                let tid = text(at(t, "id"));
                if last && at(t, "guard").is_some() {
                    c.add(
                        &here,
                        "machine/guard-group",
                        format!("{tid} is the last transition for {ev} in {st} and has a guard: when it does not hold nothing is defined"),
                    );
                }
                if !last && at(t, "guard").is_none() {
                    c.add(
                        &here,
                        "machine/guard-group",
                        format!("{tid} has no guard, so the transitions after it for {ev} in {st} never apply"),
                    );
                }
            }
        }
    }

    let mut reached: Vec<Json> = vec![initial.cloned().unwrap_or(Json::Null)];
    let mut grew = true;
    while grew {
        grew = false;
        for t in &transitions {
            let froms: Vec<Json> = match at(t, "from") {
                Some(Json::Array(a)) => a.clone(),
                other => vec![other.cloned().unwrap_or(Json::Null)],
            };
            let to = at(t, "to").cloned().unwrap_or(Json::Null);
            if froms.iter().any(|f| reached.contains(f)) && !reached.contains(&to) {
                reached.push(to);
                grew = true;
            }
        }
    }
    for (n, s) in arr(at(machine, "states")).iter().enumerate() {
        let id = at(s, "id").cloned().unwrap_or(Json::Null);
        if !reached.contains(&id) {
            c.add(
                &with(path, &[k("states"), i(n)]),
                "machine/unreachable",
                format!("no transition leads to the state {}", text(at(s, "id"))),
            );
        }
    }
    for (n, e) in arr(at(machine, "events")).iter().enumerate() {
        let id = at(e, "id");
        if !transitions
            .iter()
            .any(|t| at(t, "event") == id || (at(t, "event").is_none() && id.is_none()))
        {
            c.add(
                &with(path, &[k("events"), i(n)]),
                "machine/unused-event",
                format!("no transition is for the event {}", text(id)),
            );
        }
    }
    for (n, e) in arr(at(machine, "events")).iter().enumerate() {
        c.fields(
            &with(path, &[k("events"), i(n), k("params")]),
            at(e, "params"),
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Kinds

fn check_types(c: &mut Check) {
    let d = c.data();
    for (n, ty) in arr(at(&d, "types")).iter().enumerate() {
        let here = [k("types"), i(n)];
        c.fields(&with(&here, &[k("fields")]), at(ty, "fields"));
        if is(at(ty, "kind"), "entity") {
            let identity = at(ty, "identity");
            let found = ids(at(ty, "fields")).iter().any(|x| {
                x.as_deref() == identity.and_then(Json::as_str)
                    && identity.is_some_and(Json::is_string)
            });
            if !found {
                c.add(
                    &with(&here, &[k("identity")]),
                    "ref/unresolved",
                    format!(
                        "the identity {} is not a field of {}",
                        text(identity),
                        text(at(ty, "id"))
                    ),
                );
            }
        }
        let tid = text(at(ty, "id"));
        c.constraints(
            &with(&here, &[k("invariants")]),
            at(ty, "invariants"),
            &Scope::of(&[(&subject_name(&tid), &tid)]),
        );
    }
    for (n, e) in arr(at(&d, "errors")).iter().enumerate() {
        c.fields(&[k("errors"), i(n), k("fields")], at(e, "fields"));
    }
}

fn check_domain(c: &mut Check) {
    check_types(c);
    let d = c.data();
    for (n, e) in arr(at(&d, "events")).iter().enumerate() {
        c.fields(&[k("events"), i(n), k("fields")], at(e, "fields"));
    }
    for (n, machine) in arr(at(&d, "stateMachines")).iter().enumerate() {
        let here = [k("stateMachines"), i(n)];
        let subject = at(machine, "subject");
        let st = get(subject, "type");
        let sf = get(subject, "field");
        let ty = arr(at(&d, "types"))
            .iter()
            .find(|t| at(t, "id") == st && st.is_some());
        let field = arr(ty.and_then(|t| at(t, "fields")))
            .iter()
            .find(|f| at(f, "id") == sf && sf.is_some());
        let ft = field.and_then(|f| at(f, "type"));
        let values = arr(at(&d, "types"))
            .iter()
            .find(|t| ft.is_some() && at(t, "id") == ft && is(at(t, "kind"), "enum"));
        if ty.is_none() || field.is_none() {
            c.add(
                &with(&here, &[k("subject")]),
                "ref/unresolved",
                format!("{}.{} does not exist", text(st), text(sf)),
            );
        } else if values.is_none() {
            c.add(
                &with(&here, &[k("subject")]),
                "machine/subject",
                format!("{}.{} is not of an enum type", text(st), text(sf)),
            );
        } else if sorted_join(ids(values.and_then(|v| at(v, "values"))))
            != sorted_join(ids(at(machine, "states")))
        {
            c.add(
                &with(&here, &[k("states")]),
                "machine/subject",
                format!(
                    "the states of {} are not the values of {}",
                    text(at(machine, "id")),
                    text(values.and_then(|v| at(v, "id")))
                ),
            );
        }
        check_machine(c, machine, &here, true);
        let st = text(st);
        let scope = Scope::of(&[(&subject_name(&st), &st)]);
        for (j, t) in arr(at(machine, "transitions")).iter().enumerate() {
            c.expr(
                &with(&here, &[k("transitions"), i(j), k("guard")]),
                at(t, "guard"),
                &scope,
                Some("bool"),
            );
        }
    }
}

fn sensitive_risk(ws: &Workspace) -> Vec<String> {
    let mut out: Vec<String> = vec![
        "personal-data".into(),
        "concurrency".into(),
        "security".into(),
    ];
    let project = get(get(ws.config.as_ref(), "risk"), "high");
    for r in arr(project) {
        let r = text(Some(r));
        if r != "native-port" && r != "l4-port" && !out.contains(&r) {
            out.push(r);
        }
    }
    out
}

fn check_port(c: &mut Check) -> R<()> {
    check_types(c);
    let d = c.data();
    let errors = ids(at(&d, "errors"));
    let in_errors = |e: &Json| {
        e.as_str()
            .is_some_and(|s| errors.iter().any(|x| x.as_deref() == Some(s)))
    };
    for (n, op) in arr(at(&d, "operations")).iter().enumerate() {
        let here = [k("operations"), i(n)];
        c.fields(&with(&here, &[k("input")]), at(op, "input"));
        c.type_(&with(&here, &[k("output")]), at(op, "output"));
        for (j, e) in arr(at(op, "errors")).iter().enumerate() {
            if !in_errors(e) {
                c.add(
                    &with(&here, &[k("errors"), i(j)]),
                    "ref/unresolved",
                    format!("{} is not an error of the port", text(Some(e))),
                );
            }
        }
        let on_timeout = get(at(op, "timing"), "onTimeout");
        if let Some(t) = on_timeout
            && !arr(at(op, "errors")).contains(t)
        {
            c.add(
                &with(&here, &[k("timing"), k("onTimeout")]),
                "ref/unresolved",
                format!(
                    "{} is not an error of {}",
                    text(Some(t)),
                    text(at(op, "id"))
                ),
            );
        }
        let scope = field_scope(at(op, "input"));
        c.constraints(
            &with(&here, &[k("preconditions")]),
            at(op, "preconditions"),
            &scope,
        );
        let mut post = scope.clone();
        post.set("result", &text(at(op, "output")));
        c.constraints(
            &with(&here, &[k("postconditions")]),
            at(op, "postconditions"),
            &post,
        );
    }
    for (n, e) in arr(at(&d, "events")).iter().enumerate() {
        c.fields(&[k("events"), i(n), k("fields")], at(e, "fields"));
    }

    let machine = at(&d, "stateMachine").cloned().unwrap_or(Json::Null);
    check_machine(c, &machine, &[k("stateMachine")], true);
    let mut callable = ids(at(&d, "operations"));
    callable.extend(ids(at(&d, "events")));
    let machine_events = ids(at(&machine, "events"));
    for (n, e) in machine_events.iter().enumerate() {
        if !callable.contains(e) {
            c.add(
                &[k("stateMachine"), k("events"), i(n)],
                "port/machine-events",
                format!(
                    "{} is neither an operation nor an event of the port",
                    e.clone().unwrap_or_else(|| "undefined".into())
                ),
            );
        }
    }
    for id in &callable {
        if !machine_events.contains(id) {
            c.add(
                &[k("stateMachine"), k("events")],
                "port/machine-events",
                format!(
                    "the state machine does not say when {} may happen",
                    id.clone().unwrap_or_else(|| "undefined".into())
                ),
            );
        }
    }

    let optional = at(&d, "optional") == Some(&Json::Bool(true));
    for target in c.ws.targets() {
        if !optional && !truthy(get(at(&d, "implementations"), &target)) {
            c.add(
                &[k("implementations")],
                "port/implementation",
                format!("the port has no implementation for the target {target}"),
            );
        }
    }
    if !arr(at(&d, "ladder"))
        .iter()
        .any(|l| is(at(l, "rung"), "L4"))
    {
        c.add(
            &[k("ladder")],
            "ladder/justification",
            "a port sits on L4 and its ladder entry must say why each higher rung failed".into(),
        );
    }
    if optional {
        for (n, op) in arr(at(&d, "operations")).iter().enumerate() {
            let fails = get(at(op, "default"), "fails");
            if let Some(f) = fails
                && !arr(at(op, "errors")).contains(f)
            {
                c.add(
                    &[k("operations"), i(n), k("default"), k("fails")],
                    "port/optional-default",
                    format!(
                        "the default of {} fails with {}, which the operation does not declare",
                        text(at(op, "id")),
                        text(Some(f))
                    ),
                );
            }
        }
        if !has_errors(&c.out) {
            for (operation, message) in crate::samples::default_problems(&c.ws, &c.file)? {
                let found = arr(d.get("operations")).iter().position(|o| {
                    is(at(o, "id"), &operation) && at(o, "id").is_some_and(Json::is_string)
                });
                let path = match found {
                    Some(n) => vec![k("operations"), i(n)],
                    None => vec![k("optional")],
                };
                c.add(&path, "port/optional-default", message);
            }
        }
    }
    let reasons: Vec<String> = arr(get(at(&d, "risk"), "reasons"))
        .iter()
        .map(|r| text(Some(r)))
        .collect();
    let sensitive_list = sensitive_risk(&c.ws);
    let sensitive: Vec<String> = reasons
        .into_iter()
        .filter(|r| sensitive_list.contains(r))
        .collect();
    if truthy(get(at(&d, "approval"), "request"))
        && !is(get(at(&d, "risk"), "level"), "high")
        && (!optional || !sensitive.is_empty())
    {
        let message = if optional {
            format!(
                "an optional port classified {} is high risk",
                sensitive.join(", ")
            )
        } else {
            "a port is high risk".into()
        };
        c.add(&[k("risk")], "risk/port", message);
    }
    Ok(())
}

/// Fields of a provider with their types named as this file names them.
fn qualify_fields(c: &Check, alias: Option<&str>, fields: Option<&Json>) -> Vec<Field> {
    fields_of(fields)
        .into_iter()
        .map(|f| Field {
            ty: Some(qualify(
                &c.ws,
                &c.file,
                alias,
                f.ty.as_deref().unwrap_or("undefined"),
            )),
            id: f.id,
        })
        .collect()
}

fn check_composition(c: &mut Check) {
    let d = c.data();
    let alias_kind = |c: &Check, alias: Option<&Json>| {
        alias
            .and_then(Json::as_str)
            .and_then(|a| c.ws.provider(&c.file, a))
            .map(|p| p.kind.clone())
    };
    let features = arr(at(&d, "features")).to_vec();
    for (n, f) in features.iter().enumerate() {
        if alias_kind(c, at(f, "feature")).as_deref() != Some("feature") {
            c.add(
                &[k("features"), i(n), k("feature")],
                "ref/unresolved",
                format!(
                    "{} is not the alias of a required feature",
                    text(at(f, "feature"))
                ),
            );
        }
    }
    let feature_aliases: Vec<String> = features.iter().map(|f| text(at(f, "feature"))).collect();

    let endpoint = |c: &mut Check, path: &[Part], r: &str, kind: &str| -> Option<Json> {
        let (alias, name) = split_ref(r);
        let provider = alias.as_deref().and_then(|a| c.ws.provider(&c.file, a));
        c.use_(alias.as_deref(), &name);
        let list = arr(get(
            provider.as_ref().and_then(|p| p.get("navigation")),
            if kind == "entry" { "entries" } else { "exits" },
        ));
        let found = list.iter().find(|e| is(at(e, "id"), &name)).cloned();
        let ok = found.is_some()
            && alias
                .as_ref()
                .is_some_and(|a| !a.is_empty() && feature_aliases.contains(a));
        if !ok {
            c.add(
                path,
                "ref/unresolved",
                format!("{r} is not an {kind} of a feature of this app"),
            );
        }
        found
    };

    let entry = at(&d, "entry").cloned().unwrap_or(Json::Null);
    let to = text(at(&entry, "to"));
    if let Some(target) = endpoint(c, &[k("entry"), k("to")], &to, "entry") {
        let declared = qualify_fields(c, split_ref(&to).0.as_deref(), at(&target, "params"));
        c.args(
            &[k("entry"), k("with")],
            at(&entry, "with"),
            &Scope::default(),
            &declared,
            &format!("the entry {to}"),
        );
    }
    for (n, link) in arr(at(&d, "navigation")).iter().enumerate() {
        let from_ref = text(at(link, "from"));
        let to_ref = text(at(link, "to"));
        let from = endpoint(c, &[k("navigation"), i(n), k("from")], &from_ref, "exit");
        let to = endpoint(c, &[k("navigation"), i(n), k("to")], &to_ref, "entry");
        if let (Some(from), Some(to)) = (from, to) {
            let scope = fields_scope(&qualify_fields(
                c,
                split_ref(&from_ref).0.as_deref(),
                at(&from, "params"),
            ));
            let declared = qualify_fields(c, split_ref(&to_ref).0.as_deref(), at(&to, "params"));
            c.args(
                &[k("navigation"), i(n), k("with")],
                at(link, "with"),
                &scope,
                &declared,
                &format!("the entry {to_ref}"),
            );
        }
    }

    let wiring = arr(at(&d, "wiring")).to_vec();
    for (n, wire) in wiring.iter().enumerate() {
        if alias_kind(c, at(wire, "port")).as_deref() != Some("port") {
            c.add(
                &[k("wiring"), i(n), k("port")],
                "ref/unresolved",
                format!(
                    "{} is not the alias of a required port",
                    text(at(wire, "port"))
                ),
            );
        }
        for (j, consumer) in arr(at(wire, "consumers")).iter().enumerate() {
            if !consumer
                .as_str()
                .is_some_and(|s| feature_aliases.iter().any(|a| a == s))
            {
                c.add(
                    &[k("wiring"), i(n), k("consumers"), i(j)],
                    "ref/unresolved",
                    format!("{} is not a feature of this app", text(Some(consumer))),
                );
            }
        }
    }
    for alias in &feature_aliases {
        let Some(feature) = c.ws.provider(&c.file, alias) else {
            continue;
        };
        for requirement in arr(feature.get("requires")) {
            let ir = at(requirement, "ir");
            if ir
                .and_then(Json::as_str)
                .and_then(|id| c.ws.file(id))
                .map(|f| f.kind.clone())
                .as_deref()
                != Some("port")
            {
                continue;
            }
            let wired = wiring.iter().any(|w| {
                let port = text(at(w, "port"));
                c.ws.requirement(&c.file, &port).and_then(|r| at(r, "ir")) == ir
                    && arr(at(w, "consumers")).iter().any(|x| is(Some(x), alias))
            });
            if !wired {
                c.add(
                    &[k("wiring")],
                    "composition/unwired",
                    format!(
                        "the feature {alias} requires the port {} and nothing wires it",
                        text(ir)
                    ),
                );
            }
        }
    }
    let targets = c.ws.targets();
    for (n, t) in arr(get(at(&d, "app"), "targets")).iter().enumerate() {
        if c.ws.config.is_some() && !t.as_str().is_some_and(|s| targets.iter().any(|x| x == s)) {
            c.add(
                &[k("app"), k("targets"), i(n)],
                "ref/unresolved",
                format!("{} is not a target of the configuration", text(Some(t))),
            );
        }
    }
}

fn check_feature(c: &mut Check) -> R<()> {
    let d = c.data();
    let errors = ids(at(&d, "errors"));
    let use_cases = arr(at(&d, "useCases")).to_vec();
    let screens = arr(at(&d, "screens")).to_vec();
    let nav = at(&d, "navigation");
    let routes = arr(get(nav, "routes")).to_vec();
    let keys = arr(get(at(&d, "strings"), "keys")).to_vec();

    let text_ref = |c: &mut Check,
                    path: &[Part],
                    key: Option<&Json>,
                    args: Option<&Json>,
                    scope: Option<&Scope>| {
        let Some(key) = key else { return };
        let Some(found) = keys.iter().find(|x| at(x, "id") == Some(key)) else {
            return c.add(
                path,
                "ref/unresolved",
                format!("there is no text {}", text(Some(key))),
            );
        };
        if let Some(scope) = scope {
            let last = path.last();
            let name = if matches!(last, Some(Part::Key(s)) if s == "label") {
                "labelArgs"
            } else {
                "args"
            };
            let declared: Vec<Field> = arr(at(found, "args"))
                .iter()
                .map(|id| Field {
                    id: Some(id.clone()),
                    ty: Some("string".into()),
                })
                .collect();
            let p = with(&path[..path.len() - 1], &[k(name)]);
            c.args(
                &p,
                args,
                scope,
                &declared,
                &format!("the text {}", text(at(found, "id"))),
            );
        }
    };

    // Use cases
    for (n, use_case) in use_cases.iter().enumerate() {
        let here = [k("useCases"), i(n)];
        let uid = text(at(use_case, "id"));
        c.fields(&with(&here, &[k("input")]), at(use_case, "input"));
        c.type_(&with(&here, &[k("output")]), at(use_case, "output"));
        let declared = arr(at(use_case, "errors")).to_vec();
        for (j, e) in declared.iter().enumerate() {
            if !e
                .as_str()
                .is_some_and(|s| errors.iter().any(|x| x.as_deref() == Some(s)))
            {
                c.add(
                    &with(&here, &[k("errors"), i(j)]),
                    "ref/unresolved",
                    format!("{} is not an error of the feature", text(Some(e))),
                );
            }
        }
        let input_scope = field_scope(at(use_case, "input"));
        c.constraints(
            &with(&here, &[k("preconditions")]),
            at(use_case, "preconditions"),
            &input_scope,
        );
        let mut post = input_scope.clone();
        post.set("result", &text(at(use_case, "output")));
        c.constraints(
            &with(&here, &[k("postconditions")]),
            at(use_case, "postconditions"),
            &post,
        );

        let mut scope = input_scope.clone();
        let mut raised: Vec<Json> = Vec::new();
        let ends = |c: &mut Check, raised: &mut Vec<Json>, path: &[Part], error: Option<&Json>| {
            let e = error.cloned().unwrap_or(Json::Null);
            if !raised.contains(&e) {
                raised.push(e.clone());
            }
            if error.is_none() || !declared.contains(&e) {
                c.add(
                    path,
                    "ref/unresolved",
                    format!("{} is not an error of {uid}", text(error)),
                );
            }
        };
        let steps = arr(at(use_case, "steps")).to_vec();
        for (j, step) in steps.iter().enumerate() {
            let sp = with(&here, &[k("steps"), i(j)]);
            if truthy(at(step, "check")) {
                let check = at(step, "check");
                if get(check, "expr").is_some() {
                    c.expr(
                        &with(&sp, &[k("check"), k("expr")]),
                        get(check, "expr"),
                        &scope,
                        Some("bool"),
                    );
                } else {
                    c.type_(&with(&sp, &[k("check"), k("type")]), get(check, "type"));
                    let ty = get(check, "type").map(|t| text(Some(t)));
                    c.expr(
                        &with(&sp, &[k("check"), k("value")]),
                        get(check, "value"),
                        &scope,
                        ty.as_deref().filter(|t| !t.is_empty()),
                    );
                }
                ends(
                    c,
                    &mut raised,
                    &with(&sp, &[k("check"), k("else")]),
                    get(check, "else"),
                );
            } else if truthy(at(step, "let")) {
                let b = at(step, "let");
                c.type_(&with(&sp, &[k("let"), k("type")]), get(b, "type"));
                let ty = get(b, "type").map(|t| text(Some(t)));
                c.expr(
                    &with(&sp, &[k("let"), k("value")]),
                    get(b, "value"),
                    &scope,
                    ty.as_deref().filter(|t| !t.is_empty()),
                );
                scope.set(&text(get(b, "name")), &text(get(b, "type")));
            } else if truthy(at(step, "call")) {
                let call = at(step, "call");
                let op_ref = text(get(call, "operation"));
                let (alias, name) = split_ref(&op_ref);
                let port = alias.as_deref().and_then(|a| c.ws.provider(&c.file, a));
                let operation = port.as_ref().filter(|p| p.kind == "port").and_then(|p| {
                    arr(p.get("operations"))
                        .iter()
                        .find(|o| is(at(o, "id"), &name))
                        .cloned()
                });
                c.use_(alias.as_deref(), &name);
                match operation {
                    None => c.add(
                        &with(&sp, &[k("call"), k("operation")]),
                        "ref/unresolved",
                        format!("there is no operation {op_ref}"),
                    ),
                    Some(operation) => {
                        let declared_in =
                            qualify_fields(c, alias.as_deref(), at(&operation, "input"));
                        c.args(
                            &with(&sp, &[k("call"), k("with")]),
                            get(call, "with"),
                            &scope,
                            &declared_in,
                            &format!("the operation {op_ref}"),
                        );
                        let mapping = get(call, "errors").filter(|v| !v.is_null());
                        for pe in arr(at(&operation, "errors")) {
                            let pe = text(Some(pe));
                            c.use_(alias.as_deref(), &pe);
                            if !has(mapping, &pe) {
                                c.add(
                                    &with(&sp, &[k("call"), k("errors")]),
                                    "usecase/unmapped-error",
                                    format!("the error {pe} of {op_ref} is not mapped to an error of the feature"),
                                );
                            }
                        }
                        for (pe, fe) in entries(mapping) {
                            if !arr(at(&operation, "errors"))
                                .iter()
                                .any(|x| is(Some(x), pe))
                            {
                                c.add(
                                    &with(&sp, &[k("call"), k("errors"), k(pe)]),
                                    "ref/unresolved",
                                    format!("{op_ref} has no error {pe}"),
                                );
                            }
                            ends(
                                c,
                                &mut raised,
                                &with(&sp, &[k("call"), k("errors"), k(pe)]),
                                Some(fe),
                            );
                        }
                        if truthy(get(call, "as")) {
                            let out = qualify(
                                &c.ws,
                                &c.file,
                                alias.as_deref(),
                                &text(at(&operation, "output")),
                            );
                            scope.set(&text(get(call, "as")), &out);
                        }
                    }
                }
            } else if truthy(at(step, "apply")) {
                let apply = at(step, "apply");
                let mref = text(get(apply, "machine"));
                let (alias, name) = split_ref(&mref);
                let owner = match &alias {
                    Some(a) => c.ws.provider(&c.file, a),
                    None => Some(c.file.clone()),
                };
                let machine = owner.as_ref().and_then(|o| {
                    arr(o.get("stateMachines"))
                        .iter()
                        .find(|m| is(at(m, "id"), &name))
                        .cloned()
                });
                c.use_(alias.as_deref(), &name);
                match machine {
                    None => c.add(
                        &with(&sp, &[k("apply"), k("machine")]),
                        "ref/unresolved",
                        format!("there is no state machine {mref}"),
                    ),
                    Some(machine) => {
                        let ev = text(get(apply, "event"));
                        if event_of(Some(&machine), &ev).is_none() || get(apply, "event").is_none()
                        {
                            c.add(
                                &with(&sp, &[k("apply"), k("event")]),
                                "ref/unresolved",
                                format!("{mref} has no event {ev}"),
                            );
                        }
                        let subject = qualify(
                            &c.ws,
                            &c.file,
                            alias.as_deref(),
                            &text(get(at(&machine, "subject"), "type")),
                        );
                        c.type_(
                            &with(&sp, &[k("apply"), k("machine")]),
                            Some(&Json::String(subject.clone())),
                        );
                        c.expr(
                            &with(&sp, &[k("apply"), k("to")]),
                            get(apply, "to"),
                            &scope,
                            Some(&subject),
                        );
                        scope.set(&text(get(apply, "as")), &subject);
                    }
                }
                ends(
                    c,
                    &mut raised,
                    &with(&sp, &[k("apply"), k("else")]),
                    get(apply, "else"),
                );
            } else if at(step, "return").is_some() {
                let out = at(use_case, "output").map(|t| text(Some(t)));
                c.expr(
                    &with(&sp, &[k("return")]),
                    at(step, "return"),
                    &scope,
                    out.as_deref().filter(|t| !t.is_empty()),
                );
                if j != steps.len() - 1 {
                    c.add(
                        &sp,
                        "usecase/return",
                        format!("the steps after {} never run", text(at(step, "id"))),
                    );
                }
            }
        }
        if steps.last().and_then(|s| at(s, "return")).is_none() {
            c.add(
                &with(&here, &[k("steps")]),
                "usecase/return",
                format!("{uid} does not end with a return"),
            );
        }
        for (j, e) in declared.iter().enumerate() {
            if !raised.contains(e) {
                c.add(
                    &with(&here, &[k("errors"), i(j)]),
                    "usecase/unused-error",
                    format!("{uid} declares {} and no step ends with it", text(Some(e))),
                );
            }
        }
    }

    // Errors
    for (n, error) in arr(at(&d, "errors")).iter().enumerate() {
        c.fields(&[k("errors"), i(n), k("fields")], at(error, "fields"));
        text_ref(
            c,
            &[k("errors"), i(n), k("outcome"), k("message")],
            get(at(error, "outcome"), "message"),
            None,
            None,
        );
        if !use_cases.iter().any(|u| {
            arr(at(u, "errors"))
                .iter()
                .any(|e| Some(e) == at(error, "id"))
        }) {
            c.add(
                &[k("errors"), i(n)],
                "error/unused",
                format!("no use case ends with {}", text(at(error, "id"))),
            );
        }
    }

    // Screens
    for (n, screen) in screens.iter().enumerate() {
        let here = [k("screens"), i(n)];
        let sid = text(at(screen, "id"));
        let machine = at(screen, "viewState").cloned().unwrap_or(Json::Null);
        c.fields(&with(&here, &[k("params")]), at(screen, "params"));
        let mut names: Vec<Option<String>> = vec![Some("state".into())];
        names.extend(ids(at(screen, "params")));
        names.extend(ids(at(&machine, "fields")));
        names.extend(ids(at(&machine, "derived")));
        for (j, name) in names.iter().enumerate() {
            if names.iter().position(|x| x == name) != Some(j) {
                c.add(
                    &with(&here, &[k("viewState")]),
                    "ids/shadow",
                    format!(
                        "{} names two things an expression of {sid} can read",
                        name.clone().unwrap_or_else(|| "undefined".into())
                    ),
                );
            }
        }
        let param_scope = field_scope(at(screen, "params"));
        for (j, field) in arr(at(&machine, "fields")).iter().enumerate() {
            c.type_(
                &with(&here, &[k("viewState"), k("fields"), i(j), k("type")]),
                at(field, "type"),
            );
            let ty = at(field, "type").map(|t| text(Some(t)));
            c.expr(
                &with(&here, &[k("viewState"), k("fields"), i(j), k("initial")]),
                at(field, "initial"),
                &param_scope,
                ty.as_deref().filter(|t| !t.is_empty()),
            );
        }
        for (j, field) in arr(at(&machine, "derived")).iter().enumerate() {
            c.type_(
                &with(&here, &[k("viewState"), k("derived"), i(j), k("type")]),
                at(field, "type"),
            );
            let ty = at(field, "type").map(|t| text(Some(t)));
            c.expr(
                &with(&here, &[k("viewState"), k("derived"), i(j), k("expr")]),
                at(field, "expr"),
                &screen_scope(screen, false),
                ty.as_deref().filter(|t| !t.is_empty()),
            );
        }
        check_machine(c, &machine, &with(&here, &[k("viewState")]), false);

        let scope = screen_scope(screen, true);
        let effects = |c: &mut Check, path: &[Part], list: Option<&Json>, effect_scope: &Scope| {
            for (kx, effect) in arr(list).iter().enumerate() {
                let ep = with(path, &[i(kx)]);
                if has(Some(effect), "run") {
                    let run = at(effect, "run");
                    let Some(use_case) = use_cases
                        .iter()
                        .find(|u| at(u, "id") == run && run.is_some())
                    else {
                        c.add(
                            &with(&ep, &[k("run")]),
                            "ref/unresolved",
                            format!("there is no use case {}", text(run)),
                        );
                        continue;
                    };
                    let ucid = text(at(use_case, "id"));
                    c.args(
                        &with(&ep, &[k("with")]),
                        at(effect, "with"),
                        effect_scope,
                        &fields_of(at(use_case, "input")),
                        &format!("the use case {ucid}"),
                    );
                    for (key, param, ty) in [
                        (
                            "onSuccess",
                            "result",
                            at(use_case, "output").map(|t| text(Some(t))),
                        ),
                        ("onFailure", "error", Some("string".to_string())),
                    ] {
                        let Some(ev) = at(effect, key) else {
                            if key == "onFailure" && !arr(at(use_case, "errors")).is_empty() {
                                c.add(&ep, "effect/unhandled", format!("{ucid} can fail and the effect names no event for its failure"));
                            }
                            if key == "onSuccess" {
                                c.add(
                                    &ep,
                                    "effect/unhandled",
                                    format!("the effect names no event for the result of {ucid}"),
                                );
                            }
                            continue;
                        };
                        let Some(event) =
                            event_of(Some(&machine), &text(Some(ev))).filter(|_| ev.is_string())
                        else {
                            c.add(
                                &with(&ep, &[k(key)]),
                                "ref/unresolved",
                                format!("{sid} has no event {}", text(Some(ev))),
                            );
                            continue;
                        };
                        let params = arr(at(event, "params"));
                        let shaped = params.len() == 1
                            && is(at(&params[0], "id"), param)
                            && at(&params[0], "type").and_then(Json::as_str) == ty.as_deref()
                            && ty.is_some();
                        if !shaped {
                            c.add(
                                &with(&ep, &[k(key)]),
                                "effect/event-shape",
                                format!(
                                    "the event {} must have the one parameter {param} of type {}",
                                    text(at(event, "id")),
                                    ty.clone().unwrap_or_else(|| "undefined".into())
                                ),
                            );
                        }
                    }
                } else {
                    let nav_ref = at(effect, "navigate");
                    let Some((ri, route)) = routes
                        .iter()
                        .enumerate()
                        .find(|(_, r)| at(r, "id") == nav_ref)
                    else {
                        c.add(
                            &with(&ep, &[k("navigate")]),
                            "ref/unresolved",
                            format!("there is no route {}", text(nav_ref)),
                        );
                        continue;
                    };
                    if at(route, "from") != at(screen, "id") {
                        c.add(
                            &with(&ep, &[k("navigate")]),
                            "route/from",
                            format!(
                                "the route {} starts at {}, not at {sid}",
                                text(at(route, "id")),
                                text(at(route, "from"))
                            ),
                        );
                    }
                    let to = screens.iter().find(|s| at(s, "id") == at(route, "to"));
                    if is(at(route, "kind"), "push")
                        && let Some(to) = to
                    {
                        c.args(
                            &[k("navigation"), k("routes"), i(ri), k("params")],
                            at(route, "params"),
                            effect_scope,
                            &fields_of(at(to, "params")),
                            &format!("the screen {}", text(at(to, "id"))),
                        );
                    }
                    if is(at(route, "kind"), "back")
                        && truthy(at(route, "onArrive"))
                        && let Some(to) = to
                        && let Some(event) = event_of(
                            at(to, "viewState"),
                            &text(get(at(route, "onArrive"), "event")),
                        )
                    {
                        c.args(
                            &[
                                k("navigation"),
                                k("routes"),
                                i(ri),
                                k("onArrive"),
                                k("with"),
                            ],
                            get(at(route, "onArrive"), "with"),
                            effect_scope,
                            &fields_of(at(event, "params")),
                            &format!("the event {}", text(at(event, "id"))),
                        );
                    }
                }
            }
        };
        for (j, state) in arr(at(&machine, "states")).iter().enumerate() {
            effects(
                c,
                &with(&here, &[k("viewState"), k("states"), i(j), k("entry")]),
                at(state, "entry"),
                &scope,
            );
        }
        for (j, t) in arr(at(&machine, "transitions")).iter().enumerate() {
            let tp = with(&here, &[k("viewState"), k("transitions"), i(j)]);
            let event = event_of(Some(&machine), &text(at(t, "event")))
                .filter(|_| at(t, "event").is_some_and(Json::is_string));
            let t_scope = scope.merged(&field_scope(event.and_then(|e| at(e, "params"))));
            c.expr(
                &with(&tp, &[k("guard")]),
                at(t, "guard"),
                &t_scope,
                Some("bool"),
            );
            for (name, expr) in entries(at(t, "assign")) {
                match arr(at(&machine, "fields"))
                    .iter()
                    .find(|f| is(at(f, "id"), name))
                {
                    None => c.add(
                        &with(&tp, &[k("assign"), k(name)]),
                        "ref/unresolved",
                        format!("{name} is not a field of {sid}"),
                    ),
                    Some(field) => {
                        let ty = at(field, "type").map(|t| text(Some(t)));
                        c.expr(
                            &with(&tp, &[k("assign"), k(name)]),
                            Some(expr),
                            &t_scope,
                            ty.as_deref().filter(|t| !t.is_empty()),
                        );
                    }
                }
            }
            effects(c, &with(&tp, &[k("effects")]), at(t, "effects"), &t_scope);
        }

        // View
        let view = at(screen, "view");
        text_ref(
            c,
            &with(&here, &[k("view"), k("title")]),
            get(view, "title"),
            None,
            None,
        );
        let mut node_ids: Vec<Json> = Vec::new();
        for walked in walk_nodes(get(view, "nodes"), &with(&here, &[k("view"), k("nodes")])) {
            let node = walked.node;
            let path = walked.path;
            let nid = at(node, "id").cloned().unwrap_or(Json::Null);
            if node_ids.contains(&nid) {
                c.add(
                    &with(&path, &[k("id")]),
                    "ids/unique",
                    format!(
                        "the node {} is twice in the view of {sid}",
                        text(at(node, "id"))
                    ),
                );
            }
            node_ids.push(nid);
            let node_scope = scope.merged(&walked.items);
            text_ref(
                c,
                &with(&path, &[k("text")]),
                at(node, "text"),
                at(node, "args"),
                Some(&node_scope),
            );
            c.expr(
                &with(&path, &[k("visibleWhen")]),
                at(node, "visibleWhen"),
                &node_scope,
                Some("bool"),
            );
            c.expr(
                &with(&path, &[k("enabledWhen")]),
                at(node, "enabledWhen"),
                &node_scope,
                Some("bool"),
            );
            if at(node, "value").is_some() {
                let expected = if is(at(node, "kind"), "input") {
                    Some("string")
                } else {
                    None
                };
                c.expr(
                    &with(&path, &[k("value")]),
                    at(node, "value"),
                    &node_scope,
                    expected,
                );
            }
            if truthy(at(node, "error")) {
                c.expr(
                    &with(&path, &[k("error"), k("when")]),
                    get(at(node, "error"), "when"),
                    &node_scope,
                    Some("bool"),
                );
                text_ref(
                    c,
                    &with(&path, &[k("error"), k("text")]),
                    get(at(node, "error"), "text"),
                    None,
                    None,
                );
            }
            if truthy(at(node, "items")) {
                let items = at(node, "items");
                let source = text(get(items, "in"));
                match c.cel.check(&source, &node_scope.0) {
                    CheckResult::Err(m) => c.add(
                        &with(&path, &[k("items"), k("in")]),
                        "cel/type",
                        format!("{source}: {m}"),
                    ),
                    CheckResult::Ok(t) if !t.starts_with("list<") => c.add(
                        &with(&path, &[k("items"), k("in")]),
                        "cel/type",
                        format!("{source} has type {t}, expected a list"),
                    ),
                    CheckResult::Ok(_) => {}
                }
                let mut key_scope = node_scope.clone();
                key_scope.set(&text(get(items, "as")), "unit");
                c.expr(
                    &with(&path, &[k("items"), k("key")]),
                    get(items, "key"),
                    &key_scope,
                    None,
                );
            }
            if truthy(at(node, "accessibility")) {
                let a = at(node, "accessibility");
                text_ref(
                    c,
                    &with(&path, &[k("accessibility"), k("label")]),
                    get(a, "label"),
                    get(a, "labelArgs"),
                    Some(&node_scope),
                );
                text_ref(
                    c,
                    &with(&path, &[k("accessibility"), k("hint")]),
                    get(a, "hint"),
                    None,
                    None,
                );
            }
            if truthy(at(node, "send")) {
                let send = at(node, "send");
                let ev = get(send, "event");
                match event_of(Some(&machine), &text(ev))
                    .filter(|_| ev.is_some_and(Json::is_string))
                {
                    None => c.add(
                        &with(&path, &[k("send"), k("event")]),
                        "ref/unresolved",
                        format!("{sid} has no event {}", text(ev)),
                    ),
                    Some(event) => {
                        let input = is(at(node, "kind"), "input");
                        let params: Vec<Field> = fields_of(at(event, "params"))
                            .into_iter()
                            .filter(|p| !(input && is(p.id.as_ref(), "value")))
                            .collect();
                        if input
                            && !arr(at(event, "params"))
                                .iter()
                                .any(|p| is(at(p, "id"), "value") && is(at(p, "type"), "string"))
                        {
                            c.add(
                                &with(&path, &[k("send"), k("event")]),
                                "effect/event-shape",
                                format!("the event {} of an input must have the parameter value of type string", text(at(event, "id"))),
                            );
                        }
                        c.args(
                            &with(&path, &[k("send"), k("with")]),
                            get(send, "with"),
                            &node_scope,
                            &params,
                            &format!("the event {}", text(at(event, "id"))),
                        );
                    }
                }
            }
        }
    }

    // Navigation
    let screen_ids: Vec<Json> = screens
        .iter()
        .map(|s| at(s, "id").cloned().unwrap_or(Json::Null))
        .collect();
    let in_screens = |v: Option<&Json>| {
        v.is_some_and(|v| screen_ids.contains(v))
            || (v.is_none() && screens.iter().any(|s| at(s, "id").is_none()))
    };
    let pairs = |list: Option<&Json>| {
        Json::Array(
            arr(list)
                .iter()
                .map(|p| {
                    Json::Array(vec![
                        at(p, "id").cloned().unwrap_or(Json::Null),
                        at(p, "type").cloned().unwrap_or(Json::Null),
                    ])
                })
                .collect(),
        )
    };
    for (n, entry) in arr(get(nav, "entries")).iter().enumerate() {
        let Some(screen) = screens.iter().find(|s| at(s, "id") == at(entry, "screen")) else {
            c.add(
                &[k("navigation"), k("entries"), i(n), k("screen")],
                "ref/unresolved",
                format!("there is no screen {}", text(at(entry, "screen"))),
            );
            continue;
        };
        c.fields(
            &[k("navigation"), k("entries"), i(n), k("params")],
            at(entry, "params"),
        );
        if sherpa_js::stringify(&pairs(at(entry, "params")))
            != sherpa_js::stringify(&pairs(at(screen, "params")))
        {
            c.add(
                &[k("navigation"), k("entries"), i(n)],
                "route/params",
                format!(
                    "the entry {} does not take the parameters of {}",
                    text(at(entry, "id")),
                    text(at(screen, "id"))
                ),
            );
        }
    }
    for (n, route) in routes.iter().enumerate() {
        let here = [k("navigation"), k("routes"), i(n)];
        for end in ["from", "to"] {
            if !in_screens(at(route, end)) {
                c.add(
                    &with(&here, &[k(end)]),
                    "ref/unresolved",
                    format!("there is no screen {}", text(at(route, end))),
                );
            }
        }
        if is(at(route, "kind"), "back") && truthy(at(route, "params")) {
            c.add(
                &with(&here, &[k("params")]),
                "route/params",
                "a route back opens no screen and takes no parameters".into(),
            );
        }
        if is(at(route, "kind"), "push") && truthy(at(route, "onArrive")) {
            c.add(
                &with(&here, &[k("onArrive")]),
                "route/params",
                "only a route back sends an event on arrival".into(),
            );
        }
        let to = screens.iter().find(|s| at(s, "id") == at(route, "to"));
        if truthy(at(route, "onArrive"))
            && let Some(to) = to
        {
            let ev = get(at(route, "onArrive"), "event");
            if event_of(at(to, "viewState"), &text(ev))
                .filter(|_| ev.is_some_and(Json::is_string))
                .is_none()
            {
                c.add(
                    &with(&here, &[k("onArrive"), k("event")]),
                    "ref/unresolved",
                    format!("{} has no event {}", text(at(route, "to")), text(ev)),
                );
            }
        }
        let asked = screens.iter().any(|s| {
            let vs = at(s, "viewState");
            arr(get(vs, "transitions"))
                .iter()
                .chain(arr(get(vs, "states")))
                .any(|x| {
                    arr(at(x, "effects"))
                        .iter()
                        .chain(arr(at(x, "entry")))
                        .any(|e| at(e, "navigate") == at(route, "id"))
                })
        });
        if !asked {
            c.add(
                &here,
                "route/unused",
                format!("no effect asks for the route {}", text(at(route, "id"))),
            );
        }
    }
    for (n, exit) in arr(get(nav, "exits")).iter().enumerate() {
        if !in_screens(at(exit, "from")) {
            c.add(
                &[k("navigation"), k("exits"), i(n), k("from")],
                "ref/unresolved",
                format!("there is no screen {}", text(at(exit, "from"))),
            );
        }
        c.fields(
            &[k("navigation"), k("exits"), i(n), k("params")],
            at(exit, "params"),
        );
    }
    for (n, screen) in screens.iter().enumerate() {
        let id = at(screen, "id");
        let reachable = arr(get(nav, "entries"))
            .iter()
            .any(|e| at(e, "screen") == id)
            || routes
                .iter()
                .any(|r| at(r, "to") == id && is(at(r, "kind"), "push"));
        if !reachable {
            c.add(
                &[k("screens"), i(n)],
                "route/unreachable",
                format!("no entry and no route leads to the screen {}", text(id)),
            );
        }
    }

    check_strings(c)?;

    // Scenarios
    let mut coverable = ids(Some(&Json::Array(use_cases.clone())));
    coverable.extend(errors.clone());
    let mut covered: Vec<Json> = Vec::new();
    let walk_name = regex::Regex::new(r"^walk[0-9]+\z").expect("a fixed pattern");
    for (n, scenario) in arr(at(&d, "scenarios")).iter().enumerate() {
        let here = [k("scenarios"), i(n)];
        let sid = text(at(scenario, "id"));
        if walk_name.is_match(&sid) {
            c.add(
                &with(&here, &[k("id")]),
                "walks/reserved",
                format!("{sid} is the name of a random walk; give the scenario another ID"),
            );
        }
        for (j, id) in arr(at(scenario, "covers")).iter().enumerate() {
            if !covered.contains(id) {
                covered.push(id.clone());
            }
            if !id
                .as_str()
                .is_some_and(|s| coverable.iter().any(|x| x.as_deref() == Some(s)))
            {
                c.add(
                    &with(&here, &[k("covers"), i(j)]),
                    "ref/unresolved",
                    format!(
                        "{} is neither a use case nor an error of the feature",
                        text(Some(id))
                    ),
                );
            }
        }
        let start = at(scenario, "start");
        let entry = arr(get(nav, "entries"))
            .iter()
            .find(|e| at(e, "id") == get(start, "entry"));
        let wanted = match entry {
            Some(e) => at(e, "screen"),
            None => get(start, "screen"),
        };
        match screens.iter().find(|s| at(s, "id") == wanted) {
            None => c.add(
                &with(&here, &[k("start")]),
                "ref/unresolved",
                "the scenario starts at an entry or screen that does not exist".into(),
            ),
            Some(start_screen) => c.args(
                &with(&here, &[k("start"), k("with")]),
                get(start, "with"),
                &Scope::default(),
                &fields_of(at(start_screen, "params")),
                &format!("the screen {}", text(at(start_screen, "id"))),
            ),
        }
        for (j, answer) in arr(at(scenario, "ports")).iter().enumerate() {
            let op_ref = text(at(answer, "operation"));
            let (alias, name) = split_ref(&op_ref);
            let port = alias.as_deref().and_then(|a| c.ws.provider(&c.file, a));
            let operation = port.as_ref().and_then(|p| {
                arr(p.get("operations"))
                    .iter()
                    .find(|o| is(at(o, "id"), &name))
                    .cloned()
            });
            let (Some(operation), Some(port)) = (operation, port) else {
                c.add(
                    &with(&here, &[k("ports"), i(j), k("operation")]),
                    "ref/unresolved",
                    format!("there is no operation {op_ref}"),
                );
                continue;
            };
            let port_cel = Cel::new(c.ws.resolver(&port));
            let scope = field_scope(at(&operation, "input"));
            for (kx, expr) in arr(at(answer, "expect")).iter().enumerate() {
                let e = text(Some(expr));
                if let Some(r) = port_cel.expects(&e, &scope.0, "bool") {
                    c.add(
                        &with(&here, &[k("ports"), i(j), k("expect"), i(kx)]),
                        "cel/type",
                        format!("{e}: {r}"),
                    );
                }
            }
            if let Some(ret) = at(answer, "returns") {
                let e = text(Some(ret));
                if let Some(r) = port_cel.expects(&e, &Vec::new(), &text(at(&operation, "output")))
                {
                    c.add(
                        &with(&here, &[k("ports"), i(j), k("returns")]),
                        "cel/type",
                        format!("{e}: {r}"),
                    );
                }
            }
            if let Some(f) = at(answer, "fails")
                && !arr(at(&operation, "errors")).contains(f)
            {
                c.add(
                    &with(&here, &[k("ports"), i(j), k("fails")]),
                    "ref/unresolved",
                    format!("{op_ref} has no error {}", text(Some(f))),
                );
            }
        }
        for (j, step) in arr(at(scenario, "steps")).iter().enumerate() {
            let Some(expect) = at(step, "expect").filter(|e| truthy(Some(e))) else {
                continue;
            };
            let base = with(&here, &[k("steps"), i(j), k("expect")]);
            let Some(screen) = screens.iter().find(|s| at(s, "id") == at(expect, "screen")) else {
                c.add(
                    &with(&base, &[k("screen")]),
                    "ref/unresolved",
                    format!("there is no screen {}", text(at(expect, "screen"))),
                );
                continue;
            };
            let state_ids = ids(get(at(screen, "viewState"), "states"));
            if !at(expect, "state")
                .and_then(Json::as_str)
                .is_some_and(|s| state_ids.iter().any(|x| x.as_deref() == Some(s)))
            {
                c.add(
                    &with(&base, &[k("state")]),
                    "ref/unresolved",
                    format!(
                        "{} has no state {}",
                        text(at(expect, "screen")),
                        text(at(expect, "state"))
                    ),
                );
            }
            for (kx, expr) in arr(at(expect, "where")).iter().enumerate() {
                c.expr(
                    &with(&base, &[k("where"), i(kx)]),
                    Some(expr),
                    &screen_scope(screen, true),
                    Some("bool"),
                );
            }
            let nodes: Vec<Json> = walk_nodes(get(at(screen, "view"), "nodes"), &[])
                .iter()
                .map(|w| at(w.node, "id").cloned().unwrap_or(Json::Null))
                .collect();
            for key in ["visible", "hidden"] {
                for (kx, node) in arr(at(expect, key)).iter().enumerate() {
                    if !nodes.contains(node) {
                        c.add(
                            &with(&base, &[k(key), i(kx)]),
                            "ref/unresolved",
                            format!(
                                "the view of {} has no node {}",
                                text(at(expect, "screen")),
                                text(Some(node))
                            ),
                        );
                    }
                }
            }
        }
    }
    for (n, u) in use_cases.iter().enumerate() {
        if !at(u, "id").is_some_and(|id| covered.contains(id)) {
            c.add(
                &[k("useCases"), i(n)],
                "scenario/coverage",
                format!("no scenario covers the use case {}", text(at(u, "id"))),
            );
        }
    }
    for (n, e) in arr(at(&d, "errors")).iter().enumerate() {
        if !at(e, "id").is_some_and(|id| covered.contains(id)) {
            c.add(
                &[k("errors"), i(n)],
                "scenario/coverage",
                format!("no scenario covers the error {}", text(at(e, "id"))),
            );
        }
    }

    let mut top_level: Vec<Option<String>> = ids(Some(&Json::Array(use_cases.clone())));
    top_level.extend(ids(Some(&Json::Array(screens.clone()))));
    top_level.extend(errors.clone());
    top_level.extend(ids(Some(&Json::Array(routes.clone()))));
    let in_top = |v: &Json| {
        v.as_str()
            .is_some_and(|s| top_level.iter().any(|x| x.as_deref() == Some(s)))
    };
    for (n, nfr) in arr(at(&d, "nonFunctional")).iter().enumerate() {
        for (j, id) in arr(get(at(nfr, "criterion"), "appliesTo"))
            .iter()
            .enumerate()
        {
            if !in_top(id) {
                c.add(
                    &[
                        k("nonFunctional"),
                        i(n),
                        k("criterion"),
                        k("appliesTo"),
                        i(j),
                    ],
                    "ref/unresolved",
                    format!("there is no element {}", text(Some(id))),
                );
            }
        }
    }
    for (n, zone) in arr(at(&d, "discretion")).iter().enumerate() {
        for (j, id) in arr(at(zone, "scope")).iter().enumerate() {
            if !in_top(id) {
                c.add(
                    &[k("discretion"), i(n), k("scope"), i(j)],
                    "ref/unresolved",
                    format!("there is no element {}", text(Some(id))),
                );
            }
        }
    }

    for (n, hook) in arr(at(&d, "hooks")).iter().enumerate() {
        let at_ = at(hook, "at").filter(|v| !v.is_null());
        let hid = text(at(hook, "id"));
        let Some(screen) = screens.iter().find(|s| at(s, "id") == get(at_, "screen")) else {
            c.add(
                &[k("hooks"), i(n), k("at"), k("screen")],
                "hook/at",
                format!(
                    "the hook {hid} is attached to {}, which is not a screen of the feature",
                    text(get(at_, "screen"))
                ),
            );
            continue;
        };
        let Some(node) = get(at_, "node") else {
            continue;
        };
        let nodes: Vec<Json> = walk_nodes(get(at(screen, "view"), "nodes"), &[])
            .iter()
            .map(|w| at(w.node, "id").cloned().unwrap_or(Json::Null))
            .collect();
        if !nodes.contains(node) {
            c.add(
                &[k("hooks"), i(n), k("at"), k("node")],
                "hook/at",
                format!(
                    "the hook {hid} is attached to the node {}, which is not in the view of {}",
                    text(Some(node)),
                    text(at(screen, "id"))
                ),
            );
        }
    }
    Ok(())
}

fn check_strings(c: &mut Check) -> R<()> {
    let d = c.data();
    let strings = at(&d, "strings");
    let catalog_id = get(strings, "catalog");
    let asset = arr(at(&d, "assets"))
        .iter()
        .find(|a| at(a, "id") == catalog_id);
    let Some(asset) = asset.filter(|a| is(at(a, "format"), "strings")) else {
        c.add(
            &[k("strings"), k("catalog")],
            "ref/unresolved",
            format!("{} is not an asset of format strings", text(catalog_id)),
        );
        return Ok(());
    };
    let rel = text(at(asset, "path"));
    let path = c.ws.root.join(&rel);
    if !path.exists() {
        return Ok(());
    }
    let catalog = match parse_catalog(&read_text(&path)?) {
        Ok(cat) => cat,
        Err(m) => {
            c.add(
                &[k("strings"), k("catalog")],
                "strings/catalog",
                format!("{rel}: {m}"),
            );
            return Ok(());
        }
    };
    let language = get(strings, "language");
    if !language
        .and_then(Json::as_str)
        .is_some_and(|l| catalog.languages.iter().any(|x| x == l))
    {
        c.add(
            &[k("strings"), k("language")],
            "strings/catalog",
            format!(
                "{rel} has no column for the source language {}",
                text(language)
            ),
        );
        return Ok(());
    }
    let keys = arr(get(strings, "keys")).to_vec();
    for (n, key) in keys.iter().enumerate() {
        let kid = text(at(key, "id"));
        let texts = at(key, "id")
            .and_then(Json::as_str)
            .and_then(|id| catalog.text(id));
        let Some(texts) = texts else {
            c.add(
                &[k("strings"), k("keys"), i(n)],
                "strings/missing",
                format!("{rel} has no text for the key {kid}"),
            );
            continue;
        };
        let mut declared: Vec<String> =
            arr(at(key, "args")).iter().map(|a| text(Some(a))).collect();
        declared.sort_by(|a, b| sherpa_js::compare_utf16(a, b));
        let declared = declared.join(",");
        for lang in &catalog.languages {
            let value = texts
                .iter()
                .find(|(l, _)| l == lang)
                .map(|(_, t)| t.clone())
                .unwrap_or_default();
            if value.is_empty() {
                let severity = if is(language, lang) {
                    "error"
                } else {
                    "warning"
                };
                c.add_as(
                    &[k("strings"), k("keys"), i(n)],
                    "strings/missing",
                    format!("the key {kid} has no text in {lang}"),
                    severity,
                );
            } else if placeholders(&value).join(",") != declared {
                let shown = if declared.is_empty() {
                    "(none)".to_string()
                } else {
                    declared.clone()
                };
                c.add(
                    &[k("strings"), k("keys"), i(n)],
                    "strings/placeholders",
                    format!(
                        "the text of {kid} in {lang} does not have exactly the placeholders {shown}"
                    ),
                );
            }
        }
    }
    for (key, _) in &catalog.texts {
        if !keys.iter().any(|x| is(at(x, "id"), key)) {
            c.add_as(
                &[k("strings"), k("keys")],
                "strings/undeclared",
                format!("{rel} has the key {key}, which the IR does not declare"),
                "warning",
            );
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Rules for every kind

fn check_assets(c: &mut Check) -> R<()> {
    let d = c.data();
    for (n, asset) in arr(at(&d, "assets")).iter().enumerate() {
        let rel = text(at(asset, "path"));
        let path = c.ws.root.join(&rel);
        if !path.exists() {
            c.add(
                &[k("assets"), i(n), k("path")],
                "asset/missing",
                format!("there is no file {rel}"),
            );
            continue;
        }
        let actual = sha256(&std::fs::read(&path).map_err(|e| e.to_string())?);
        if !is(at(asset, "hash"), &actual) {
            c.add(
                &[k("assets"), i(n), k("hash")],
                "asset/hash",
                format!("{rel} has changed: its hash is {actual}. A new version of the IR must record it; run \"sherpa ir link\""),
            );
        }
    }
    Ok(())
}

fn annotated(value: &Json, path: &mut Vec<Part>, out: &mut Vec<(Json, Path)>) {
    match value {
        Json::Array(a) => {
            for (n, x) in a.iter().enumerate() {
                path.push(i(n));
                annotated(x, path, out);
                path.pop();
            }
        }
        Json::Object(o) => {
            if truthy(o.get("annotations")) {
                out.push((value.clone(), path.clone()));
            }
            for (key, item) in sherpa_js::js_entries(o) {
                if key != "annotations" && key != "requires" {
                    path.push(k(key));
                    annotated(item, path, out);
                    path.pop();
                }
            }
        }
        _ => {}
    }
}

fn kind_at(path: &[Part]) -> &'static str {
    for p in path.iter().rev() {
        if let Part::Key(s) = p
            && let Some(kind) = element_kind(s)
        {
            return kind;
        }
    }
    "file"
}

fn check_ladder(c: &mut Check) -> R<()> {
    let d = c.data();
    let ladder = arr(at(&d, "ladder")).to_vec();
    let declared = arr(at(&d, "profiles")).to_vec();
    let targets = c.ws.targets();
    let justified = |id: &str, rung: &str| {
        ladder
            .iter()
            .any(|l| is(at(l, "element"), id) && is(at(l, "rung"), rung))
    };
    let ws = c.ws.clone();

    for (n, use_) in declared.iter().enumerate() {
        let pid = text(at(use_, "id"));
        let Some(profile) = at(use_, "id")
            .and_then(Json::as_str)
            .and_then(|id| ws.profile(id))
        else {
            c.add(
                &[k("profiles"), i(n)],
                "ladder/unknown-profile",
                format!("there is no profile {pid}"),
            );
            continue;
        };
        for target in &targets {
            let Some(pack) = ws.pack(target) else {
                c.add(
                    &[k("profiles"), i(n)],
                    "ladder/lowering",
                    format!("the profile {pid} cannot be used: the target {target} has no pack"),
                );
                continue;
            };
            for rule in arr(at(&profile.manifest, "lowering")) {
                let rid = text(at(rule, "id"));
                if !truthy(get(at(&pack.manifest, "lowering"), &rid)) {
                    c.add(
                        &[k("profiles"), i(n)],
                        "ladder/lowering",
                        format!("the profile {pid} cannot be used: the pack of {target} has no lowering rule {rid}"),
                    );
                }
            }
        }
    }

    let mut found = Vec::new();
    annotated(&d, &mut Vec::new(), &mut found);
    for (element, path) in found {
        let annotations = at(&element, "annotations");
        let id = match at(&element, "id") {
            None | Some(Json::Null) => String::new(),
            other => text(other),
        };
        for (profile_id, annotation) in
            entries(get(annotations, "profiles").filter(|v| !v.is_null()))
        {
            let here = with(&path, &[k("annotations"), k("profiles"), k(profile_id)]);
            let profile = ws.profile(profile_id);
            let Some(profile) =
                profile.filter(|_| declared.iter().any(|p| is(at(p, "id"), profile_id)))
            else {
                c.add(&here, "ladder/unknown-profile", format!("{id} uses the profile {profile_id}, which the file does not declare in \"profiles\""));
                continue;
            };
            let kind = kind_at(&path);
            if !arr(at(&profile.manifest, "appliesTo"))
                .iter()
                .any(|x| is(Some(x), kind))
            {
                c.add(
                    &here,
                    "ladder/applies-to",
                    format!("the profile {profile_id} does not apply to a {kind}"),
                );
            }
            let errors = sherpa_schema::Ajv::validate_once(
                &profile.annotation_schema,
                &sherpa_schema::ajv::to_data(annotation),
            )?;
            if !errors.is_empty() {
                c.add(
                    &here,
                    "ladder/annotation",
                    format!(
                        "the annotation of {id} is not valid for {profile_id}: {}",
                        sherpa_schema::schema_texts(&errors, "the annotation")
                    ),
                );
                continue;
            }
            let mut scope = Scope::of(&[("annotation", "unit"), ("element", "unit")]);
            let mut values = Obj::new();
            values.insert("annotation".into(), annotation.clone());
            values.insert("element".into(), serde_json::json!({"id": id}));
            let mut inputs: Vec<(String, Json)> = Vec::new();
            for input in arr(at(&profile.manifest, "inputs")) {
                let rel = text(at(input, "path"));
                let file = ws.root.join(&rel);
                if !file.exists() {
                    c.add(
                        &here,
                        "ladder/input",
                        format!("the profile {profile_id} reads {rel}, which does not exist"),
                    );
                    continue;
                }
                let parsed: Json = serde_json::from_str(&read_text(&file)?)
                    .map_err(|e| format!("SyntaxError: {e}"))?;
                let value = if text(at(input, "format")).starts_with("dtcg") {
                    token_index(&parsed)
                } else {
                    parsed
                };
                let iid = text(at(input, "id"));
                match inputs.iter_mut().find(|(n, _)| *n == iid) {
                    Some(e) => e.1 = value,
                    None => inputs.push((iid, value)),
                }
            }
            for (name, value) in inputs {
                scope.set(&name, "unit");
                values.insert(name, value);
            }
            for constraint in arr(at(&profile.manifest, "constraints")) {
                let cid = text(at(constraint, "id"));
                match Cel::default().evaluate(&text(at(constraint, "expr")), &scope.0, &values) {
                    Ok(Json::Bool(true)) => {}
                    Ok(_) => c.add(
                        &here,
                        "ladder/constraint",
                        format!(
                            "{id} breaks the constraint {cid} of {profile_id}: {}",
                            text(at(constraint, "description"))
                        ),
                    ),
                    Err(m) if m.starts_with("gap(") => return Err(m),
                    Err(m) => c.add(
                        &here,
                        "ladder/constraint",
                        format!("the constraint {cid} of {profile_id} cannot be evaluated: {m}"),
                    ),
                }
            }
            if !justified(&id, "L1") {
                c.add(
                    &here,
                    "ladder/justification",
                    format!("{id} sits on L1 and no ladder entry says why L0 failed"),
                );
            }
        }
        if truthy(get(annotations, "assets")) && !justified(&id, "L2") {
            c.add(
                &with(&path, &[k("annotations"), k("assets")]),
                "ladder/justification",
                format!("{id} sits on L2 and no ladder entry says why the higher rungs failed"),
            );
        }
        if truthy(get(annotations, "marks")) {
            let marks_path = with(&path, &[k("annotations"), k("marks")]);
            if !justified(&id, "L3") {
                c.add(
                    &marks_path,
                    "ladder/justification",
                    format!("{id} sits on L3 and no ladder entry says why the higher rungs failed"),
                );
            }
            for (target, mark) in entries(get(annotations, "marks")) {
                let here = with(&marks_path, &[k(target)]);
                let Some(pack) = ws.pack(target) else {
                    c.add(
                        &here,
                        "ladder/lowering",
                        format!("the target {target} has no pack to check this mark"),
                    );
                    continue;
                };
                let schema_path = at(&pack.manifest, "marks")
                    .filter(|v| !v.is_null())
                    .or_else(|| {
                        get(at(&pack.manifest, "deliver"), "marks").filter(|v| !v.is_null())
                    });
                let Some(schema_path) = schema_path.filter(|v| truthy(Some(v))) else {
                    c.add(&here, "ladder/mark", format!("the pack {target} declares no mark schema, so a mark on {target} cannot be lowered"));
                    continue;
                };
                let rel = text(Some(schema_path));
                let full = pack.dir.join(&rel);
                if !full.exists() {
                    c.add(
                        &here,
                        "ladder/mark",
                        format!(
                            "the pack {target} names the mark schema {rel}, which it does not have"
                        ),
                    );
                    continue;
                }
                let schema: Json = serde_json::from_str(&read_text(&full)?)
                    .map_err(|e| format!("SyntaxError: {e}"))?;
                let errors =
                    sherpa_schema::Ajv::validate_once(&schema, &sherpa_schema::ajv::to_data(mark))?;
                if !errors.is_empty() {
                    c.add(
                        &here,
                        "ladder/mark",
                        format!(
                            "the mark of {id} on {target} is not one the pack lowers: {}",
                            sherpa_schema::schema_texts(&errors, "the mark")
                        ),
                    );
                    continue;
                }
                let reasons =
                    get(at(&pack.manifest, "deliver"), "reasons").filter(|v| !v.is_null());
                for (reason, codes) in entries(get(Some(mark), "reasons").filter(|v| !v.is_null()))
                {
                    let rp = with(&here, &[k("reasons"), k(reason)]);
                    let known = get(reasons, reason).filter(|v| truthy(Some(v)));
                    let Some(known) = known else {
                        c.add(
                            &rp,
                            "ladder/mark",
                            format!("the pack {target} knows no required-reason API {reason}"),
                        );
                        continue;
                    };
                    let accepted: Vec<String> = arr(at(known, "codes"))
                        .iter()
                        .map(|x| text(Some(x)))
                        .collect();
                    for code in arr(Some(codes)) {
                        if !arr(at(known, "codes")).contains(code) {
                            c.add(
                                &rp,
                                "ladder/mark",
                                format!("{} is not a reason the pack {target} accepts for {reason} ({})", text(Some(code)), accepted.join(", ")),
                            );
                        }
                    }
                }
            }
        }
    }

    let order = ["L0", "L1", "L2", "L3", "L4"];
    for (n, entry) in ladder.iter().enumerate() {
        let idx = order.iter().position(|r| is(at(entry, "rung"), r));
        let needed: &[&str] = match idx {
            Some(x) => &order[..x],
            None => &order[..4],
        };
        let given: Vec<Json> = arr(at(entry, "rejected"))
            .iter()
            .map(|r| at(r, "rung").cloned().unwrap_or(Json::Null))
            .collect();
        for rung in needed {
            if !given.iter().any(|g| is(Some(g), rung)) {
                c.add(
                    &[k("ladder"), i(n), k("rejected")],
                    "ladder/justification",
                    format!(
                        "the ladder entry of {} does not say why {rung} failed",
                        text(at(entry, "element"))
                    ),
                );
            }
        }
    }
    Ok(())
}

fn l0_strings(value: &Json, path: &mut Vec<Part>, out: &mut Vec<(String, Path)>) {
    match value {
        Json::String(s) => out.push((s.clone(), path.clone())),
        Json::Array(a) => {
            for (n, x) in a.iter().enumerate() {
                path.push(i(n));
                l0_strings(x, path, out);
                path.pop();
            }
        }
        Json::Object(o) => {
            for (key, item) in sherpa_js::js_entries(o) {
                if [
                    "marks",
                    "citations",
                    "implementations",
                    "origin",
                    "requires",
                    "assets",
                ]
                .contains(&key.as_str())
                {
                    continue;
                }
                if key == "targets"
                    && path.len() == 1
                    && matches!(&path[0], Part::Key(s) if s == "app")
                {
                    continue;
                }
                path.push(k(key));
                l0_strings(item, path, out);
                path.pop();
            }
        }
        _ => {}
    }
}

/// The size and transparency of a PNG, from its header, or why it is not one.
pub fn png_header(bytes: &[u8]) -> Result<(u32, u32, bool), String> {
    let signature = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 33 || bytes[..8] != signature {
        return Err("it is not a PNG".into());
    }
    if &bytes[12..16] != b"IHDR" {
        return Err("it has no PNG header".into());
    }
    let colour = bytes[25];
    let alpha = colour == 4 || colour == 6 || bytes.windows(4).any(|w| w == b"tRNS");
    let be = |o: usize| u32::from_be_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    Ok((be(16), be(20), alpha))
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| is_js_space(c))
}

fn check_app(c: &mut Check) -> R<()> {
    let d = c.data();
    let ws = c.ws.clone();
    let lowered = |target: &str, table: &str, id: Option<&Json>| -> Option<bool> {
        let pack = ws.pack(target)?;
        let key = text(id);
        Some(truthy(get(get(at(&pack.manifest, "deliver"), table), &key)))
    };
    if c.file.kind == "port" {
        let targets: Vec<String> = entries(at(&d, "implementations").filter(|v| !v.is_null()))
            .into_iter()
            .map(|(t, _)| t.clone())
            .collect();
        for (n, use_) in arr(at(&d, "capabilities")).iter().enumerate() {
            let cap = at(use_, "capability");
            for target in &targets {
                if lowered(target, "capabilities", cap) == Some(false) {
                    c.add(
                        &[k("capabilities"), i(n), k("capability")],
                        "app/lowering",
                        format!(
                            "the pack {target} does not say what {} declares (deliver.capabilities), so no app can ask for it there",
                            text(cap)
                        ),
                    );
                }
            }
            let purpose = at(use_, "purpose").filter(|v| !v.is_null());
            let list = entries(purpose);
            let bad = list.is_empty()
                || list
                    .iter()
                    .any(|(_, t)| !t.as_str().is_some_and(|s| !js_trim(s).is_empty()));
            if bad {
                c.add(
                    &[k("capabilities"), i(n), k("purpose")],
                    "app/purpose",
                    format!(
                        "{} needs a purpose: why the app asks, as the person will read it",
                        text(cap)
                    ),
                );
            }
        }
        let mut seen: Vec<String> = Vec::new();
        for (n, use_) in arr(at(&d, "capabilities")).iter().enumerate() {
            let cap = text(at(use_, "capability"));
            if seen.contains(&cap) {
                c.add(
                    &[k("capabilities"), i(n)],
                    "app/purpose",
                    format!("{cap} is declared twice"),
                );
            }
            seen.push(cap);
        }
        for (n, use_) in arr(at(&d, "data")).iter().enumerate() {
            let kind = at(use_, "kind");
            for target in &targets {
                if lowered(target, "data", kind) == Some(false) {
                    c.add(
                        &[k("data"), i(n), k("kind")],
                        "app/lowering",
                        format!(
                            "the pack {target} does not say how {} is declared (deliver.data)",
                            text(kind)
                        ),
                    );
                }
            }
            if at(use_, "tracking") == Some(&Json::Bool(true))
                && at(use_, "linked") != Some(&Json::Bool(true))
            {
                c.add(
                    &[k("data"), i(n)],
                    "app/lowering",
                    format!("{} tracks the person but is not linked to them: data that tracks a person is linked to them", text(kind)),
                );
            }
        }
        return Ok(());
    }
    if c.file.kind != "composition" {
        return Ok(());
    }
    let app = at(&d, "app")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(Json::Object(Obj::new()));
    let targets: Vec<String> = arr(at(&app, "targets"))
        .iter()
        .map(|t| text(Some(t)))
        .collect();
    let mut languages: Vec<String> = Vec::new();
    for r in arr(at(&d, "requires")) {
        let Some(provider) = ws.provider_of(&c.file, r) else {
            continue;
        };
        if provider.kind != "feature" {
            continue;
        }
        let strings = provider.get("strings");
        let asset = arr(provider.get("assets"))
            .iter()
            .find(|a| at(a, "id") == get(strings, "catalog"));
        let Some(asset) = asset else { continue };
        let path = ws.root.join(text(at(asset, "path")));
        if !path.exists() {
            continue;
        }
        if let Ok(cat) = parse_catalog(&read_text(&path)?) {
            for l in cat.languages {
                if !languages.contains(&l) {
                    languages.push(l);
                }
            }
        }
    }
    for (n, w) in arr(at(&d, "wiring")).iter().enumerate() {
        let r = arr(at(&d, "requires"))
            .iter()
            .find(|x| at(x, "as") == at(w, "port"));
        let port = r.and_then(|r| ws.provider_of(&c.file, r));
        let Some(port) = port.filter(|p| p.kind == "port") else {
            continue;
        };
        let module_on =
            |target: &str| truthy(get(get(port.get("implementations"), target), "module"));
        for use_ in arr(port.get("capabilities")) {
            let cap = at(use_, "capability");
            for target in &targets {
                if module_on(target) && lowered(target, "capabilities", cap) == Some(false) {
                    c.add(
                        &[k("wiring"), i(n)],
                        "app/lowering",
                        format!(
                            "{} asks for {}, and the pack {target} does not say what it declares",
                            port.id,
                            text(cap)
                        ),
                    );
                }
            }
            let missing: Vec<String> = languages
                .iter()
                .filter(|l| {
                    let v = get(at(use_, "purpose"), l).filter(|v| !v.is_null());
                    js_trim(&v.map(|x| text(Some(x))).unwrap_or_default()).is_empty()
                })
                .cloned()
                .collect();
            if !missing.is_empty() {
                c.add(
                    &[k("wiring"), i(n)],
                    "app/purpose",
                    format!(
                        "{} asks for {} without saying why in {}, a language of the app",
                        port.id,
                        text(cap),
                        missing.join(", ")
                    ),
                );
            }
        }
        for use_ in arr(port.get("data")) {
            for target in &targets {
                if module_on(target) && lowered(target, "data", at(use_, "kind")) == Some(false) {
                    c.add(
                        &[k("wiring"), i(n)],
                        "app/lowering",
                        format!(
                            "{} handles {}, and the pack {target} does not say how it is declared",
                            port.id,
                            text(at(use_, "kind"))
                        ),
                    );
                }
            }
        }
    }
    let assets = arr(at(&d, "assets")).to_vec();
    for (role, id) in entries(at(&app, "icon").filter(|v| !v.is_null())) {
        let here = [k("app"), k("icon"), k(role)];
        let Some(asset) = assets.iter().find(|a| at(a, "id") == Some(id)) else {
            c.add(
                &here,
                "app/icon",
                format!(
                    "the {role} icon is {}, which is not an asset of the composition",
                    text(Some(id))
                ),
            );
            continue;
        };
        if !is(at(asset, "format"), "png") {
            c.add(
                &here,
                "app/icon",
                format!(
                    "the {role} icon {} is {}, and an icon is a png",
                    text(Some(id)),
                    text(at(asset, "format"))
                ),
            );
            continue;
        }
        let rel = text(at(asset, "path"));
        let full = ws.root.join(&rel);
        if !full.exists() {
            continue;
        }
        match png_header(&std::fs::read(&full).map_err(|e| e.to_string())?) {
            Err(m) => c.add(&here, "app/icon", format!("{rel}: {m}")),
            Ok((w, h, alpha)) => {
                let least = if role == "flat" { 1024 } else { 432 };
                if w != h {
                    c.add(
                        &here,
                        "app/icon",
                        format!("{rel} is {w}×{h}; an icon is square"),
                    );
                } else if w < least {
                    c.add(
                        &here,
                        "app/icon",
                        format!("{rel} is {w} pixels wide; the {role} icon is at least {least}"),
                    );
                }
                if role == "flat" && alpha {
                    c.add(&here, "app/icon", format!("{rel} has an alpha channel; the flat icon is opaque, as the stores want it"));
                }
            }
        }
    }
    if let Some(launch) = at(&app, "launch").filter(|v| truthy(Some(v))) {
        let background = text(at(launch, "background"));
        let mut known = false;
        for a in assets.iter().filter(|a| is(at(a, "format"), "dtcg")) {
            let full = ws.root.join(text(at(a, "path")));
            if !full.exists() {
                continue;
            }
            let mut node: Option<Json> = Some(
                serde_json::from_str(&read_text(&full)?)
                    .map_err(|e| format!("SyntaxError: {e}"))?,
            );
            for part in background.split('.') {
                node = match node {
                    Some(Json::Object(o)) => o.get(part).cloned(),
                    Some(Json::Array(a)) => part
                        .parse::<usize>()
                        .ok()
                        .filter(|_| sherpa_js::is_index(part))
                        .and_then(|x| a.get(x).cloned()),
                    _ => None,
                };
            }
            if node
                .as_ref()
                .and_then(|n| at(n, "$value"))
                .is_some_and(Json::is_string)
            {
                known = true;
                break;
            }
        }
        if !known {
            c.add(
                &[k("app"), k("launch"), k("background")],
                "app/launch",
                format!("the launch background {background} is not a colour token of the composition's assets"),
            );
        }
        if truthy(at(launch, "mark"))
            && !assets
                .iter()
                .any(|a| at(a, "id") == at(launch, "mark") && is(at(a, "format"), "png"))
        {
            c.add(
                &[k("app"), k("launch"), k("mark")],
                "app/launch",
                format!(
                    "the launch mark {} is not a png asset of the composition",
                    text(at(launch, "mark"))
                ),
            );
        }
    }
    Ok(())
}

/// A hook's ID word by word: at a lower case letter or digit followed by a capital, and at every run of other characters.
fn hook_words(id: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for ch in id.chars() {
        if !ch.is_ascii_alphanumeric() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
        } else {
            if ch.is_ascii_uppercase()
                && prev.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit())
                && !cur.is_empty()
            {
                words.push(std::mem::take(&mut cur));
            }
            cur.push(ch);
        }
        prev = Some(ch);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

fn check_platform_names(c: &mut Check) -> R<()> {
    let mut names: Vec<String> = PLATFORM_NAMES.iter().map(|s| s.to_string()).collect();
    for (_, pack) in &c.ws.packs {
        names.extend(
            arr(at(&pack.manifest, "names"))
                .iter()
                .map(|n| text(Some(n))),
        );
    }
    let source = format!("(?<![A-Za-z0-9])(?:{})(?![A-Za-z0-9])", names.join("|"));
    let pattern = sherpa_cel::regexp::compile(&source, false).ok_or_else(|| {
        format!("gap(0203): the platform names as JavaScript reads them: {source}")
    })?;
    let find = |s: &str| -> R<Option<String>> {
        pattern
            .find(s)
            .map(|m| m.map(|m| m.as_str().to_string()))
            .map_err(|e| format!("gap(0203): {e}"))
    };
    let d = c.data();
    let mut strings = Vec::new();
    l0_strings(&d, &mut Vec::new(), &mut strings);
    for (s, path) in strings {
        if let Some(hit) = find(&s)? {
            c.add(
                &path,
                "l0/platform-name",
                format!("\"{hit}\" is the name of a platform API; the core IR names no platform"),
            );
        }
    }
    for (n, hook) in arr(at(&d, "hooks")).iter().enumerate() {
        let id = match at(hook, "id") {
            None | Some(Json::Null) => String::new(),
            other => text(other),
        };
        let words = hook_words(&id);
        let cap = |w: &String| {
            let mut cs = w.chars();
            cs.next()
                .map(|f| f.to_ascii_uppercase().to_string() + cs.as_str())
                .unwrap_or_default()
        };
        let spaced = words.iter().map(cap).collect::<Vec<_>>().join(" ");
        let word = words
            .iter()
            .find(|w| HOOK_PLATFORM_WORDS.contains(&w.to_lowercase().as_str()))
            .cloned();
        let named = match find(&spaced)? {
            Some(h) => Some(h),
            None => find(&words.iter().map(cap).collect::<String>())?,
        };
        if let Some(carried) = word.or(named) {
            c.add(
                &[k("hooks"), i(n), k("id")],
                "l0/platform-name",
                format!("the hook {id} carries \"{carried}\", the name of a platform; a hook is named for what it refines, not where"),
            );
        }
    }
    Ok(())
}

fn check_uses(c: &mut Check) {
    let d = c.data();
    for (n, requirement) in arr(at(&d, "requires")).iter().enumerate() {
        let uses: Vec<Json> = arr(at(requirement, "uses")).to_vec();
        let alias = text(at(requirement, "as"));
        let used = c
            .used
            .iter()
            .find(|(a, _)| *a == alias)
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        let provider = at(requirement, "ir")
            .and_then(Json::as_str)
            .and_then(|id| c.ws.file(id));
        for name in &used {
            if let Some(p) = &provider
                && provided_kind(p.data(), name).is_none_or(|x| x.is_empty())
            {
                continue;
            }
            if !uses.iter().any(|u| is(Some(u), name)) {
                c.add(
                    &[k("requires"), i(n), k("uses")],
                    "link/undeclared-use",
                    format!("the file uses {alias}.{name} and does not list it in \"uses\""),
                );
            }
        }
        for (j, name) in uses.iter().enumerate() {
            let nm = text(Some(name));
            let is_used = name.as_str().is_some_and(|s| used.iter().any(|u| u == s));
            if !is_used
                && c.file.kind != "composition"
                && let Some(p) = &provider
                && provided_kind(p.data(), &nm).as_deref() != Some("type")
            {
                c.add(
                    &[k("requires"), i(n), k("uses"), i(j)],
                    "link/unused",
                    format!("the file lists {alias}.{nm} in \"uses\" and does not use it"),
                );
            }
        }
    }
}

fn check_size(c: &mut Check) {
    let budget = get(
        get(c.ws.config.as_ref(), "limits"),
        "implementerContextTokens",
    )
    .filter(|v| !v.is_null())
    .map(|v| v.as_f64().unwrap_or(f64::NAN))
    .unwrap_or(DEFAULT_CONTEXT_TOKENS);
    let tokens = (sherpa_js::utf16_len(&c.file.source.text) as f64 / 4.0).ceil();
    if tokens > budget {
        c.add(
            &[],
            "budget/size",
            format!(
                "the IR with its snapshots is about {} tokens, over the implementer's budget of {}: it must be split",
                sherpa_js::js_number(tokens),
                sherpa_js::js_number(budget)
            ),
        );
    }
}

fn check_frozen(c: &mut Check) {
    if !is(c.file.get("status"), "frozen") {
        return;
    }
    let record = c.file.get("frozen").filter(|v| truthy(Some(v)));
    let Some(record) = record else {
        return c.add(&[k("status")], "freeze/record", "the file says it is frozen and has no freeze record; only a flow's green light freezes".into());
    };
    if !is(at(record, "hash"), &ir_hash(c.file.data())) {
        c.add(
            &[],
            "freeze/changed",
            format!(
                "{} {} is frozen and its content has changed; a change needs a new version (\"sherpa ir bump\")",
                c.file.id, c.file.version
            ),
        );
    }
}

/// Layer 1 of G2 for one file.
pub fn check_file(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Vec<Diagnostic>> {
    let mut c = Check::new(ws, file);
    c.out.extend(link_file(ws, file));
    match file.kind.as_str() {
        "domain" => check_domain(&mut c),
        "port" => check_port(&mut c)?,
        "feature" => check_feature(&mut c)?,
        "composition" => check_composition(&mut c),
        _ => {}
    }
    check_assets(&mut c)?;
    check_app(&mut c)?;
    check_ladder(&mut c)?;
    check_platform_names(&mut c)?;
    check_uses(&mut c);
    check_size(&mut c);
    check_frozen(&mut c);
    c.out.extend(check_provenance(ws, file)?);

    if file.kind == "feature" && !has_errors(&c.out) {
        let scenarios = arr(file.get("scenarios")).to_vec();
        for result in run_scenarios(ws, file)? {
            if at(&result, "ok") == Some(&Json::Bool(true)) {
                continue;
            }
            let index = scenarios
                .iter()
                .position(|s| at(s, "id") == at(&result, "id"));
            let index = index
                .map(|x| Part::Index(x as f64))
                .unwrap_or(Part::Index(-1.0));
            let failure = at(&result, "failure");
            let step = get(failure, "step").and_then(Json::as_f64).unwrap_or(-1.0);
            let path = if step >= 0.0 {
                vec![k("scenarios"), index, k("steps"), Part::Index(step)]
            } else {
                vec![k("scenarios"), index]
            };
            c.add(
                &path,
                "scenario/fails",
                format!(
                    "the scenario {} fails: {}",
                    text(at(&result, "id")),
                    text(get(failure, "message"))
                ),
            );
        }
    }
    if !has_errors(&c.out) {
        let more = check_version(ws, file)?;
        c.out.extend(more);
    }
    Ok(c.out)
}

/// Layer 1 of G2 for the whole project.
pub fn check_workspace(ws: &Rc<Workspace>) -> R<Vec<Diagnostic>> {
    let mut out = ws.diagnostics.clone();
    for file in &ws.files {
        out.extend(check_file(ws, file)?);
    }
    out.extend(crate::app::delivery_choice_problems(ws)?);
    Ok(out)
}
