//! The release record (13 FS-REL-23…28): `.sherpa/release/<composition>/<nnnn>.yaml`, a chain per
//! composition whose every version holds the whole state, checked on every read; a broken chain
//! has no head. Only `target.link`/`target.unlink` of identity fields and `release.cut` write it,
//! each version an act of the person.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sherpa_base::{Diagnostic, Hash, Hashed, RuleId, hash_of};
use sherpa_ir::version::Version as SemVer;
use sherpa_pack::model::SettingScope;
use sherpa_pack::settings::{self, Values};
use sherpa_sign::{Act, ActKind, Mode};

use super::delivery::{self, Form};
use super::{Release, ReleaseError};

/// The release records' folder.
pub const DIR: &str = ".sherpa/release";
/// File names out of order, a gap, or a `previous` that is not the version before's.
pub const CHAIN: RuleId = RuleId::new("release/chain");
/// A version that does not read as one.
pub const SHAPE: RuleId = RuleId::new("release/shape");
/// An act that does not hold, or a signature that does not verify.
pub const SIGNER: RuleId = RuleId::new("release/signer");
/// A version or build lower than the one before.
pub const MONOTONIC: RuleId = RuleId::new("release/monotonic");
/// An identity field that does not hold.
pub const FIELD: RuleId = RuleId::new("release/field");
/// A library version below the least one (FS-REL-33).
pub const SEMVER: RuleId = RuleId::new("release/semver");
/// A build number above the packs' maximum.
pub const BUILD_MAX: RuleId = RuleId::new("release/build-max");

/// The record tag.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tag {
    /// `release`.
    #[default]
    Release,
}

/// The surface a library release published (FS-REL-33).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Surface {
    /// The closure's IR versions.
    pub closure: BTreeMap<String, String>,
    /// The public names, by target.
    pub names: BTreeMap<String, Vec<String>>,
}

/// The release of a version.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    /// The release version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<SemVer>,
    /// The build number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<u64>,
    /// For a library, the surface it published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Surface>,
}

/// One version of a release record (FS-REL-23).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordVersion {
    /// The record kind.
    pub record: Tag,
    /// Its number, from 1.
    pub number: u32,
    /// The SHA-256 of the previous version's bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<Hash>,
    /// The composition.
    pub composition: String,
    /// The release.
    #[serde(default)]
    pub release: ReleaseInfo,
    /// The identity values by target (by environment for a `perEnvironment` field).
    #[serde(default)]
    pub targets: BTreeMap<String, Values>,
    /// The act that wrote it.
    pub act: Act,
}

#[derive(Serialize)]
struct Content<'a> {
    number: u32,
    previous: Option<Hash>,
    composition: &'a str,
    release: &'a ReleaseInfo,
    targets: &'a BTreeMap<String, Values>,
}

impl Hashed for Content<'_> {
    const PURPOSE: &'static str = "release/1";
}

impl RecordVersion {
    /// The hash its act is given on: every field but the act.
    ///
    /// # Errors
    ///
    /// [`ReleaseError::Canonical`] when a field has no canonical form.
    pub fn content_hash(&self) -> Result<Hash, ReleaseError> {
        Ok(hash_of(&Content {
            number: self.number,
            previous: self.previous,
            composition: &self.composition,
            release: &self.release,
            targets: &self.targets,
        })?)
    }
}

/// A composition's release record as read, with every problem of FS-REL-24.
#[derive(Clone, Debug, Default)]
pub struct ReleaseRecord {
    /// The composition.
    pub composition: String,
    /// The versions that read, in order.
    pub versions: Vec<RecordVersion>,
    /// The hash of each version's bytes, in order.
    pub hashes: Vec<Hash>,
    /// Every problem: with any, there is no head.
    pub problems: Vec<Diagnostic>,
}

impl ReleaseRecord {
    /// The head: the last version, when the chain has no problem (FS-REL-23, FS-REL-24).
    #[must_use]
    pub fn head(&self) -> Option<&RecordVersion> {
        if self.problems.is_empty() {
            self.versions.last()
        } else {
            None
        }
    }

    /// The hash of the head's bytes.
    #[must_use]
    pub fn head_hash(&self) -> Option<Hash> {
        self.head().and(self.hashes.last().copied())
    }

