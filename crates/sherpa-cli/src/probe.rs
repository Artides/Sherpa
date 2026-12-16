//! The probe (S7-R0-06): one JSON request per line on stdin, one JSON answer per line, for the differential harness. The
//! verbs are those of `src/cli/probe.ts`, ported slice by slice; a verb not ported yet is answered as an unknown verb would be.
//! Deleted at the cutover.

use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn verb(name: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "json.canonical" => Ok(Value::String(sherpa_js::canonical_json(
            r.get("value").unwrap_or(&Value::Null),
        ))),
        "hash" => Ok(Value::String(match r.get("text") {
            Some(Value::String(t)) => sherpa_js::sha256(t.as_bytes()),
            _ => sherpa_js::hash_of(r.get("value").unwrap_or(&Value::Null)),
        })),
        "yaml.parse" => {
            let text = r.get("text").and_then(Value::as_str).unwrap_or_default();
            sherpa_yaml::document::SourceDocument::parse(text)
                .map(|d| json!({"data": d.data.to_json(), "diagnostics": d.diagnostics()}))
        }
        "yaml.stringify" => Ok(json!(sherpa_yaml::write::stringify(
            r.get("value").unwrap_or(&Value::Null)
        ))),
        "settings.resolve" => settings_resolve(r),
        "cel.check" => Ok(match cel_of(r).check(expr_of(r), &scope_of(r)) {
            sherpa_cel::CheckResult::Ok(t) => json!({"ok": true, "type": t}),
            sherpa_cel::CheckResult::Err(m) => json!({"ok": false, "message": m}),
        }),
        "cel.eval" => {
            let empty = serde_json::Map::new();
            let values = r.get("values").and_then(Value::as_object).unwrap_or(&empty);
            cel_of(r).evaluate(expr_of(r), &scope_of(r), values)
        }
        "schema.validate" => schema_validate(r),
        "yaml.document.set" => {
            let path = r
                .get("path")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            sherpa_yaml::edit::set_in(
                str_of(r, "text"),
                &path,
                r.get("value").unwrap_or(&Value::Null),
            )
            .map(Value::String)
            .map_err(edit_message)
        }
        "yaml.document.delete" => {
            let path = r
                .get("path")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            sherpa_yaml::edit::delete_in(str_of(r, "text"), &path)
                .map(Value::String)
                .map_err(edit_message)
        }
        "ir.check" => sherpa_ir::ir_check(std::path::Path::new(str_of(r, "root"))),
        "link" => ir_of(r).map(|(ws, file)| {
            Value::Array(
                sherpa_ir::link::link_file(&ws, &file)
                    .iter()
                    .map(|d| json!({"ruleId": d.rule, "message": d.message, "file": d.file}))
                    .collect(),
            )
        }),
        "walks" => ir_of(r).and_then(|(ws, file)| sherpa_ir::walks::build_walks(&ws, &file)),
        // Not a verb of the oracle: the R3 spike compares it with the stored vectors.json (0203).
        "vectors" => ir_of(r).and_then(|(ws, file)| sherpa_ir::version::build_vectors(&ws, &file)),
        "mutants" => ir_of(r).map(|(_, file)| {
            Value::Array(
                sherpa_ir::mutate::mutants_of(&file)
                    .iter()
                    .map(|m| serde_json::json!({"id": m.id, "path": m.path, "change": m.change}))
                    .collect(),
            )
        }),
        // Not a verb of the oracle: compared with its module read directly (xtask mutation, 0205).
        "mutation" => {
            ir_of(r).and_then(|(ws, file)| sherpa_ir::mutate::mutation_report(&ws, &file))
        }
        "views" => ir_of(r).and_then(|(ws, file)| sherpa_ir::views::view_vectors(&ws, &file)),
        "walks.selftest" => ir_of(r).and_then(|(ws, file)| {
            let walks = sherpa_ir::walks::build_walks(&ws, &file)?;
            sherpa_ir::walks::walk_self_test(&ws, &file, &walks)
        }),
        "file.read" => sherpa_engine::ide::read_project_file(
            std::path::Path::new(str_of(r, "root")),
            str_of(r, "path"),
        ),
        "artifact.file" => sherpa_engine::ide::artifact_file(
            std::path::Path::new(str_of(r, "root")),
            str_of(r, "artifact"),
        )
        .map(|f| f.map_or(Value::Null, Value::String)),
        "artifact.version" => sherpa_engine::ide::artifact_version(
            std::path::Path::new(str_of(r, "root")),
            str_of(r, "artifact"),
        )
        .map(|f| f.map_or(Value::Null, Value::String)),
        "gates.last" => sherpa_engine::ide::last_gates(std::path::Path::new(str_of(r, "root")))
            .map(Value::Array),
        "findings.all" => Ok(Value::Array(sherpa_engine::ide::all_findings(
            std::path::Path::new(str_of(r, "root")),
        ))),
        "stamps.changed" => {
            let after = sherpa_engine::ide::stamps_of(std::path::Path::new(str_of(r, "root")));
            Ok(serde_json::json!(sherpa_engine::ide::changed_stamps(
                &Default::default(),
                &after
            )))
        }
        "markdown" => ir_of(r)
            .and_then(|(_ws, file)| sherpa_ir::markdown::to_markdown(&file).map(Value::String)),
        "oracle.problems" => ir_of(r).and_then(|(ws, file)| {
            sherpa_ir::oracle::oracle_problems(&ws, &file).map(Value::Array)
        }),
        "oracle.compute" => ir_of(r).and_then(|(ws, file)| {
            let mut o = serde_json::Map::new();
            for (k, t) in sherpa_ir::oracle::compute_oracles(&ws, &file)? {
                o.insert(k.to_string(), Value::String(t));
            }
            Ok(Value::Object(o))
        }),
        "interpreter.run" => ir_of(r)
            .and_then(|(ws, file)| sherpa_ir::interp::run_scenarios(&ws, &file).map(Value::Array)),
        "tokens.estimate" => {
            let texts: Vec<&str> = r
                .get("texts")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            Ok(Value::from(sherpa_js::tokens_estimate(&texts)))
        }
        _ => return None,
    })
}

