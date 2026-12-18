//! A target's settings in a project (13 FS-REL-02…12): the places each value is read from,
//! `target.show`, `target.link` and `target.unlink`, `target.secret`, and the check of values in
//! the wrong place.

use std::collections::BTreeMap;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_pack::model::{Setting, SettingScope};
use sherpa_pack::recipe::Environment;
use sherpa_pack::settings::{self, Places, Resolved, SecretRef, Values};

use super::config::{CONFIG, SETTINGS};
use super::home::{Home, MACHINE, PERSON, set_in};
use super::record;
use super::{Release, ReleaseError};

/// An identity value given without `app` (exit 2).
pub const NEEDS_APP: RuleId = RuleId::new("target/needs-app");
/// A secret's value given where a reference is expected (exit 5).
pub const SECRET_VALUE: RuleId = RuleId::new("settings/secret-value");
/// A command that writes the settings folder with none to write to (exit 5).
pub const NO_HOME: RuleId = RuleId::new("settings/no-home");

/// Every field `target`'s pack declares, the app's and the library's included.
fn declared<'p>(
    ctx: &'p Release<'_>,
    target: &str,
) -> Result<BTreeMap<String, &'p Setting>, ReleaseError> {
    let pack = ctx.pack(target)?;
    let mut all = settings::declared(pack, Some("app"));
    all.extend(settings::declared(pack, Some("library")));
    Ok(all)
}

/// The places of `target` (FS-REL-04), with the identity of `app`'s release record head.
#[must_use]
pub fn places(ctx: &Release<'_>, target: &str, app: Option<&str>) -> Places {
    let config = ctx.config();
    let home = ctx.home;
    let from_home = |rel: &str| home.map_or_default(|h| h.targets(rel, target));
    Places {
        env: ctx.env.clone(),
        allow_env: ctx.allow_env,
        project_machine: from_home(&Home::project_file(ctx.root)),
        machine: from_home(MACHINE),
        release: app.map_or_default(|a| record::read(ctx, a).identity(target)),
        project_settings: config.project_values(target),
        config: config.config_values(target),
        person: from_home(PERSON),
        secrets: home.map_or_default(|h| h.secrets(target)),
        home: ctx.env.get("HOME").map(std::path::PathBuf::from),
    }
}

/// Resolves every field of `target` for `env`, with `app`'s identity (FS-REL-04). A secret shows
/// its reference only.
///
/// # Errors
///
/// `target/unknown` (exit 2), `pack/missing` (exit 5).
pub fn resolve_all(
    ctx: &Release<'_>,
    target: &str,
    app: Option<&str>,
    env: Environment,
) -> Result<Vec<Resolved>, ReleaseError> {
    ctx.config().target(target).map_err(ReleaseError::Usage)?;
    let fields = declared(ctx, target)?;
    let places = places(ctx, target, app);
    Ok(fields
        .iter()
        .filter(|(_, s)| app.is_some() || s.scope != SettingScope::Identity)
        .map(|(f, s)| settings::resolve(target, f, s, env, &places))
        .collect())
}

/// `target.show {target, app?, env?}` (FS-REL-02): a read of every resolved value with its scope,
/// source, environment and override; `missing` with how to set it. Runs no tool.
///
/// # Errors
///
/// As [`resolve_all`].
pub fn show(
    ctx: &Release<'_>,
    target: &str,
    app: Option<&str>,
    env: Environment,
) -> Result<Vec<Resolved>, ReleaseError> {
    resolve_all(ctx, target, app, env)
}

