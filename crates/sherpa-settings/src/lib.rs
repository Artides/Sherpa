//! Pack-declared settings with scopes (0141), a port of `src/core/settings.ts` (S7-R1). One resolver reads every value a
//! pack declares, in the order: the environment, this person's machine files, the committed source of the field's scope,
//! what the pack says.
//!
//! Not ported yet (0199): an identity value from a release record (the record's chain and signatures come with R2's
//! workspace), the schema check of `.sherpa/config.yaml` and `pack.yaml` (a file that fails it is read as its data), and
//! reading a secret's value (`reveal`).

use serde_json::{Map, Value, json};
use std::path::Path;

pub type Obj = Map<String, Value>;

/// A field a pack declares.
#[derive(Clone, Debug)]
pub struct SettingDef {
    pub field: String,
    pub scope: String,
    pub ty: String,
    pub pattern: Option<String>,
    pub values: Option<Vec<String>>,
    pub per_environment: bool,
    pub default: Option<String>,
    pub from: Vec<String>,
    pub provide_tool: bool,
}

fn def_of(field: &str, def: &Value) -> SettingDef {
    let s = |k: &str| def.get(k).and_then(Value::as_str).map(String::from);
    SettingDef {
        field: field.into(),
        scope: s("scope").unwrap_or_default(),
        ty: s("type").unwrap_or_default(),
        pattern: s("pattern"),
        values: def.get("values").and_then(Value::as_array).map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        }),
        per_environment: def
            .get("perEnvironment")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        default: s("default"),
        from: def
            .get("from")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        provide_tool: s("provide").as_deref() == Some("tool"),
    }
}

/// `settingsOf`: the pack's own settings, then those of its library form that it does not declare itself.
pub fn settings_of(manifest: &Value) -> Vec<SettingDef> {
    let own: Vec<SettingDef> = manifest
        .get("settings")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(f, d)| def_of(f, d)).collect())
        .unwrap_or_default();
    let library = manifest
        .pointer("/deliver/library/settings")
        .and_then(Value::as_object);
    let mut out = own.clone();
    if let Some(lib) = library {
        for (f, d) in lib {
            if !own.iter().any(|o| &o.field == f) {
                out.push(def_of(f, d));
            }
        }
    }
    out
}

pub fn setting_of(manifest: &Value, field: &str) -> Option<SettingDef> {
    settings_of(manifest).into_iter().find(|d| d.field == field)
}

/// `SHERPA_IOS_APP_ID`, `SHERPA_IOS_APP_ID_RELEASE`: camelCase becomes UPPER_SNAKE.
pub fn env_name(target: &str, field: &str, env: Option<&str>) -> String {
    let snake = |s: &str| -> String {
        // s.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/[^A-Za-z0-9]+/g, "_").toUpperCase()
        let chars: Vec<char> = s.chars().collect();
        let mut a = String::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            a.push(c);
            if (c.is_ascii_lowercase() || c.is_ascii_digit())
                && chars.get(i + 1).is_some_and(|n| n.is_ascii_uppercase())
            {
                a.push('_');
                a.push(chars[i + 1]);
                i += 2;
                continue;
            }
            i += 1;
        }
        let mut b = String::new();
        let mut in_run = false;
        for c in a.chars() {
            if c.is_ascii_alphanumeric() {
                b.push(c);
                in_run = false;
            } else if !in_run {
                b.push('_');
                in_run = true;
            }
        }
        js_upper(&b)
    };
    match env {
        Some(e) => format!("SHERPA_{}_{}_{}", snake(target), snake(field), snake(e)),
        None => format!("SHERPA_{}_{}", snake(target), snake(field)),
    }
}

fn js_upper(s: &str) -> String {
    s.to_uppercase()
}

/// The hash that names a project in a person's settings: of its root folder as given, never its name.
pub fn root_hash(root: &str) -> String {
    sherpa_js::sha256(root.as_bytes())[7..23].to_string()
}

/// Node's `path.join` (POSIX): the parts joined with `/`, then normalized.
pub fn join(parts: &[&str]) -> String {
    let joined = parts
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("/");
    if joined.is_empty() {
        return ".".into();
    }
    normalize(&joined)
}

