//! Act records (FS-REL-15, FS-REL-16, FS-REL-18).

use std::fmt;

use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, Timestamp, to_canonical_bytes};

use crate::SignError;
use crate::author::Author;
use crate::ssh::Signature;

/// The project's signing mode (FS-REL-15): `none` unless the project says `ssh`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Acts name their person and are not signed.
    #[default]
    None,
    /// Every act is signed with the person's SSH key.
    Ssh,
}

/// The kind of an act; it decides the act's namespace (FS-REL-18).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ActKind {
    /// Answers, confirmations, readies, accepts, amendments, intents, decisions, proposal groups.
    Answer,
    /// A flow's green light.
    GreenLight,
    /// A release approval of a G5 packet.
    ReleaseApproval,
    /// A version of a release record.
    Release,
    /// A version of the approvers chain.
    Approvers,
    /// A G0 baseline.
    Baseline,
}

/// The fixed signature namespaces (FS-REL-18).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Namespace {
    /// `sherpa-answer`.
    Answer,
    /// `sherpa-approval`: green lights and release approvals.
    Approval,
    /// `sherpa-release`: release record versions.
    Release,
    /// `sherpa-approvers`: approvers chain versions.
    Approvers,
    /// `sherpa-baseline`: the G0 baseline.
    Baseline,
}

impl Namespace {
    /// Its text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Answer => "sherpa-answer",
            Self::Approval => "sherpa-approval",
            Self::Release => "sherpa-release",
            Self::Approvers => "sherpa-approvers",
            Self::Baseline => "sherpa-baseline",
        }
    }
}

impl fmt::Display for Namespace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl ActKind {
    /// The namespace its signature is made under (FS-REL-18).
    #[must_use]
    pub const fn namespace(self) -> Namespace {
        match self {
            Self::Answer => Namespace::Answer,
            Self::GreenLight | Self::ReleaseApproval => Namespace::Approval,
            Self::Release => Namespace::Release,
            Self::Approvers => Namespace::Approvers,
            Self::Baseline => Namespace::Baseline,
        }
    }
}

/// An act record (FS-REL-16, FS-REL-17): who gave which act on what, when; with `ssh`, its
/// signature over the canonical JSON of every other field.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Act {
    /// The act's kind.
    pub kind: ActKind,
    /// What it is about: a flow, a question, a packet, a release record, an artifact.
    pub about: String,
    /// The hash of the packet or record it was given on.
    #[schemars(with = "String")]
    pub hash: Hash,
    /// The person's name, as git gives it.
    pub person: String,
    /// `name <email>`, as git gives it.
    pub author: String,
    /// When.
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// With `ssh`: the approvers chain version that was the head when the act was given, so a
    /// reader verifies the signer against that version (FS-REL-19).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approvers: Option<u32>,
    /// With `ssh`: the signature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<Signature>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Signed<'a> {
    kind: ActKind,
    about: &'a str,
    hash: Hash,
    person: &'a str,
    author: &'a str,
    at: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    approvers: Option<u32>,
}

impl Act {
    /// An unsigned act of `kind` about `about` on `hash`, by `author` at `at`.
    #[must_use]
    pub fn new(kind: ActKind, about: &str, hash: Hash, author: &Author, at: Timestamp) -> Self {
        Self {
            kind,
            about: about.to_owned(),
            hash,
            person: author.name.clone(),
            author: author.ident.clone(),
            at,
            approvers: None,
            signature: None,
        }
    }

    /// The bytes a signature covers: the canonical JSON (RFC 8785) of every field but the
    /// signature (FS-REL-17).
    ///
    /// # Errors
    ///
    /// [`SignError::Canonical`] when a field has no canonical form.
    pub fn signed_bytes(&self) -> Result<Vec<u8>, SignError> {
        Ok(to_canonical_bytes(&Signed {
            kind: self.kind,
            about: &self.about,
            hash: self.hash,
            person: &self.person,
            author: &self.author,
            at: self.at,
            approvers: self.approvers,
        })?)
    }
}
