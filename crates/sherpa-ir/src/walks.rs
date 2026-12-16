//! `interpreter/walks.ts`: the random walks of a feature, from seeds derived from its IR hash (mulberry32).

use crate::interp::{DrawCall, Interpreter};
use crate::js::*;
use crate::link::ir_hash;
use crate::samples::values_of;
use crate::scopes::{is_ignored, is_terminal, leaves};
use crate::version::ORACLE_VERSION;
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use sherpa_cel::Cel;
use std::cell::RefCell;
use std::rc::Rc;

type R<T> = Result<T, String>;

pub const WALKS: usize = 30;
pub const MAX_EVENTS: f64 = 12.0;
const MAX_SEEDS: usize = 300;
const TRIES_PER_STEP: usize = 6;

/// mulberry32, seeded with the first four bytes of the seed's SHA-256.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: &str) -> Rng {
        use sha2::Digest;
        let d = sha2::Sha256::digest(seed.as_bytes());
        Rng(u32::from_be_bytes([d[0], d[1], d[2], d[3]]))
    }

    pub fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

type Shared = Rc<RefCell<Rng>>;

fn pick<T: Clone>(rng: &Shared, list: &[T]) -> Option<T> {
    let x = rng.borrow_mut().draw();
    list.get((x * list.len() as f64).floor() as usize).cloned()
}

fn literal(v: Option<&Json>) -> Option<Json> {
    v.map(|v| Json::String(sherpa_js::stringify(v)))
}

/// Values of a type: those of that type already on the screen, lists of up to three items, then the plain ones.
fn choices(
    ws: &Rc<Workspace>,
    file: &Rc<IrFile>,
    cel: &Cel,
    ty: &str,
    seen: &[Json],
    rng: &Shared,
) -> R<Vec<Json>> {
    let plain = values_of(ws, file, ty)?;
    let units: Vec<u16> = ty.encode_utf16().collect();
    let is_list = ty.starts_with("list<");
    let inner = if is_list {
        String::from_utf16_lossy(&units[5..units.len() - 1])
    } else {
        String::new()
    };
    let list = if is_list {
        values_of(ws, file, &inner)?
    } else {
        Vec::new()
    };
    let mut lists = Vec::new();
    if !list.is_empty() {
        for n in 0..4 {
            let mut items = Vec::new();
            for _ in 0..n {
                let mut pool = list.clone();
                pool.extend(
                    seen.iter()
                        .filter(|v| cel.conforms(v, &inner).is_none())
                        .cloned(),
                );
                items.push(pick(rng, &pool).unwrap_or(Json::Null));
            }
            lists.push(Json::Array(items));
        }
    }
    let mut out: Vec<Json> = seen
        .iter()
        .filter(|v| cel.conforms(v, ty).is_none())
        .cloned()
        .collect();
    out.extend(lists);
    out.extend(plain);
    Ok(out)
}

/// Every value inside a value, the value first.
fn values_in(value: &Json, out: &mut Vec<Json>) {
    if value.is_null() {
        return;
    }
    out.push(value.clone());
    match value {
        Json::Array(a) => a.iter().for_each(|v| values_in(v, out)),
        Json::Object(o) => sherpa_js::js_entries(o)
            .into_iter()
            .for_each(|(_, v)| values_in(v, out)),
        _ => {}
    }
}

/// The events a person can send: those no effect or route sends on its own.
fn user_events(feature: &Json, screen: &Json) -> Vec<Json> {
    fn visit(v: &Json, internal: &mut Vec<String>) {
        match v {
            Json::Array(a) => a.iter().for_each(|x| visit(x, internal)),
            Json::Object(o) => {
                for key in ["onSuccess", "onFailure"] {
                    if let Some(Json::String(s)) = o.get(key) {
                        internal.push(s.clone());
                    }
                }
                if let Some(Json::String(s)) = o.get("onArrive").and_then(|a| a.get("event")) {
                    internal.push(s.clone());
                }
                sherpa_js::js_entries(o)
                    .into_iter()
                    .for_each(|(_, x)| visit(x, internal));
            }
            _ => {}
        }
    }
    let mut internal = Vec::new();
    visit(feature, &mut internal);
    arr(get(at(screen, "viewState"), "events"))
        .iter()
        .filter(|e| {
            !at(e, "id")
                .and_then(Json::as_str)
                .is_some_and(|id| internal.iter().any(|x| x == id))
        })
        .cloned()
        .collect()
}

