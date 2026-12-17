//! Settings resolution (13 FS-REL-04…07, FS-REL-10, FS-REL-11, FS-REL-13): the fields a pack
//! declares, where a value is found first, the checks on a value, and secret references resolved
//! only when a program needs them.
//!
//! Resolution is a pure function of [`Places`] (the values each place holds) and the environment;
//! reading those places from files is the engine's.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use sherpa_base::{Cancel, Diagnostic, RuleId};
use sherpa_tools::{ToolCall, ToolRunner};

use crate::load::Pack;
use crate::model::{Setting, SettingScope, SettingType};
use crate::recipe::Environment;

/// A value for a field no pack declares.
pub const UNKNOWN: RuleId = RuleId::new("settings/unknown");
/// A value that does not match its field's type, values or pattern.
pub const INVALID: RuleId = RuleId::new("settings/invalid");
/// A value in a place that does not hold its scope.
pub const OUT_OF_SCOPE: RuleId = RuleId::new("settings/out-of-scope");
/// A value with no value: only a person can provide it (exit 3).
pub const MISSING: RuleId = RuleId::new("settings/missing");
/// A secret reference of no known form (exit 5).
pub const SECRET_REFERENCE: RuleId = RuleId::new("secret/reference");
/// A secret reference that does not resolve when needed (exit 3).
pub const SECRET_UNRESOLVED: RuleId = RuleId::new("secret/unresolved");
/// A `file:` secret readable or writable by anyone but its owner (exit 5).
pub const SECRET_FILE_MODE: RuleId = RuleId::new("secret/file-mode");

/// The environment variable that lets an identity value come from the environment (FS-REL-05).
pub const IDENTITY_OVERRIDE: &str = "SHERPA_IDENTITY_OVERRIDE";

/// Every field the target's pack declares for `form` (`app` or `library`), the form's own fields
/// merged over the pack's (FS-REL-31).
#[must_use]
pub fn declared<'p>(pack: &'p Pack, form: Option<&str>) -> BTreeMap<String, &'p Setting> {
    let mut out: BTreeMap<String, &Setting> = pack
        .manifest
        .settings
        .iter()
        .map(|(k, v)| (k.clone(), v))
        .collect();
    let block = match form {
        Some("app") => pack.manifest.deliver.app.as_ref(),
        Some("library") => pack.manifest.deliver.library.as_ref(),
        _ => None,
    };
    if let Some(b) = block {
        out.extend(b.settings.iter().map(|(k, v)| (k.clone(), v)));
    }
    out
}

/// Where a value was found (FS-REL-02, FS-REL-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "place", content = "name")]
pub enum Source {
    /// An environment variable.
    Environment(String),
    /// The project's machine file in the settings folder.
    ProjectMachine,
    /// `machine.yaml` in the settings folder.
    Machine,
    /// The head of the composition's release record.
    Release,
    /// `.sherpa/settings.yaml`.
    ProjectSettings,
    /// `.sherpa/config.yaml`.
    Config,
    /// `settings.yaml` in the settings folder.
    Person,
    /// One of the pack's `from` places.
    From(String),
    /// The pack's default.
    Default,
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Environment(v) => write!(f, "environment {v}"),
            Self::ProjectMachine => f.write_str("the project's machine file"),
            Self::Machine => f.write_str("machine.yaml"),
            Self::Release => f.write_str("the release record"),
            Self::ProjectSettings => f.write_str(".sherpa/settings.yaml"),
            Self::Config => f.write_str(".sherpa/config.yaml"),
            Self::Person => f.write_str("settings.yaml"),
            Self::From(p) => write!(f, "{p}"),
            Self::Default => f.write_str("the pack's default"),
        }
    }
}

/// The values one place holds for one target, by field. A value by environment is either under
/// `<field>@<env>` or an object `{debug, release}` under `<field>`.
pub type Values = BTreeMap<String, Value>;

/// The values every place holds for one target, and the environment (FS-REL-04).
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// The process environment, as read when the command started.
    pub env: BTreeMap<String, String>,
    /// Whether the command runs with `--allow-env` (FS-REL-05).
    pub allow_env: bool,
    /// The project's machine file.
    pub project_machine: Values,
    /// `machine.yaml`.
    pub machine: Values,
    /// The release record's head, for this target.
    pub release: Values,
    /// `.sherpa/settings.yaml`.
    pub project_settings: Values,
    /// `.sherpa/config.yaml`'s `settings.<target>`.
    pub config: Values,
    /// The settings folder's `settings.yaml`, `targets.<target>`.
    pub person: Values,
    /// The settings folder's `settings.yaml`, `secrets.<target>`.
    pub secrets: Values,
    /// The person's home folder, for the pack's `from` paths.
    pub home: Option<PathBuf>,
}

/// A field's resolution (FS-REL-02, FS-REL-04).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    /// The field.
    pub field: String,
    /// Its scope.
    pub scope: SettingScope,
    /// The value found; a secret's is its reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// Where it was found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// The environment, when the field varies by environment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    /// Whether an environment variable overrode a `project` or `identity` value.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overridden: bool,
    /// When no value resolves: the command or variable that would set it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub how: Option<String>,
}

