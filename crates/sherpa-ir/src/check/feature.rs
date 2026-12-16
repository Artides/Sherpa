//! Feature files (FS-IR-39…55).

use std::collections::{BTreeMap, BTreeSet};

use sherpa_expr::{TypeExpr, TypePlace};

use super::machine::{self, Flavour, MachineView};
use super::{Checker, args};
use crate::model::common::Field;
use crate::model::feature::{
    Answer, Effect, FeatureBody, Node, Route, RouteKind, Scenario, ScenarioStep, Screen, Start,
    Step, UseCase,
};
use crate::model::machine::Send;
use crate::model::{Doc, IrFile};
use crate::names::NameKind;
use crate::report::join;

pub(crate) fn check(c: &mut Checker<'_>, d: &Doc<FeatureBody>) {
    let body = &d.body;
    c.namespace();
    let errors: BTreeSet<&str> = body.errors.iter().map(|e| e.meta.id.as_str()).collect();
    let mut ended = BTreeSet::new();
    for (i, u) in body.use_cases.iter().enumerate() {
        use_case(c, &join("/useCases", i), u, &errors);
        ended.extend(u.errors.iter().map(String::as_str));
    }
    for (i, e) in body.errors.iter().enumerate() {
        c.fields(&join(&join("/errors", i), "fields"), &e.fields);
        if !ended.contains(e.meta.id.as_str()) {
            c.error(
                "ir/error/unused",
                &join("/errors", i),
                &[("error", &e.meta.id)],
            );
        }
    }
    let mut navigated = BTreeSet::new();
    let mut views = BTreeMap::new();
    for (i, s) in body.screens.iter().enumerate() {
        let at = join("/screens", i);
        navigated.extend(screen(c, &at, s, body));
        let mut nodes = BTreeMap::new();
        collect_nodes(
            &s.view.nodes,
            &join(&join(&at, "view"), "nodes"),
            &mut nodes,
            c,
        );
        views.insert(s.meta.id.as_str(), nodes);
    }
    navigation(c, body, &navigated);
    strings(c, body);
    scenarios(c, body, &views);
    let ids = super::feature_ids(&c.entry.data);
    for (i, nf) in body.non_functional.iter().enumerate() {
        for (j, a) in nf.criterion.applies_to.iter().enumerate() {
            if !ids.contains(a.as_str()) {
                c.error(
                    "ir/ref/unresolved",
                    &join(
                        &join(&join(&join("/nonFunctional", i), "criterion"), "appliesTo"),
                        j,
                    ),
                    &[("name", a)],
                );
            }
        }
    }
    for (i, dz) in body.discretion.iter().enumerate() {
        for (j, a) in dz.scope.iter().enumerate() {
            if !ids.contains(a.as_str()) {
                c.error(
                    "ir/ref/unresolved",
                    &join(&join(&join("/discretion", i), "scope"), j),
                    &[("name", a)],
                );
            }
        }
    }
    for (i, h) in body.hooks.iter().enumerate() {
        let at = join(&join("/hooks", i), "at");
        let ok = match &h.at {
            crate::model::feature::HookAt::Node(n) => views
                .get(n.screen.as_str())
                .is_some_and(|v| v.contains_key(n.node.as_str())),
            crate::model::feature::HookAt::Moment(m) => views.contains_key(m.screen.as_str()),
        };
        if !ok {
            c.error("ir/hook/at", &at, &[]);
        }
    }
}

fn port_operation<'a>(file: &'a IrFile, name: &str) -> Option<&'a crate::model::port::Operation> {
    match file {
        IrFile::Port(p) => p.body.operations.iter().find(|o| o.meta.id == name),
        _ => None,
    }
}

