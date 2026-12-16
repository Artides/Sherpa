//! `interpreter/mutate.ts`: mutation testing of a feature's scenarios on the reference interpreter (0074).

use crate::interp::{Interpreter, run_scenarios};
use crate::js::*;
use crate::walks::build_walks;
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::rc::Rc;

type R<T> = Result<T, String>;

/// What a mutant does to a copy of the data.
enum Edit {
    /// `array.splice(index, 1)` on the array at the path.
    Splice(Vec<Json>, usize),
    /// `object[key] = value` on the object at the path.
    Set(Vec<Json>, String, Json),
    /// `delete object[key]` on the object at the path.
    Delete(Vec<Json>, String),
}

/// One small change to a feature IR that a good set of scenarios notices.
pub struct Mutant {
    pub id: String,
    pub path: Vec<Json>,
    pub change: String,
    edit: Edit,
    /// False when no record of the interpreter can show the change: listed, not scored (0074).
    pub observable: bool,
}

fn nav<'a>(data: &'a mut Json, path: &[Json]) -> Option<&'a mut Json> {
    let mut at = data;
    for part in path {
        at = match part {
            Json::String(key) => at.get_mut(key.as_str())?,
            Json::Number(n) => at.get_mut(n.as_u64()? as usize)?,
            _ => return None,
        };
    }
    Some(at)
}

impl Mutant {
    pub fn apply(&self, data: &mut Json) {
        match &self.edit {
            Edit::Splice(path, index) => {
                if let Some(Json::Array(list)) = nav(data, path)
                    && *index < list.len()
                {
                    list.remove(*index);
                }
            }
            Edit::Set(path, key, value) => {
                if let Some(Json::Object(o)) = nav(data, path) {
                    o.insert(key.clone(), value.clone());
                }
            }
            Edit::Delete(path, key) => {
                if let Some(Json::Object(o)) = nav(data, path) {
                    o.shift_remove(key);
                }
            }
        }
    }
}

/// `!==` between two values of the data: primitives by value, objects and arrays by identity (never equal here).
fn differs(a: Option<&Json>, b: Option<&Json>) -> bool {
    match (a, b) {
        (None, None) => false,
        (Some(Json::Null), Some(Json::Null)) => false,
        (Some(Json::Bool(x)), Some(Json::Bool(y))) => x != y,
        (Some(Json::String(x)), Some(Json::String(y))) => x != y,
        (Some(Json::Number(x)), Some(Json::Number(y))) => x.as_f64() != y.as_f64(),
        _ => true,
    }
}

fn s(key: &str) -> Json {
    Json::String(key.to_string())
}

fn n(index: usize) -> Json {
    json!(index)
}

fn joined(path: &[Json], more: &[Json]) -> Vec<Json> {
    let mut p = path.to_vec();
    p.extend_from_slice(more);
    p
}

/// The nodes of a screen's view with their paths, depth first.
fn nodes_of<'a>(nodes: Option<&'a Json>, path: &[Json], out: &mut Vec<(&'a Json, Vec<Json>)>) {
    for (i, node) in arr(nodes).iter().enumerate() {
        out.push((node, joined(path, &[n(i)])));
        nodes_of(
            get(Some(node), "children"),
            &joined(path, &[n(i), s("children")]),
            out,
        );
    }
}