impl Resolved {
    /// The value as text, when there is one.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        self.value.as_ref().map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
    }
}

/// The environment variable of `field` on `target` (FS-REL-04): `SHERPA_<TARGET>_<FIELD>`, with
/// `_<ENV>` for a value by environment.
#[must_use]
pub fn variable(target: &str, field: &str, env: Option<Environment>) -> String {
    let up = |s: &str| {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    let mut out = format!("SHERPA_{}_{}", up(target), up(field));
    if let Some(e) = env {
        out.push('_');
        out.push_str(&up(e.name()));
    }
    out
}

fn lookup(values: &Values, field: &str, env: Option<Environment>) -> Option<Value> {
    if let Some(e) = env {
        if let Some(v) = values.get(&format!("{field}@{}", e.name())) {
            return Some(v.clone());
        }
        if let Some(Value::Object(m)) = values.get(field) {
            return m.get(e.name()).cloned();
        }
    }
    values.get(field).filter(|v| !v.is_object()).cloned()
}

/// How a person sets `field` (FS-REL-10).
#[must_use]
pub fn how_to_set(
    target: &str,
    field: &str,
    scope: SettingScope,
    env: Option<Environment>,
) -> String {
    let at = env.map_or_else(String::new, |e| format!("@{}", e.name()));
    match scope {
        SettingScope::Identity => {
            format!("target.link {target} --app <composition> {field}{at}=<value>")
        }
        SettingScope::Secret => format!(
            "target.secret {target} {field} env:<NAME>|file:<path>|keychain:<service>/<account>"
        ),
        _ => format!(
            "target.link {target} {field}{at}=<value>, or {}",
            variable(target, field, env)
        ),
    }
}

/// Resolves `field` of `target` for `env` (FS-REL-04, FS-REL-05): first found wins. Never
/// resolves a secret's reference.
#[must_use]
pub fn resolve(
    target: &str,
    field: &str,
    setting: &Setting,
    env: Environment,
    places: &Places,
) -> Resolved {
    let scope = setting.scope;
    let by_env = setting.per_environment.then_some(env);
    let mut out = Resolved {
        field: field.to_owned(),
        scope,
        value: None,
        source: None,
        env: by_env.map(|e| e.name().to_owned()),
        overridden: false,
        how: None,
    };
    let found = |out: &mut Resolved, v: Value, s: Source| {
        out.value = Some(v);
        out.source = Some(s);
    };
    let var = variable(target, field, by_env);
    if let Some(v) = places.env.get(&var) {
        let counts = match scope {
            SettingScope::Project => places.allow_env,
            SettingScope::Identity => {
                places.env.get(IDENTITY_OVERRIDE).map(String::as_str) == Some("1")
            }
            _ => true,
        };
        if counts {
            out.overridden = matches!(scope, SettingScope::Project | SettingScope::Identity);
            found(&mut out, Value::String(v.clone()), Source::Environment(var));
            return out;
        }
    }
    if scope == SettingScope::Machine {
        if let Some(v) = lookup(&places.project_machine, field, by_env) {
            found(&mut out, v, Source::ProjectMachine);
            return out;
        }
        if let Some(v) = lookup(&places.machine, field, by_env) {
            found(&mut out, v, Source::Machine);
            return out;
        }
    }
    let scoped = match scope {
        SettingScope::Identity => {
            lookup(&places.release, field, by_env).map(|v| (v, Source::Release))
        }
        SettingScope::Project => lookup(&places.project_settings, field, by_env)
            .map(|v| (v, Source::ProjectSettings))
            .or_else(|| lookup(&places.config, field, by_env).map(|v| (v, Source::Config))),
        SettingScope::Person => lookup(&places.person, field, by_env).map(|v| (v, Source::Person)),
        SettingScope::Secret => lookup(&places.secrets, field, by_env).map(|v| (v, Source::Person)),
        SettingScope::Machine => None,
    };
    if let Some((v, s)) = scoped {
        found(&mut out, v, s);
        return out;
    }
    for place in &setting.from {
        if let Some(name) = place.strip_prefix("env:") {
            if let Some(v) = places.env.get(name) {
                found(
                    &mut out,
                    Value::String(v.clone()),
                    Source::From(place.clone()),
                );
                return out;
            }
        } else if let Some(home) = &places.home
            && let Ok(text) = std::fs::read_to_string(home.join(place.trim_start_matches("~/")))
        {
            found(
                &mut out,
                Value::String(text.trim().to_owned()),
                Source::From(place.clone()),
            );
            return out;
        }
    }
    if !matches!(scope, SettingScope::Identity | SettingScope::Secret)
        && let Some(d) = &setting.default
    {
        found(&mut out, d.clone(), Source::Default);
        return out;
    }
    out.how = Some(how_to_set(target, field, scope, by_env));
    out
}

/// Checks a value against its field (FS-REL-06): its type, its `values` and its `pattern`.
///
/// # Errors
///
/// `settings/invalid` naming the field.
pub fn check_value(field: &str, setting: &Setting, value: &Value) -> Result<(), Box<Diagnostic>> {
    let bad = |why: &str| {
        Err(Box::new(
            Diagnostic::error(INVALID)
                .with("field", field)
                .with("reason", why),
        ))
    };
    match (setting.ty, value) {
        (SettingType::Bool, Value::Bool(_)) => return Ok(()),
        (SettingType::Bool, _) => return bad("bool"),
        (_, Value::String(_)) => {}
        _ => return bad("type"),
    }
    let text = value.as_str().unwrap_or_default();
    if setting.ty == SettingType::Enum && !setting.values.iter().any(|v| v == text) {
        return bad("values");
    }
    if setting.ty == SettingType::Secret && text.parse::<SecretRef>().is_err() {
        return bad("reference");
    }
    if let Some(p) = &setting.pattern {
        let full = Regex::new(&format!("^(?:{p})$"));
        if !full.is_ok_and(|r| r.is_match(text)) {
            return bad("pattern");
        }
    }
    Ok(())
}

/// A secret reference (FS-REL-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretRef {
    /// `env:<NAME>`.
    Env(String),
    /// `file:<path>`.
    File(PathBuf),
    /// `keychain:<service>/<account>`.
    Keychain {
        /// The service.
        service: String,
        /// The account.
        account: String,
    },
}

