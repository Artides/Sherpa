//! Composition files (FS-IR-56…60).

use std::collections::{BTreeMap, BTreeSet};

use super::{Checker, args};
use crate::model::composition::CompositionBody;
use crate::model::feature::{Expect, Node, ScenarioStep, Start};
use crate::model::header::{AssetFormat, Header};
use crate::model::{Doc, IrFile};
use crate::names::NameKind;
use crate::report::join;

/// The composed features, by alias.
type Composed<'s> = BTreeMap<String, &'s IrFile>;

fn entry_params(file: &IrFile, name: &str) -> Vec<String> {
    match file {
        IrFile::Feature(f) => f
            .body
            .navigation
            .entries
            .iter()
            .find(|e| e.meta.id == name)
            .map_or_else(Vec::new, |e| {
                e.params.iter().map(|p| p.meta.id.clone()).collect()
            }),
        _ => Vec::new(),
    }
}

/// The alias of a `feature.Name` reference.
fn feature_of(text: &str) -> Option<String> {
    text.split_once('.').map(|(alias, _)| alias.to_owned())
}

pub(crate) fn check(c: &mut Checker<'_>, d: &Doc<CompositionBody>) {
    app(c, &d.body, &d.header);
    let composed = features(c, &d.body);
    navigation(c, &d.body, &composed);
    wiring(c, &d.body, &composed);
    journeys(c, &d.body, &composed);
}

/// FS-IR-86: what each journey covers, starts at, answers and expects exists; every link is
/// covered.
fn journeys(c: &mut Checker<'_>, body: &CompositionBody, composed: &Composed<'_>) {
    let links: BTreeSet<&str> = body.navigation.iter().map(|l| l.meta.id.as_str()).collect();
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    for (i, sc) in body.scenarios.iter().enumerate() {
        let at = join("/scenarios", i);
        let id = &sc.meta.id;
        if id.len() > 4 && id.starts_with("walk") && id[4..].bytes().all(|b| b.is_ascii_digit()) {
            c.error("ir/scenario/reserved-id", &join(&at, "id"), &[("id", id)]);
        }
        for (j, cv) in sc.covers.iter().enumerate() {
            if links.contains(cv.as_str()) {
                covered.insert(cv.as_str());
            } else {
                c.error(
                    "ir/ref/unresolved",
                    &join(&join(&at, "covers"), j),
                    &[("name", cv), ("expected", "link")],
                );
            }
        }
        match &sc.start {
            Start::Entry(e) if *e == body.entry.meta.id => {}
            Start::Entry(e) => c.error(
                "ir/ref/unresolved",
                &join(&join(&at, "start"), "entry"),
                &[("name", e), ("expected", "the composition's entry")],
            ),
            Start::Screen(s) => c.error(
                "ir/ref/unresolved",
                &join(&join(&join(&at, "start"), "screen"), "id"),
                &[("name", &s.id), ("expected", "the composition's entry")],
            ),
        }
        for (j, p) in sc.ports.iter().enumerate() {
            let pp = join(&join(&at, "ports"), j);
            c.reference(&join(&pp, "operation"), &p.operation, NameKind::Operation);
        }
        for (j, step) in sc.steps.iter().enumerate() {
            if let ScenarioStep::Expect(x) = step {
                expect(
                    c,
                    &join(&join(&join(&at, "steps"), j), "expect"),
                    x,
                    composed,
                );
            }
        }
    }
    if links.is_empty() {
        return;
    }
    for (i, link) in body.navigation.iter().enumerate() {
        if !covered.contains(link.meta.id.as_str()) {
            c.error(
                "ir/scenario/coverage",
                &join("/navigation", i),
                &[("uncovered", &link.meta.id)],
            );
        }
    }
}

/// An `expect` of a journey: `alias.Screen` of a composed feature, one of its states and nodes.
fn expect(c: &mut Checker<'_>, xp: &str, x: &Expect, composed: &Composed<'_>) {
    let found = x.screen.split_once('.').and_then(|(alias, name)| {
        let IrFile::Feature(f) = composed.get(alias)? else {
            return None;
        };
        f.body.screens.iter().find(|s| s.meta.id == name)
    });
    let Some(screen) = found else {
        c.error(
            "ir/ref/unresolved",
            &join(xp, "screen"),
            &[
                ("name", &x.screen),
                ("expected", "screen of a composed feature"),
            ],
        );
        return;
    };
    if !screen.machine.states.iter().any(|s| s.meta.id == x.state) {
        c.error(
            "ir/machine/unknown-state",
            &join(xp, "state"),
            &[("state", &x.state)],
        );
    }
    let mut nodes = BTreeSet::new();
    collect_nodes(&screen.view.nodes, &mut nodes);
    for (key, list) in [("visible", &x.visible), ("hidden", &x.hidden)] {
        for (k, n) in list.iter().enumerate() {
            if !nodes.contains(n.as_str()) {
                c.error(
                    "ir/ref/unresolved",
                    &join(&join(xp, key), k),
                    &[("name", n), ("expected", "node")],
                );
            }
        }
    }
}