    /// Whether there is no record at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.versions.is_empty() && self.problems.is_empty()
    }

    /// The identity values of `target` at the head.
    #[must_use]
    pub fn identity(&self, target: &str) -> Values {
        self.head()
            .and_then(|h| h.targets.get(target).cloned())
            .unwrap_or_default()
    }
}

/// The path of version `n` of `composition`'s record.
#[must_use]
pub fn path(composition: &str, n: u32) -> String {
    format!("{DIR}/{composition}/{n:04}.yaml")
}

fn problem(rule: RuleId, file: &str, reason: &str) -> Diagnostic {
    Diagnostic::error(rule)
        .at(file, None)
        .with("reason", reason)
}

/// Reads and checks `composition`'s release record (FS-REL-24): file names in order with no gap,
/// each `previous`, each version's shape, each act (with `ssh`, each signature), version and build
/// that only grow, and each identity field declared, valid and set per environment when it must.
#[must_use]
pub fn read(ctx: &Release<'_>, composition: &str) -> ReleaseRecord {
    let mut out = ReleaseRecord {
        composition: composition.to_owned(),
        ..ReleaseRecord::default()
    };
    let dir = ctx.root.join(DIR).join(composition);
    let mut names: Vec<String> = std::fs::read_dir(&dir).map_or_default(|d| {
        d.filter_map(Result::ok)
            .filter(|e| e.path().is_file())
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .filter(|n| {
                std::path::Path::new(n)
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("yaml"))
            })
            .collect()
    });
    names.sort();
    let signing = ctx.config().signing;
    let chain = (signing == Mode::Ssh).then(|| super::acts::chain(ctx));
    let mut previous: Option<Hash> = None;
    for (i, name) in names.iter().enumerate() {
        let n = u32::try_from(i + 1).unwrap_or(u32::MAX);
        let rel = format!("{DIR}/{composition}/{name}");
        if *name != format!("{n:04}.yaml") {
            out.problems.push(problem(CHAIN, &rel, "order"));
            break;
        }
        let read = sherpa_sign::read_yaml::<RecordVersion>(&ctx.root.join(&rel), &rel, &SHAPE);
        let Ok(Some((v, bytes))) = read else {
            out.problems.push(problem(SHAPE, &rel, "shape"));
            break;
        };
        if v.number != n || v.composition != composition {
            out.problems.push(problem(SHAPE, &rel, "number"));
        }
        if v.previous != previous {
            out.problems.push(problem(CHAIN, &rel, "previous"));
        }
        if v.act.kind != ActKind::Release || v.content_hash().ok() != Some(v.act.hash) {
            out.problems.push(problem(SIGNER, &rel, "act"));
        }
        match &chain {
            Some(Ok(c)) if c.verify(&v.act).is_err() => {
                out.problems.push(problem(SIGNER, &rel, "signature"));
            }
            Some(Err(_)) => out.problems.push(problem(SIGNER, &rel, "approvers")),
            _ => {}
        }
        if let Some(before) = out.versions.last() {
            let lower = |a: Option<SemVer>, b: Option<SemVer>| matches!((a, b), (Some(a), Some(b)) if a < b);
            if lower(v.release.version, before.release.version)
                || matches!((v.release.build, before.release.build), (Some(a), Some(b)) if a < b)
            {
                out.problems.push(problem(MONOTONIC, &rel, "lower"));
            }
        }
        out.problems.extend(field_problems(ctx, &v, &rel));
        let hash = Hash::of_bytes(&bytes);
        previous = Some(hash);
        out.hashes.push(hash);
        out.versions.push(v);
    }
    out
}

