//! Floors and expiry warnings (13 FS-REL-37, FS-REL-44) and `run` (FS-REL-45).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, RuleId, Timestamp};
use sherpa_pack::load::Pack;
use sherpa_pack::model::Form as FormBlock;
use sherpa_pack::recipe::{self, Call, Ended, Environment, Inputs, Roots};

use super::delivery::{self, Form};
use super::{Release, ReleaseError};

/// A floor that warns: it takes effect within this many days.
pub const FLOOR_DAYS: i64 = 90;
/// Signing material that warns: it expires within this many days.
pub const EXPIRY_DAYS: i64 = 30;
/// `run` on a target delivered as a library (exit 5).
pub const RUN_LIBRARY: RuleId = RuleId::new("run/library");
/// A floor that warns.
pub const FLOOR_SOON: RuleId = RuleId::new("floors/soon");
/// Signing material that expires soon.
pub const EXPIRES_SOON: RuleId = RuleId::new("release/expires-soon");

const DAY_MS: i64 = 86_400_000;

/// The block of `form` in `pack`.
#[must_use]
pub fn block(pack: &Pack, form: Form) -> Option<&FormBlock> {
    match form {
        Form::App => pack.manifest.deliver.app.as_ref(),
        Form::Library => pack.manifest.deliver.library.as_ref(),
    }
}

fn date(text: &str) -> Option<Timestamp> {
    format!("{text}T00:00:00Z")
        .parse()
        .ok()
        .or_else(|| text.parse().ok())
}

fn below(value: &str, least: &str) -> bool {
    let parts = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| p.trim().parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parts(value), parts(least));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x < y;
        }
    }
    false
}

/// The dated floors of `form` on `pack` at `now` (FS-REL-37): a floor not met whose date is past
/// is an error `floors/<id>`; one that takes effect within 90 days a warning. The value a floor
/// reads is one of the pack's `platform` values; a unit floor needs a unit of that ID declared.
#[must_use]
pub fn floors(pack: &Pack, form: Form, now: Timestamp) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let Some(b) = block(pack, form) else {
        return (errors, warnings);
    };
    for f in &b.floors {
        let met = match (&f.platform, &f.at_least, &f.unit) {
            (Some(p), Some(least), _) => pack
                .manifest
                .platform
                .values
                .get(p)
                .and_then(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .or_else(|| Some(v.to_string()))
                })
                .is_some_and(|v| !below(&v, least)),
            (_, _, Some(u)) => pack
                .manifest
                .units
                .iter()
                .chain(b.units.iter())
                .any(|d| d.id == *u),
            _ => true,
        };
        if met {
            continue;
        }
        let Some(after) = date(&f.after) else {
            continue;
        };
        let d = |rule: RuleId| {
            Diagnostic::error(rule)
                .with("floor", f.id.as_str())
                .with("after", f.after.as_str())
                .with("description", f.description.as_str())
        };
        if after.millis() <= now.millis() {
            errors.push(d(RuleId::owned(format!("floors/{}", f.id))));
        } else if after.millis() - now.millis() <= FLOOR_DAYS * DAY_MS {
            let mut w = d(FLOOR_SOON);
            w.severity = sherpa_base::Severity::Warning;
            warnings.push(w);
        }
    }
    (errors, warnings)
}

/// What a check of the `local` layer gave, kept in a machine file for the warnings (FS-REL-38,
/// FS-REL-44).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    /// The check.
    pub check: String,
    /// Whether it passed.
    pub ok: bool,
    /// The fingerprint of what it checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// When what it checked expires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
}

/// The machine file of the last checks of `app` on `target`.
#[must_use]
pub fn checks_path(app: &str, target: &str) -> String {
    format!(".sherpa/cache/release/{app}-{target}-checks.json")
}

