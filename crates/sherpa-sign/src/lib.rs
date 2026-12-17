//! A person's acts and their optional SSH signatures (`docs/rewrite/spec/13-targets-release.md`
//! FS-REL-15…22).
//!
//! An act record says who gave an act, when, on which packet or record hash (FS-REL-16). With the
//! project's signing mode `ssh`, the act is also signed on the engine's machine by `ssh-keygen -Y
//! sign` under its namespace (FS-REL-17, FS-REL-18), and every reader verifies the signature in
//! process with `ssh-key` (FS-REL-19, decision 0207) against the approvers chain (FS-REL-20), which
//! counts only when its root is among the person's trusted roots (FS-REL-21). The key never enters
//! this process: only its path and the public half are read.

pub mod act;
pub mod approvers;
pub mod author;
pub mod ssh;

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sherpa_base::{Diagnostic, RuleId};

pub use act::{Act, ActKind, Mode, Namespace};
pub use approvers::{Chain, Person, Version as ApproversVersion};
pub use author::{Author, author};
pub use ssh::{Key, KeySource, Signature, choose_key, keygen, sign, verify};

/// No git identity: nobody is guessed (`act/no-author`, exit 5).
pub const NO_AUTHOR: RuleId = RuleId::new("act/no-author");
/// No key given and none in the person's settings (`signing/no-key`, exit 5).
pub const NO_KEY: RuleId = RuleId::new("signing/no-key");
/// A parameter holds key material or a secret's value (`secret/value`, exit 2).
pub const SECRET_VALUE: RuleId = RuleId::new("secret/value");
/// A signature that does not verify (`signing/invalid`): the act counts as never given.
pub const INVALID: RuleId = RuleId::new("signing/invalid");
/// `ssh-keygen` could not sign or make a key (`signing/failed`, exit 1).
pub const FAILED: RuleId = RuleId::new("signing/failed");
/// The approvers chain has a problem, or there is none (`approvers/chain`).
pub const CHAIN: RuleId = RuleId::new("approvers/chain");
/// The chain's root is not among the person's trusted roots (`approvers/untrusted`).
pub const UNTRUSTED: RuleId = RuleId::new("approvers/untrusted");

/// Why an act could not be given or a chain read.
#[derive(Debug, thiserror::Error)]
pub enum SignError {
    /// Refused: the diagnostic names the rule (exit 5, or 2 for `secret/value`).
    #[error("refused: {}", .0.rule)]
    Refused(Box<Diagnostic>),
    /// `ssh-keygen` or `git` could not be run.
    #[error(transparent)]
    Tool(#[from] sherpa_tools::ToolError),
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

impl SignError {
    /// A refusal under `rule`.
    #[must_use]
    pub fn refused(d: Diagnostic) -> Self {
        Self::Refused(Box::new(d))
    }

    /// The rule of the error, when it is a refusal.
    #[must_use]
    pub fn rule(&self) -> Option<&str> {
        match self {
            Self::Refused(d) => Some(d.rule.as_str()),
            _ => None,
        }
    }

    /// The exit of the act that met this error (FS-PRIN-18).
    #[must_use]
    pub fn exit(&self) -> u8 {
        match self {
            Self::Refused(d) if d.rule == SECRET_VALUE => 2,
            Self::Refused(d) if d.rule == FAILED => 1,
            Self::Refused(_) => 5,
            _ => 1,
        }
    }
}

/// Reads the YAML record at `path`; `None` when there is no file.
///
/// # Errors
///
/// A diagnostic `rule` at the file when it exists and does not read as `T`.
pub fn read_yaml<T: DeserializeOwned>(
    path: &Path,
    rel: &str,
    rule: &RuleId,
) -> Result<Option<(T, Vec<u8>)>, Box<Diagnostic>> {
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(None);
    };
    let bad = || Box::new(Diagnostic::error(rule.clone()).at(rel, None));
    let text = String::from_utf8(bytes.clone()).map_err(|_| bad())?;
    let source = sherpa_text::read(&text, rel);
    if !source.is_clean() {
        return Err(bad());
    }
    let json = source.root.map_or(serde_json::Value::Null, |n| n.to_json());
    let value = serde_json::from_value(json).map_err(|_| bad())?;
    Ok(Some((value, bytes)))
}

/// The canonical YAML text of `value` (FS-REC-05).
///
/// # Errors
///
/// [`SignError`] when it has no YAML form.
pub fn yaml_text<T: Serialize>(value: &T) -> Result<String, SignError> {
    Ok(sherpa_text::to_yaml(&serde_json::to_value(value)?)?)
}