/// FS-IR-40…42: a use case's steps, the errors it can end with, and what it maps.
fn use_case(c: &mut Checker<'_>, at: &str, u: &UseCase, feature_errors: &BTreeSet<&str>) {
    c.fields(&join(at, "input"), &u.input);
    c.type_expr(&join(at, "output"), &u.output, TypePlace::Output);
    c.unique(&join(at, "steps"), u.steps.iter().map(Step::meta));
    c.unique(
        &join(at, "preconditions"),
        u.preconditions.iter().map(|x| &x.meta),
    );
    c.unique(
        &join(at, "postconditions"),
        u.postconditions.iter().map(|x| &x.meta),
    );
    let steps = join(at, "steps");
    let ends = steps_of(c, &steps, u);
    // FS-IR-42: the last step returns and nothing follows a return.
    match u.steps.iter().position(|s| matches!(s, Step::Return(_))) {
        Some(i) if i + 1 == u.steps.len() => {}
        Some(i) => c.error("ir/usecase/return", &join(&steps, i + 1), &[]),
        None => c.error("ir/usecase/return", &steps, &[]),
    }
    let declared: BTreeSet<&str> = u.errors.iter().map(String::as_str).collect();
    let mut reached = BTreeSet::new();
    for (error, pointer) in &ends {
        if !feature_errors.contains(error.as_str()) || !declared.contains(error.as_str()) {
            c.error(
                "ir/ref/unresolved",
                pointer,
                &[("name", error), ("expected", "error of the use case")],
            );
        }
        reached.insert(error.as_str());
    }
    for (i, e) in u.errors.iter().enumerate() {
        let ep = join(&join(at, "errors"), i);
        if !feature_errors.contains(e.as_str()) {
            c.error(
                "ir/ref/unresolved",
                &ep,
                &[("name", e), ("expected", "error")],
            );
        } else if !reached.contains(e.as_str()) && !through_failed(c, u) {
            c.error("ir/usecase/unused-error", &ep, &[("error", e)]);
        }
    }
}

/// Whether a step of the use case reaches a provider whose requirement failed to link: what it can
/// raise is unknown, so no error is reported unused (FS-IR-05).
fn through_failed(c: &Checker<'_>, u: &UseCase) -> bool {
    u.steps.iter().any(|s| {
        let target = match s {
            Step::Call(call) => &call.operation,
            Step::Apply(apply) => &apply.machine,
            _ => return false,
        };
        target
            .split_once('.')
            .is_some_and(|(alias, _)| c.failed(alias))
    })
}

fn canonical(text: &str, place: TypePlace) -> Option<String> {
    TypeExpr::parse(text, place).ok().map(|t| t.to_string())
}

fn params_of<'m>(s: &'m Screen, event: &str) -> Option<&'m [Field]> {
    s.machine
        .events
        .iter()
        .find(|e| e.meta.id == event)
        .map(|e| e.params.as_slice())
}

/// FS-IR-44…46: a screen's types, machine, effects and view. Returns the routes its machine asks for.
fn screen<'b>(c: &mut Checker<'_>, at: &str, s: &'b Screen, body: &'b FeatureBody) -> Vec<&'b str> {
    c.fields(&join(at, "params"), &s.params);
    c.unique(&join(at, "fields"), s.fields.iter().map(|f| &f.meta));
    for (i, f) in s.fields.iter().enumerate() {
        c.type_expr(
            &join(&join(&join(at, "fields"), i), "type"),
            &f.ty,
            TypePlace::Value,
        );
    }
    c.unique(&join(at, "derived"), s.derived.iter().map(|f| &f.meta));
    for (i, f) in s.derived.iter().enumerate() {
        c.type_expr(
            &join(&join(&join(at, "derived"), i), "type"),
            &f.ty,
            TypePlace::Value,
        );
    }
    let mp = join(at, "machine");
    c.unique(
        &join(&mp, "events"),
        s.machine.events.iter().map(|e| &e.meta),
    );
    for (i, e) in s.machine.events.iter().enumerate() {
        c.fields(&join(&join(&join(&mp, "events"), i), "params"), &e.params);
    }
    let view = MachineView {
        pointer: mp.clone(),
        initial: &s.machine.initial,
        states: &s.machine.states,
        events: s
            .machine
            .events
            .iter()
            .map(|e| e.meta.id.as_str())
            .collect(),
        transitions: &s.machine.transitions,
        ignored: &s.machine.ignored,
        flavour: Flavour::Screen,
    };
    machine::check(c, &view);
    let fields: BTreeSet<&str> = s.fields.iter().map(|f| f.meta.id.as_str()).collect();
    let mut routes = Vec::new();
    for (i, t) in s.machine.transitions.iter().enumerate() {
        let tp = join(&join(&mp, "transitions"), i);
        for key in t.assign.keys() {
            if !fields.contains(key.as_str()) {
                c.error(
                    "ir/ref/unresolved",
                    &join(&join(&tp, "assign"), key),
                    &[("name", key), ("expected", "field")],
                );
            }
        }
        for (j, e) in t.effects.iter().enumerate() {
            routes.extend(effect(c, &join(&join(&tp, "effects"), j), e, s, body));
        }
    }
    for (i, st) in s.machine.states.iter().enumerate() {
        for (j, e) in st.entry.iter().enumerate() {
            routes.extend(effect(
                c,
                &join(&join(&join(&join(&mp, "states"), i), "entry"), j),
                e,
                s,
                body,
            ));
        }
    }
    view_nodes(c, &join(&join(at, "view"), "nodes"), &s.view.nodes, s);
    routes
}

