//! What the project's configuration says about targets, signing, delivery and release (13
//! FS-REL-01, FS-REL-03, FS-REL-15, FS-REL-29, FS-REL-40; 07 FS-GATE-46).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_pack::settings::Values;
use sherpa_sign::Mode;

/// The project's configuration file.
pub const CONFIG: &str = ".sherpa/config.yaml";
/// The settings the engine sets by command (plan Q7).
pub const SETTINGS: &str = ".sherpa/settings.yaml";
/// A key set in both the configuration and `.sherpa/settings.yaml` (FS-REC-04).
pub const DUPLICATE: RuleId = RuleId::new("settings/duplicate");
/// `targets` written as anything but a list of names (FS-REL-01, reading of 2026-12-18 (M10)).
pub const TARGETS: RuleId = RuleId::new("config/targets");
/// A target the project does not name (exit 2).
pub const UNKNOWN_TARGET: RuleId = RuleId::new("target/unknown");
/// The default cap on person units per IR and target (FS-GATE-46).
pub const PERSON_UNITS: u32 = 2;

/// Reads the YAML file `rel` under `root` as JSON; `Null` when it is absent or does not read.
#[must_use]
pub fn read_value(root: &Path, rel: &str) -> Value {
    std::fs::read_to_string(root.join(rel))
        .ok()
        .and_then(|t| sherpa_text::read(&t, rel).root.map(|n| n.to_json()))
        .unwrap_or(Value::Null)
}

/// The values under `value.<a>.<b>` as a map.
#[must_use]
pub fn values_at(value: &Value, a: &str, b: &str) -> Values {
    value
        .get(a)
        .and_then(|v| v.get(b))
        .and_then(Value::as_object)
        .map_or_default(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// The project's configuration, as the release and the last gates read it.
#[derive(Debug, Clone, Default)]
pub struct ProjectConfig {
    /// `targets` (FS-REL-01).
    pub targets: Vec<String>,
    /// The signing mode (FS-REL-15).
    pub signing: Mode,
    /// `delivery.<target>` (FS-REL-29).
    pub delivery: BTreeMap<String, String>,
    /// `release.online: required` (FS-REL-40).
    pub online_required: bool,
    /// `limits.personUnits` (FS-GATE-46).
    pub person_units: u32,
    /// The raw configuration.
    pub config: Value,
    /// The raw `.sherpa/settings.yaml`.
    pub settings: Value,
    /// What reading found: `settings/duplicate`, `config/targets`.
    pub diagnostics: Vec<Diagnostic>,
}

impl ProjectConfig {
    /// Reads the configuration of the project at `root`.
    #[must_use]
    pub fn read(root: &Path) -> Self {
        let config = read_value(root, CONFIG);
        let settings = read_value(root, SETTINGS);
        let mut diagnostics = Vec::new();
        let mode = |v: &Value| {
            v.get("signing")
                .and_then(Value::as_str)
                .map(|s| if s == "ssh" { Mode::Ssh } else { Mode::None })
        };
        let signing = match (mode(&config), mode(&settings)) {
            (Some(a), Some(_)) => {
                diagnostics.push(
                    Diagnostic::error(DUPLICATE)
                        .at(SETTINGS, None)
                        .with("key", "signing"),
                );
                a
            }
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => Mode::None,
        };
        let targets = crate::generate::installed::targets(&config);
        if config.get("targets").is_some_and(|t| !t.is_array()) {
            diagnostics.push(Diagnostic::error(TARGETS).at(CONFIG, None));
        }
        let delivery = config
            .get("delivery")
            .and_then(Value::as_object)
            .map_or_default(|m| {
                m.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                    .collect()
            });
        let online_required = config
            .get("release")
            .and_then(|r| r.get("online"))
            .and_then(Value::as_str)
            == Some("required");
        let person_units = config
            .get("limits")
            .and_then(|l| l.get("personUnits"))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(PERSON_UNITS);
        Self {
            targets,
            signing,
            delivery,
            online_required,
            person_units,
            config,
            settings,
            diagnostics,
        }
    }

    /// Whether the project names `target` (FS-REL-01).
    ///
    /// # Errors
    ///
    /// `target/unknown` (exit 2).
    pub fn target(&self, target: &str) -> Result<(), Box<Diagnostic>> {
        if self.targets.iter().any(|t| t == target) {
            Ok(())
        } else {
            Err(Box::new(
                Diagnostic::error(UNKNOWN_TARGET).with("target", target),
            ))
        }
    }

    /// `config.yaml`'s `settings.<target>`.
    #[must_use]
    pub fn config_values(&self, target: &str) -> Values {
        values_at(&self.config, "settings", target)
    }

    /// `.sherpa/settings.yaml`'s `settings.<target>`.
    #[must_use]
    pub fn project_values(&self, target: &str) -> Values {
        values_at(&self.settings, "settings", target)
    }
}
