//! The person's settings (plan 7.9): engine and Node, the signing key's path (never its content), theme, density, motion,
//! the events console. Kept in the IDE's own folder per person, never in a project.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sherpa_client::EngineSetting;

use crate::theme::{Density, ThemeMode};

/// The environment variable that moves the IDE's settings folder (tests, portable installs).
pub const HOME_VARIABLE: &str = "SHERPA_IDE_HOME";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The engine's repository (discovery then follows plan 7.1 from step 2).
    pub engine_repository: Option<PathBuf>,
    /// A full command line for the engine, program first; wins over the repository.
    pub engine_command: Option<Vec<String>>,
    /// The Node program; absent, `node` on the `PATH`.
    pub node: Option<PathBuf>,
    /// The path of the signing key. A path only: the IDE never reads or sends the key itself.
    pub signing_key: Option<PathBuf>,
    pub theme: ThemeMode,
    pub density: Density,
    /// The in-app switch beside the system's reduced-motion setting.
    pub reduce_motion: bool,
    pub events_console: bool,
    /// Seconds between the engine's checks for changes no call made (`serve --watch`).
    pub watch_seconds: Option<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("the settings file {path} cannot be read: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("the settings file {path} is not valid: {source}")]
    Parse { path: PathBuf, source: serde_json::Error },
    #[error("the settings cannot be written to {path}: {source}")]
    Write { path: PathBuf, source: std::io::Error },
    #[error("the signing key must be the path of a key file, not the key itself")]
    KeyMaterial,
}

impl Settings {
    /// The engine setting discovery takes, if the person gave one.
    pub fn engine(&self) -> Option<EngineSetting> {
        if let Some(line) = self.engine_command.as_ref().filter(|l| !l.is_empty()) {
            return Some(EngineSetting::Command(line.iter().map(Into::into).collect()));
        }
        self.engine_repository.clone().map(EngineSetting::Repository)
    }

    pub fn node(&self) -> PathBuf {
        self.node.clone().unwrap_or_else(|| PathBuf::from("node"))
    }

    pub fn watch_seconds(&self) -> u32 {
        self.watch_seconds.unwrap_or(2)
    }

    /// Refuses what must never be stored: key material where a path belongs.
    pub fn check(&self) -> Result<(), SettingsError> {
        if let Some(key) = &self.signing_key
            && sherpa_protocol::looks_like_key_material(&key.to_string_lossy())
        {
            return Err(SettingsError::KeyMaterial);
        }
        Ok(())
    }

    /// Reads the settings of `folder`; none written yet gives the defaults.
    pub fn load(folder: &Path) -> Result<Self, SettingsError> {
        let path = folder.join("settings.json");
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).map_err(|source| SettingsError::Parse { path, source }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(SettingsError::Read { path, source }),
        }
    }

    /// Writes the settings of `folder`, after [`Settings::check`]. Written to a temporary file then renamed.
    pub fn save(&self, folder: &Path) -> Result<(), SettingsError> {
        self.check()?;
        let path = folder.join("settings.json");
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(folder)?;
            let temporary = folder.join("settings.json.new");
            std::fs::write(&temporary, serde_json::to_string_pretty(self).expect("settings serialize"))?;
            std::fs::rename(&temporary, &path)
        };
        write().map_err(|source| SettingsError::Write { path: path.clone(), source })
    }
}

/// The IDE's folder for this person: `SHERPA_IDE_HOME`, else the platform's place for application settings.
pub fn folder() -> PathBuf {
    if let Some(home) = std::env::var_os(HOME_VARIABLE) {
        return PathBuf::from(home);
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support").join("Sherpa IDE")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or(home).join("Sherpa IDE")
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("sherpa-ide")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_written_gives_the_defaults_and_a_save_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap(), Settings::default());
        let settings =
            Settings { theme: ThemeMode::Dark, density: Density::Compact, signing_key: Some("/keys/me".into()), ..Default::default() };
        settings.save(dir.path()).unwrap();
        assert_eq!(Settings::load(dir.path()).unwrap(), settings);
    }

    #[test]
    fn a_key_is_never_stored() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings { signing_key: Some("-----BEGIN OPENSSH PRIVATE KEY-----\nabc".into()), ..Default::default() };
        assert!(matches!(settings.save(dir.path()), Err(SettingsError::KeyMaterial)));
        assert!(!dir.path().join("settings.json").exists());
    }

    #[test]
    fn the_command_wins_over_the_repository() {
        let settings =
            Settings { engine_repository: Some("/repo".into()), engine_command: Some(vec!["sherpa".into()]), ..Default::default() };
        assert!(matches!(settings.engine(), Some(EngineSetting::Command(_))));
        let settings = Settings { engine_repository: Some("/repo".into()), ..Default::default() };
        assert!(matches!(settings.engine(), Some(EngineSetting::Repository(_))));
    }
}