/// FS-IR-45: a `run` names a use case and handles its outcome; a `navigate` and an `exit` start
/// at this screen.
fn effect<'b>(
    c: &mut Checker<'_>,
    at: &str,
    requested: &'b Effect,
    screen: &Screen,
    body: &'b FeatureBody,
) -> Option<&'b str> {
    match requested {
        Effect::Navigate(route) => {
            match body.navigation.routes.iter().find(|r| r.meta.id == *route) {
                None => c.error(
                    "ir/ref/unresolved",
                    &join(at, "navigate"),
                    &[("name", route), ("expected", "route")],
                ),
                Some(r) if r.from != screen.meta.id => {
                    c.error("ir/route/from", &join(at, "navigate"), &[("route", route)]);
                }
                Some(_) => {}
            }
            Some(route.as_str())
        }
        Effect::Exit(exit) => {
            let xp = join(at, "exit");
            match body.navigation.exits.iter().find(|x| x.meta.id == exit.id) {
                None => c.error(
                    "ir/ref/unresolved",
                    &join(&xp, "id"),
                    &[("name", &exit.id), ("expected", "exit")],
                ),
                Some(x) => {
                    if x.from != screen.meta.id {
                        c.error("ir/route/from", &join(&xp, "id"), &[("route", &exit.id)]);
                    }
                    let names: Vec<&str> = x.params.iter().map(|p| p.meta.id.as_str()).collect();
                    args(c, &join(&xp, "with"), exit.with.keys(), &names);
                }
            }
            Some(exit.id.as_str())
        }
        Effect::Run(run) => {
            let rp = join(at, "run");
            let Some(target) = body.use_cases.iter().find(|x| x.meta.id == run.use_case) else {
                c.error(
                    "ir/ref/unresolved",
                    &join(&rp, "useCase"),
                    &[("name", &run.use_case), ("expected", "use case")],
                );
                return None;
            };
            let inputs: Vec<&str> = target.input.iter().map(|f| f.meta.id.as_str()).collect();
            args(c, &join(&rp, "with"), run.with.keys(), &inputs);
            let unit = target.output == "unit";
            let output = canonical(&target.output, TypePlace::Output);
            match &run.on_success {
                None if !(unit && target.errors.is_empty()) => {
                    c.error("ir/effect/unhandled", &rp, &[("missing", "onSuccess")]);
                }
                None => {}
                Some(ev) => match params_of(screen, ev) {
                    None => c.error(
                        "ir/effect/unhandled",
                        &join(&rp, "onSuccess"),
                        &[("event", ev)],
                    ),
                    Some(params) => {
                        let ok = if unit {
                            params.is_empty()
                        } else {
                            matches!(params, [p] if p.meta.id == "result" && canonical(&p.ty, TypePlace::Value) == output)
                        };
                        if !ok {
                            c.error(
                                "ir/effect/event-shape",
                                &join(&rp, "onSuccess"),
                                &[("event", ev)],
                            );
                        }
                    }
                },
            }
            match &run.on_failure {
                None if !target.errors.is_empty() => {
                    c.error("ir/effect/unhandled", &rp, &[("missing", "onFailure")]);
                }
                None => {}
                Some(ev) => match params_of(screen, ev) {
                    None => c.error(
                        "ir/effect/unhandled",
                        &join(&rp, "onFailure"),
                        &[("event", ev)],
                    ),
                    Some(params) => {
                        if !matches!(params, [p] if p.meta.id == "error" && p.ty == "string") {
                            c.error(
                                "ir/effect/event-shape",
                                &join(&rp, "onFailure"),
                                &[("event", ev)],
                            );
                        }
                    }
                },
            }
            None
        }
    }
}

