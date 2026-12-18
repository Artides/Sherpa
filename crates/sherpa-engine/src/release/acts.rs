//! Giving and reading a person's acts in a project (13 FS-REL-15…22): the project's signing mode,
//! the git identity, the signature with the person's key, and the approvers chain it is checked
//! against; `approvers.simulate` on a copy.

use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, RuleId};
use sherpa_sign::approvers::{self, Chain, Next, Person};
use sherpa_sign::{Act, ActKind, Mode};

use super::config::SETTINGS;
use super::home::{PERSON, set_in};
use super::{Release, ReleaseError};

/// `approvers.simulate` without an explicit `$SHERPA_HOME` (exit 5).
pub const SIMULATE_HOME: RuleId = RuleId::new("approvers/simulate-home");
/// `approvers.simulate` on a project that has a chain or a configured mode (exit 5).
pub const SIMULATE_REAL: RuleId = RuleId::new("approvers/simulate-real");
/// The name every simulated act's signer has (FS-REL-22).
pub const SIMULATED: &str = "simulated-owner";

/// The approvers chain acts are checked against (FS-REL-20, FS-REL-21): it must exist, pass every
/// check and have a trusted root.
///
/// # Errors
///
/// `approvers/chain` or `approvers/untrusted` (exit 5).
pub fn chain(ctx: &Release<'_>) -> Result<Chain, ReleaseError> {
    let chain = Chain::read(ctx.root)
        .map_err(|mut d| {
            ReleaseError::refused(
                d.pop()
                    .unwrap_or_else(|| Diagnostic::error(sherpa_sign::CHAIN)),
            )
        })?
        .ok_or_else(|| {
            ReleaseError::refused(Diagnostic::error(sherpa_sign::CHAIN).with("reason", "none"))
        })?;
    let trusted = ctx.home.map_or_default(|h| h.trusted_roots(ctx.env));
    chain
        .check_trusted(&trusted)
        .map_err(ReleaseError::Refused)?;
    Ok(chain)
}

/// Gives an act of `kind` about `about` on `hash` (FS-REL-16, FS-REL-17): names the person git
/// names; with `ssh`, signs it with the act's key or the person's `signing.key` and checks the
/// signer is in the chain's head.
///
/// # Errors
///
/// `act/no-author`, `settings/duplicate`, `approvers/chain`, `approvers/untrusted`,
/// `signing/no-key`, `signing/invalid` (exit 5); `secret/value` (exit 2).
pub fn give(
    ctx: &Release<'_>,
    kind: ActKind,
    about: &str,
    hash: Hash,
) -> Result<Act, ReleaseError> {
    give_by(ctx, kind, about, hash, None)
}

/// As [`give`], by `author` when given (a flow act names the person its call names, 08
/// FS-FLOW-11), else by the person git names.
///
/// # Errors
///
/// As [`give`].
pub fn give_by(
    ctx: &Release<'_>,
    kind: ActKind,
    about: &str,
    hash: Hash,
    author: Option<&sherpa_sign::Author>,
) -> Result<Act, ReleaseError> {
    let config = ctx.config();
    if let Some(d) = config.diagnostics.first() {
        return Err(ReleaseError::refused(d.clone()));
    }
    if config.signing == Mode::Ssh {
        // Refuse key material before anything runs.
        let settings_key = ctx.home.and_then(super::home::Home::signing_key);
        sherpa_sign::choose_key(ctx.key, settings_key.as_deref())?;
    }
    let author = match author {
        Some(a) => a.clone(),
        None => sherpa_sign::author(ctx.local, ctx.cancel)?,
    };
    let mut act = Act::new(kind, about, hash, &author, ctx.clock.now());
    if config.signing == Mode::Ssh {
        let chain = chain(ctx)?;
        let settings_key = ctx.home.and_then(super::home::Home::signing_key);
        let key = sherpa_sign::choose_key(ctx.key, settings_key.as_deref())?;
        act.approvers = Some(chain.head_number());
        sherpa_sign::sign(&mut act, &key, &ctx.work("sign"), ctx.local, ctx.cancel)?;
        chain.verify(&act).map_err(ReleaseError::Refused)?;
    }
    Ok(act)
}