/// Node's `path.normalize` (POSIX).
pub fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let trailing = path.ends_with('/');
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|l| *l != "..") {
                    out.pop();
                } else if !absolute {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let mut s = out.join("/");
    if s.is_empty() && !absolute {
        s = ".".into();
    }
    if !s.is_empty() && trailing {
        s.push('/');
    }
    if absolute { format!("/{s}") } else { s }
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

/// Where a person's settings are: `SHERPA_HOME`, or `~/.config/sherpa`.
pub fn settings_dir() -> String {
    std::env::var("SHERPA_HOME").unwrap_or_else(|_| join(&[&home(), ".config", "sherpa"]))
}

pub fn machine_path() -> String {
    join(&[&settings_dir(), "machine.yaml"])
}

pub fn project_machine_path(root: &str) -> String {
    join(&[
        &settings_dir(),
        "projects",
        &format!("{}.yaml", root_hash(root)),
    ])
}

/// `parse(readFileSync(path)) ?? {}`: a file's data, `{}` when it is absent or null. A file that does not parse is an error.
fn read_map(path: &str) -> Result<Value, String> {
    if !Path::new(path).exists() {
        return Ok(json!({}));
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let doc = sherpa_yaml::document::SourceDocument::parse(&text)?;
    if let Some(e) = doc.syntax.first() {
        return Err(sherpa_yaml::document::yaml_problem(e.code).1.into());
    }
    Ok(match doc.value {
        Value::Null => json!({}),
        v => v,
    })
}

/// A value written per environment as `{debug, release}`, or one string for both.
fn pick(value: Option<&Value>, env: Option<&str>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Object(m) => env
            .and_then(|e| m.get(e))
            .and_then(Value::as_str)
            .map(String::from),
        _ => None,
    }
}

fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key),
        _ => None,
    }
}

fn expand_home(value: &str) -> String {
    if let Some(rest) = value.strip_prefix("~/") {
        join(&[&home(), rest])
    } else {
        value.to_string()
    }
}

/// `referenceProblem`.
pub fn reference_problem(reference: &str) -> Option<String> {
    let known = ["keychain:", "env:", "file:", "secret-service:"];
    if !known.iter().any(|k| reference.starts_with(k)) {
        let units: Vec<u16> = reference.encode_utf16().take(12).collect();
        return Some(format!(
            "\"{}…\" is not a reference: Sherpa stores no secret, only where it is (keychain:, env:, file:)",
            String::from_utf16_lossy(&units)
        ));
    }
    if reference.starts_with("secret-service:") {
        return Some("secret-service: references are not read yet on this platform".into());
    }
    None
}

/// A project as the resolver needs it.
pub struct Project {
    pub root: String,
    pub config: Option<Value>,
    pub packs: Vec<(String, Value)>,
}

impl Project {
    /// `.sherpa/config.yaml` and `.sherpa/packs/*/pack.yaml`, as `Workspace.load` reads them (without their schemas, 0199).
    pub fn load(root: &str) -> Result<Project, String> {
        let dir = join(&[root, ".sherpa"]);
        let config_path = join(&[&dir, "config.yaml"]);
        let config = if Path::new(&config_path).exists() {
            let text = std::fs::read_to_string(&config_path).map_err(|e| e.to_string())?;
            let doc = sherpa_yaml::document::SourceDocument::parse(&text)?;
            if doc.syntax.is_empty() {
                Some(doc.data.to_json())
            } else {
                None
            }
        } else {
            None
        };
        let base = join(&[&dir, "packs"]);
        let mut names: Vec<String> = match std::fs::read_dir(&base) {
            Ok(entries) => entries
                .filter_map(Result::ok)
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect(),
            Err(_) => Vec::new(),
        };
        names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        let mut packs: Vec<(String, Value)> = Vec::new();
        for name in names {
            let path = join(&[&base, &name, "pack.yaml"]);
            if !Path::new(&path).exists() {
                continue;
            }
            let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let doc = sherpa_yaml::document::SourceDocument::parse(&text)?;
            if !doc.syntax.is_empty() {
                continue;
            }
            let data = doc.data.to_json();
            let target = data
                .get("target")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            match packs.iter_mut().find(|(t, _)| *t == target) {
                Some(entry) => entry.1 = data,
                None => packs.push((target, data)),
            }
        }
        Ok(Project {
            root: root.into(),
            config,
            packs,
        })
    }