fn collect_nodes<'n>(
    nodes: &'n [Node],
    pointer: &str,
    out: &mut BTreeMap<&'n str, String>,
    c: &mut Checker<'_>,
) {
    for (i, n) in nodes.iter().enumerate() {
        let tag = node_tag(n);
        let at = join(&join(pointer, i), tag);
        let id = n.meta().id.as_str();
        if out.contains_key(id) {
            c.error("ir/ids/unique", &join(&at, "id"), &[("id", id)]);
        } else {
            out.insert(id, at.clone());
        }
        collect_nodes(n.children(), &join(&at, "children"), out, c);
    }
}

pub(super) const fn node_tag(n: &Node) -> &'static str {
    n.tag()
}

/// FS-IR-46: a node's `send` names an event of the machine with the right params.
fn view_nodes(c: &mut Checker<'_>, pointer: &str, nodes: &[Node], s: &Screen) {
    for (i, n) in nodes.iter().enumerate() {
        let at = join(&join(pointer, i), node_tag(n));
        let send: Option<&Send> = match n {
            Node::Input(x) => Some(&x.send),
            Node::Action(x) => Some(&x.send),
            _ => None,
        };
        if let Some(send) = send {
            let sp = join(&at, "send");
            match params_of(s, &send.event) {
                None => c.error(
                    "ir/machine/unknown-event",
                    &join(&sp, "event"),
                    &[("event", &send.event)],
                ),
                Some(params) => {
                    if let Node::Input(_) = n {
                        if !matches!(params, [p] if p.meta.id == "value" && p.ty == "string") {
                            c.error(
                                "ir/effect/event-shape",
                                &join(&sp, "event"),
                                &[("event", &send.event)],
                            );
                        }
                    } else {
                        let names: Vec<&str> = params.iter().map(|p| p.meta.id.as_str()).collect();
                        args(c, &join(&sp, "with"), send.with.keys(), &names);
                    }
                }
            }
        }
        view_nodes(c, &join(&at, "children"), n.children(), s);
    }
}