/// `mutantsOf`: the changes tried on a feature IR, in the order of the file.
pub fn mutants_of(file: &IrFile) -> Vec<Mutant> {
    let data = file.data();
    let mut out: Vec<Mutant> = Vec::new();
    let mut add = |kind: &str,
                   element: String,
                   path: Vec<Json>,
                   change: String,
                   edit: Edit,
                   observable: bool| {
        out.push(Mutant {
            id: format!("{kind}:{element}"),
            path,
            change,
            edit,
            observable,
        });
    };
    for (si, screen) in arr(data.get("screens")).iter().enumerate() {
        let machine = get(Some(screen), "viewState");
        let vs = vec![s("screens"), n(si), s("viewState")];
        let states: Vec<Option<&Json>> = arr(get(machine, "states"))
            .iter()
            .map(|x| get(Some(x), "id"))
            .collect();
        for (i, t) in arr(get(machine, "transitions")).iter().enumerate() {
            let name = format!("{}.{}", text(screen.get("id")), text(get(Some(t), "id")));
            let list = joined(&vs, &[s("transitions")]);
            let path = joined(&list, &[n(i)]);
            add(
                "removeTransition",
                name.clone(),
                path.clone(),
                format!("the transition {name} is removed"),
                Edit::Splice(list.clone(), i),
                true,
            );
            if let Some(Json::String(guard)) = get(Some(t), "guard") {
                add(
                    "negateGuard",
                    name.clone(),
                    joined(&path, &[s("guard")]),
                    format!("the guard of {name} is negated"),
                    Edit::Set(
                        path.clone(),
                        "guard".into(),
                        Json::String(format!("!({guard})")),
                    ),
                    true,
                );
                add(
                    "dropGuard",
                    name.clone(),
                    joined(&path, &[s("guard")]),
                    format!("the guard of {name} is removed"),
                    Edit::Delete(path.clone(), "guard".into()),
                    true,
                );
            }
            let to = get(Some(t), "to");
            let other = states.iter().copied().find(|id| differs(*id, to)).flatten();
            if truthy(other) {
                let other = other.cloned().unwrap_or(Json::Null);
                add(
                    "retarget",
                    name.clone(),
                    joined(&path, &[s("to")]),
                    format!(
                        "{name} leads to {} and not to {}",
                        text(Some(&other)),
                        text(to)
                    ),
                    Edit::Set(path.clone(), "to".into(), other),
                    true,
                );
            }
            for (field, _) in entries(get(Some(t), "assign")) {
                add(
                    "dropAssign",
                    format!("{name}.{field}"),
                    joined(&path, &[s("assign"), s(field)]),
                    format!("{name} no longer assigns {field}"),
                    Edit::Delete(joined(&path, &[s("assign")]), field.clone()),
                    true,
                );
            }
            for (e, effect) in arr(get(Some(t), "effects")).iter().enumerate() {
                let what = if truthy(get(Some(effect), "run")) {
                    format!("run {}", text(get(Some(effect), "run")))
                } else if truthy(get(Some(effect), "navigate")) {
                    format!("navigate {}", text(get(Some(effect), "navigate")))
                } else {
                    format!("effect {e}")
                };
                add(
                    "dropEffect",
                    format!("{name}.{e}"),
                    joined(&path, &[s("effects"), n(e)]),
                    format!("{name} no longer does \"{what}\""),
                    Edit::Splice(joined(&path, &[s("effects")]), e),
                    true,
                );
            }
        }
        for (i, derived) in arr(get(machine, "derived")).iter().enumerate() {
            if !is(get(Some(derived), "type"), "bool") {
                continue;
            }
            let name = format!(
                "{}.{}",
                text(screen.get("id")),
                text(get(Some(derived), "id"))
            );
            let path = joined(&vs, &[s("derived"), n(i)]);
            add(
                "negateDerived",
                name.clone(),
                joined(&path, &[s("expr")]),
                format!("the derived value {name} is negated"),
                Edit::Set(
                    path,
                    "expr".into(),
                    Json::String(format!("!({})", text(get(Some(derived), "expr")))),
                ),
                true,
            );
        }
        // What a person sees and can use on the screen (0074).
        let mut nodes = Vec::new();
        nodes_of(
            get(get(Some(screen), "view"), "nodes"),
            &[s("screens"), n(si), s("view"), s("nodes")],
            &mut nodes,
        );
        for (node, path) in nodes {
            let name = format!("{}.{}", text(screen.get("id")), text(get(Some(node), "id")));
            if let Some(Json::String(visible)) = get(Some(node), "visibleWhen") {
                add(
                    "negateVisible",
                    name.clone(),
                    joined(&path, &[s("visibleWhen")]),
                    format!("{name} shows when it is hidden now, and the other way round"),
                    Edit::Set(
                        path.clone(),
                        "visibleWhen".into(),
                        Json::String(format!("!({visible})")),
                    ),
                    true,
                );
                add(
                    "dropVisible",
                    name.clone(),
                    joined(&path, &[s("visibleWhen")]),
                    format!("{name} always shows"),
                    Edit::Delete(path.clone(), "visibleWhen".into()),
                    true,
                );
            }
            if let Some(Json::String(enabled)) = get(Some(node), "enabledWhen") {
                add(
                    "negateEnabled",
                    name.clone(),
                    joined(&path, &[s("enabledWhen")]),
                    format!("{name} can be used when it cannot now, and the other way round"),
                    Edit::Set(
                        path.clone(),
                        "enabledWhen".into(),
                        Json::String(format!("!({enabled})")),
                    ),
                    false,
                );
            }
        }
    }
    for (u, use_case) in arr(data.get("useCases")).iter().enumerate() {
        let errors = arr(get(Some(use_case), "errors"));
        let another = |error: Option<&Json>| errors.iter().find(|e| differs(Some(e), error));
        for (i, step) in arr(get(Some(use_case), "steps")).iter().enumerate() {
            let name = format!(
                "{}.{}",
                text(get(Some(use_case), "id")),
                text(get(Some(step), "id"))
            );
            let steps = vec![s("useCases"), n(u), s("steps")];
            let path = joined(&steps, &[n(i)]);
            if truthy(get(Some(step), "check")) {
                add(
                    "dropCheck",
                    name.clone(),
                    path.clone(),
                    format!(
                        "the use case {} no longer makes the check {}",
                        text(get(Some(use_case), "id")),
                        text(get(Some(step), "id"))
                    ),
                    Edit::Splice(steps.clone(), i),
                    true,
                );
            }
            // The error a step gives, changed for another error of the use case (0074).
            for kind in ["check", "apply"] {
                let given = get(get(Some(step), kind), "else");
                let other = another(given);
                if let (Some(Json::String(g)), Some(o)) = (given, other)
                    && truthy(Some(o))
                {
                    add(
                        "swapError",
                        name.clone(),
                        joined(&path, &[s(kind), s("else")]),
                        format!("the step {name} gives {} and not {g}", text(Some(o))),
                        Edit::Set(joined(&path, &[s(kind)]), "else".into(), o.clone()),
                        true,
                    );
                }
            }
            for (port_error, given) in entries(get(get(Some(step), "call"), "errors")) {
                if let Some(o) = another(Some(given))
                    && truthy(Some(o))
                {
                    add(
                        "swapError",
                        format!("{name}.{port_error}"),
                        joined(&path, &[s("call"), s("errors"), s(port_error)]),
                        format!(
                            "the step {name} gives {} and not {} when the port fails with {port_error}",
                            text(Some(o)),
                            text(Some(given))
                        ),
                        Edit::Set(
                            joined(&path, &[s("call"), s("errors")]),
                            port_error.clone(),
                            o.clone(),
                        ),
                        true,
                    );
                }
            }
        }
    }
    out
}