impl fmt::Display for SecretRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Env(n) => write!(f, "env:{n}"),
            Self::File(p) => write!(f, "file:{}", p.display()),
            Self::Keychain { service, account } => write!(f, "keychain:{service}/{account}"),
        }
    }
}

impl FromStr for SecretRef {
    type Err = Box<Diagnostic>;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || Box::new(Diagnostic::error(SECRET_REFERENCE).with("reference", "<not shown>"));
        if let Some(n) = text.strip_prefix("env:") {
            let ok = !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            return if ok {
                Ok(Self::Env(n.to_owned()))
            } else {
                Err(bad())
            };
        }
        if let Some(p) = text.strip_prefix("file:") {
            return if p.is_empty() {
                Err(bad())
            } else {
                Ok(Self::File(PathBuf::from(p)))
            };
        }
        if let Some(rest) = text.strip_prefix("keychain:")
            && let Some((service, account)) = rest.split_once('/')
            && !service.is_empty()
            && !account.is_empty()
        {
            return Ok(Self::Keychain {
                service: service.to_owned(),
                account: account.to_owned(),
            });
        }
        Err(bad())
    }
}

fn unresolved(field: &str, r: &SecretRef) -> Box<Diagnostic> {
    Box::new(
        Diagnostic::error(SECRET_UNRESOLVED)
            .with("field", field)
            .with("reference", r.to_string()),
    )
}

#[cfg(unix)]
fn owner_only(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    // No bit for the group or others (mode & 0o077 == 0): the six low bits are clear.
    std::fs::metadata(path).is_ok_and(|m| m.permissions().mode().trailing_zeros() >= 6)
}

#[cfg(not(unix))]
fn owner_only(_: &Path) -> bool {
    true
}

/// Resolves the secret `r` of `field` (FS-REL-11, FS-REL-13), when a program that needs it runs:
/// from the process environment, a file only its owner can read, or the operating system's
/// credential store through its command-line tool. The value is registered as a known secret for
/// the rest of the process, so every output the engine keeps has it masked.
///
/// # Errors
///
/// `secret/file-mode` (exit 5) naming the field and path; `secret/unresolved` (exit 3) naming the
/// field and the reference, never a value.
pub fn resolve_secret(
    field: &str,
    r: &SecretRef,
    env: &BTreeMap<String, String>,
    tools: &dyn ToolRunner,
    cancel: &Cancel,
) -> Result<String, Box<Diagnostic>> {
    let value = match r {
        SecretRef::Env(name) => env.get(name).cloned().ok_or_else(|| unresolved(field, r))?,
        SecretRef::File(path) => {
            if !path.exists() {
                return Err(unresolved(field, r));
            }
            if !owner_only(path) {
                return Err(Box::new(
                    Diagnostic::error(SECRET_FILE_MODE)
                        .with("field", field)
                        .with("path", path.display().to_string()),
                ));
            }
            let mut text = std::fs::read_to_string(path).map_err(|_| unresolved(field, r))?;
            if text.ends_with('\n') {
                text.pop();
                if text.ends_with('\r') {
                    text.pop();
                }
            }
            text
        }
        SecretRef::Keychain { service, account } => {
            let call = ToolCall::new(
                "security",
                [
                    "find-generic-password",
                    "-s",
                    service.as_str(),
                    "-a",
                    account.as_str(),
                    "-w",
                ],
                Duration::from_secs(120),
            );
            let out = tools.run(&call, cancel).map_err(|_| unresolved(field, r))?;
            if !out.exit.success() {
                return Err(unresolved(field, r));
            }
            out.stdout.trim_end_matches(['\n', '\r']).to_owned()
        }
    };
    if value.is_empty() {
        return Err(unresolved(field, r));
    }
    sherpa_store::secrets::register(&value);
    Ok(value)
}