/// FS-IR-47, FS-IR-48: entries, routes and exits; every screen reachable, every route asked for.
fn navigation(c: &mut Checker<'_>, body: &FeatureBody, navigated: &BTreeSet<&str>) {
    let screens: BTreeMap<&str, &Screen> = body
        .screens
        .iter()
        .map(|s| (s.meta.id.as_str(), s))
        .collect();
    let typed = |fields: &[Field]| -> BTreeSet<(String, Option<String>)> {
        fields
            .iter()
            .map(|f| (f.meta.id.clone(), canonical(&f.ty, TypePlace::Value)))
            .collect()
    };
    let mut reachable = BTreeSet::new();
    for (i, e) in body.navigation.entries.iter().enumerate() {
        let at = join("/navigation/entries", i);
        c.fields(&join(&at, "params"), &e.params);
        match screens.get(e.screen.as_str()) {
            None => c.error(
                "ir/ref/unresolved",
                &join(&at, "screen"),
                &[("name", &e.screen), ("expected", "screen")],
            ),
            Some(s) => {
                reachable.insert(e.screen.as_str());
                if typed(&e.params) != typed(&s.params) {
                    c.error("ir/route/params", &join(&at, "params"), &[]);
                }
            }
        }
    }
    for (i, r) in body.navigation.routes.iter().enumerate() {
        route(
            c,
            &join("/navigation/routes", i),
            r,
            &screens,
            navigated,
            &mut reachable,
        );
    }
    for (i, x) in body.navigation.exits.iter().enumerate() {
        let at = join("/navigation/exits", i);
        c.fields(&join(&at, "params"), &x.params);
        if !screens.contains_key(x.from.as_str()) {
            c.error(
                "ir/ref/unresolved",
                &join(&at, "from"),
                &[("name", &x.from), ("expected", "screen")],
            );
        }
        if !navigated.contains(x.meta.id.as_str()) {
            c.error("ir/route/unused", &at, &[("route", &x.meta.id)]);
        }
    }
    for (i, s) in body.screens.iter().enumerate() {
        if !reachable.contains(s.meta.id.as_str()) {
            c.error(
                "ir/route/unreachable",
                &join("/screens", i),
                &[("screen", &s.meta.id)],
            );
        }
    }
}

/// FS-IR-49: every text named is a declared key, with the placeholders its key declares.
fn strings(c: &mut Checker<'_>, body: &FeatureBody) {
    let keys: BTreeMap<&str, Vec<&str>> = body
        .strings
        .iter()
        .flat_map(|s| s.keys.iter())
        .map(|k| (k.id.as_str(), k.args.iter().map(String::as_str).collect()))
        .collect();
    if let Some(s) = &body.strings {
        c.unique("/strings/keys", std::iter::empty());
        let mut seen = BTreeSet::new();
        for (i, k) in s.keys.iter().enumerate() {
            if !seen.insert(k.id.as_str()) {
                c.error(
                    "ir/ids/unique",
                    &join(&join("/strings/keys", i), "id"),
                    &[("id", &k.id)],
                );
            }
        }
        let catalog = c
            .entry
            .ir
            .header()
            .assets
            .iter()
            .find(|a| a.meta.id == s.catalog);
        if !catalog.is_some_and(|a| a.format == crate::model::header::AssetFormat::Strings) {
            c.error(
                "ir/ref/unresolved",
                "/strings/catalog",
                &[("name", &s.catalog), ("expected", "strings asset")],
            );
        }
    }
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut named: Vec<(String, String, Option<Vec<String>>)> = Vec::new();
    for (i, e) in body.errors.iter().enumerate() {
        named.push((
            e.outcome.message.clone(),
            join(&join(&join("/errors", i), "outcome"), "message"),
            None,
        ));
    }
    for (i, s) in body.screens.iter().enumerate() {
        let vp = join(&join("/screens", i), "view");
        named.push((s.view.title.clone(), join(&vp, "title"), None));
        texts_of(&s.view.nodes, &join(&vp, "nodes"), &mut named);
    }
    for (key, pointer, given) in named {
        match keys.get(key.as_str()) {
            None => c.error(
                "ir/ref/unresolved",
                &pointer,
                &[("name", &key), ("expected", "text key")],
            ),
            Some(declared) => {
                if let Some(given) = given {
                    args(c, &pointer_of_args(&pointer), given.iter(), declared);
                }
            }
        }
        used.insert(key);
    }
    if let Some(s) = &body.strings {
        for (i, k) in s.keys.iter().enumerate() {
            if !used.contains(&k.id) {
                c.warning(
                    "ir/strings/unused",
                    &join("/strings/keys", i),
                    &[("key", &k.id)],
                );
            }
        }
    }
}

/// The pointer of the `args` beside a text key's pointer (`…/text` → `…/args`, `…/label` → `…/labelArgs`).
fn pointer_of_args(pointer: &str) -> String {
    pointer.strip_suffix("/label").map_or_else(
        || {
            pointer
                .strip_suffix("/text")
                .map_or_else(|| pointer.to_owned(), |p| format!("{p}/args"))
        },
        |p| format!("{p}/labelArgs"),
    )
}