    pub fn pack(&self, target: &str) -> Option<&Value> {
        self.packs.iter().find(|(t, _)| t == target).map(|(_, m)| m)
    }
}

/// What the resolver found: the fields the probe compares.
#[derive(Debug, Default, PartialEq)]
pub struct Resolved {
    pub value: Option<String>,
    pub reference: Option<String>,
    pub source: Option<String>,
    pub problem: Option<String>,
}

/// `resolveSetting` with no options but the environment: where a field's value is, in order. `allow_env` is `--allow-env`.
pub fn resolve(
    project: &Project,
    target: &str,
    def: &SettingDef,
    env: Option<&str>,
    allow_env: bool,
) -> Result<Resolved, String> {
    let env = if def.per_environment {
        Some(env.unwrap_or("release"))
    } else {
        None
    };
    let found = |value: &str, source: String| -> Result<Resolved, String> {
        if def.scope == "secret" || def.ty == "secret" {
            return Ok(Resolved {
                value: None,
                reference: Some(value.into()),
                source: Some(source),
                problem: reference_problem(value),
            });
        }
        let v = if def.ty == "path" {
            expand_home(value)
        } else {
            value.to_string()
        };
        if let Some(pattern) = &def.pattern {
            let re = regex::Regex::new(&format!("^(?:{pattern})$"))
                .map_err(|e| format!("the pattern {pattern} is not one this engine reads: {e}"))?;
            if !re.is_match(&v) {
                let problem = format!("{} is \"{v}\", which does not match {pattern}", def.field);
                return Ok(Resolved {
                    value: Some(v),
                    source: Some(source),
                    problem: Some(problem),
                    reference: None,
                });
            }
        }
        if def.ty == "enum"
            && let Some(values) = &def.values
            && !values.contains(&v)
        {
            let problem = format!("{} is \"{v}\", not one of {}", def.field, values.join(", "));
            return Ok(Resolved {
                value: Some(v),
                source: Some(source),
                problem: Some(problem),
                reference: None,
            });
        }
        Ok(Resolved {
            value: Some(v),
            source: Some(source),
            ..Default::default()
        })
    };

    // 1. The environment of the process.
    let mut names = Vec::new();
    if let Some(e) = env {
        names.push(env_name(target, &def.field, Some(e)));
    }
    names.push(env_name(target, &def.field, None));
    for name in names {
        let Ok(value) = std::env::var(&name) else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        if def.scope == "identity"
            && std::env::var("SHERPA_IDENTITY_OVERRIDE").as_deref() != Ok("1")
        {
            continue;
        }
        if def.scope == "project" && !allow_env {
            continue;
        }
        return found(&value, format!("env {name}"));
    }
    // 2. and 3. This person's machine: the project's own file, then machine.yaml.
    if def.scope != "identity" && def.scope != "project" {
        for path in [project_machine_path(&project.root), machine_path()] {
            let map = read_map(&path)?;
            if let Some(value) = pick(get(&map, target).and_then(|t| get(t, &def.field)), env) {
                return found(&value, path);
            }
        }
    }
    // 4. The committed source of the field's scope.
    if def.scope == "identity" && Path::new(&join(&[&project.root, ".sherpa", "release"])).exists()
    {
        return Err("not ported yet (0199): an identity value from a release record".into());
    }
    if def.scope == "project" {
        let config = project.config.clone().unwrap_or(Value::Null);
        let value = pick(
            config
                .get("settings")
                .and_then(|s| get(s, target))
                .and_then(|t| get(t, &def.field)),
            env,
        );
        if let Some(value) = value {
            return found(
                &value,
                format!(".sherpa/config.yaml settings.{target}.{}", def.field),
            );
        }
        if let Some(Value::String(old)) = config
            .get("adapters")
            .and_then(|a| get(a, target))
            .and_then(|t| get(t, &def.field))
        {
            return found(
                old,
                format!(
                    ".sherpa/config.yaml adapters.{target}.{} (deprecated)",
                    def.field
                ),
            );
        }
    }
    if def.scope == "person" {
        let path = join(&[&settings_dir(), "settings.yaml"]);
        let map = read_map(&path)?;
        if let Some(value) = pick(
            get(&map, "targets")
                .and_then(|t| get(t, target))
                .and_then(|t| get(t, &def.field)),
            env,
        ) {
            return found(&value, path);
        }
    }
    // 5. What the pack says when nobody set it.
    for from in &def.from {
        if let Some(name) = from.strip_prefix("env:") {
            if let Ok(value) = std::env::var(name)
                && !value.is_empty()
            {
                return found(&value, format!("env {name} (the pack's default source)"));
            }
        } else if Path::new(&expand_home(from)).exists() {
            return found(from, format!("{from} (the pack's default source)"));
        }
    }
    if def.provide_tool {
        return Ok(Resolved {
            source: Some("tool".into()),
            ..Default::default()
        });
    }
    if let Some(d) = &def.default {
        return found(d, "the pack's default".into());
    }
    Ok(Resolved::default())
}