/// The non-secret values `target`'s recipes read, resolved for `env`; every missing value is a
/// `settings/missing` naming how to set it (FS-REL-10).
///
/// # Errors
///
/// As [`resolve_all`]; [`ReleaseError::Waits`] when a value the recipes need is missing.
pub fn recipe_values(
    ctx: &Release<'_>,
    target: &str,
    app: Option<&str>,
    env: Environment,
    needed: &[String],
) -> Result<RecipeValues, ReleaseError> {
    let all = resolve_all(ctx, target, app, env)?;
    let mut values = BTreeMap::new();
    let mut secrets = BTreeMap::new();
    let mut missing = Vec::new();
    for r in all {
        match r.text() {
            Some(v) if r.scope == SettingScope::Secret => {
                secrets.insert(r.field.clone(), v);
            }
            Some(v) => {
                values.insert(r.field.clone(), v);
            }
            None if needed.contains(&r.field) => missing.push(
                Diagnostic::error(settings::MISSING)
                    .with("field", r.field.as_str())
                    .with("how", r.how.unwrap_or_default()),
            ),
            None => {}
        }
    }
    if missing.is_empty() {
        Ok((values, secrets))
    } else {
        Err(ReleaseError::Waits(missing))
    }
}

/// The values a code flow's recipes read, for every installed target: each non-secret value
/// the target resolves without an app, for debug (13 FS-REL-04, reading of 2026-12-18 (M10)).
/// A missing value is left out: the recipe that reads it fails at staging, naming it.
#[must_use]
pub fn code_values(ctx: &Release<'_>) -> BTreeMap<String, BTreeMap<String, String>> {
    ctx.packs
        .keys()
        .filter_map(|target| {
            let all = resolve_all(ctx, target, None, Environment::Debug).ok()?;
            let values: BTreeMap<String, String> = all
                .into_iter()
                .filter(|r| r.scope != SettingScope::Secret)
                .filter_map(|r| r.text().map(|v| (r.field, v)))
                .collect();
            Some((target.clone(), values))
        })
        .collect()
}

/// The values a recipe reads, and the references of the secrets it names, by field.
pub type RecipeValues = (BTreeMap<String, String>, BTreeMap<String, String>);

/// One value `target.link` sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    /// The field.
    pub field: String,
    /// The environment, for a `perEnvironment` field.
    pub env: Option<Environment>,
    /// The value.
    pub value: Value,
}

/// What `target.link` or `target.unlink` wrote, and where.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Linked {
    /// `(field, place)` in the order written.
    pub written: Vec<(String, String)>,
}

fn key(field: &str, env: Option<Environment>) -> String {
    env.map_or_else(|| field.to_owned(), |e| format!("{field}@{}", e.name()))
}

fn home<'h>(ctx: &'h Release<'_>) -> Result<&'h Home, ReleaseError> {
    ctx.home
        .ok_or_else(|| ReleaseError::refused(Diagnostic::error(NO_HOME)))
}