pub(crate) fn observed(results: &[Json]) -> String {
    let list: Vec<Json> = results
        .iter()
        .map(|r| {
            json!([
                at(r, "id").cloned().unwrap_or(Json::Null),
                at(r, "ok").cloned().unwrap_or(Json::Null),
                at(r, "records").cloned().unwrap_or(Json::Null)
            ])
        })
        .collect();
    sherpa_js::stringify(&Json::Array(list))
}

pub(crate) fn failed(results: &[Json]) -> bool {
    results.iter().any(|r| !truthy(at(r, "ok")))
}

/// `declaredEquivalent`: `.sherpa/mutants/<ir>.yaml`, for this version only.
pub fn declared_equivalent(
    root: &std::path::Path,
    file: &IrFile,
) -> R<HashMap<String, (String, String)>> {
    let path = root
        .join(".sherpa")
        .join("mutants")
        .join(format!("{}.yaml", file.id));
    let mut out = HashMap::new();
    if !path.exists() {
        return Ok(out);
    }
    let source = Source::new(&path.to_string_lossy(), &read_text(&path)?)?;
    if let Some(e) = source.doc.syntax.first() {
        return Err(format!(
            "{}: {}",
            path.display(),
            sherpa_yaml::document::yaml_problem(e.code).1
        ));
    }
    let data = source.doc.value;
    if differs(
        get(Some(&data), "version"),
        Some(&Json::String(file.version.clone())),
    ) {
        return Ok(out);
    }
    let or_empty = |v: Option<&Json>| match v {
        None | Some(Json::Null) => String::new(),
        other => text(other),
    };
    for e in arr(get(Some(&data), "equivalent")) {
        out.insert(
            text(get(Some(e), "mutant")),
            (
                or_empty(get(Some(e), "reason")),
                or_empty(get(Some(e), "by")),
            ),
        );
    }
    Ok(out)
}