/// The text keys a view names: `(key, pointer, given placeholders)`; `None` where a key takes none.
fn texts_of(nodes: &[Node], pointer: &str, out: &mut Vec<(String, String, Option<Vec<String>>)>) {
    for (i, n) in nodes.iter().enumerate() {
        let at = join(&join(pointer, i), node_tag(n));
        let mut text = |key: &str, field: &str, given: Option<Vec<String>>| {
            out.push((key.to_owned(), join(&at, field), given));
        };
        let accessibility = match n {
            Node::Text(x) => {
                if let Some(t) = &x.text {
                    text(t, "text", Some(x.args.keys().cloned().collect()));
                }
                x.when.accessibility.as_ref()
            }
            Node::Input(x) => {
                text(&x.text, "text", Some(Vec::new()));
                if let Some(e) = &x.error {
                    out.push((
                        e.text.clone(),
                        join(&join(&at, "error"), "text"),
                        Some(Vec::new()),
                    ));
                }
                x.when.accessibility.as_ref()
            }
            Node::Action(x) => {
                text(&x.text, "text", Some(Vec::new()));
                x.when.accessibility.as_ref()
            }
            Node::Message(x) => {
                text(&x.text, "text", Some(x.args.keys().cloned().collect()));
                x.when.accessibility.as_ref()
            }
            Node::List(x) => x.when.accessibility.as_ref(),
            Node::Group(x) => x.when.accessibility.as_ref(),
            Node::Progress(x) => Some(&x.accessibility),
        };
        if let Some(a) = accessibility {
            let ap = join(&at, "accessibility");
            if let Some(l) = &a.label {
                out.push((
                    l.clone(),
                    join(&ap, "label"),
                    Some(a.label_args.keys().cloned().collect()),
                ));
            }
            if let Some(h) = &a.hint {
                out.push((h.clone(), join(&ap, "hint"), Some(Vec::new())));
            }
        }
        texts_of(n.children(), &join(&at, "children"), out);
    }
}

/// FS-IR-50, FS-IR-51: scenarios name what exists, and every use case and error is covered.
fn scenarios(
    c: &mut Checker<'_>,
    body: &FeatureBody,
    views: &BTreeMap<&str, BTreeMap<&str, String>>,
) {
    c.unique("/scenarios", body.scenarios.iter().map(|s| &s.meta));
    let mut covered = BTreeSet::new();
    let coverable: BTreeSet<&str> = body
        .use_cases
        .iter()
        .map(|u| u.meta.id.as_str())
        .chain(body.errors.iter().map(|e| e.meta.id.as_str()))
        .collect();
    for (i, sc) in body.scenarios.iter().enumerate() {
        scenario(
            c,
            &join("/scenarios", i),
            sc,
            body,
            views,
            &coverable,
            &mut covered,
        );
    }
    for (i, u) in body.use_cases.iter().enumerate() {
        if !covered.contains(u.meta.id.as_str()) {
            c.error(
                "ir/scenario/coverage",
                &join("/useCases", i),
                &[("uncovered", &u.meta.id)],
            );
        }
    }
    for (i, e) in body.errors.iter().enumerate() {
        if !covered.contains(e.meta.id.as_str()) {
            c.error(
                "ir/scenario/coverage",
                &join("/errors", i),
                &[("uncovered", &e.meta.id)],
            );
        }
    }
}