/// The identity fields of a version that do not hold (FS-REL-07, FS-REL-24).
fn field_problems(ctx: &Release<'_>, v: &RecordVersion, rel: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (target, values) in &v.targets {
        let Some(pack) = ctx.packs.get(target) else {
            continue;
        };
        let mut declared = settings::declared(pack, Some("app"));
        declared.extend(settings::declared(pack, Some("library")));
        for (field, value) in values {
            let Some(setting) = declared.get(field) else {
                out.push(
                    Diagnostic::error(settings::UNKNOWN)
                        .at(rel, None)
                        .with("field", field.as_str()),
                );
                continue;
            };
            let bad = |reason: &str| {
                Diagnostic::error(FIELD)
                    .at(rel, None)
                    .with("field", field.as_str())
                    .with("reason", reason)
            };
            if setting.scope != SettingScope::Identity {
                out.push(bad("scope"));
                continue;
            }
            let per_env: Vec<&Value> = match value {
                Value::Object(m) if setting.per_environment => {
                    let both: Vec<&Value> = ["debug", "release"]
                        .iter()
                        .filter_map(|e| m.get(*e))
                        .collect();
                    if both.len() != 2 {
                        out.push(bad("environments"));
                    }
                    both
                }
                Value::Object(_) => {
                    out.push(bad("environments"));
                    Vec::new()
                }
                other if setting.per_environment => {
                    out.push(bad("environments"));
                    vec![other]
                }
                other => vec![other],
            };
            for x in &per_env {
                if settings::check_value(field, setting, x).is_err() {
                    out.push(bad("value"));
                }
            }
            if setting.unique && per_env.len() == 2 && per_env[0] == per_env[1] {
                out.push(bad("unique"));
            }
        }
    }
    out
}

/// Writes the next version of `composition`'s record, the head changed by `change`, as an act of
/// the person (FS-REL-25). Returns the version written.
///
/// # Errors
///
/// `release/chain` (exit 5) when the record has a problem: nothing may be added until it is
/// repaired; the act's refusals; a field that does not hold (`release/field`, exit 5).
pub fn write_next(
    ctx: &Release<'_>,
    composition: &str,
    change: impl FnOnce(&mut RecordVersion),
) -> Result<RecordVersion, ReleaseError> {
    let record = read(ctx, composition);
    if let Some(p) = record.problems.first() {
        return Err(ReleaseError::refused(
            Diagnostic::error(CHAIN)
                .with("composition", composition)
                .with("cause", p.rule.as_str()),
        ));
    }
    let number = u32::try_from(record.versions.len() + 1).unwrap_or(u32::MAX);
    let author = sherpa_sign::Author {
        name: String::new(),
        ident: String::new(),
    };
    let mut next = RecordVersion {
        record: Tag::Release,
        number,
        previous: record.hashes.last().copied(),
        composition: composition.to_owned(),
        release: record.versions.last().map_or_default(|v| v.release.clone()),
        targets: record.versions.last().map_or_default(|v| v.targets.clone()),
        act: Act::new(
            ActKind::Release,
            composition,
            Hash::of_bytes(b""),
            &author,
            ctx.clock.now(),
        ),
    };
    change(&mut next);
    let rel = path(composition, number);
    if let Some(d) = field_problems(ctx, &next, &rel).into_iter().next() {
        return Err(ReleaseError::refused(d));
    }
    next.act = super::acts::give(ctx, ActKind::Release, composition, next.content_hash()?)?;
    let text = sherpa_sign::yaml_text(&next)?;
    sherpa_store::write_atomic(&ctx.root.join(&rel), text.as_bytes())?;
    Ok(next)
}

/// What `release.cut` did (FS-REL-26).
#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    /// No version was given: the head and the least version are shown and nothing is cut
    /// (exit 3).
    Shown {
        /// The head's version and build.
        head: Option<(Option<SemVer>, Option<u64>)>,
        /// The least version of a library (FS-REL-33).
        least: Option<delivery::Least>,
    },
    /// A version was written.
    Cut(Box<RecordVersion>),
}

impl Cut {
    /// Its exit.
    #[must_use]
    pub const fn exit(&self) -> u8 {
        match self {
            Self::Shown { .. } => 3,
            Self::Cut(_) => 0,
        }
    }
}