thread_local! {
    /// The engine's ajv instance: compiled once per schema, kept for the process (0202).
    static AJV: std::cell::RefCell<Option<sherpa_schema::Ajv>> = const { std::cell::RefCell::new(None) };
}

fn schema_validate(r: &Value) -> Result<Value, String> {
    let text = r.get("text").and_then(Value::as_str).unwrap_or_default();
    let schema = r.get("schema").and_then(Value::as_str).unwrap_or_default();
    let doc = sherpa_yaml::document::SourceDocument::parse(text)?;
    AJV.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(sherpa_schema::Ajv::engine()?);
        }
        let ajv = slot.as_mut().expect("made above");
        sherpa_schema::validate_against(ajv, &doc, schema).map(Value::Array)
    })
}

/// `engineMessage` of an editor's error: a path through a scalar in the engine's words (the replay keeps the editor's).
fn edit_message(m: String) -> String {
    if m.starts_with("Expected YAML collection at") || m.contains("Remaining path") {
        "the path does not lead into a map or a list".into()
    } else {
        m
    }
}

fn str_of<'a>(r: &'a Value, key: &str) -> &'a str {
    r.get(key).and_then(Value::as_str).unwrap_or_default()
}

thread_local! {
    /// Projects by root, loaded once per process as the TypeScript probe keeps them.
    static PROJECTS: std::cell::RefCell<Vec<(String, std::rc::Rc<sherpa_ir::workspace::Workspace>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

type Loaded = (
    std::rc::Rc<sherpa_ir::workspace::Workspace>,
    std::rc::Rc<sherpa_ir::workspace::IrFile>,
);

fn ir_of(r: &Value) -> Result<Loaded, String> {
    let root = str_of(r, "root");
    let ws = PROJECTS.with(|cell| -> Result<_, String> {
        let mut list = cell.borrow_mut();
        if let Some((_, ws)) = list.iter().find(|(k, _)| k == root) {
            return Ok(ws.clone());
        }
        let ws = sherpa_ir::load(std::path::Path::new(root))?;
        list.push((root.to_string(), ws.clone()));
        Ok(ws)
    })?;
    let id = str_of(r, "ir");
    let file = ws
        .file(id)
        .ok_or_else(|| format!("there is no IR {id} in {root}"))?;
    Ok((ws, file))
}

fn cel_of(_: &Value) -> sherpa_cel::Cel {
    sherpa_cel::Cel::default()
}

fn expr_of(r: &Value) -> &str {
    r.get("expr").and_then(Value::as_str).unwrap_or_default()
}

fn scope_of(r: &Value) -> sherpa_cel::Scope {
    r.get("scope")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Answers one request line.
pub fn answer(line: &str) -> String {
    let request: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return json!({"id": null, "ok": false, "error": "the request is not valid JSON"})
                .to_string();
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let name = request
        .get("verb")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match verb(name, &request) {
        None => json!({"id": id, "ok": false, "error": format!("the probe has no verb {}", js_string(request.get("verb")))}).to_string(),
        Some(Ok(result)) => json!({"id": id, "ok": true, "result": result}).to_string(),
        Some(Err(error)) => json!({"id": id, "ok": false, "error": error}).to_string(),
    }
}

/// `String(x)` of a request's field, for the texts that quote it.
fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => sherpa_js::js_number(n.as_f64().unwrap_or(f64::NAN)),
        Some(other) => other.to_string(),
    }
}

/// Reads requests until stdin closes.
pub fn probe() -> u8 {
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let _ = writeln!(out, "{}", answer(&line));
    }
    0
}

fn settings_resolve(r: &Value) -> Result<Value, String> {
    let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default();
    let (root, target, field) = (s("root"), s("target"), s("field"));
    let project = sherpa_settings::Project::load(root)?;
    let pack = project
        .pack(target)
        .ok_or_else(|| format!("there is no pack for {target}"))?;
    let def = sherpa_settings::setting_of(pack, field)
        .ok_or_else(|| format!("the pack {target} declares no setting {field}"))?;
    let found = sherpa_settings::resolve(&project, target, &def, None, false)?;
    let mut out = json!({"value": found.value, "source": found.source});
    if let Some(problem) = found.problem {
        out["problem"] = json!(problem);
    }
    Ok(out)
}