/// The steps of a use case (FS-IR-40, FS-IR-41): returns the errors its steps can end with, and where.
fn steps_of(c: &mut Checker<'_>, steps: &str, u: &UseCase) -> Vec<(String, String)> {
    let mut ends: Vec<(String, String)> = Vec::new();
    for (i, step) in u.steps.iter().enumerate() {
        let sp = join(steps, i);
        match step {
            Step::Check(s) => {
                let sp = join(&sp, "check");
                if let Some(ty) = &s.ty {
                    c.type_expr(&join(&sp, "type"), ty, TypePlace::Value);
                }
                ends.push((s.otherwise.clone(), join(&sp, "else")));
            }
            Step::Let(s) => {
                c.type_expr(&join(&join(&sp, "let"), "type"), &s.ty, TypePlace::Value);
            }
            Step::Call(s) => {
                let sp = join(&sp, "call");
                let Some((provider, name)) =
                    c.reference(&join(&sp, "operation"), &s.operation, NameKind::Operation)
                else {
                    continue;
                };
                let Some(op) = port_operation(provider, &name) else {
                    continue;
                };
                let inputs: Vec<&str> = op.input.iter().map(|f| f.meta.id.as_str()).collect();
                args(c, &join(&sp, "with"), s.with.keys(), &inputs);
                let raised: BTreeSet<&str> = op.raises.iter().map(|r| r.error.as_str()).collect();
                for r in &raised {
                    if !s.errors.contains_key(*r) {
                        c.error(
                            "ir/usecase/unmapped-error",
                            &join(&sp, "errors"),
                            &[("error", r)],
                        );
                    }
                }
                for (key, mapped) in &s.errors {
                    let kp = join(&join(&sp, "errors"), key);
                    if !raised.contains(key.as_str()) {
                        c.error(
                            "ir/ref/unresolved",
                            &kp,
                            &[("name", key), ("expected", "error the operation raises")],
                        );
                    }
                    ends.push((mapped.clone(), kp));
                }
            }
            Step::Apply(s) => {
                let sp = join(&sp, "apply");
                if let Some((provider, name)) =
                    c.reference(&join(&sp, "machine"), &s.machine, NameKind::Lifecycle)
                    && let IrFile::Domain(dom) = provider
                    && let Some(l) = dom.body.lifecycles.iter().find(|l| l.meta.id == name)
                    && !l.machine.events.iter().any(|e| e.meta.id == s.event)
                {
                    c.error(
                        "ir/machine/unknown-event",
                        &join(&sp, "event"),
                        &[("event", &s.event)],
                    );
                }
                ends.push((s.otherwise.clone(), join(&sp, "else")));
            }
            Step::Return(_) => {}
        }
    }
    ends
}

/// One route (FS-IR-47): its screens exist, its params fit, and the screen machine asks for it (FS-IR-48).
fn route<'b>(
    c: &mut Checker<'_>,
    at: &str,
    r: &'b Route,
    screens: &BTreeMap<&str, &Screen>,
    navigated: &BTreeSet<&str>,
    reachable: &mut BTreeSet<&'b str>,
) {
    if !screens.contains_key(r.from.as_str()) {
        c.error(
            "ir/ref/unresolved",
            &join(at, "from"),
            &[("name", &r.from), ("expected", "screen")],
        );
    }
    let Some(target) = screens.get(r.to.as_str()) else {
        c.error(
            "ir/ref/unresolved",
            &join(at, "to"),
            &[("name", &r.to), ("expected", "screen")],
        );
        return;
    };
    match r.kind {
        RouteKind::Push | RouteKind::Modal => {
            reachable.insert(r.to.as_str());
            if r.on_arrive.is_some() {
                c.error("ir/route/params", &join(at, "onArrive"), &[]);
            }
            let names: Vec<&str> = target.params.iter().map(|p| p.meta.id.as_str()).collect();
            args(c, &join(at, "params"), r.params.keys(), &names);
        }
        RouteKind::Back => {
            if !r.params.is_empty() {
                c.error("ir/route/params", &join(at, "params"), &[]);
            }
            if let Some(arrive) = &r.on_arrive {
                match params_of(target, &arrive.event) {
                    None => c.error(
                        "ir/machine/unknown-event",
                        &join(&join(at, "onArrive"), "event"),
                        &[("event", &arrive.event)],
                    ),
                    Some(params) => {
                        let names: Vec<&str> = params.iter().map(|p| p.meta.id.as_str()).collect();
                        args(
                            c,
                            &join(&join(at, "onArrive"), "with"),
                            arrive.with.keys(),
                            &names,
                        );
                    }
                }
            }
        }
    }
    if !navigated.contains(r.meta.id.as_str()) {
        c.error("ir/route/unused", at, &[("route", &r.meta.id)]);
    }
}