fn collect_nodes<'n>(nodes: &'n [Node], out: &mut BTreeSet<&'n str>) {
    for n in nodes {
        out.insert(n.meta().id.as_str());
        collect_nodes(n.children(), out);
    }
}

/// FS-IR-57: targets are distinct targets of the project; the icon and launch mark are PNG assets.
fn app(c: &mut Checker<'_>, body: &CompositionBody, header: &Header) {
    let mut targets = BTreeSet::new();
    for (i, t) in body.app.targets.iter().enumerate() {
        let known = c.context.targets.as_ref().is_none_or(|k| k.contains(t));
        if !targets.insert(t.as_str()) || !known {
            c.error("ir/app/target", &join("/app/targets", i), &[("target", t)]);
        }
    }
    let png = |id: &str| {
        header
            .assets
            .iter()
            .any(|a| a.meta.id == id && a.format == AssetFormat::Png)
    };
    if let Some(icon) = &body.app.icon {
        let images = [
            ("flat", Some(&icon.flat)),
            ("foreground", icon.foreground.as_ref()),
            ("monochrome", icon.monochrome.as_ref()),
        ];
        for (key, id) in images {
            if let Some(id) = id
                && !png(id)
            {
                c.error("ir/app/icon", &join("/app/icon", key), &[("asset", id)]);
            }
        }
    }
    if let Some(mark) = body.app.launch.as_ref().and_then(|l| l.mark.as_ref())
        && !png(mark)
    {
        c.error("ir/app/launch", "/app/launch/mark", &[("asset", mark)]);
    }
}

/// FS-IR-58: features are required feature files, once each. A failed requirement reports nothing more.
fn features<'s>(c: &mut Checker<'s>, body: &CompositionBody) -> Composed<'s> {
    let mut composed = Composed::new();
    for (i, f) in body.features.iter().enumerate() {
        if c.failed(&f.feature) {
            continue;
        }
        let at = join(&join("/features", i), "feature");
        match c.provider(&f.feature) {
            Some(file @ IrFile::Feature(_)) => {
                c.used.insert((f.feature.clone(), String::new()));
                if composed.insert(f.feature.clone(), file).is_some() {
                    c.error("ir/ids/unique", &at, &[("id", &f.feature)]);
                }
            }
            _ => c.error(
                "ir/ref/unresolved",
                &at,
                &[("name", &f.feature), ("expected", "feature")],
            ),
        }
    }
    c.unique("/features", body.features.iter().map(|f| &f.meta));
    composed
}

/// FS-IR-58: the entry and links name composed features; every feature is reachable from the entry;
/// an exit with no link warns.
fn navigation(c: &mut Checker<'_>, body: &CompositionBody, composed: &Composed<'_>) {
    let mut start = None;
    if let Some((file, name)) = c.reference("/entry/to", &body.entry.to, NameKind::Entry) {
        if composed.contains_key(&feature_of(&body.entry.to).unwrap_or_default()) {
            start = feature_of(&body.entry.to);
            let params = entry_params(file, &name);
            let names: Vec<&str> = params.iter().map(String::as_str).collect();
            args(c, "/entry/with", body.entry.with.keys(), &names);
        } else {
            c.error(
                "ir/ref/unresolved",
                "/entry/to",
                &[
                    ("name", &body.entry.to),
                    ("expected", "entry of a composed feature"),
                ],
            );
        }
    }
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut linked_exits = BTreeSet::new();
    for (i, link) in body.navigation.iter().enumerate() {
        let at = join("/navigation", i);
        let from = c.reference(&join(&at, "from"), &link.from, NameKind::Exit);
        let to = c.reference(&join(&at, "to"), &link.to, NameKind::Entry);
        if from.is_some() {
            linked_exits.insert(link.from.clone());
        }
        if let (Some(_), Some((file, name))) = (from, to) {
            let params = entry_params(file, &name);
            let names: Vec<&str> = params.iter().map(String::as_str).collect();
            args(c, &join(&at, "with"), link.with.keys(), &names);
            if let (Some(a), Some(b)) = (feature_of(&link.from), feature_of(&link.to)) {
                edges.entry(a).or_default().insert(b);
            }
        }
    }
    let mut reached = BTreeSet::new();
    let mut stack: Vec<String> = start.into_iter().collect();
    while let Some(f) = stack.pop() {
        if reached.insert(f.clone()) {
            stack.extend(edges.get(&f).into_iter().flatten().cloned());
        }
    }
    for (i, f) in body.features.iter().enumerate() {
        let Some(IrFile::Feature(file)) = composed.get(&f.feature) else {
            continue;
        };
        let at = join("/features", i);
        if !reached.contains(&f.feature) {
            c.error(
                "ir/composition/unreachable-feature",
                &at,
                &[("feature", &f.feature)],
            );
        }
        for exit in &file.body.navigation.exits {
            let full = format!("{}.{}", f.feature, exit.meta.id);
            if !linked_exits.contains(&full) {
                c.warning("ir/composition/open-exit", &at, &[("exit", &full)]);
            }
        }
    }
}