/// `target.link {target, set, app?, machine?}` (FS-REL-08): checks every value (FS-REL-06,
/// FS-REL-07), then writes each to its scope's place: identity values as one new release record
/// version of `app`, project values to `.sherpa/settings.yaml`, machine values to the project's
/// machine file (or `machine.yaml` with `machine_all`), person values to the settings folder.
///
/// # Errors
///
/// `target/unknown`, `target/needs-app` (exit 2); `settings/unknown`, `settings/invalid`,
/// `settings/secret-value`, `settings/duplicate`, `release/field` (exit 5). Nothing is written
/// on any of them.
#[expect(
    clippy::too_many_lines,
    reason = "every value checked first, then each written to its scope's place, in one pass"
)]
pub fn link(
    ctx: &Release<'_>,
    target: &str,
    sets: &[Set],
    app: Option<&str>,
    machine_all: bool,
) -> Result<Linked, ReleaseError> {
    let config = ctx.config();
    config.target(target).map_err(ReleaseError::Usage)?;
    let fields = declared(ctx, target)?;
    let mut identity: Vec<&Set> = Vec::new();
    for s in sets {
        let Some(setting) = fields.get(&s.field) else {
            return Err(ReleaseError::refused(
                Diagnostic::error(settings::UNKNOWN).with("field", s.field.as_str()),
            ));
        };
        if setting.scope == SettingScope::Secret {
            return Err(ReleaseError::refused(
                Diagnostic::error(SECRET_VALUE).with("field", s.field.as_str()),
            ));
        }
        if s.env.is_some() && !setting.per_environment {
            return Err(ReleaseError::refused(
                Diagnostic::error(settings::INVALID)
                    .with("field", s.field.as_str())
                    .with("reason", "environment"),
            ));
        }
        settings::check_value(&s.field, setting, &s.value).map_err(ReleaseError::Refused)?;
        match setting.scope {
            SettingScope::Identity if app.is_none() => {
                return Err(ReleaseError::usage(
                    Diagnostic::error(NEEDS_APP).with("field", s.field.as_str()),
                ));
            }
            SettingScope::Identity => identity.push(s),
            SettingScope::Project
                if config
                    .config_values(target)
                    .contains_key(&key(&s.field, s.env)) =>
            {
                return Err(ReleaseError::refused(
                    Diagnostic::error(super::config::DUPLICATE)
                        .at(CONFIG, None)
                        .with("key", format!("settings.{target}.{}", s.field)),
                ));
            }
            SettingScope::Machine | SettingScope::Person => {
                home(ctx)?;
            }
            _ => {}
        }
    }
    // Unique identity fields must differ by environment (FS-REL-07).
    if let Some(app) = app {
        let head = record::read(ctx, app).identity(target);
        for s in &identity {
            let Some(setting) = fields.get(&s.field) else {
                continue;
            };
            if !setting.unique {
                continue;
            }
            let other_env = match s.env {
                Some(Environment::Debug) => Environment::Release,
                Some(Environment::Release) => Environment::Debug,
                None => continue,
            };
            let other = identity
                .iter()
                .find(|o| o.field == s.field && o.env == Some(other_env))
                .map(|o| o.value.clone())
                .or_else(|| {
                    head.get(&s.field)
                        .and_then(|v| v.get(other_env.name()))
                        .cloned()
                });
            if other.as_ref() == Some(&s.value) {
                return Err(ReleaseError::refused(
                    Diagnostic::error(record::FIELD)
                        .with("field", s.field.as_str())
                        .with("reason", "unique"),
                ));
            }
        }
    }
    let mut out = Linked::default();
    let mut project = config.settings.clone();
    let mut project_changed = false;
    for s in sets {
        let Some(setting) = fields.get(&s.field) else {
            continue;
        };
        let k = key(&s.field, s.env);
        match setting.scope {
            SettingScope::Project => {
                set_in(
                    &mut project,
                    &["settings", target, &k],
                    Some(s.value.clone()),
                );
                project_changed = true;
                out.written.push((s.field.clone(), SETTINGS.to_owned()));
            }
            SettingScope::Machine => {
                let h = home(ctx)?;
                let rel = if machine_all {
                    MACHINE.to_owned()
                } else {
                    Home::project_file(ctx.root)
                };
                h.set(&rel, &["targets", target, &k], Some(s.value.clone()))?;
                out.written.push((s.field.clone(), rel));
            }
            SettingScope::Person => {
                home(ctx)?.set(PERSON, &["targets", target, &k], Some(s.value.clone()))?;
                out.written.push((s.field.clone(), PERSON.to_owned()));
            }
            SettingScope::Identity | SettingScope::Secret => {}
        }
    }
    if project_changed {
        let text = sherpa_text::to_yaml(&project)?;
        sherpa_store::write_atomic(&ctx.root.join(SETTINGS), text.as_bytes())?;
    }
    if let (Some(app), false) = (app, identity.is_empty()) {
        let written = record::write_next(ctx, app, |next| {
            let values = next.targets.entry(target.to_owned()).or_default();
            for s in &identity {
                set_identity(values, &s.field, s.env, Some(s.value.clone()));
            }
        })?;
        for s in &identity {
            out.written
                .push((s.field.clone(), record::path(app, written.number)));
        }
    }
    Ok(out)
}