/// One scenario (FS-IR-50): what it covers, starts at, answers and expects exists.
fn scenario<'b>(
    c: &mut Checker<'_>,
    at: &str,
    sc: &'b Scenario,
    body: &FeatureBody,
    views: &BTreeMap<&str, BTreeMap<&str, String>>,
    coverable: &BTreeSet<&str>,
    covered: &mut BTreeSet<&'b str>,
) {
    let id = &sc.meta.id;
    if id.len() > 4 && id.starts_with("walk") && id[4..].bytes().all(|b| b.is_ascii_digit()) {
        c.error("ir/scenario/reserved-id", &join(at, "id"), &[("id", id)]);
    }
    for (j, cv) in sc.covers.iter().enumerate() {
        if coverable.contains(cv.as_str()) {
            covered.insert(cv.as_str());
        } else {
            c.error(
                "ir/ref/unresolved",
                &join(&join(at, "covers"), j),
                &[("name", cv), ("expected", "use case or error")],
            );
        }
    }
    match &sc.start {
        Start::Entry(e) => {
            if !body.navigation.entries.iter().any(|x| x.meta.id == *e) {
                c.error(
                    "ir/ref/unresolved",
                    &join(&join(at, "start"), "entry"),
                    &[("name", e), ("expected", "entry")],
                );
            }
        }
        Start::Screen(s) => match body.screens.iter().find(|x| x.meta.id == s.id) {
            None => c.error(
                "ir/ref/unresolved",
                &join(&join(&join(at, "start"), "screen"), "id"),
                &[("name", &s.id), ("expected", "screen")],
            ),
            Some(screen) => {
                let names: Vec<&str> = screen.params.iter().map(|p| p.meta.id.as_str()).collect();
                args(
                    c,
                    &join(&join(&join(at, "start"), "screen"), "with"),
                    s.with.keys(),
                    &names,
                );
            }
        },
    }
    for (j, p) in sc.ports.iter().enumerate() {
        let pp = join(&join(at, "ports"), j);
        let Some((provider, name)) =
            c.reference(&join(&pp, "operation"), &p.operation, NameKind::Operation)
        else {
            continue;
        };
        if let (Answer::Fails(e), Some(op)) = (&p.answer, port_operation(provider, &name))
            && !op.raises.iter().any(|r| r.error == *e)
        {
            c.error(
                "ir/ref/unresolved",
                &join(&join(&pp, "answer"), "fails"),
                &[("name", e), ("expected", "error the operation raises")],
            );
        }
    }
    for (j, step) in sc.steps.iter().enumerate() {
        if let ScenarioStep::Back(_) = step {
            c.error("ir/scenario/back", &join(&join(at, "steps"), j), &[]);
        }
        let ScenarioStep::Expect(x) = step else {
            continue;
        };
        let xp = join(&join(&join(at, "steps"), j), "expect");
        let Some(screen) = body.screens.iter().find(|s| s.meta.id == x.screen) else {
            c.error(
                "ir/ref/unresolved",
                &join(&xp, "screen"),
                &[("name", &x.screen), ("expected", "screen")],
            );
            continue;
        };
        if !screen.machine.states.iter().any(|s| s.meta.id == x.state) {
            c.error(
                "ir/machine/unknown-state",
                &join(&xp, "state"),
                &[("state", &x.state)],
            );
        }
        let nodes = views.get(x.screen.as_str());
        for (key, list) in [("visible", &x.visible), ("hidden", &x.hidden)] {
            for (k, n) in list.iter().enumerate() {
                if !nodes.is_some_and(|v| v.contains_key(n.as_str())) {
                    c.error(
                        "ir/ref/unresolved",
                        &join(&join(&xp, key), k),
                        &[("name", n), ("expected", "node")],
                    );
                }
            }
        }
    }
}