struct Generator {
    ws: Rc<Workspace>,
    file: Rc<IrFile>,
    cel: Cel,
}

/// A walk's answers drawn from the contract: a declared error now and then, else a value its postconditions accept.
fn drawer(
    ws: Rc<Workspace>,
    rng: Shared,
    seen: Vec<Json>,
    drawn: Rc<RefCell<Vec<Json>>>,
) -> crate::interp::Draw {
    Box::new(move |call: &DrawCall| {
        let errors = arr(at(call.operation, "errors")).to_vec();
        if !errors.is_empty() && rng.borrow_mut().draw() < 0.25 {
            let answer = json!({"operation": call.r, "fails": pick(&rng, &errors)});
            drawn.borrow_mut().push(answer.clone());
            return Ok(Some(answer));
        }
        let cel = Cel::new(ws.resolver(&call.port));
        let output = text(at(call.operation, "output"));
        let mut items = Vec::new();
        if output.starts_with("list<") {
            let units: Vec<u16> = output.encode_utf16().collect();
            let inner = String::from_utf16_lossy(&units[5..units.len() - 1]);
            for v in choices(&ws, &call.port, &cel, &inner, &seen, &rng)? {
                if call.valid(&Json::Array(vec![v.clone()]))? {
                    items.push(v);
                }
            }
        }
        let mut options = Vec::new();
        if !items.is_empty() {
            for i in 0..8 {
                let mut list = Vec::new();
                for _ in 0..1 + (i % 3) {
                    list.push(pick(&rng, &items).unwrap_or(Json::Null));
                }
                options.push(Json::Array(list));
            }
        }
        options.extend(choices(&ws, &call.port, &cel, &output, &seen, &rng)?);
        let mut order: Vec<(f64, Json)> = options
            .into_iter()
            .map(|v| (rng.borrow_mut().draw(), v))
            .collect();
        order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, v) in order {
            if call.valid(&v)? {
                let answer = json!({"operation": call.r, "returns": sherpa_js::stringify(&v)});
                drawn.borrow_mut().push(answer.clone());
                return Ok(Some(answer));
            }
        }
        Ok(None)
    })
}

impl Generator {
    fn run(&self, walk: &Json, draw: Option<crate::interp::Draw>) -> R<Json> {
        let mut it = match draw {
            Some(d) => Interpreter::with_draw(&self.ws, &self.file, d),
            None => Interpreter::new(&self.ws, &self.file),
        };
        it.run(walk)
    }

    fn screen(&self, id: &Json) -> Json {
        arr(self.file.get("screens"))
            .iter()
            .find(|s| at(s, "id") == Some(id))
            .cloned()
            .unwrap_or(Json::Null)
    }

    fn starts(&self, rng: &Shared) -> R<Json> {
        let entries = arr(get(self.file.get("navigation"), "entries")).to_vec();
        let screens = arr(self.file.get("screens")).to_vec();
        if !entries.is_empty() && (rng.borrow_mut().draw() < 0.6 || screens.is_empty()) {
            let e = pick(rng, &entries).unwrap_or(Json::Null);
            return Ok(json!({"entry": at(&e, "id")}));
        }
        let screen = pick(rng, &screens).unwrap_or(Json::Null);
        let params = arr(at(&screen, "params")).to_vec();
        let mut values = Obj::new();
        for p in &params {
            let list = choices(
                &self.ws,
                &self.file,
                &self.cel,
                &text(at(p, "type")),
                &[],
                rng,
            )?;
            if let Some(v) = literal(pick(rng, &list).as_ref()) {
                values.insert(text(at(p, "id")), v);
            }
        }
        let mut out = Obj::new();
        out.insert(
            "screen".into(),
            at(&screen, "id").cloned().unwrap_or(Json::Null),
        );
        if !params.is_empty() {
            out.insert("with".into(), Json::Object(values));
        }
        Ok(Json::Object(out))
    }