/// Whether a recorded act counts (FS-REL-19): with `none` every act record counts; with `ssh`
/// its signature must verify against the trusted chain.
///
/// # Errors
///
/// `signing/invalid`, `approvers/chain` or `approvers/untrusted`: the act counts as never given.
pub fn counts(ctx: &Release<'_>, act: &Act) -> Result<(), Box<Diagnostic>> {
    if ctx.config().signing == Mode::None {
        return Ok(());
    }
    let chain = chain(ctx).map_err(|e| match e {
        ReleaseError::Refused(d) => d,
        other => Box::new(Diagnostic::error(sherpa_sign::CHAIN).with("reason", other.to_string())),
    })?;
    chain.verify(act).map(|_| ())
}

/// The signer of a project's flow acts on a release context (13 FS-REL-17…21,
/// [`crate::flow::seal`]): the mode, key, chain and trusted roots of `ctx`.
pub struct Signer<'a> {
    /// The release context: the project, the person's settings folder, the tools that run
    /// `ssh-keygen` and the act's `key`.
    pub ctx: &'a Release<'a>,
}

impl crate::flow::seal::Acts for Signer<'_> {
    fn signed(&self) -> bool {
        self.ctx.config().signing == Mode::Ssh
    }

    fn give(
        &self,
        kind: ActKind,
        about: &str,
        hash: Hash,
        author: &str,
    ) -> Result<Act, crate::interview::InterviewError> {
        let person = sherpa_sign::Author::parse(author).ok_or_else(|| {
            crate::interview::InterviewError::refused(Diagnostic::error(sherpa_sign::NO_AUTHOR))
        })?;
        give_by(self.ctx, kind, about, hash, Some(&person)).map_err(|e| match e {
            ReleaseError::Refused(d) => crate::interview::InterviewError::Refused(d),
            ReleaseError::Usage(d) => crate::interview::InterviewError::Usage(d),
            other => {
                let rule = other
                    .rules()
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| sherpa_sign::FAILED.to_string());
                let d = Diagnostic::error(RuleId::owned(rule)).with("reason", other.to_string());
                if other.exit() == 2 {
                    crate::interview::InterviewError::Usage(Box::new(d))
                } else {
                    crate::interview::InterviewError::refused(d)
                }
            }
        })
    }

    fn counts(&self, act: &Act) -> bool {
        counts(self.ctx, act).is_ok()
    }

    fn ready(&self) -> Result<(), crate::interview::InterviewError> {
        if !self.signed() {
            return Ok(());
        }
        let refused = |e: ReleaseError| match e {
            ReleaseError::Refused(d) => crate::interview::InterviewError::Refused(d),
            ReleaseError::Usage(d) => crate::interview::InterviewError::Usage(d),
            other => crate::interview::InterviewError::refused(
                Diagnostic::error(sherpa_sign::FAILED).with("reason", other.to_string()),
            ),
        };
        let settings_key = self.ctx.home.and_then(super::home::Home::signing_key);
        sherpa_sign::choose_key(self.ctx.key, settings_key.as_deref())
            .map_err(|e| refused(ReleaseError::from(e)))?;
        chain(self.ctx).map_err(refused)?;
        Ok(())
    }
}

/// What `approvers.simulate` made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Simulated {
    /// The throwaway key's path, in the settings folder.
    pub key: std::path::PathBuf,
    /// The chain's root, now trusted in that folder.
    pub root: Hash,
}

/// `approvers.simulate` (FS-REL-22): on a copy only, sets `signing: ssh` in
/// `.sherpa/settings.yaml`, makes a throwaway key pair in the settings folder, writes approvers
/// version 1 listing `simulated-owner` signed by it, and trusts its root in that folder only.
///
/// # Errors
///
/// `approvers/simulate-home` without an explicit `$SHERPA_HOME`; `approvers/simulate-real` on a
/// project with a chain or a configured `signing` (exit 5); nothing is written then.
pub fn simulate(ctx: &Release<'_>) -> Result<Simulated, ReleaseError> {
    let Some(home) = ctx.home.filter(|h| h.explicit) else {
        return Err(ReleaseError::refused(Diagnostic::error(SIMULATE_HOME)));
    };
    let config = ctx.config();
    let has_chain = ctx.root.join(approvers::DIR).exists();
    if has_chain || config.config.get("signing").is_some() {
        return Err(ReleaseError::refused(Diagnostic::error(SIMULATE_REAL)));
    }
    let author = sherpa_sign::author(ctx.local, ctx.cancel)?;
    let key_path = home.dir.join("keys").join(SIMULATED);
    let line = sherpa_sign::keygen(&key_path, SIMULATED, ctx.local, ctx.cancel)?;
    let key = sherpa_sign::Key {
        path: key_path.clone(),
        source: sherpa_sign::KeySource::Settings,
    };
    approvers::write_next(&Next {
        root: ctx.root,
        people: vec![Person {
            id: SIMULATED.to_owned(),
            name: SIMULATED.to_owned(),
            key: line,
        }],
        author: &author,
        at: ctx.clock.now(),
        key: &key,
        work: &ctx.work("sign"),
        tools: ctx.local,
        cancel: ctx.cancel,
    })?;
    let mut settings = config.settings;
    set_in(
        &mut settings,
        &["signing"],
        Some(Value::String("ssh".into())),
    );
    let text = sherpa_text::to_yaml(&settings)?;
    sherpa_store::write_atomic(&ctx.root.join(SETTINGS), text.as_bytes())?;
    let root = Hash::of_bytes(&std::fs::read(ctx.root.join(approvers::path(1)))?);
    trust(home, &root)?;
    home.set(
        PERSON,
        &["signing", "key"],
        Some(Value::String(key_path.display().to_string())),
    )?;
    Ok(Simulated {
        key: key_path,
        root,
    })
}

