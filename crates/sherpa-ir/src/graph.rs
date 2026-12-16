//! The projections (src/core/projections/graph.ts and mermaid.ts): each IR file as typed graphs a person reads as Mermaid
//! diagrams, and what makes a graph unreadable. `ir graph` runs on files no schema has checked, so the values are taken as
//! JavaScript takes them: a missing value is `undefined`, a template writes any value, and reading a key of `undefined` or
//! `null` throws, with JavaScript's message.

use crate::js::text;
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};

/// A JavaScript value read from the IR: None is `undefined`.
pub(crate) type V = Option<Json>;
pub(crate) type R<T> = Result<T, String>;

/// `v[key]`: undefined on anything but an object, a throw on `undefined` and `null`.
pub(crate) fn get(v: &V, key: &str) -> R<V> {
    match v {
        None => Err(format!(
            "Cannot read properties of undefined (reading '{key}')"
        )),
        Some(Json::Null) => Err(format!("Cannot read properties of null (reading '{key}')")),
        Some(Json::Object(o)) => Ok(o.get(key).cloned()),
        Some(Json::String(s)) if key == "length" => Ok(Some(json!(s.encode_utf16().count()))),
        Some(Json::Array(a)) if key == "length" => Ok(Some(json!(a.len()))),
        Some(Json::Array(a)) => Ok(sherpa_js::is_index(key)
            .then(|| key.parse::<usize>().ok())
            .flatten()
            .and_then(|i| a.get(i).cloned())),
        Some(Json::String(s)) => Ok(key
            .parse::<usize>()
            .ok()
            .filter(|_| sherpa_js::is_index(key))
            .and_then(|i| {
                s.encode_utf16()
                    .nth(i)
                    .map(|u| json!(String::from_utf16_lossy(&[u])))
            })),
        Some(_) => Ok(None),
    }
}