/// `counterexampleOf`: the first walk whose records differ between the IR and the IR with the mutant.
pub fn counterexample_of(
    ws: &Rc<Workspace>,
    file: &Rc<IrFile>,
    mutant_id: &str,
) -> R<Option<String>> {
    let Some(mutant) = mutants_of(file).into_iter().find(|m| m.id == mutant_id) else {
        return Ok(None);
    };
    let mut data = file.data().clone();
    mutant.apply(&mut data);
    let changed = Rc::new(file.with_data(data)?);
    let mut sets: Vec<(&str, Vec<Json>)> = Vec::new();
    for (prefix, of) in [("", file), ("mutated:", &changed)] {
        if let Ok(walks) = build_walks(ws, of) {
            let list = arr(walks.get("walks"))
                .iter()
                .map(|w| {
                    let mut o = Obj::new();
                    for key in ["id", "start", "steps", "ports"] {
                        if let Some(v) = w.get(key) {
                            o.insert(key.into(), v.clone());
                        }
                    }
                    Json::Object(o)
                })
                .collect();
            sets.push((prefix, list));
        }
    }
    let run = |f: &Rc<IrFile>, walk: &Json| match Interpreter::new(ws, f).run(walk) {
        Ok(r) => sherpa_js::stringify(&json!([at(&r, "ok"), at(&r, "records")])),
        Err(m) => format!("error: {m}"),
    };
    for (prefix, walks) in &sets {
        for walk in walks {
            if run(file, walk) != run(&changed, walk) {
                return Ok(Some(format!("{prefix}{}", text(walk.get("id")))));
            }
        }
    }
    Ok(None)
}

/// `mutationReport`: the scenarios of one IR file against its mutants, on the reference interpreter alone.
pub fn mutation_report(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Json> {
    let all = mutants_of(file);
    let unobservable: Vec<Json> = all
        .iter()
        .filter(|m| !m.observable)
        .map(|m| json!({"id": m.id, "change": m.change}))
        .collect();
    let mutants: Vec<&Mutant> = all.iter().filter(|m| m.observable).collect();
    let total = mutants.len();
    let (mut caught, mut invalid) = (0usize, 0usize);
    let mut survivors: Vec<Json> = Vec::new();
    let mut equivalent: Vec<Json> = Vec::new();
    if total > 0 {
        let baseline = observed(&run_scenarios(ws, file)?);
        let declared = declared_equivalent(&ws.root, file)?;
        for mutant in &mutants {
            let mut data = file.data().clone();
            mutant.apply(&mut data);
            let results = match file
                .with_data(data)
                .and_then(|f| run_scenarios(ws, &Rc::new(f)))
            {
                Ok(r) => r,
                Err(_) => {
                    invalid += 1;
                    continue;
                }
            };
            if failed(&results) || observed(&results) != baseline {
                caught += 1;
                continue;
            }
            let declaration = declared.get(&mutant.id);
            // Declared equivalent: out of the score only if no walk shows a difference (0074).
            let counterexample = match declaration {
                Some(_) => counterexample_of(ws, file, &mutant.id)?,
                None => None,
            };
            match (declaration, &counterexample) {
                (Some((reason, by)), None) => equivalent.push(
                    json!({"id": mutant.id, "change": mutant.change, "reason": reason, "by": by}),
                ),
                _ => {
                    let mut o =
                        json!({"id": mutant.id, "path": mutant.path, "change": mutant.change});
                    if let Some(c) = counterexample {
                        o["counterexample"] = Json::String(c);
                    }
                    survivors.push(o);
                }
            }
        }
    }
    let counted = total as f64 - invalid as f64 - equivalent.len() as f64;
    let score = if total == 0 || counted == 0.0 {
        1.0
    } else {
        caught as f64 / counted
    };
    Ok(json!({
        "total": total,
        "caught": caught,
        "invalid": invalid,
        "survivors": survivors,
        "score": sherpa_js::json_number(score),
        "unobservable": unobservable,
        "equivalent": equivalent,
    }))
}