/// The last checks of `app` on `target`, from the machine file.
#[must_use]
pub fn last_checks(ctx: &Release<'_>, app: &str, target: &str) -> Vec<Checked> {
    std::fs::read_to_string(ctx.root.join(checks_path(app, target)))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Whether `expires` is past at `now`.
#[must_use]
pub fn expired(expires: &str, now: Timestamp) -> bool {
    date(expires).is_some_and(|t| t.millis() <= now.millis())
}

/// The warnings of `app` on `target` at the engine's clock (FS-REL-44): floors within 90 days and
/// signing material that expires within 30. A warning never stops anything.
#[must_use]
pub fn warnings(ctx: &Release<'_>, app: &str, target: &str, form: Option<Form>) -> Vec<Diagnostic> {
    let now = ctx.clock.now();
    let mut out = Vec::new();
    if let (Some(pack), Some(form)) = (ctx.packs.get(target), form) {
        out.extend(floors(pack, form, now).1);
    }
    for c in last_checks(ctx, app, target) {
        let Some(e) = c.expires.as_deref().and_then(date) else {
            continue;
        };
        let left = e.millis() - now.millis();
        if left > 0 && left <= EXPIRY_DAYS * DAY_MS {
            let mut w = Diagnostic::warning(EXPIRES_SOON)
                .with("check", c.check.as_str())
                .with("expires", c.expires.clone().unwrap_or_default());
            if let Some(f) = &c.fingerprint {
                w = w.with("fingerprint", f.as_str());
            }
            out.push(w);
        }
    }
    out
}

/// `run {target, app}` (FS-REL-45): runs the pack's `app.launch` recipe with the resolved machine
/// settings, the placeholder identity when there is no release record. Never a gate; writes only
/// machine files.
///
/// # Errors
///
/// `run/library` (exit 5) on a library; [`ReleaseError::Waits`] naming each missing machine value
/// before any tool runs (FS-REL-10); `recipe/*` when the recipe fails (exit 1).
pub fn run(
    ctx: &Release<'_>,
    target: &str,
    app: &str,
    brief: Option<&sherpa_brief::Brief>,
) -> Result<Vec<recipe::RunEntry>, ReleaseError> {
    let config = ctx.config();
    config.target(target).map_err(ReleaseError::Usage)?;
    let pack = ctx.pack(target)?;
    let d = delivery::of(&config, brief, Some(pack), app, target);
    if d.form == Some(Form::Library) {
        return Err(ReleaseError::refused(
            Diagnostic::error(RUN_LIBRARY).with("target", target),
        ));
    }
    let id = recipe::for_role(pack, "app.launch", Some("app")).ok_or_else(|| {
        ReleaseError::refused(
            Diagnostic::error(RuleId::new("pack/no-recipe")).with("role", "app.launch"),
        )
    })?;
    let needed = recipe_settings(pack, id);
    let (settings, _) =
        super::settings::recipe_values(ctx, target, Some(app), Environment::Debug, &needed)?;
    let roots = Roots::of(ctx.root, target);
    let call = Call {
        pack,
        roots: &roots,
        environment: Environment::Debug,
        project: serde_json::json!({}),
        settings,
        secrets: BTreeMap::new(),
        inputs: Inputs::default(),
    };
    let o = recipe::run(&call, id, ctx.tools, ctx.cancel);
    match o.ended {
        Ended::Done => Ok(o.runs),
        Ended::Cancelled => Err(ReleaseError::refused(Diagnostic::error(RuleId::new(
            "run/cancelled",
        )))),
        Ended::Failed(d) => Err(ReleaseError::Refused(d)),
    }
}

/// The settings the recipe `id` reads, by name (`settings.<name>` in its text).
#[must_use]
pub fn recipe_settings(pack: &Pack, id: &str) -> Vec<String> {
    let Some((_, r)) = recipe::recipe(pack, id) else {
        return Vec::new();
    };
    let text = serde_json::to_string(r).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for (i, _) in text.match_indices("settings.") {
        let name: String = text[i + "settings.".len()..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The secret settings the recipe `id` names in its environment (FS-PACK-27).
#[must_use]
pub fn recipe_secrets(pack: &Pack, id: &str) -> Vec<String> {
    let Some((_, r)) = recipe::recipe(pack, id) else {
        return Vec::new();
    };
    let text = serde_json::to_value(r).unwrap_or_default();
    let mut out = Vec::new();
    collect_secrets(&text, &mut out);
    out
}

fn collect_secrets(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(m) => {
            if let (Some(serde_json::Value::String(s)), 1) = (m.get("secret"), m.len())
                && !out.contains(s)
            {
                out.push(s.clone());
            }
            m.values().for_each(|x| collect_secrets(x, out));
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| collect_secrets(x, out)),
        _ => {}
    }
}