fn set_identity(values: &mut Values, field: &str, env: Option<Environment>, value: Option<Value>) {
    match env {
        Some(e) => {
            let mut obj = values
                .get(field)
                .filter(|v| v.is_object())
                .cloned()
                .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
            set_in(&mut obj, &[e.name()], value);
            if obj.as_object().is_some_and(serde_json::Map::is_empty) {
                values.remove(field);
            } else {
                values.insert(field.to_owned(), obj);
            }
        }
        None => match value {
            Some(v) => {
                values.insert(field.to_owned(), v);
            }
            None => {
                values.remove(field);
            }
        },
    }
}

/// `target.unlink {target, fields, app?}` (FS-REL-08): removes values the same way; an identity
/// removal is a new release record version.
///
/// # Errors
///
/// As [`link`].
pub fn unlink(
    ctx: &Release<'_>,
    target: &str,
    fields_to_remove: &[String],
    app: Option<&str>,
) -> Result<Linked, ReleaseError> {
    let config = ctx.config();
    config.target(target).map_err(ReleaseError::Usage)?;
    let fields = declared(ctx, target)?;
    let mut out = Linked::default();
    let mut identity = Vec::new();
    for f in fields_to_remove {
        let Some(setting) = fields.get(f) else {
            return Err(ReleaseError::refused(
                Diagnostic::error(settings::UNKNOWN).with("field", f.as_str()),
            ));
        };
        match setting.scope {
            SettingScope::Identity if app.is_none() => {
                return Err(ReleaseError::usage(
                    Diagnostic::error(NEEDS_APP).with("field", f.as_str()),
                ));
            }
            SettingScope::Identity => identity.push(f.clone()),
            SettingScope::Project => {
                let mut project = config.settings.clone();
                set_in(&mut project, &["settings", target, f], None);
                let text = sherpa_text::to_yaml(&project)?;
                sherpa_store::write_atomic(&ctx.root.join(SETTINGS), text.as_bytes())?;
                out.written.push((f.clone(), SETTINGS.to_owned()));
            }
            SettingScope::Machine => {
                let rel = Home::project_file(ctx.root);
                home(ctx)?.set(&rel, &["targets", target, f], None)?;
                out.written.push((f.clone(), rel));
            }
            SettingScope::Person => {
                home(ctx)?.set(PERSON, &["targets", target, f], None)?;
                out.written.push((f.clone(), PERSON.to_owned()));
            }
            SettingScope::Secret => {
                home(ctx)?.set(PERSON, &["secrets", target, f], None)?;
                out.written.push((f.clone(), PERSON.to_owned()));
            }
        }
    }
    if let (Some(app), false) = (app, identity.is_empty()) {
        let written = record::write_next(ctx, app, |next| {
            let values = next.targets.entry(target.to_owned()).or_default();
            for f in &identity {
                values.remove(f);
            }
        })?;
        for f in identity {
            out.written.push((f, record::path(app, written.number)));
        }
    }
    Ok(out)
}

/// The checks of `target.secret` on its target and field, before any value is asked
/// (FS-REL-12): the target is the project's, the field a declared secret, and there is a settings
/// folder to record it in.
///
/// # Errors
///
/// `settings/unknown` or `settings/out-of-scope` for a field that is not a declared secret; the
/// target's or the folder's refusal.
pub fn secret_field(ctx: &Release<'_>, target: &str, field: &str) -> Result<(), ReleaseError> {
    let scope = scope_of(ctx, target, field)?;
    secret_scope(scope, field)?;
    home(ctx).map(|_| ())
}