    fn walk(&self, index: usize, seed: &str) -> R<Option<Json>> {
        let rng: Shared = Rc::new(RefCell::new(Rng::new(&format!("{seed}:{index}"))));
        let length = 1 + (rng.borrow_mut().draw() * MAX_EVENTS).floor() as usize;
        let start = self.starts(&rng)?;
        let mut steps: Vec<Json> = Vec::new();
        let mut ports: Vec<Json> = Vec::new();
        let script = |steps: &[Json], ports: &[Json]| json!({"id": format!("seed{index}"), "start": start, "steps": steps, "ports": ports});
        let drawn = Rc::new(RefCell::new(Vec::new()));
        let mut result = self.run(
            &script(&steps, &ports),
            Some(drawer(
                self.ws.clone(),
                rng.clone(),
                Vec::new(),
                drawn.clone(),
            )),
        )?;
        if at(&result, "ok") != Some(&Json::Bool(true)) {
            return Ok(None);
        }
        ports.extend(drawn.borrow().iter().cloned());
        for _ in 0..length {
            let last = arr(at(&result, "records"))
                .last()
                .cloned()
                .unwrap_or(Json::Null);
            let screen = self.screen(at(&last, "screen").unwrap_or(&Json::Null));
            let machine = at(&screen, "viewState");
            let state = text(at(&last, "state"));
            if is_terminal(machine, &state) {
                break;
            }
            let events = user_events(self.file.data(), &screen);
            let handled: Vec<Json> = events
                .iter()
                .filter(|e| {
                    arr(get(machine, "transitions"))
                        .iter()
                        .any(|t| at(t, "event") == at(e, "id") && leaves(t, &state))
                })
                .cloned()
                .collect();
            let ignored: Vec<Json> = events
                .iter()
                .filter(|e| is_ignored(machine, &state, &text(at(e, "id"))))
                .cloned()
                .collect();
            let mut top = vec![
                at(&last, "viewState").cloned().unwrap_or(Json::Null),
                at(&last, "derived").cloned().unwrap_or(Json::Null),
            ];
            top.extend(
                arr(at(&last, "calls"))
                    .iter()
                    .map(|c| at(c, "returns").cloned().unwrap_or(Json::Null)),
            );
            let mut seen = Vec::new();
            values_in(&Json::Array(top), &mut seen);
            let mut extended = false;
            let mut tries = 0;
            while tries < TRIES_PER_STEP && !extended {
                tries += 1;
                let pool = if !handled.is_empty()
                    && (rng.borrow_mut().draw() < 0.85 || ignored.is_empty())
                {
                    &handled
                } else {
                    &ignored
                };
                if pool.is_empty() {
                    break;
                }
                let event = pick(&rng, pool).unwrap_or(Json::Null);
                let params = arr(at(&event, "params")).to_vec();
                let mut args = Obj::new();
                for p in &params {
                    let list = choices(
                        &self.ws,
                        &self.file,
                        &self.cel,
                        &text(at(p, "type")),
                        &seen,
                        &rng,
                    )?;
                    if let Some(v) = literal(pick(&rng, &list).as_ref()) {
                        args.insert(text(at(p, "id")), v);
                    }
                }
                let mut step = Obj::new();
                step.insert(
                    "send".into(),
                    at(&event, "id").cloned().unwrap_or(Json::Null),
                );
                if !params.is_empty() {
                    step.insert("with".into(), Json::Object(args));
                }
                let step = Json::Object(step);
                let mut next_steps = steps.clone();
                next_steps.push(step.clone());
                let drawn = Rc::new(RefCell::new(Vec::new()));
                let next = self.run(
                    &script(&next_steps, &ports),
                    Some(drawer(
                        self.ws.clone(),
                        rng.clone(),
                        seen.clone(),
                        drawn.clone(),
                    )),
                )?;
                if at(&next, "ok") != Some(&Json::Bool(true)) {
                    continue;
                }
                steps.push(step);
                ports.extend(drawn.borrow().iter().cloned());
                result = next;
                extended = true;
            }
            if !extended {
                break;
            }
        }
        let fin = self.run(&script(&steps, &ports), None)?;
        if at(&fin, "ok") != Some(&Json::Bool(true)) {
            return Ok(None);
        }
        Ok(Some(
            json!({"index": index, "start": start, "steps": steps, "ports": ports, "records": at(&fin, "records")}),
        ))
    }
}

