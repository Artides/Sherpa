//! The approvers chain (FS-REL-20, FS-REL-21): `.sherpa/approvers/0001.yaml`, `0002.yaml`, …, each
//! the whole list of people whose keys may sign, bound to the version before by the SHA-256 of its
//! bytes and signed by a person of that version. It counts only when the SHA-256 of its first
//! version is among the person's trusted roots, which never live in the project.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Cancel, Diagnostic, Hash, Hashed, Timestamp, hash_of};
use sherpa_tools::ToolRunner;
use ssh_key::PublicKey;

use crate::act::{Act, ActKind};
use crate::author::Author;
use crate::ssh::{self, Key};
use crate::{CHAIN, SignError, UNTRUSTED, read_yaml, yaml_text};

/// The chain's folder, relative to the project.
pub const DIR: &str = ".sherpa/approvers";

/// One person of the chain. People have no roles (FS-PRIN-10).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Person {
    /// A short ID.
    pub id: String,
    /// The name a review reads.
    pub name: String,
    /// The OpenSSH public key line.
    pub key: String,
}

/// The record tag of a version.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tag {
    /// `approvers`.
    #[default]
    Approvers,
}

/// One version of the chain.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// The record kind.
    pub record: Tag,
    /// Its number, from 1.
    pub number: u32,
    /// The SHA-256 of the previous version's bytes; none for the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<Hash>,
    /// The people whose keys may sign.
    pub people: Vec<Person>,
    /// The act that wrote it, signed by a person of the version before (of itself for the first).
    pub act: Act,
}

#[derive(Serialize)]
struct Content<'a> {
    number: u32,
    previous: Option<Hash>,
    people: &'a [Person],
}

impl Hashed for Content<'_> {
    const PURPOSE: &'static str = "approvers/1";
}

impl Version {
    /// The hash its act is given on: its number, previous and people.
    ///
    /// # Errors
    ///
    /// [`SignError::Canonical`] when a field has no canonical form.
    pub fn content_hash(&self) -> Result<Hash, SignError> {
        Ok(hash_of(&Content {
            number: self.number,
            previous: self.previous,
            people: &self.people,
        })?)
    }

    /// The public keys of its people that parse.
    #[must_use]
    pub fn keys(&self) -> Vec<PublicKey> {
        self.people
            .iter()
            .filter_map(|p| ssh::public_key(&p.key).ok())
            .collect()
    }
}

/// A chain that passed every check.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Chain {
    /// The versions, in order.
    pub versions: Vec<Version>,
    /// The SHA-256 of the first version's bytes: the chain's root.
    pub root: Hash,
}

fn problem(path: &str, reason: &str) -> Diagnostic {
    Diagnostic::error(CHAIN)
        .at(path, None)
        .with("reason", reason)
}

/// The path of version `n`.
#[must_use]
pub fn path(n: u32) -> String {
    format!("{DIR}/{n:04}.yaml")
}

impl Chain {
    /// Reads and checks the chain of the project at `root` (FS-REL-20): file names in order with
    /// no gap, each `previous`, each act's hash, each signature (version 1 by a person it lists,
    /// version N by a person of version N−1). `None` when there is no chain.
    ///
    /// # Errors
    ///
    /// Every problem, as `approvers/chain` with its file and reason.
    pub fn read(root: &Path) -> Result<Option<Self>, Vec<Diagnostic>> {
        let mut names: Vec<String> = std::fs::read_dir(root.join(DIR)).map_or_else(
            |_| Vec::new(),
            |d| {
                d.filter_map(Result::ok)
                    .filter_map(|e| e.file_name().to_str().map(str::to_owned))
                    .filter(|n| {
                        Path::new(n)
                            .extension()
                            .is_some_and(|x| x.eq_ignore_ascii_case("yaml"))
                    })
                    .collect()
            },
        );
        if names.is_empty() {
            return Ok(None);
        }
        names.sort();
        let mut problems = Vec::new();
        let mut versions: Vec<Version> = Vec::new();
        let mut previous_bytes: Option<Vec<u8>> = None;
        let mut root_hash = None;
        for (i, name) in names.iter().enumerate() {
            let n = u32::try_from(i + 1).unwrap_or(u32::MAX);
            let rel = format!("{DIR}/{name}");
            if *name != format!("{n:04}.yaml") {
                problems.push(problem(&rel, "order"));
                break;
            }
            let Ok(Some((v, bytes))) = read_yaml::<Version>(&root.join(&rel), &rel, &CHAIN) else {
                problems.push(problem(&rel, "shape"));
                break;
            };
            if v.number != n {
                problems.push(problem(&rel, "number"));
            }
            if v.previous != previous_bytes.as_deref().map(Hash::of_bytes) {
                problems.push(problem(&rel, "previous"));
            }
            if v.act.kind != ActKind::Approvers || v.content_hash().ok() != Some(v.act.hash) {
                problems.push(problem(&rel, "act"));
            }
            let signers = versions.last().unwrap_or(&v).keys();
            if ssh::verify(&v.act, &signers).is_err() {
                problems.push(problem(&rel, "signature"));
            }
            if i == 0 {
                root_hash = Some(Hash::of_bytes(&bytes));
            }
            previous_bytes = Some(bytes);
            versions.push(v);
        }
        match root_hash {
            Some(root) if problems.is_empty() => Ok(Some(Self { versions, root })),
            _ => Err(problems),
        }
    }