/// The scope of `target`'s declared `field`.
fn scope_of(ctx: &Release<'_>, target: &str, field: &str) -> Result<SettingScope, ReleaseError> {
    ctx.config().target(target).map_err(ReleaseError::Usage)?;
    let fields = declared(ctx, target)?;
    fields.get(field).map(|s| s.scope).ok_or_else(|| {
        ReleaseError::refused(Diagnostic::error(settings::UNKNOWN).with("field", field))
    })
}

fn secret_scope(scope: SettingScope, field: &str) -> Result<(), ReleaseError> {
    if scope == SettingScope::Secret {
        Ok(())
    } else {
        Err(ReleaseError::refused(
            Diagnostic::error(settings::OUT_OF_SCOPE).with("field", field),
        ))
    }
}

/// `target.secret {target, field, ref}` (FS-REL-12): records a reference in the settings folder
/// after checking its form; a value is never accepted.
///
/// # Errors
///
/// `secret/reference` (exit 5) when `reference` is not a reference; `settings/unknown` or
/// `settings/out-of-scope` for a field that is not a declared secret.
pub fn secret(
    ctx: &Release<'_>,
    target: &str,
    field: &str,
    reference: &str,
) -> Result<(), ReleaseError> {
    let scope = scope_of(ctx, target, field)?;
    reference
        .parse::<SecretRef>()
        .map_err(ReleaseError::Refused)?;
    secret_scope(scope, field)?;
    home(ctx)?.set(
        PERSON,
        &["secrets", target, field],
        Some(Value::String(reference.to_owned())),
    )
}

fn scope_name(s: SettingScope) -> &'static str {
    match s {
        SettingScope::Identity => "identity",
        SettingScope::Project => "project",
        SettingScope::Machine => "machine",
        SettingScope::Person => "person",
        SettingScope::Secret => "secret",
    }
}

/// The values in a wrong place or of no setting (FS-REL-06): `settings/out-of-scope` at its key,
/// `settings/unknown`, `settings/invalid`. `check` reports them.
#[must_use]
pub fn check(ctx: &Release<'_>) -> Vec<Diagnostic> {
    let config = ctx.config();
    let mut out = config.diagnostics.clone();
    for target in &config.targets {
        let Ok(fields) = declared(ctx, target) else {
            continue;
        };
        let mut places: Vec<(String, Values, &[SettingScope])> = vec![
            (
                CONFIG.to_owned(),
                config.config_values(target),
                &[SettingScope::Project],
            ),
            (
                SETTINGS.to_owned(),
                config.project_values(target),
                &[SettingScope::Project],
            ),
        ];
        if let Some(h) = ctx.home {
            places.push((
                Home::project_file(ctx.root),
                h.targets(&Home::project_file(ctx.root), target),
                &[SettingScope::Machine],
            ));
            places.push((
                MACHINE.to_owned(),
                h.targets(MACHINE, target),
                &[SettingScope::Machine],
            ));
            places.push((
                PERSON.to_owned(),
                h.targets(PERSON, target),
                &[SettingScope::Person],
            ));
            places.push((
                format!("{PERSON}#secrets"),
                h.secrets(target),
                &[SettingScope::Secret],
            ));
        }
        for (file, values, allowed) in places {
            for (k, v) in values {
                let field = k.split('@').next().unwrap_or(&k).to_owned();
                let pointer = format!("/settings/{target}/{k}");
                let Some(setting) = fields.get(&field) else {
                    out.push(
                        Diagnostic::error(settings::UNKNOWN)
                            .at(&file, None)
                            .pointer(pointer)
                            .with("field", field),
                    );
                    continue;
                };
                if !allowed.contains(&setting.scope) {
                    out.push(
                        Diagnostic::error(settings::OUT_OF_SCOPE)
                            .at(&file, None)
                            .pointer(pointer)
                            .with("field", field)
                            .with("scope", scope_name(setting.scope)),
                    );
                    continue;
                }
                if let Err(d) = settings::check_value(&field, setting, &v) {
                    out.push(d.at(&file, None).pointer(pointer));
                }
            }
        }
    }
    out
}