/// `walkSeed`: the hash of what the IR says, without its version, as a file written at format 0.1.
pub fn walk_seed(data: &Json) -> String {
    let mut content = match data {
        Json::Object(o) => o.clone(),
        _ => Obj::new(),
    };
    content.shift_remove("version");
    content.insert("sherpa".into(), json!("0.1"));
    ir_hash(&Json::Object(content))
}

/// `buildWalks`.
pub fn build_walks(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Json> {
    if file.kind != "feature" {
        return Err(format!(
            "{} is a {}: only a feature has walks",
            file.id, file.kind
        ));
    }
    let seed = walk_seed(file.data());
    let generator = Generator {
        ws: ws.clone(),
        file: file.clone(),
        cel: Cel::new(ws.resolver(file)),
    };
    let mut walks: Vec<Json> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let (mut tried, mut dropped) = (0, 0);
    let mut index = 0;
    while index < MAX_SEEDS && walks.len() < WALKS {
        tried += 1;
        let walk = generator.walk(index, &seed)?;
        index += 1;
        let key = walk
            .as_ref()
            .map(|w| sherpa_js::stringify(at(w, "records").unwrap_or(&Json::Null)))
            .unwrap_or_default();
        let Some(walk) = walk.filter(|_| !seen.contains(&key)) else {
            dropped += 1;
            continue;
        };
        seen.push(key);
        let n = walks.len() + 1;
        let mut out = Obj::new();
        out.insert("id".into(), json!(format!("walk{n:02}")));
        out.insert("title".into(), json!(format!("Random walk {n}")));
        if let Json::Object(o) = walk {
            out.extend(o);
        }
        walks.push(Json::Object(out));
    }
    Ok(
        json!({"oracle": ORACLE_VERSION, "ir": file.id, "version": file.version, "irHash": ir_hash(file.data()),
        "seed": seed, "tried": tried, "dropped": dropped, "walks": walks}),
    )
}

/// Runs each scenario of a list in a fresh interpreter, as `runAll` does.
fn run_all(ws: &Rc<Workspace>, file: &Rc<IrFile>, list: &[Json]) -> R<Vec<Json>> {
    list.iter()
        .map(|sc| Interpreter::new(ws, file).run(sc))
        .collect()
}

/// `walkSelfTest`: the walks against the mutants of their IR, how many of the changes the scenarios are measured on a walk
/// notices. A mutant whose IR no longer runs is not counted.
pub fn walk_self_test(ws: &Rc<Workspace>, file: &Rc<IrFile>, walks: &Json) -> R<Json> {
    use crate::mutate::{failed, mutants_of, observed};
    let scenarios: Vec<Json> = arr(at(file.data(), "scenarios")).to_vec();
    let walk_list: Vec<Json> = arr(at(walks, "walks"))
        .iter()
        .map(|w| {
            let mut o = serde_json::Map::new();
            for k in ["id", "start", "steps", "ports"] {
                if let Some(v) = at(w, k) {
                    o.insert(k.into(), v.clone());
                }
            }
            Json::Object(o)
        })
        .collect();
    let base_scenarios = observed(&run_all(ws, file, &scenarios)?);
    let base_walks = observed(&run_all(ws, file, &walk_list)?);
    let (mut counted, mut by_walks, mut by_scenarios) = (0usize, 0usize, 0usize);
    let mut only = Vec::new();
    for mutant in mutants_of(file).iter().filter(|m| m.observable) {
        let mut data = file.data().clone();
        mutant.apply(&mut data);
        let Ok(changed) = file.with_data(data) else {
            continue;
        };
        let changed = Rc::new(changed);
        let (Ok(sr), Ok(wr)) = (
            run_all(ws, &changed, &scenarios),
            run_all(ws, &changed, &walk_list),
        ) else {
            continue;
        };
        counted += 1;
        let k_s = failed(&sr) || observed(&sr) != base_scenarios;
        let k_w = failed(&wr) || observed(&wr) != base_walks;
        by_scenarios += k_s as usize;
        by_walks += k_w as usize;
        if k_s && !k_w {
            only.push(Json::String(mutant.change.clone()));
        }
    }
    let score = if counted == 0 {
        1.0
    } else {
        by_walks as f64 / counted as f64
    };
    Ok(
        json!({"counted": counted, "byWalks": by_walks, "byScenarios": by_scenarios, "onlyScenarios": only, "score": sherpa_js::json_number(score)}),
    )
}
