//! Targets and release (`docs/rewrite/spec/13-targets-release.md`): where each setting's value
//! lives and how it resolves ([`settings`]), the person's settings folder ([`home`]), acts and
//! their signatures ([`acts`]), the release record ([`record`]), delivery forms and the library
//! surface ([`delivery`]), G5 and the release approval ([`g5`]), `target.check` and `run`
//! ([`target`]).
//!
//! Nothing here writes a secret's value or a machine or person value into the project
//! (FS-REL-14): the store refuses a write that holds a known secret, and machine and person
//! values go to the settings folder only.

pub mod acts;
pub mod config;
pub mod delivery;
pub mod g5;
pub mod home;
pub mod record;
pub mod settings;
pub mod target;

use std::collections::BTreeMap;
use std::path::Path;

use sherpa_base::{Cancel, Clock, Diagnostic, IdSource};
use sherpa_pack::load::Pack;
use sherpa_sign::SignError;
use sherpa_tools::ToolRunner;

pub use config::ProjectConfig;
pub use home::Home;

/// Why a release command did not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    /// Refused (exit 5).
    #[error("refused: {}", .0.rule)]
    Refused(Box<Diagnostic>),
    /// A usage error (exit 2).
    #[error("usage: {}", .0.rule)]
    Usage(Box<Diagnostic>),
    /// Waits for a person (exit 3): each diagnostic names what is missing and how to set it.
    #[error("waits for a person: {}", .0.iter().map(|d| d.rule.as_str()).collect::<Vec<_>>().join(", "))]
    Waits(Vec<Diagnostic>),
    /// An act could not be given.
    #[error(transparent)]
    Sign(#[from] SignError),
    /// A gate's record could not be read or written.
    #[error(transparent)]
    Gate(#[from] crate::gate::GateError),
    /// A file could not be read.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A file could not be written.
    #[error(transparent)]
    Store(#[from] sherpa_store::StoreError),
    /// A value has no canonical form.
    #[error(transparent)]
    Canonical(#[from] sherpa_base::CanonicalError),
    /// A value has no JSON form.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A value has no YAML form.
    #[error(transparent)]
    Yaml(#[from] sherpa_text::WriteError),
}

impl ReleaseError {
    /// A refusal.
    #[must_use]
    pub fn refused(d: Diagnostic) -> Self {
        Self::Refused(Box::new(d))
    }

    /// A usage error.
    #[must_use]
    pub fn usage(d: Diagnostic) -> Self {
        Self::Usage(Box::new(d))
    }

    /// The exit (FS-PRIN-18).
    #[must_use]
    pub fn exit(&self) -> u8 {
        match self {
            Self::Refused(_) | Self::Store(sherpa_store::StoreError::SecretInRecord(_)) => 5,
            Self::Usage(_) => 2,
            Self::Waits(_) => 3,
            Self::Sign(s) => s.exit(),
            Self::Gate(g) => g.exit(),
            _ => 1,
        }
    }

    /// The rules it names.
    #[must_use]
    pub fn rules(&self) -> Vec<String> {
        match self {
            Self::Refused(d) | Self::Usage(d) => vec![d.rule.to_string()],
            Self::Waits(ds) => ds.iter().map(|d| d.rule.to_string()).collect(),
            Self::Sign(s) => s.rule().map(str::to_owned).into_iter().collect(),
            Self::Store(sherpa_store::StoreError::SecretInRecord(_)) => {
                vec!["secret/in-record".to_owned()]
            }
            Self::Gate(g) => g.rule().into_iter().collect(),
            _ => Vec::new(),
        }
    }
}

/// What release commands run with.
pub struct Release<'a> {
    /// The project.
    pub root: &'a Path,
    /// The person's settings folder, when there is one.
    pub home: Option<&'a Home>,
    /// The process environment, read once.
    pub env: &'a BTreeMap<String, String>,
    /// The installed pack of each target.
    pub packs: &'a BTreeMap<String, Pack>,
    /// The tools.
    pub tools: &'a dyn ToolRunner,
    /// The local programs an act runs: `git` for its author, `ssh-keygen` for keys and
    /// signatures. Never a tool recording: they reach no network and read no machine setting
    /// (13 FS-REL-19, reading of 2026-12-18 (M10)).
    pub local: &'a dyn ToolRunner,
    /// The engine's clock.
    pub clock: &'a dyn Clock,
    /// Where record IDs are drawn.
    pub ids: &'a dyn IdSource,
    /// The cancel signal.
    pub cancel: &'a Cancel,
    /// `--allow-env` (FS-REL-05).
    pub allow_env: bool,
    /// The act's `key` parameter (FS-REL-17).
    pub key: Option<&'a str>,
}

impl std::fmt::Debug for Release<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Release")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Release<'_> {
    /// The project's configuration.
    #[must_use]
    pub fn config(&self) -> ProjectConfig {
        ProjectConfig::read(self.root)
    }

    /// The pack of `target`.
    ///
    /// # Errors
    ///
    /// `pack/missing` (exit 5) when no pack serves the target (FS-REL-01).
    pub fn pack(&self, target: &str) -> Result<&Pack, ReleaseError> {
        self.packs.get(target).ok_or_else(|| {
            ReleaseError::refused(
                Diagnostic::error(sherpa_base::RuleId::new("pack/missing")).with("target", target),
            )
        })
    }

    /// A machine folder for work files.
    #[must_use]
    pub fn work(&self, name: &str) -> std::path::PathBuf {
        self.root.join(".sherpa/cache").join(name)
    }
}