/// `asArray`.
pub(crate) fn arr(v: &V) -> Vec<V> {
    match v {
        Some(Json::Array(a)) => a.iter().cloned().map(Some).collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn s(v: &V) -> String {
    text(v.as_ref())
}

pub(crate) fn truthy(v: &V) -> bool {
    crate::js::truthy(v.as_ref())
}

/// `===` between two values read from the IR: two objects are never the same one.
pub(crate) fn same(a: &V, b: &V) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Json::Object(_) | Json::Array(_)), _)
        | (_, Some(Json::Object(_) | Json::Array(_))) => false,
        (Some(Json::Number(x)), Some(Json::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// `Object.keys(v ?? {})`.
pub(crate) fn keys(v: &V) -> Vec<String> {
    match v {
        Some(Json::Object(o)) => sherpa_js::js_entries(o)
            .into_iter()
            .map(|(k, _)| k.clone())
            .collect(),
        Some(Json::Array(a)) => (0..a.len()).map(|i| i.to_string()).collect(),
        Some(Json::String(t)) => (0..t.encode_utf16().count())
            .map(|i| i.to_string())
            .collect(),
        _ => Vec::new(),
    }
}

/// `Object.entries(v ?? {})`.
pub(crate) fn entries(v: &V) -> Vec<(String, V)> {
    match v {
        Some(Json::Object(o)) => sherpa_js::js_entries(o)
            .into_iter()
            .map(|(k, x)| (k.clone(), Some(x.clone())))
            .collect(),
        Some(Json::Array(a)) => a
            .iter()
            .enumerate()
            .map(|(i, x)| (i.to_string(), Some(x.clone())))
            .collect(),
        Some(Json::String(t)) => t
            .encode_utf16()
            .enumerate()
            .map(|(i, u)| (i.to_string(), Some(json!(String::from_utf16_lossy(&[u])))))
            .collect(),
        _ => Vec::new(),
    }
}

fn st(t: &str) -> V {
    Some(json!(t))
}

#[derive(Clone)]
pub struct Node {
    pub id: V,
    pub label: V,
    pub kind: V,
    pub ports: Option<Vec<V>>,
    pub badges: Vec<V>,
}

#[derive(Clone)]
pub struct Edge {
    pub from: V,
    pub to: V,
    pub label: V,
    pub kind: V,
    pub badges: Vec<V>,
}

pub struct Graph {
    pub id: String,
    pub title: V,
    pub diagram: &'static str,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

fn node(id: V, label: V, kind: V) -> Node {
    Node {
        id,
        label,
        kind,
        ports: None,
        badges: Vec::new(),
    }
}

fn edge(from: V, to: V, label: V, kind: &str) -> Edge {
    Edge {
        from,
        to,
        label,
        kind: st(kind),
        badges: Vec::new(),
    }
}

const START: &str = "__start";

fn badges_of(element: &V) -> R<Vec<V>> {
    let annotations = match get(element, "annotations")? {
        None | Some(Json::Null) => Some(json!({})),
        a => a,
    };
    let mut out: Vec<V> = Vec::new();
    let profiles = get(&annotations, "profiles")?;
    out.extend(keys(&profiles).into_iter().map(|k| Some(json!(k))));
    let marks = get(&annotations, "marks")?;
    out.extend(
        keys(&marks)
            .into_iter()
            .map(|t| Some(json!(format!("mark:{t}")))),
    );
    for a in arr(&get(&annotations, "assets")?) {
        out.push(Some(json!(format!("asset:{}", s(&get(&a, "asset")?)))));
    }
    Ok(out)
}

fn statechart(id: String, title: V, machine: &V) -> R<Graph> {
    let mut nodes = vec![node(st(START), st("start"), st("start"))];
    for state in arr(&get(machine, "states")?) {
        let (sid, label, terminal) = (
            get(&state, "id")?,
            get(&state, "title")?,
            get(&state, "terminal")?,
        );
        let mut n = node(
            sid,
            label,
            st(if truthy(&terminal) {
                "terminal"
            } else {
                "state"
            }),
        );
        n.badges = badges_of(&state)?;
        nodes.push(n);
    }
    let mut edges = vec![edge(
        st(START),
        get(machine, "initial")?,
        st("initial"),
        "initial",
    )];
    for t in arr(&get(machine, "transitions")?) {
        let from = get(&t, "from")?;
        let states = match &from {
            Some(Json::Array(a)) => a.iter().cloned().map(Some).collect(),
            other => vec![other.clone()],
        };
        for from in states {
            let guard = get(&t, "guard")?;
            let event = get(&t, "event")?;
            let label = if guard.is_some() {
                Some(json!(format!("{} [{}]", s(&event), s(&guard))))
            } else {
                event
            };
            let mut e = edge(from, get(&t, "to")?, label, "transition");
            e.badges = badges_of(&t)?;
            edges.push(e);
        }
    }
    Ok(Graph {
        id,
        title,
        diagram: "statechart",
        nodes,
        edges,
    })
}

fn fields(list: &V) -> R<Vec<V>> {
    arr(list)
        .iter()
        .map(|f| {
            Ok(Some(json!(format!(
                "{}: {}",
                s(&get(f, "id")?),
                s(&get(f, "type")?)
            ))))
        })
        .collect()
}

fn domain_graphs(file: &IrFile) -> R<Vec<Graph>> {
    let d = Some(file.data().clone());
    let fid = st(&file.id);
    let title = get(&d, "title")?;
    let types = arr(&get(&d, "types")?);
    let mut nodes = vec![node(fid.clone(), title.clone(), st("domain"))];
    let mut edges = Vec::new();
    for ty in &types {
        let ports = if same(&get(ty, "kind")?, &st("enum")) {
            arr(&get(ty, "values")?)
                .iter()
                .map(|v| get(v, "id"))
                .collect::<R<Vec<_>>>()?
        } else {
            fields(&get(ty, "fields")?)?
        };
        let mut n = node(get(ty, "id")?, get(ty, "title")?, get(ty, "kind")?);
        n.ports = Some(ports);
        n.badges = badges_of(ty)?;
        nodes.push(n);
        edges.push(edge(fid.clone(), get(ty, "id")?, st("defines"), "defines"));
        for field in arr(&get(ty, "fields")?) {
            let mut target = None;
            for t in &types {
                let pattern = format!("(^|<|, ){}(>|,|$)", s(&get(t, "id")?));
                let Some(re) = sherpa_cel::regexp::compile(&pattern, false) else {
                    return Err(format!(
                        "gap(0203): the pattern /{pattern}/ is not read as JavaScript reads it"
                    ));
                };
                if re.is_match(&s(&get(&field, "type")?)).unwrap_or(false) {
                    target = Some(t.clone());
                    break;
                }
            }
            if let Some(target) = target {
                edges.push(edge(
                    get(ty, "id")?,
                    get(&target, "id")?,
                    get(&field, "id")?,
                    "field",
                ));
            }
        }
    }
    for error in arr(&get(&d, "errors")?) {
        let mut n = node(get(&error, "id")?, get(&error, "title")?, st("error"));
        n.ports = Some(fields(&get(&error, "fields")?)?);
        nodes.push(n);
        edges.push(edge(
            fid.clone(),
            get(&error, "id")?,
            st("defines"),
            "defines",
        ));
    }
    for event in arr(&get(&d, "events")?) {
        nodes.push(node(get(&event, "id")?, get(&event, "title")?, st("event")));
        edges.push(edge(
            fid.clone(),
            get(&event, "id")?,
            st("defines"),
            "defines",
        ));
    }
    let mut out = vec![Graph {
        id: format!("{}/classes", file.id),
        title: st(&format!("{}: types", s(&title))),
        diagram: "classes",
        nodes,
        edges,
    }];
    for m in arr(&get(&d, "stateMachines")?) {
        out.push(statechart(
            format!("{}/machine/{}", file.id, s(&get(&m, "id")?)),
            get(&m, "title")?,
            &m,
        )?);
    }
    Ok(out)
}

fn feature_graphs(file: &IrFile) -> R<Vec<Graph>> {
    let d = Some(file.data().clone());
    let navigation = get(&d, "navigation")?;
    let title = get(&d, "title")?;
    let mut nav = Graph {
        id: format!("{}/navigation", file.id),
        title: st(&format!("{}: navigation", s(&title))),
        diagram: "navigation",
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    for screen in arr(&get(&d, "screens")?) {
        let mut n = node(get(&screen, "id")?, get(&screen, "title")?, st("screen"));
        n.badges = badges_of(&screen)?;
        nav.nodes.push(n);
    }
    for entry in arr(&get(&navigation, "entries")?) {
        let id = st(&format!("entry:{}", s(&get(&entry, "id")?)));
        nav.nodes
            .push(node(id.clone(), get(&entry, "title")?, st("entry")));
        nav.edges
            .push(edge(id, get(&entry, "screen")?, st("opens"), "entry"));
    }
    for route in arr(&get(&navigation, "routes")?) {
        let (from, to) = (get(&route, "from")?, get(&route, "to")?);
        let label = st(&format!(
            "{} ({})",
            s(&get(&route, "id")?),
            s(&get(&route, "kind")?)
        ));
        let mut e = edge(from, to, label, "");
        e.kind = get(&route, "kind")?;
        e.badges = badges_of(&route)?;
        nav.edges.push(e);
    }
    for exit in arr(&get(&navigation, "exits")?) {
        let id = st(&format!("exit:{}", s(&get(&exit, "id")?)));
        nav.nodes
            .push(node(id.clone(), get(&exit, "title")?, st("exit")));
        nav.edges
            .push(edge(get(&exit, "from")?, id, st("leaves"), "exit"));
    }

    let mut flows = Vec::new();
    for use_case in arr(&get(&d, "useCases")?) {
        let mut g = Graph {
            id: format!("{}/flow/{}", file.id, s(&get(&use_case, "id")?)),
            title: st(&format!("{}: flow", s(&get(&use_case, "title")?))),
            diagram: "flow",
            nodes: vec![node(st(START), st("start"), st("start"))],
            edges: Vec::new(),
        };
        let steps = arr(&get(&use_case, "steps")?);
        let fail = |g: &mut Graph, from: V, error: V, label: V| {
            let id = st(&format!("error:{}", s(&error)));
            if !g.nodes.iter().any(|n| same(&n.id, &id)) {
                g.nodes.push(node(id.clone(), error, st("error")));
            }
            g.edges.push(edge(from, id, label, "failure"));
        };
        for (i, step) in steps.iter().enumerate() {
            let mut kind = "step";
            for k in ["check", "let", "call", "apply", "return"] {
                if get(step, k)?.is_some() {
                    kind = k;
                    break;
                }
            }
            let mut n = node(get(step, "id")?, get(step, "title")?, st(kind));
            n.badges = badges_of(step)?;
            g.nodes.push(n);
            let from = if i == 0 {
                st(START)
            } else {
                get(&steps[i - 1], "id")?
            };
            g.edges.push(edge(
                from,
                get(step, "id")?,
                st(if i == 0 { "begins" } else { "then" }),
                "next",
            ));
            if truthy(&get(step, "check")?) {
                let error = get(&get(step, "check")?, "else")?;
                fail(&mut g, get(step, "id")?, error, st("otherwise"));
            }
            if truthy(&get(step, "apply")?) {
                let error = get(&get(step, "apply")?, "else")?;
                fail(&mut g, get(step, "id")?, error, st("ignored"));
            }
            let call = get(step, "call")?;
            let errors = match &call {
                None | Some(Json::Null) => None,
                c => get(c, "errors")?,
            };
            for (port_error, feature_error) in entries(&errors) {
                fail(&mut g, get(step, "id")?, feature_error, st(&port_error));
            }
            if get(step, "return")?.is_some() {
                g.nodes.push(node(st("__end"), st("result"), st("end")));
                g.edges
                    .push(edge(get(step, "id")?, st("__end"), st("returns"), "result"));
            }
        }
        flows.push(g);
    }

    let mut out = vec![nav];
    for screen in arr(&get(&d, "screens")?) {
        let id = format!("{}/screen/{}", file.id, s(&get(&screen, "id")?));
        let title = st(&format!("{}: view-state", s(&get(&screen, "title")?)));
        out.push(statechart(id, title, &get(&screen, "viewState")?)?);
    }
    out.extend(flows);
    Ok(out)
}

fn port_graphs(file: &IrFile) -> R<Vec<Graph>> {
    let d = Some(file.data().clone());
    let fid = st(&file.id);
    let title = get(&d, "title")?;
    let mut root = node(fid.clone(), title.clone(), st("port"));
    root.badges = vec![st("L4")];
    let mut card = Graph {
        id: format!("{}/contract", file.id),
        title: st(&format!("{}: contract", s(&title))),
        diagram: "contract",
        nodes: vec![root],
        edges: Vec::new(),
    };
    for op in arr(&get(&d, "operations")?) {
        let op_id = get(&op, "id")?;
        let input = arr(&get(&op, "input")?)
            .iter()
            .map(|f| Ok(format!("{}: {}", s(&get(f, "id")?), s(&get(f, "type")?))))
            .collect::<R<Vec<_>>>()?
            .join(", ");
        let signature = format!("{}({input}) {}", s(&op_id), s(&get(&op, "output")?));
        let mut n = node(get(&op, "id")?, get(&op, "title")?, st("operation"));
        n.ports = Some(vec![st(&signature)]);
        n.badges = badges_of(&op)?;
        card.nodes.push(n);
        card.edges.push(edge(
            fid.clone(),
            get(&op, "id")?,
            st("operation"),
            "operation",
        ));
        for error in arr(&get(&op, "errors")?) {
            card.edges.push(edge(
                get(&op, "id")?,
                st(&format!("error:{}", s(&error))),
                st("may fail with"),
                "failure",
            ));
        }
    }
    for error in arr(&get(&d, "errors")?) {
        let id = st(&format!("error:{}", s(&get(&error, "id")?)));
        card.nodes
            .push(node(id.clone(), get(&error, "title")?, st("error")));
        card.edges
            .push(edge(fid.clone(), id, st("error"), "defines"));
    }
    for event in arr(&get(&d, "events")?) {
        let id = st(&format!("event:{}", s(&get(&event, "id")?)));
        card.nodes
            .push(node(id.clone(), get(&event, "title")?, st("event")));
        card.edges
            .push(edge(fid.clone(), id, st("event"), "defines"));
    }
    let machine = statechart(
        format!("{}/machine", file.id),
        st(&format!("{}: states", s(&title))),
        &get(&d, "stateMachine")?,
    )?;
    Ok(vec![card, machine])
}

/// `String(v).split(".")[0]`.
fn first_part(v: &V) -> V {
    st(s(v).split('.').next().unwrap_or_default())
}

fn composition_graphs(file: &IrFile) -> R<Vec<Graph>> {
    let d = Some(file.data().clone());
    let title = get(&d, "title")?;
    let mut g = Graph {
        id: format!("{}/wiring", file.id),
        title: st(&format!("{}: wiring", s(&title))),
        diagram: "wiring",
        nodes: vec![node(st("app"), get(&get(&d, "app")?, "name")?, st("app"))],
        edges: Vec::new(),
    };
    let features = arr(&get(&d, "features")?);
    for feature in &features {
        g.nodes.push(node(
            get(feature, "feature")?,
            get(feature, "title")?,
            st("feature"),
        ));
    }
    let entry = get(&d, "entry")?;
    let to = get(&entry, "to")?;
    g.edges.push(edge(
        st("app"),
        first_part(&to),
        st(&format!("starts at {}", s(&to))),
        "entry",
    ));
    for feature in &features {
        let f = get(feature, "feature")?;
        if !g.edges.iter().any(|e| same(&e.to, &f)) {
            g.edges.push(edge(st("app"), f, st("contains"), "contains"));
        }
    }
    for wire in arr(&get(&d, "wiring")?) {
        let id = st(&format!("port:{}", s(&get(&wire, "port")?)));
        if !g.nodes.iter().any(|n| same(&n.id, &id)) {
            let mut n = node(id.clone(), get(&wire, "title")?, st("port"));
            n.badges = vec![st("L4")];
            g.nodes.push(n);
        }
        for consumer in arr(&get(&wire, "consumers")?) {
            let label = st(&format!("given to ({})", s(&get(&wire, "scope")?)));
            g.edges.push(edge(id.clone(), consumer, label, "wiring"));
        }
    }
    for link in arr(&get(&d, "navigation")?) {
        let (from, to) = (get(&link, "from")?, get(&link, "to")?);
        g.edges.push(edge(
            first_part(&from),
            first_part(&to),
            st(&format!("{} to {}", s(&from), s(&to))),
            "navigation",
        ));
    }
    Ok(vec![g])
}

/// `projectFile`: the fixed projections of one IR file.
pub fn project_file(file: &IrFile) -> R<Vec<Graph>> {
    match file.kind.as_str() {
        "domain" => domain_graphs(file),
        "feature" => feature_graphs(file),
        "port" => port_graphs(file),
        "composition" => composition_graphs(file),
        _ => Ok(Vec::new()),
    }
}

/// `projectDependencies`: the dependency graph of the project, from `requires`.
pub fn project_dependencies(ws: &Workspace) -> R<Graph> {
    let mut g = Graph {
        id: "dependencies".into(),
        title: st("Dependencies"),
        diagram: "dependencies",
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    for file in &ws.files {
        let d = Some(file.data().clone());
        let ladder = arr(&get(&d, "ladder")?)
            .iter()
            .map(|l| get(l, "rung"))
            .collect::<R<Vec<_>>>()?;
        let mut badges: Vec<V> = Vec::new();
        if file.kind == "port" {
            badges.push(st("L4"));
        }
        for p in arr(&get(&d, "profiles")?) {
            badges.push(get(&p, "id")?);
        }
        badges.extend(
            ladder
                .into_iter()
                .filter(|r| same(r, &st("L2")) || same(r, &st("L3"))),
        );
        // `new Set`: the first of equal values, objects all kept.
        let mut kept: Vec<V> = Vec::new();
        for b in badges {
            if !kept.iter().any(|k| same(k, &b)) {
                kept.push(b);
            }
        }
        let label = st(&format!(
            "{} ({} {})",
            s(&get(&d, "title")?),
            file.kind,
            file.version
        ));
        let mut n = node(st(&file.id), label, st(&file.kind));
        n.badges = kept;
        g.nodes.push(n);
        for requirement in arr(&get(&d, "requires")?) {
            let label = st(&format!(
                "requires {} as {}",
                s(&get(&requirement, "version")?),
                s(&get(&requirement, "as")?)
            ));
            g.edges.push(edge(
                st(&file.id),
                get(&requirement, "ir")?,
                label,
                "requires",
            ));
        }
    }
    Ok(g)
}

/// `x.trim()` on a value, as `name` in the source.
fn trimmed(v: &V, name: &str) -> R<String> {
    match v {
        Some(Json::String(t)) => Ok(t.trim_matches(crate::scopes::is_js_space).to_string()),
        None => Err("Cannot read properties of undefined (reading 'trim')".into()),
        Some(Json::Null) => Err("Cannot read properties of null (reading 'trim')".into()),
        Some(_) => Err(format!("{name}.trim is not a function")),
    }
}

/// `graphProblems`: a node no edge touches, an edge without a label, an edge to nowhere.
pub fn graph_problems(graph: &Graph) -> R<Vec<String>> {
    let mut problems = Vec::new();
    let mut ids: Vec<&V> = Vec::new();
    for n in &graph.nodes {
        if !ids.iter().any(|k| same(k, &n.id))
            || matches!(n.id, Some(Json::Object(_) | Json::Array(_)))
        {
            ids.push(&n.id);
        }
    }
    if ids.len() != graph.nodes.len() {
        problems.push(format!("{}: two nodes have the same ID", graph.id));
    }
    let has = |v: &V| ids.iter().any(|k| same(k, v));
    for e in &graph.edges {
        if !has(&e.from) || !has(&e.to) {
            problems.push(format!(
                "{}: the edge {} -> {} has an end that is not a node",
                graph.id,
                s(&e.from),
                s(&e.to)
            ));
        }
        if trimmed(&e.label, "edge.label")?.is_empty() {
            problems.push(format!(
                "{}: the edge {} -> {} has no label",
                graph.id,
                s(&e.from),
                s(&e.to)
            ));
        }
    }
    for n in &graph.nodes {
        let touched = graph
            .edges
            .iter()
            .any(|e| same(&e.from, &n.id) || same(&e.to, &n.id));
        if !touched && graph.nodes.len() > 1 {
            problems.push(format!("{}: the node {} is an orphan", graph.id, s(&n.id)));
        }
        if trimmed(&n.label, "node.label")?.is_empty() {
            problems.push(format!("{}: the node {} has no label", graph.id, s(&n.id)));
        }
    }
    Ok(problems)
}

// mermaid.ts

/// `x.replace(...)` on a value, as `name` in the source.
fn replaced(v: &V, name: &str, f: impl Fn(&str) -> String) -> R<String> {
    match v {
        Some(Json::String(t)) => Ok(f(t)),
        None => Err("Cannot read properties of undefined (reading 'replace')".into()),
        Some(Json::Null) => Err("Cannot read properties of null (reading 'replace')".into()),
        Some(_) => Err(format!("{name}.replace is not a function")),
    }
}

fn safe(id: &V) -> R<String> {
    replaced(id, "id", |t| {
        t.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c.to_string()
                } else {
                    "_".repeat(c.len_utf16())
                }
            })
            .collect()
    })
}

fn quote(t: &str) -> String {
    t.replace('"', "'").replace('<', "‹").replace('>', "›")
}

/// `[].join(", ")` of badges: `undefined` and `null` give nothing.
fn joined(badges: &[V]) -> String {
    badges
        .iter()
        .map(|b| match b {
            None | Some(Json::Null) => String::new(),
            other => s(other),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn label(l: &V, badges: &[V]) -> String {
    let b = if badges.is_empty() {
        String::new()
    } else {
        format!(" «{}»", joined(badges))
    };
    quote(&format!("{}{b}", s(l)))
}

fn state_diagram(g: &Graph) -> R<String> {
    let mut lines = vec!["stateDiagram-v2".to_string()];
    for n in &g.nodes {
        if same(&n.kind, &st("start")) {
            continue;
        }
        lines.push(format!(
            "  {}: {}",
            safe(&n.id)?,
            label(&n.label, &n.badges).replace(':', " -")
        ));
    }
    for e in &g.edges {
        let from = if same(&e.kind, &st("initial")) {
            "[*]".to_string()
        } else {
            safe(&e.from)?
        };
        lines.push(format!(
            "  {from} --> {}: {}",
            safe(&e.to)?,
            label(&e.label, &e.badges).replace(':', " -")
        ));
    }
    for n in &g.nodes {
        if same(&n.kind, &st("terminal")) {
            lines.push(format!("  {} --> [*]: final", safe(&n.id)?));
        }
    }
    Ok(lines.join("\n"))
}

fn class_diagram(g: &Graph) -> R<String> {
    let mut lines = vec!["classDiagram".to_string()];
    for n in &g.nodes {
        lines.push(format!(
            "  class {}[\"{}\"] {{",
            safe(&n.id)?,
            label(&n.label, &n.badges)
        ));
        lines.push(format!("    <<{}>>", s(&n.kind)));
        for port in n.ports.iter().flatten() {
            lines.push(format!(
                "    {}",
                replaced(port, "text", quote)?.replace(['{', '}'], "")
            ));
        }
        lines.push("  }".into());
    }
    for e in &g.edges {
        lines.push(format!(
            "  {} --> {} : {}",
            safe(&e.from)?,
            safe(&e.to)?,
            label(&e.label, &e.badges)
        ));
    }
    Ok(lines.join("\n"))
}

fn shape(kind: &V) -> (&'static str, &'static str) {
    match kind.as_ref().and_then(Json::as_str) {
        Some("start" | "end") => ("((", "))"),
        Some("entry" | "exit") => ("([", "])"),
        Some("error") => ("{{", "}}"),
        Some("check") => ("{", "}"),
        Some("port") => ("[[", "]]"),
        _ => ("[", "]"),
    }
}

fn flowchart(g: &Graph) -> R<String> {
    let mut lines = vec![
        if g.diagram == "flow" {
            "flowchart TD"
        } else {
            "flowchart LR"
        }
        .to_string(),
    ];
    for n in &g.nodes {
        let (open, close) = shape(&n.kind);
        lines.push(format!(
            "  {}{open}\"{}\"{close}",
            safe(&n.id)?,
            label(&n.label, &n.badges)
        ));
    }
    for e in &g.edges {
        lines.push(format!(
            "  {} -->|\"{}\"| {}",
            safe(&e.from)?,
            label(&e.label, &e.badges),
            safe(&e.to)?
        ));
    }
    Ok(lines.join("\n"))
}

/// `toMermaid`.
pub fn to_mermaid(g: &Graph) -> R<String> {
    match g.diagram {
        "statechart" => state_diagram(g),
        "classes" | "contract" => class_diagram(g),
        _ => flowchart(g),
    }
}

/// `irGraph`: `{graphs, problems, ok}`.
pub fn ir_graph(ws: &Workspace, id: Option<&str>) -> R<Json> {
    let graphs = match id {
        Some(id) => {
            let file = ws.file(id).ok_or_else(|| format!("there is no IR {id}"))?;
            project_file(&file)?
        }
        None => {
            let mut all = vec![project_dependencies(ws)?];
            for f in &ws.files {
                all.extend(project_file(f)?);
            }
            all
        }
    };
    let mut problems = Vec::new();
    for g in &graphs {
        problems.extend(graph_problems(g)?);
    }
    let mut shown = Vec::new();
    for g in &graphs {
        let mut o = serde_json::Map::new();
        o.insert("id".into(), json!(g.id));
        if let Some(t) = &g.title {
            o.insert("title".into(), t.clone());
        }
        o.insert("diagram".into(), json!(g.diagram));
        o.insert("mermaid".into(), json!(to_mermaid(g)?));
        shown.push(Json::Object(o));
    }
    let ok = problems.is_empty();
    Ok(json!({"graphs": shown, "problems": problems, "ok": ok}))
}
