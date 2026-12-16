//! `interpreter/samples.ts` and `interpreter/defaults.ts`: values of a type worth trying, a domain's invariant vectors, a
//! port's contract cases, and whether an optional port's default holds its contract.

use crate::interp::conforms;
use crate::js::*;
use crate::scopes::{field_scope, subject_name};
use crate::workspace::{IrFile, Workspace};
use base64::Engine as _;
use serde_json::{Value as Json, json};
use sherpa_cel::Cel;
use sherpa_cel::irtype::{TypeExpr, parse_type};
use std::rc::Rc;

type R<T> = Result<T, String>;

const MAX_TRIES: usize = 5000;

/// A type of an IR, with the file that declares it: its invariants are read in that file's scope.
#[derive(Clone)]
pub struct Def {
    pub json: Json,
    pub owner: Rc<IrFile>,
}

impl Def {
    fn id(&self) -> String {
        text(at(&self.json, "id"))
    }
}

/// `resolve(type)` of a file.
fn resolve(ws: &Rc<Workspace>, file: &Rc<IrFile>, alias: Option<&str>, name: &str) -> Option<Def> {
    ws.type_def(file, alias, name)
        .map(|(json, owner)| Def { json, owner })
}

struct Limits {
    numbers: Vec<f64>,
    timestamps: Vec<String>,
    durations: Vec<String>,
}