    /// The last version.
    #[must_use]
    pub fn head(&self) -> Option<&Version> {
        self.versions.last()
    }

    /// The head's number.
    #[must_use]
    pub fn head_number(&self) -> u32 {
        self.head().map_or(0, |v| v.number)
    }

    /// Whether the chain's root is among `trusted` (FS-REL-21).
    ///
    /// # Errors
    ///
    /// `approvers/untrusted` naming the root.
    pub fn check_trusted(&self, trusted: &[String]) -> Result<(), Box<Diagnostic>> {
        if trusted.iter().any(|t| t.trim() == self.root.to_string()) {
            Ok(())
        } else {
            Err(Box::new(
                Diagnostic::error(UNTRUSTED).with("root", self.root.to_string()),
            ))
        }
    }

    /// Verifies a signed act against the version that was the head when it was given (FS-REL-19).
    ///
    /// # Errors
    ///
    /// `signing/invalid` when it does not verify.
    pub fn verify(&self, act: &Act) -> Result<String, Box<Diagnostic>> {
        let n = act.approvers.unwrap_or_else(|| self.head_number());
        let keys = self
            .versions
            .iter()
            .find(|v| v.number == n)
            .map_or_else(Vec::new, Version::keys);
        ssh::verify(act, &keys)
    }
}

/// What writing the next version needs.
pub struct Next<'a> {
    /// The project.
    pub root: &'a Path,
    /// The people of the new version.
    pub people: Vec<Person>,
    /// Who gives the act.
    pub author: &'a Author,
    /// When.
    pub at: Timestamp,
    /// The key it is signed with.
    pub key: &'a Key,
    /// A machine folder for `ssh-keygen`'s files.
    pub work: &'a Path,
    /// The tools.
    pub tools: &'a dyn ToolRunner,
    /// The cancel signal.
    pub cancel: &'a Cancel,
}

/// Writes the next version of the chain at `next.root` (`approvers.sign`), signed with
/// `next.key`; the first version when there is none. Returns its number.
///
/// # Errors
///
/// `approvers/chain` when the chain has a problem (nothing may be added to it), or a
/// [`SignError`] of signing or writing.
pub fn write_next(next: &Next<'_>) -> Result<u32, SignError> {
    let chain = Chain::read(next.root)
        .map_err(|mut d| SignError::refused(d.pop().unwrap_or_else(|| Diagnostic::error(CHAIN))))?;
    let (number, previous) = match &chain {
        Some(c) => {
            let n = c.head_number();
            let bytes = std::fs::read(next.root.join(path(n)))?;
            (n + 1, Some(Hash::of_bytes(&bytes)))
        }
        None => (1, None),
    };
    let mut version = Version {
        record: Tag::Approvers,
        number,
        previous,
        people: next.people.clone(),
        act: Act::new(
            ActKind::Approvers,
            "approvers",
            Hash::of_bytes(b""),
            next.author,
            next.at,
        ),
    };
    version.act.hash = version.content_hash()?;
    version.act.approvers = Some(number.saturating_sub(1).max(1));
    ssh::sign(
        &mut version.act,
        next.key,
        next.work,
        next.tools,
        next.cancel,
    )?;
    let text = yaml_text(&version)?;
    sherpa_store::write_atomic(&next.root.join(path(number)), text.as_bytes())?;
    Ok(number)
}