fn is_port(c: &Checker<'_>, ir: &str) -> bool {
    c.snapshot
        .working
        .get(ir)
        .is_some_and(|e| matches!(e.ir, IrFile::Port(_)))
        || c.snapshot
            .frozen
            .get(ir)
            .is_some_and(|v| v.values().any(|e| matches!(e.ir, IrFile::Port(_))))
}

/// FS-IR-59: every port a composed feature requires is wired once; a required port has a module per target.
/// The languages of the string catalogues of the composed features, read from their header rows.
fn catalogue_languages(c: &Checker<'_>, composed: &Composed<'_>) -> BTreeSet<String> {
    let Some(root) = c.context.root.as_ref() else {
        return BTreeSet::new();
    };
    let mut out = BTreeSet::new();
    for file in composed.values() {
        let IrFile::Feature(f) = file else { continue };
        let Some(strings) = &f.body.strings else {
            continue;
        };
        let asset = f
            .header
            .assets
            .iter()
            .find(|a| a.meta.id == strings.catalog);
        let Some(text) = asset.and_then(|a| std::fs::read_to_string(root.join(&a.path)).ok())
        else {
            continue;
        };
        let head = text.lines().next().unwrap_or_default();
        out.extend(head.split(',').skip(1).map(|l| l.trim().to_owned()));
    }
    out
}

fn wiring(c: &mut Checker<'_>, body: &CompositionBody, composed: &Composed<'_>) {
    c.unique("/wiring", body.wiring.iter().map(|w| &w.meta));
    let languages = catalogue_languages(c, composed);
    let mut wired: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (i, w) in body.wiring.iter().enumerate() {
        if c.failed(&w.port) {
            continue;
        }
        let at = join("/wiring", i);
        let Some(IrFile::Port(port)) = c.provider(&w.port) else {
            c.error(
                "ir/ref/unresolved",
                &join(&at, "port"),
                &[("name", &w.port), ("expected", "port")],
            );
            continue;
        };
        c.used.insert((w.port.clone(), String::new()));
        let port_id = port.header.id.clone();
        // FS-IR-60: every purpose has a text in every language of the app's catalogues.
        for (k, cap) in port.body.capabilities.iter().enumerate() {
            for lang in languages.iter().filter(|l| !cap.purpose.contains_key(*l)) {
                c.error(
                    "ir/app/purpose",
                    &at,
                    &[
                        ("port", &port_id),
                        ("capability", &k.to_string()),
                        ("language", lang),
                    ],
                );
            }
        }
        let mut seen = BTreeSet::new();
        for (j, consumer) in w.consumers.iter().enumerate() {
            if c.failed(consumer) {
                continue;
            }
            let cp = join(&join(&at, "consumers"), j);
            if !seen.insert(consumer.as_str()) {
                c.error("ir/ids/unique", &cp, &[("id", consumer)]);
                continue;
            }
            match composed.get(consumer) {
                None => c.error(
                    "ir/ref/unresolved",
                    &cp,
                    &[("name", consumer), ("expected", "composed feature")],
                ),
                Some(file) if file.header().requires.iter().any(|r| r.ir == port_id) => {
                    *wired
                        .entry((consumer.clone(), port_id.clone()))
                        .or_default() += 1;
                }
                Some(_) => {
                    c.error(
                        "ir/composition/not-required",
                        &cp,
                        &[("feature", consumer), ("port", &port_id)],
                    );
                }
            }
        }
        if !port.body.optional {
            for t in &body.app.targets {
                if !port.body.implementations.contains_key(t) {
                    c.error(
                        "ir/port/implementation",
                        &at,
                        &[("target", t), ("port", &port_id)],
                    );
                }
            }
        }
    }
    for (i, f) in body.features.iter().enumerate() {
        let Some(file) = composed.get(&f.feature) else {
            continue;
        };
        let ports: Vec<String> = file
            .header()
            .requires
            .iter()
            .filter(|r| is_port(c, &r.ir))
            .map(|r| r.ir.clone())
            .collect();
        for port in ports {
            let at = join("/features", i);
            let params = [("feature", f.feature.as_str()), ("port", port.as_str())];
            match wired
                .get(&(f.feature.clone(), port.clone()))
                .copied()
                .unwrap_or(0)
            {
                0 => c.error("ir/composition/unwired", &at, &params),
                1 => {}
                _ => c.error("ir/composition/double-wired", &at, &params),
            }
        }
    }
}