fn dedupe(list: Vec<Json>) -> Vec<Json> {
    let mut out: Vec<Json> = Vec::new();
    for x in list {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// JavaScript's `\s`.
const JS_SPACE: &str = r"[\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";

/// The whole numbers written in a list of expressions (JavaScript's `\b` is ASCII).
fn boundaries(exprs: &[String]) -> Vec<f64> {
    let strings = regex::Regex::new(r#""(?:[^"\\]|\\.)*""#).expect("a fixed pattern");
    let digits = regex::Regex::new(r"(?-u:\b)[0-9]+(?-u:\b)").expect("a fixed pattern");
    let mut found: Vec<f64> = Vec::new();
    for e in exprs {
        let cleaned = strings.replace_all(e, "");
        for m in digits.find_iter(&cleaned) {
            let n = sherpa_cel::jsnum::string_to_number(m.as_str());
            if !found.contains(&n) {
                found.push(n);
            }
        }
    }
    found.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    found
}

fn stamp(ms: f64) -> String {
    sherpa_store::clock::to_iso(ms as i64).replace(".000Z", "Z")
}

/// `durationNear`: a duration literal moved by some milliseconds, written as the engine writes a duration.
fn duration_near(literal: &str, ms: f64) -> R<String> {
    let expr = format!(
        "duration(s) + duration(\"{}s\")",
        sherpa_js::js_number(ms / 1000.0)
    );
    let mut values = Obj::new();
    values.insert("s".into(), Json::String(literal.to_string()));
    let v = Cel::default().evaluate(
        &expr,
        &vec![("s".to_string(), "string".to_string())],
        &values,
    )?;
    Ok(text(Some(&v)))
}

fn moments(exprs: &[String]) -> R<(Vec<String>, Vec<String>)> {
    let found = |name: &str| -> Vec<String> {
        let re = regex::Regex::new(&format!(
            r#"(?-u:\b){name}\({JS_SPACE}*"([^"]+)"{JS_SPACE}*\)"#
        ))
        .expect("a fixed pattern");
        exprs
            .iter()
            .flat_map(|e| {
                re.captures_iter(e)
                    .map(|c| c[1].to_string())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let mut timestamps: Vec<String> = Vec::new();
    for t in found("timestamp") {
        let ms = sherpa_cel::date_ms(&t)?;
        if ms.is_nan() {
            continue;
        }
        for s in [stamp(ms), stamp(ms - 1.0), stamp(ms + 1.0)] {
            if !timestamps.contains(&s) {
                timestamps.push(s);
            }
        }
    }
    let mut durations: Vec<String> = Vec::new();
    for d in found("duration") {
        let near: R<Vec<String>> = [0.0, -1.0, 1.0]
            .iter()
            .map(|ms| duration_near(&d, *ms))
            .collect();
        match near {
            Ok(list) => {
                for s in list {
                    if !durations.contains(&s) {
                        durations.push(s);
                    }
                }
            }
            Err(m) if m.starts_with("gap(") => return Err(m),
            Err(_) => {}
        }
    }
    Ok((timestamps, durations))
}

fn limits_of(exprs: &[String]) -> R<Limits> {
    let (timestamps, durations) = moments(exprs)?;
    Ok(Limits {
        numbers: boundaries(exprs),
        timestamps,
        durations,
    })
}

fn sized(n: f64) -> Option<usize> {
    (n > 0.0 && n <= 100000.0).then_some(n as usize)
}

/// Values of a type worth trying, the plainest first.
fn candidates(
    ws: &Rc<Workspace>,
    file: &Rc<IrFile>,
    ty: Option<&TypeExpr>,
    all: &Limits,
) -> R<Vec<Json>> {
    let Some(ty) = ty else { return Ok(Vec::new()) };
    let limits = &all.numbers;
    Ok(match ty {
        TypeExpr::Prim(name) => match name.as_str() {
            "string" => {
                let mut out: Vec<Json> = ["Sample", "", " ", "\u{a0}", "a"]
                    .iter()
                    .map(|s| json!(s))
                    .collect();
                for n in limits.iter().filter_map(|n| sized(*n)) {
                    out.push(json!("a".repeat(n)));
                    out.push(json!("a".repeat(n + 1)));
                    out.push(json!("\u{1F600}".repeat(n)));
                }
                out
            }
            "int" => {
                let mut out = vec![1.0, 0.0, -1.0];
                for n in limits {
                    out.extend([n - 1.0, *n, n + 1.0]);
                }
                dedupe(out.into_iter().map(sherpa_js::json_number).collect())
            }
            "double" => vec![json!(1.5), json!(0), json!(-1.5)],
            "bool" => vec![json!(true), json!(false)],
            "timestamp" => {
                let mut out: Vec<Json> = [
                    "2026-01-02T03:04:05Z",
                    "1970-01-01T00:00:00Z",
                    "2026-01-02T03:04:05.250Z",
                ]
                .iter()
                .map(|s| json!(s))
                .collect();
                out.extend(all.timestamps.iter().map(|s| json!(s)));
                dedupe(out)
            }
            "duration" => {
                let mut out: Vec<Json> = ["90s", "0s", "-1s", "0.25s"]
                    .iter()
                    .map(|s| json!(s))
                    .collect();
                out.extend(all.durations.iter().map(|s| json!(s)));
                dedupe(out)
            }
            "bytes" => {
                let b64 =
                    |n: usize| base64::engine::general_purpose::STANDARD.encode(vec![b'a'; n]);
                let mut out = vec![json!("AQID"), json!("")];
                for n in limits.iter().filter_map(|n| sized(*n)) {
                    out.push(json!(b64(n)));
                    out.push(json!(b64(n + 1)));
                }
                out
            }
            _ => Vec::new(),
        },
        TypeExpr::Unit => vec![Json::Null],
        TypeExpr::List(item) => match candidates(ws, file, Some(item), all)?.into_iter().next() {
            None => vec![json!([])],
            Some(first) => vec![json!([]), json!([first])],
        },
        TypeExpr::Map(_, _) => vec![json!({})],
        TypeExpr::Named { alias, name } => {
            let Some(def) = resolve(ws, file, alias.as_deref(), name) else {
                return Ok(Vec::new());
            };
            if is(at(&def.json, "kind"), "enum") {
                arr(at(&def.json, "values"))
                    .iter()
                    .map(|v| at(v, "id").cloned().unwrap_or(Json::Null))
                    .collect()
            } else {
                base_of(ws, &def)?
                    .map(|b| vec![Json::Object(b)])
                    .unwrap_or_default()
            }
        }
    })
}

/// The first invariant a value breaks, in the order of the IR.
fn broken(ws: &Rc<Workspace>, def: &Def, value: &Json) -> R<Option<String>> {
    let cel = Cel::new(ws.resolver(&def.owner));
    let id = def.id();
    let name = subject_name(&id);
    let scope = vec![(name.clone(), id.clone())];
    let mut values = Obj::new();
    values.insert(name, value.clone());
    for inv in arr(at(&def.json, "invariants")) {
        if cel.evaluate(&text(at(inv, "expr")), &scope, &values)? != Json::Bool(true) {
            return Ok(Some(text(at(inv, "id"))));
        }
    }
    Ok(None)
}

fn field_choices(ws: &Rc<Workspace>, def: &Def) -> R<Vec<(String, Vec<Json>)>> {
    let exprs: Vec<String> = arr(at(&def.json, "invariants"))
        .iter()
        .map(|i| text(at(i, "expr")))
        .collect();
    let limits = limits_of(&exprs)?;
    arr(at(&def.json, "fields"))
        .iter()
        .map(|f| {
            let ty = at(f, "type").and_then(Json::as_str).and_then(parse_type);
            Ok((
                text(at(f, "id")),
                candidates(ws, &def.owner, ty.as_ref(), &limits)?,
            ))
        })
        .collect()
}

/// Every combination, the first choices first, up to a bound.
fn combinations(choices: &[(String, Vec<Json>)]) -> Vec<Obj> {
    let mut out = Vec::new();
    if choices.iter().any(|(_, l)| l.is_empty()) {
        return out;
    }
    let mut index = vec![0usize; choices.len()];
    for _ in 0..MAX_TRIES {
        let mut o = Obj::new();
        for (n, (id, list)) in choices.iter().enumerate() {
            o.insert(id.clone(), list[index[n]].clone());
        }
        out.push(o);
        let mut at = choices.len() as isize - 1;
        while at >= 0 {
            let a = at as usize;
            index[a] += 1;
            if index[a] >= choices[a].1.len() {
                index[a] = 0;
                at -= 1;
            } else {
                break;
            }
        }
        if at < 0 {
            break;
        }
    }
    out
}

/// A value of an entity or value type that breaks no invariant.
pub fn base_of(ws: &Rc<Workspace>, def: &Def) -> R<Option<Obj>> {
    for value in combinations(&field_choices(ws, def)?) {
        if broken(ws, def, &Json::Object(value.clone()))?.is_none() {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

/// JavaScript's `===` of a candidate and a field's value: objects and arrays are never the same.
fn same(a: &Json, b: Option<&Json>) -> bool {
    match (a, b) {
        (Json::Object(_) | Json::Array(_), _) => false,
        (Json::Number(x), Some(Json::Number(y))) => x.as_f64() == y.as_f64(),
        (x, Some(y)) => x == y,
        _ => false,
    }
}

/// `invariantVectors`: `{samples, invariants}`.
pub fn invariant_vectors(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<(Obj, Vec<Json>)> {
    let mut samples = Obj::new();
    let mut invariants = Vec::new();
    for ty in arr(file.get("types")) {
        if is(at(ty, "kind"), "enum") {
            continue;
        }
        let tid = text(at(ty, "id"));
        let def = resolve(ws, file, None, &tid).ok_or_else(|| {
            format!("Cannot read properties of undefined (reading 'kind'): {tid}")
        })?;
        let Some(base) = base_of(ws, &def)? else {
            return Err(format!(
                "no value of {tid} that satisfies its invariants was found in {MAX_TRIES} tries"
            ));
        };
        samples.insert(tid.clone(), Json::Object(base.clone()));
        if arr(at(&def.json, "invariants")).is_empty() {
            continue;
        }
        invariants.push(json!({"type": def.id(), "value": base, "broken": null}));
        for (field, list) in field_choices(ws, &def)? {
            for candidate in list {
                if same(&candidate, base.get(&field)) {
                    continue;
                }
                let mut value = base.clone();
                value.insert(field.clone(), candidate);
                let value = Json::Object(value);
                let b = broken(ws, &def, &value)?;
                invariants.push(json!({"type": def.id(), "value": value, "broken": b}));
            }
        }
    }
    Ok((samples, invariants))
}

/// `contractCases`.
pub fn contract_cases(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Vec<Json>> {
    let cel = Cel::new(ws.resolver(file));
    let mut cases = Vec::new();
    let mut first: Vec<Json> = Vec::new();
    for operation in arr(file.get("operations")) {
        let oid = text(at(operation, "id"));
        let inputs = arr(at(operation, "input"));
        let scope = field_scope(at(operation, "input"));
        let conditions: Vec<String> = arr(at(operation, "preconditions"))
            .iter()
            .chain(arr(at(operation, "postconditions")))
            .map(|c| text(at(c, "expr")))
            .collect();
        let limits = limits_of(&conditions)?;
        let mut choices: Vec<(String, Vec<Json>)> = Vec::new();
        for input in inputs {
            let ty = at(input, "type")
                .and_then(Json::as_str)
                .and_then(parse_type);
            let def = match &ty {
                Some(TypeExpr::Named { alias, name }) => resolve(ws, file, alias.as_deref(), name),
                _ => None,
            };
            let iid = text(at(input, "id"));
            match def.filter(|d| !is(at(&d.json, "kind"), "enum")) {
                None => choices.push((iid, candidates(ws, file, ty.as_ref(), &limits)?)),
                Some(def) => {
                    let short: Vec<(String, Vec<Json>)> = field_choices(ws, &def)?
                        .into_iter()
                        .map(|(id, list)| {
                            (
                                id,
                                list.into_iter()
                                    .filter(|v| {
                                        v.as_str().is_none_or(|s| sherpa_js::utf16_len(s) < 200)
                                    })
                                    .collect(),
                            )
                        })
                        .collect();
                    let mut kept = Vec::new();
                    for value in combinations(&short) {
                        let v = Json::Object(value);
                        if broken(ws, &def, &v)?.is_none() {
                            kept.push(v);
                        }
                    }
                    kept.truncate(500);
                    choices.push((iid, kept));
                }
            }
        }
        let mut tried: Vec<String> = Vec::new();
        let mut kept = 0usize;
        let all = if inputs.is_empty() {
            vec![Obj::new()]
        } else {
            combinations(&choices)
        };
        for args in all {
            let mut allowed = true;
            for pre in arr(at(operation, "preconditions")) {
                if cel.evaluate(&text(at(pre, "expr")), &scope.0, &args)? != Json::Bool(true) {
                    allowed = false;
                    break;
                }
            }
            if !allowed {
                continue;
            }
            let mut parts: Vec<String> = Vec::new();
            for (name, value) in sherpa_js::js_entries(&args) {
                match value {
                    Json::Object(o) => {
                        for (k, v) in sherpa_js::js_entries(o) {
                            parts.push(format!("{name}.{k}={}", sherpa_js::stringify(v)));
                        }
                    }
                    Json::Array(a) => {
                        for (k, v) in a.iter().enumerate() {
                            parts.push(format!("{name}.{k}={}", sherpa_js::stringify(v)));
                        }
                    }
                    v => parts.push(format!("{name}={}", sherpa_js::stringify(v))),
                }
            }
            if kept > 0 && parts.iter().all(|p| tried.contains(p)) {
                continue;
            }
            for p in parts {
                if !tried.contains(&p) {
                    tried.push(p);
                }
            }
            let call = json!({"operation": oid, "args": args});
            if kept == 0 {
                first.push(call.clone());
            }
            kept += 1;
            cases.push(json!({"id": format!("{oid}-{kept}"), "calls": [call]}));
        }
        if kept == 0 {
            return Err(format!(
                "no arguments that satisfy the preconditions of {oid} were found"
            ));
        }
    }
    if first.len() > 1 {
        cases.push(json!({"id": "in-order", "calls": first}));
    }
    Ok(cases)
}

/// `checkObservation`: what is wrong with what a call of a port made an implementation do, or nothing.
pub fn check_observation(ws: &Rc<Workspace>, file: &Rc<IrFile>, seen: &Json) -> R<Option<String>> {
    let Some(operation) = arr(file.get("operations"))
        .iter()
        .find(|o| at(o, "id") == at(seen, "operation"))
    else {
        return Ok(Some(format!(
            "the port has no operation {}",
            text(at(seen, "operation"))
        )));
    };
    let oid = text(at(operation, "id"));
    let cel = Cel::new(ws.resolver(file));
    if let Some(error) = at(seen, "error") {
        return Ok(if arr(at(operation, "errors")).contains(error) {
            None
        } else {
            Some(format!(
                "{oid} failed with {}, which the operation does not declare",
                text(Some(error))
            ))
        });
    }
    let output = text(at(operation, "output"));
    let problem = if is(at(operation, "output"), "unit") {
        None
    } else {
        conforms(&cel, at(seen, "result"), &output)
    };
    if let Some(p) = problem {
        return Ok(Some(format!("the result of {oid} is not a {output}: {p}")));
    }
    let mut scope = field_scope(at(operation, "input"));
    scope.set("result", &output);
    let mut values = match at(seen, "args") {
        Some(Json::Object(o)) => o.clone(),
        _ => Obj::new(),
    };
    if let Some(r) = at(seen, "result") {
        values.insert("result".into(), r.clone());
    }
    for post in arr(at(operation, "postconditions")) {
        if cel.evaluate(&text(at(post, "expr")), &scope.0, &values)? != Json::Bool(true) {
            return Ok(Some(format!(
                "the result of {oid} breaks the postcondition {} ({})",
                text(at(post, "id")),
                text(at(post, "expr"))
            )));
        }
    }
    Ok(None)
}

fn default_value(ws: &Rc<Workspace>, file: &Rc<IrFile>, operation: &Json) -> R<Json> {
    Cel::new(ws.resolver(file)).evaluate(
        &text(get(at(operation, "default"), "returns")),
        &Vec::new(),
        &Obj::new(),
    )
}

fn default_answer(ws: &Rc<Workspace>, file: &Rc<IrFile>, operation: &Json, args: &Json) -> R<Json> {
    let answer = at(operation, "default");
    let mut out = Obj::new();
    out.insert(
        "operation".into(),
        at(operation, "id").cloned().unwrap_or(Json::Null),
    );
    out.insert("args".into(), args.clone());
    if let Some(f) = get(answer, "fails") {
        out.insert("error".into(), f.clone());
    } else if get(answer, "returns").is_some() {
        out.insert("result".into(), default_value(ws, file, operation)?);
    }
    Ok(Json::Object(out))
}

/// `defaultProblems`: `(operation, message)` for each way the default of an optional port breaks its contract.
pub fn default_problems(ws: &Rc<Workspace>, file: &Rc<IrFile>) -> R<Vec<(String, String)>> {
    if file.get("optional") != Some(&Json::Bool(true)) {
        return Ok(Vec::new());
    }
    let mut problems = Vec::new();
    let operations = arr(file.get("operations"));
    for op in operations {
        if !is(at(op, "output"), "unit") && at(op, "default").is_none() {
            let oid = text(at(op, "id"));
            problems.push((
                oid.clone(),
                format!("{oid} gives a {} and has no default: an optional port says what its default answers", text(at(op, "output"))),
            ));
        }
    }
    for op in operations {
        if get(at(op, "default"), "returns").is_none() {
            continue;
        }
        if let Err(m) = default_value(ws, file, op) {
            if m.starts_with("gap(") {
                return Err(m);
            }
            let oid = text(at(op, "id"));
            problems.push((
                oid.clone(),
                format!("the default of {oid} must be a constant that reads no input: {m}"),
            ));
        }
    }
    if !problems.is_empty() {
        return Ok(problems);
    }
    let cases = match contract_cases(ws, file) {
        Ok(c) => c,
        Err(m) if m.starts_with("gap(") => return Err(m),
        Err(m) => {
            return Ok(vec![(
                String::new(),
                format!("the contract cases cannot be made: {m}"),
            )]);
        }
    };
    let mut seen: Vec<String> = Vec::new();
    for item in &cases {
        for call in arr(at(item, "calls")) {
            let Some(op) = operations
                .iter()
                .find(|o| at(o, "id") == at(call, "operation"))
            else {
                continue;
            };
            let oid = text(at(op, "id"));
            if seen.contains(&oid) {
                continue;
            }
            let args = at(call, "args").cloned().unwrap_or(Json::Null);
            let problem = match default_answer(ws, file, op, &args)
                .and_then(|a| check_observation(ws, file, &a))
            {
                Ok(p) => p,
                Err(m) if m.starts_with("gap(") => return Err(m),
                Err(m) => Some(format!("its default cannot be evaluated: {m}")),
            };
            if let Some(p) = problem {
                seen.push(oid.clone());
                problems.push((
                    oid.clone(),
                    format!(
                        "the default of {oid}, called with {}: {p}",
                        sherpa_js::stringify(&args)
                    ),
                ));
            }
        }
    }
    Ok(problems)
}

/// `valuesOf`: plain values of a type, as the contract cases and the random walks try them.
pub fn values_of(ws: &Rc<Workspace>, file: &Rc<IrFile>, ty: &str) -> R<Vec<Json>> {
    let parsed = parse_type(ty);
    let def = match &parsed {
        Some(TypeExpr::Named { alias, name }) => resolve(ws, file, alias.as_deref(), name),
        _ => None,
    };
    if let Some(def) =
        def.filter(|d| !is(at(&d.json, "kind"), "enum") && truthy(at(&d.json, "fields")))
    {
        return variants_of(ws, &def);
    }
    let none = Limits {
        numbers: Vec::new(),
        timestamps: Vec::new(),
        durations: Vec::new(),
    };
    candidates(ws, file, parsed.as_ref(), &none)
}

/// A valid value of an entity or value type, and the valid values that differ from it in one field.
fn variants_of(ws: &Rc<Workspace>, def: &Def) -> R<Vec<Json>> {
    let Some(base) = base_of(ws, def)? else {
        return Ok(Vec::new());
    };
    let mut out = vec![Json::Object(base.clone())];
    for (field, list) in field_choices(ws, def)? {
        for candidate in list {
            if same(&candidate, base.get(&field))
                || candidate
                    .as_str()
                    .is_some_and(|s| sherpa_js::utf16_len(s) > 200)
            {
                continue;
            }
            let mut value = base.clone();
            value.insert(field.clone(), candidate);
            let value = Json::Object(value);
            if broken(ws, def, &value)?.is_none() {
                out.push(value);
            }
        }
    }
    Ok(out)
}