/// `approvers.trust {root}` (FS-REL-21): adds `root` to the person's trusted roots.
///
/// # Errors
///
/// [`ReleaseError`] when the settings folder cannot be written.
pub fn trust(home: &super::Home, root: &Hash) -> Result<(), ReleaseError> {
    let mut roots = home.trusted_roots(&std::collections::BTreeMap::new());
    if !roots.iter().any(|r| *r == root.to_string()) {
        roots.push(root.to_string());
    }
    home.set(
        PERSON,
        &["trustedRoots"],
        Some(Value::Array(roots.into_iter().map(Value::String).collect())),
    )
}

/// `approvers.sign {add?, remove?, key?}` (FS-REL-20): the next version of the chain, its people
/// those of the head with `remove` taken out and `add` put in, signed with the act's key or the
/// person's `signing.key`. A chain that exists must pass every check and be trusted; the new
/// version must be signed by a person of the head (the first by a person it lists): when the
/// chain does not read with it, it is taken back and the act refused.
///
/// # Errors
///
/// `approvers/chain`, `approvers/untrusted`, `signing/no-key`, `signing/invalid` (exit 5);
/// `approvers/person` (exit 2) when an added person's ID is already listed or a removed one is
/// not; `approvers/empty` (exit 5) when the version would list nobody.
pub fn sign(ctx: &Release<'_>, add: Vec<Person>, remove: &[String]) -> Result<u32, ReleaseError> {
    let existing = if ctx.root.join(approvers::DIR).exists() {
        Some(chain(ctx)?)
    } else {
        None
    };
    let mut people: Vec<Person> = existing
        .as_ref()
        .and_then(Chain::head)
        .map_or_else(Vec::new, |v| v.people.clone());
    for id in remove {
        let before = people.len();
        people.retain(|p| p.id != *id);
        if people.len() == before {
            return Err(ReleaseError::usage(
                Diagnostic::error(PERSON_RULE).with("removed", id.as_str()),
            ));
        }
    }
    for p in add {
        if people.iter().any(|q| q.id == p.id) {
            return Err(ReleaseError::usage(
                Diagnostic::error(PERSON_RULE).with("added", p.id.as_str()),
            ));
        }
        sherpa_sign::ssh::public_key(&p.key).map_err(ReleaseError::Usage)?;
        people.push(p);
    }
    if people.is_empty() {
        return Err(ReleaseError::refused(Diagnostic::error(EMPTY)));
    }
    let settings_key = ctx.home.and_then(super::home::Home::signing_key);
    let key = sherpa_sign::choose_key(ctx.key, settings_key.as_deref())?;
    let author = sherpa_sign::author(ctx.local, ctx.cancel)?;
    let number = approvers::write_next(&Next {
        root: ctx.root,
        people,
        author: &author,
        at: ctx.clock.now(),
        key: &key,
        work: &ctx.work("sign"),
        tools: ctx.local,
        cancel: ctx.cancel,
    })?;
    if let Err(mut found) = Chain::read(ctx.root) {
        let _ = std::fs::remove_file(ctx.root.join(approvers::path(number)));
        return Err(ReleaseError::refused(
            found
                .pop()
                .unwrap_or_else(|| Diagnostic::error(sherpa_sign::CHAIN)),
        ));
    }
    Ok(number)
}

/// An added person already listed, or a removed one not listed (exit 2).
pub const PERSON_RULE: RuleId = RuleId::new("approvers/person");
/// A version that would list nobody (exit 5).
pub const EMPTY: RuleId = RuleId::new("approvers/empty");