/// `writeProjectSetting`: a project value into `.sherpa/config.yaml`, by the IR editor (0204), so its comments stay.
/// `None` removes the value. Gives the path written.
pub fn write_project_setting(
    root: &str,
    target: &str,
    field: &str,
    value: Option<&str>,
    env: Option<&str>,
) -> Result<String, String> {
    let path = join(&[root, ".sherpa", "config.yaml"]);
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut at = vec![
        serde_json::json!("settings"),
        serde_json::json!(target),
        serde_json::json!(field),
    ];
    if let Some(e) = env {
        at.push(serde_json::json!(e));
    }
    let out = match value {
        None => sherpa_yaml::edit::delete_in(&text, &at)?,
        Some(v) => sherpa_yaml::edit::set_in(&text, &at, &serde_json::json!(v))?,
    };
    sherpa_store::store::write_text(std::path::Path::new(&path), out.as_bytes())
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// `packSecretProblems` (pack/secret-in-argv): a command that names a secret in its arguments or its folder, where any
/// program on the machine can read it.
pub fn pack_secret_problems(target: &str, manifest: &Value) -> Vec<String> {
    let secrets: Vec<String> = settings_of(manifest)
        .into_iter()
        .filter(|d| d.scope == "secret" || d.ty == "secret")
        .map(|d| d.field)
        .collect();
    let entries = |v: Option<&Value>| -> Vec<(String, Value)> {
        v.and_then(Value::as_object)
            .map(|o| {
                sherpa_js::js_entries(o)
                    .into_iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            })
            .unwrap_or_default()
    };
    let checks = |v: Option<&Value>| -> Vec<(String, Value)> {
        v.and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|c| {
                        let id = match c.get("id") {
                            Some(Value::String(s)) => s.clone(),
                            Some(Value::Number(n)) => {
                                sherpa_js::js_number(n.as_f64().unwrap_or(f64::NAN))
                            }
                            Some(Value::Bool(b)) => b.to_string(),
                            Some(Value::Null) => "null".into(),
                            None => "undefined".into(),
                            Some(_) => "[object Object]".into(),
                        };
                        (format!("check {id}"), c.clone())
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut commands = entries(manifest.get("adapter"));
    commands.extend(entries(manifest.pointer("/deliver/app/adapter")));
    commands.extend(entries(manifest.pointer("/deliver/library/adapter")));
    commands.extend(checks(manifest.pointer("/deliver/library/checks")));
    commands.extend(checks(manifest.pointer("/release/checks")));
    let named = regex::Regex::new(r"\{secret:([A-Za-z0-9_]+)\}").expect("a fixed pattern");
    let mut out = Vec::new();
    for (name, command) in commands {
        let run = command.get("run").cloned().unwrap_or(Value::Null);
        let cwd = match command.get("cwd") {
            None | Some(Value::Null) => Value::String(String::new()),
            Some(v) => v.clone(),
        };
        let visible = sherpa_js::stringify(&Value::Array(vec![run, cwd]));
        for m in named.captures_iter(&visible) {
            out.push(format!(
                "the {name} command of the pack {target} names the secret {} in its arguments; a secret reaches a program only through env",
                &m[1]
            ));
        }
        for field in &secrets {
            // `new RegExp(`\\{${field}\\}`)`: a field is a key of the manifest; one that is no pattern finds nothing here.
            if regex::Regex::new(&format!(r"\{{{field}\}}")).is_ok_and(|re| re.is_match(&visible)) {
                out.push(format!(
                    "the {name} command of the pack {target} puts the secret {field} in its arguments; a secret reaches a program only through env, as {{secret:{field}}}"
                ));
            }
        }
    }
    out
}