/// `release.cut {app, version?}` (FS-REL-26, FS-REL-33): writes the next version with `version`
/// and the build one above the head's (for an app on any target).
///
/// # Errors
///
/// `release/chain`, `release/monotonic`, `release/semver`, `release/build-max` (exit 5); a
/// version that is not one (exit 2).
pub fn cut(
    ctx: &Release<'_>,
    app: &str,
    version: Option<&str>,
    brief: Option<&sherpa_brief::Brief>,
) -> Result<Cut, ReleaseError> {
    let record = read(ctx, app);
    if let Some(p) = record.problems.first() {
        return Err(ReleaseError::refused(
            Diagnostic::error(CHAIN)
                .with("composition", app)
                .with("cause", p.rule.as_str()),
        ));
    }
    let config = ctx.config();
    let forms: Vec<(String, Option<Form>)> = config
        .targets
        .iter()
        .map(|t| {
            let d = delivery::of(&config, brief, ctx.packs.get(t), app, t);
            (t.clone(), d.form)
        })
        .collect();
    let any_app = forms.iter().any(|(_, f)| *f == Some(Form::App));
    let any_library = forms.iter().any(|(_, f)| *f == Some(Form::Library));
    let least = if any_library {
        Some(delivery::least_version(ctx, app, &record, brief)?)
    } else {
        None
    };
    let head = record.head().map(|h| (h.release.version, h.release.build));
    let Some(text) = version else {
        return Ok(Cut::Shown { head, least });
    };
    let v: SemVer = text.parse().map_err(|_| {
        ReleaseError::usage(Diagnostic::error(RuleId::new("release/version")).with("version", text))
    })?;
    if let Some((Some(h), _)) = head
        && v < h
    {
        return Err(ReleaseError::refused(
            Diagnostic::error(MONOTONIC)
                .with("version", text)
                .with("head", h.to_string()),
        ));
    }
    if let Some(l) = &least
        && v < l.version
    {
        return Err(ReleaseError::refused(
            Diagnostic::error(SEMVER)
                .with("version", text)
                .with("least", l.version.to_string()),
        ));
    }
    let build = if any_app {
        let next = head.and_then(|(_, b)| b).unwrap_or(0) + 1;
        let max = forms
            .iter()
            .filter_map(|(t, _)| ctx.packs.get(t))
            .map(|p| p.manifest.release.build_max)
            .min();
        if max.is_some_and(|m| next > m) {
            return Err(ReleaseError::refused(
                Diagnostic::error(BUILD_MAX).with("build", next.to_string()),
            ));
        }
        Some(next)
    } else {
        None
    };
    let surface = least.map(|l| l.surface);
    let written = write_next(ctx, app, |next| {
        next.release.version = Some(v);
        next.release.build = build;
        if surface.is_some() {
            next.release.surface = surface;
        }
    })?;
    Ok(Cut::Cut(Box::new(written)))
}

/// One version as `release.show` lists it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    /// Its number.
    pub number: u32,
    /// Its release version.
    pub version: Option<String>,
    /// Its build.
    pub build: Option<u64>,
    /// Who wrote it.
    pub author: String,
}

/// What `release.show` gives (FS-REL-28).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Show {
    /// The composition.
    pub composition: String,
    /// The head's number, when there is a head.
    pub head: Option<u32>,
    /// The head's identity by target.
    pub identity: BTreeMap<String, Values>,
    /// Every version, in order.
    pub history: Vec<Listed>,
    /// Every problem of the chain.
    pub problems: Vec<Diagnostic>,
    /// The delivery form per target.
    pub delivery: Vec<delivery::Delivery>,
    /// The warnings at the engine's clock (FS-REL-44).
    pub warnings: Vec<Diagnostic>,
}

/// `release.show {app}` (FS-REL-28): a read; it changes nothing and runs no tool.
#[must_use]
pub fn show(ctx: &Release<'_>, app: &str, brief: Option<&sherpa_brief::Brief>) -> Show {
    let record = read(ctx, app);
    let config = ctx.config();
    let delivery: Vec<delivery::Delivery> = config
        .targets
        .iter()
        .map(|t| delivery::of(&config, brief, ctx.packs.get(t), app, t))
        .collect();
    let mut warnings = Vec::new();
    for d in &delivery {
        warnings.extend(super::target::warnings(ctx, app, &d.target, d.form));
    }
    Show {
        composition: app.to_owned(),
        head: record.head().map(|h| h.number),
        identity: record.head().map_or_default(|h| h.targets.clone()),
        history: record
            .versions
            .iter()
            .map(|v| Listed {
                number: v.number,
                version: v.release.version.map(|x| x.to_string()),
                build: v.release.build,
                author: v.act.author.clone(),
            })
            .collect(),
        problems: record.problems,
        delivery,
        warnings,
    }
}
