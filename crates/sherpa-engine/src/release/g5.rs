//! G5, the release gate (07 FS-GATE-47; 13 FS-REL-34…43): outside flows, on
//! `<composition>@<target>[:<env>]`, its layers `record`, `g4`, `floors`, `local`, `package`,
//! `online` and `approval` in that order; the release packet; the release approval, the one
//! approval outside flows. G5 never writes the release record, never uploads, and writes only
//! machine files and its packet.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sherpa_base::{Diagnostic, Hash, Hashed, RecordId, RecordKind, RuleId, hash_of};
use sherpa_brief::Brief;
use sherpa_model::Gate;
use sherpa_pack::model::{Fact, SettingScope};
use sherpa_pack::recipe::{self, Call, CheckResult, Ended, Environment, Inputs, RoleResult, Roots};
use sherpa_pack::settings::{self, SecretRef};
use sherpa_sign::{Act, ActKind, Mode};

use super::delivery::{self, Form};
use super::record::{self, ReleaseRecord};
use super::target::{self, Checked};
use super::{Release, ReleaseError};
use crate::gate::finding::{Evidence, Finding, FindingKey, Raised, Severity};
use crate::gate::result::{GateResult, LayerKind, LayerResult, Provenance, Status};

/// G5's layers, in order (FS-REL-34).
pub const LAYERS: [(&str, LayerKind); 7] = [
    ("record", LayerKind::Program),
    ("g4", LayerKind::Program),
    ("floors", LayerKind::Program),
    ("local", LayerKind::Tool),
    ("package", LayerKind::Tool),
    ("online", LayerKind::Tool),
    ("approval", LayerKind::Act),
];

/// No release record: the record layer waits.
pub const UNLINKED: RuleId = RuleId::new("release/unlinked");
/// An identity override is in effect.
pub const OVERRIDE: RuleId = RuleId::new("release/override");
/// The published surface is not the library's current one.
pub const SURFACE: RuleId = RuleId::new("release/surface");
/// G4 is not complete for the code on the target.
pub const G4: RuleId = RuleId::new("g5/g4");
/// The package recipe failed or emitted no artifact.
pub const PACKAGE: RuleId = RuleId::new("g5/package");
/// Online checks required and none declared.
pub const ONLINE: RuleId = RuleId::new("g5/online");
/// The approval waits for a person's act.
pub const APPROVAL: RuleId = RuleId::new("g5/approval");
/// A packet that is not the one now staged (exit 5).
pub const STALE: RuleId = RuleId::new("packet/stale");
/// The approvals folder.
pub const APPROVALS: &str = ".sherpa/approvals";

/// What G5 runs on.
#[derive(Clone, Copy, Debug)]
pub struct Args<'a> {
    /// The composition.
    pub app: &'a str,
    /// The target.
    pub target: &'a str,
    /// The environment (`release` unless named).
    pub env: Environment,
    /// `--online`.
    pub online: bool,
    /// The app's brief, for its open questions and the delivery form.
    pub brief: Option<&'a Brief>,
}

impl Args<'_> {
    /// The subject, `<composition>@<target>:<env>`.
    #[must_use]
    pub fn subject(&self) -> String {
        format!("{}@{}:{}", self.app, self.target, self.env.name())
    }
}

/// The head of the release record as the packet names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadRef {
    /// Its number.
    pub number: u32,
    /// The hash of its bytes.
    pub hash: Hash,
    /// Who wrote it.
    pub author: String,
}

/// The artifact a package recipe made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactRef {
    /// Its path, relative to the project.
    pub path: String,
    /// The hash of its bytes.
    pub hash: Hash,
}

/// The release packet (FS-REL-41).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleasePacket {
    /// The delivery form.
    pub form: Form,
    /// The composition.
    pub composition: String,
    /// The target.
    pub target: String,
    /// The environment.
    pub environment: String,
    /// The release record's head.
    pub head: HeadRef,
    /// The release version.
    pub version: Option<String>,
    /// The build.
    pub build: Option<u64>,
    /// The identity resolved for the environment.
    pub identity: BTreeMap<String, String>,
    /// What the app asks for and its data uses, as the built product declares them.
    pub declared: Vec<Fact>,
    /// The checks' fingerprints.
    pub fingerprints: BTreeMap<String, String>,
    /// The earliest expiry of the checks.
    pub earliest_expiry: Option<String>,
    /// The artifact.
    pub artifact: ArtifactRef,
    /// For a library, its surface size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<usize>,
    /// The signing mode the record was written under (Q-REL-1).
    pub signing: Mode,
    /// Whether the online layer ran.
    pub online: bool,
    /// The warnings of earlier layers.
    pub warnings: Vec<String>,
}

impl Hashed for ReleasePacket {
    const PURPOSE: &'static str = "packet/1";
}

impl ReleasePacket {
    /// The packet's text, rendered from the object alone (FS-GATE-48): words first, identifiers in
    /// the References block (FS-GATE-49).
    #[must_use]
    pub fn text(&self) -> String {
        let what = match self.form {
            Form::App => "an app for a store",
            Form::Library => "a library for a registry",
        };
        let mut t = format!(
            "A release is ready for a person's approval: {what}, built in the {} environment. \
             The approval holds for this packet only: a new head of the release record, another \
             environment, a changed check or another package needs a new approval.\n",
            self.environment
        );
        if !self.warnings.is_empty() {
            t.push_str("Some checks warn; see the references.\n");
        }
        t.push_str("\nReferences\n");
        let _ = writeln!(t, "- composition: {}", self.composition);
        let _ = writeln!(t, "- target: {}", self.target);
        let _ = writeln!(
            t,
            "- head: {} ({}), by {}",
            self.head.number, self.head.hash, self.head.author
        );
        let _ = writeln!(
            t,
            "- release: {} build {}",
            self.version.as_deref().unwrap_or("none"),
            self.build
                .map_or_else(|| "none".to_owned(), |b| b.to_string())
        );
        for (k, v) in &self.identity {
            let _ = writeln!(t, "- identity {k}: {v}");
        }
        for f in &self.declared {
            let _ = writeln!(t, "- declares {}: {}", f.kind, f.value);
        }
        for (k, v) in &self.fingerprints {
            let _ = writeln!(t, "- check {k}: {v}");
        }
        if let Some(e) = &self.earliest_expiry {
            let _ = writeln!(t, "- earliest expiry: {e}");
        }
        let _ = writeln!(
            t,
            "- artifact: {} ({})",
            self.artifact.path, self.artifact.hash
        );
        if let Some(n) = self.surface {
            let _ = writeln!(t, "- surface: {n} names");
        }
        let _ = writeln!(
            t,
            "- signing: {}",
            if self.signing == Mode::Ssh {
                "ssh"
            } else {
                "none"
            }
        );
        let _ = writeln!(
            t,
            "- online checks: {}",
            if self.online { "ran" } else { "skipped" }
        );
        for w in &self.warnings {
            let _ = writeln!(t, "- warning: {w}");
        }
        t
    }
}

/// The folder of `app`'s release packets.
#[must_use]
pub fn packets_dir(app: &str) -> String {
    format!("{}/{app}/packets", record::DIR)
}

/// What a G5 run gave.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The result.
    pub result: GateResult,
    /// The packet staged, when every earlier layer passed and no brief question is open.
    pub packet: Option<(Hash, ReleasePacket)>,
    /// The warnings of the layers.
    pub warnings: Vec<Diagnostic>,
    /// The recipes run.
    pub recipes_run: Vec<String>,
}

/// One approval record, `.sherpa/approvals/RL-<uuid>.yaml` (FS-REL-42).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    /// Its record ID.
    pub id: RecordId,
    /// The gate.
    pub gate: Gate,
    /// The composition.
    pub composition: String,
    /// The target.
    pub target: String,
    /// The environment.
    pub environment: String,
    /// The packet's hash.
    pub packet: Hash,
    /// The release record head's hash.
    pub head: Hash,
    /// The checks' fingerprints.
    pub fingerprints: BTreeMap<String, String>,
    /// The artifact's hash.
    pub artifact: Hash,
    /// The act.
    pub act: Act,
}

fn finding(rule: &str, parts: &[&str], about: &str, blocking: bool) -> Finding {
    Finding {
        key: FindingKey::program(rule, parts),
        role: None,
        elements: parts.iter().map(|p| (*p).to_owned()).collect(),
        evidence: Evidence {
            program: Some(rule.to_owned()),
            ..Evidence::default()
        },
        verified: true,
        severity: if blocking {
            Severity::Blocking
        } else {
            Severity::Question
        },
        raised: Raised { k: 1, n: 1 },
        merged: 0,
        about: vec![about.to_owned()],
        options: Vec::new(),
        proposed: None,
        id: None,
        state: None,
        element_hash: None,
    }
}

fn from_diag(d: &Diagnostic, part: &str, about: &str, blocking: bool) -> Finding {
    let mut f = finding(d.rule.as_str(), &[part], about, blocking);
    f.evidence.why = d
        .params
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    f
}

#[derive(Default)]
struct State {
    record: ReleaseRecord,
    form: Option<Form>,
    identity: BTreeMap<String, String>,
    warnings: Vec<Diagnostic>,
    checks: Vec<Checked>,
    fingerprints: BTreeMap<String, String>,
    artifact: Option<ArtifactRef>,
    declared: Vec<Fact>,
    surface: Option<usize>,
    online_ran: bool,
    runs: Vec<String>,
    flaky: u32,
}

/// Runs a recipe once more when it fails (07 FS-GATE-23); a recipe that cannot start or has no
/// recorded answer is not re-run.
fn run_recipe(ctx: &Release<'_>, call: &Call<'_>, id: &str, state: &mut State) -> recipe::Outcome {
    state.runs.push(id.to_owned());
    let first = recipe::run(call, id, ctx.tools, ctx.cancel);
    let retry = matches!(&first.ended, Ended::Failed(d) if d.rule.as_str() == "recipe/exit");
    if !retry {
        return first;
    }
    state.runs.push(id.to_owned());
    let second = recipe::run(call, id, ctx.tools, ctx.cancel);
    if second.ended == Ended::Done {
        state.flaky += 1;
    }
    second
}

/// Runs G5 on `args` (FS-REL-34…41, FS-GATE-47). The brief's questions due at G5 are asked
/// first (FS-GATE-02); no packet is staged while one is open.
///
/// # Errors
///
/// [`ReleaseError`] when a file cannot be read or written; every check's problem is a finding.
#[expect(
    clippy::too_many_lines,
    reason = "the seven layers in order, each short, sharing the state the packet is made of"
)]
pub fn run(ctx: &Release<'_>, args: Args<'_>) -> Result<Outcome, ReleaseError> {
    let subject = args.subject();
    let config = ctx.config();
    config.target(args.target).map_err(ReleaseError::Usage)?;
    let pack = ctx.pack(args.target)?;
    let overdue: Vec<Finding> = args
        .brief
        .map_or_default(|b| crate::gate::g1::overdue(ctx.root, b, sherpa_brief::model::Gate::G5));
    let mut state = State::default();
    let mut layers: Vec<LayerResult> = Vec::new();
    let mut stopped = false;
    let roots = Roots::of(ctx.root, args.target);
    let now = ctx.clock.now();
    for (name, kind) in LAYERS {
        if stopped {
            layers.push(LayerResult {
                name: name.to_owned(),
                kind,
                status: Status::NotRun,
                provenance: None,
                findings: Vec::new(),
            });
            continue;
        }
        let mut provenance = Provenance::Deterministic;
        let findings: Vec<Finding> = match name {
            "record" => {
                state.record = record::read(ctx, args.app);
                let d = delivery::of(&config, args.brief, Some(pack), args.app, args.target);
                state.form = d.form;
                let mut out: Vec<Finding> = Vec::new();
                if let Some(p) = &d.problem {
                    let waits = p.rule == delivery::UNSETTLED;
                    out.push(from_diag(p, args.target, args.app, !waits));
                }
                if state.record.is_empty() {
                    out.push(finding(UNLINKED.as_str(), &[args.app], args.app, false));
                } else {
                    for p in &state.record.problems {
                        out.push(from_diag(p, args.app, args.app, true));
                    }
                }
                if state.record.head().is_some() {
                    let form_name = state.form.map(Form::name);
                    let places = super::settings::places(ctx, args.target, Some(args.app));
                    for (field, setting) in settings::declared(pack, form_name) {
                        if setting.scope != SettingScope::Identity {
                            continue;
                        }
                        let r = settings::resolve(args.target, &field, setting, args.env, &places);
                        if r.overridden {
                            out.push(finding(OVERRIDE.as_str(), &[&field], args.app, true));
                        }
                        match r.text() {
                            Some(v) => {
                                state.identity.insert(field.clone(), v);
                            }
                            None => {
                                out.push(finding(
                                    record::FIELD.as_str(),
                                    &[&field],
                                    args.app,
                                    true,
                                ));
                            }
                        }
                    }
                    if state.form == Some(Form::Library) {
                        let now_names = delivery::surface(ctx, args.app, args.target)?;
                        state.surface = Some(now_names.len());
                        let published = state
                            .record
                            .head()
                            .and_then(|h| h.release.surface.as_ref())
                            .and_then(|s| s.names.get(args.target).cloned());
                        if published.as_ref() != Some(&now_names) {
                            out.push(finding(SURFACE.as_str(), &[args.target], args.app, true));
                        }
                    }
                }
                out
            }
            "g4" => {
                if crate::gate::g4::complete(ctx.root, ctx.packs, args.app)? {
                    Vec::new()
                } else {
                    vec![finding(G4.as_str(), &[args.app], args.app, true)]
                }
            }
            "floors" => {
                let Some(form) = state.form else {
                    continue_not_run(&mut layers, name, kind);
                    continue;
                };
                let (errors, warnings) = target::floors(pack, form, now);
                state.warnings.extend(warnings);
                errors
                    .iter()
                    .map(|d| from_diag(d, args.target, args.app, true))
                    .collect()
            }
            "local" => {
                let Some(form) = state.form else {
                    continue_not_run(&mut layers, name, kind);
                    continue;
                };
                let block = target::block(pack, form);
                let mut out = Vec::new();
                for check in block.map_or_default(|b| b.checks.clone()) {
                    let mut needed = target::recipe_settings(pack, &check);
                    needed.retain(|n| !state.identity.contains_key(n));
                    let (mut values, refs) = match super::settings::recipe_values(
                        ctx,
                        args.target,
                        Some(args.app),
                        args.env,
                        &needed,
                    ) {
                        Ok(v) => v,
                        Err(ReleaseError::Waits(ds)) => {
                            out.extend(ds.iter().map(|d| from_diag(d, &check, args.app, false)));
                            continue;
                        }
                        Err(e) => return Err(e),
                    };
                    values.extend(state.identity.clone());
                    let mut secrets = BTreeMap::new();
                    let mut stop = false;
                    for field in target::recipe_secrets(pack, &check) {
                        let Some(reference) = refs.get(&field) else {
                            out.push(finding(
                                settings::MISSING.as_str(),
                                &[&field],
                                args.app,
                                false,
                            ));
                            stop = true;
                            continue;
                        };
                        let resolved = reference.parse::<SecretRef>().and_then(|r| {
                            settings::resolve_secret(&field, &r, ctx.env, ctx.tools, ctx.cancel)
                        });
                        match resolved {
                            Ok(v) => {
                                secrets.insert(field, v);
                            }
                            Err(d) => {
                                let waits = d.rule == settings::SECRET_UNRESOLVED;
                                out.push(from_diag(&d, &field, args.app, !waits));
                                stop = true;
                            }
                        }
                    }
                    if stop {
                        continue;
                    }
                    let call = Call {
                        pack,
                        roots: &roots,
                        environment: args.env,
                        project: serde_json::json!({}),
                        settings: values,
                        secrets,
                        inputs: Inputs::default(),
                    };
                    let o = run_recipe(ctx, &call, &check, &mut state);
                    let result = match (&o.ended, o.result) {
                        (Ended::Done, RoleResult::Check(r)) => r,
                        _ => CheckResult::default(),
                    };
                    let equals = block.and_then(|b| b.equals.get(&check));
                    let equal = equals
                        .is_none_or(|field| state.identity.get(field) == result.value.as_ref());
                    let fresh = result
                        .expires
                        .as_deref()
                        .is_none_or(|e| !target::expired(e, now));
                    let ok = result.ok == Some(true) && equal && fresh;
                    if !ok {
                        out.push(finding(
                            &format!("local/{check}"),
                            &[args.target],
                            args.app,
                            true,
                        ));
                    }
                    if let Some(f) = &result.fingerprint {
                        state.fingerprints.insert(check.clone(), f.clone());
                    }
                    state.checks.push(Checked {
                        check: check.clone(),
                        ok,
                        fingerprint: result.fingerprint.clone(),
                        expires: result.expires.clone(),
                    });
                }
                let text = serde_json::to_string(&state.checks)?;
                sherpa_store::write_atomic(
                    &ctx.root.join(target::checks_path(args.app, args.target)),
                    text.as_bytes(),
                )?;
                state
                    .warnings
                    .extend(target::warnings(ctx, args.app, args.target, None));
                provenance = Provenance::Tool { flaky: state.flaky };
                out
            }
            "package" => {
                let Some(form) = state.form else {
                    continue_not_run(&mut layers, name, kind);
                    continue;
                };
                provenance = Provenance::Tool { flaky: state.flaky };
                package(ctx, args, pack, form, &roots, &mut state)?
            }
            "online" => {
                let asked = args.online || config.online_required;
                state.online_ran = asked;
                // No pack declares online checks yet (decision 0147).
                if asked && config.online_required {
                    vec![finding(ONLINE.as_str(), &[args.target], args.app, true)]
                } else {
                    if asked {
                        state.warnings.push(
                            Diagnostic::warning(ONLINE).with("reason", "no online check declared"),
                        );
                    }
                    Vec::new()
                }
            }
            _ => {
                if overdue.iter().any(Finding::is_open_question) {
                    vec![finding(APPROVAL.as_str(), &[args.app], args.app, false)]
                } else {
                    approval_layer(ctx, args, &subject, &state)?
                }
            }
        };
        let status = LayerResult::status_of(&findings);
        if status == Status::Fail || (name == "record" && status == Status::Waits) {
            stopped = true;
        }
        layers.push(LayerResult {
            name: name.to_owned(),
            kind,
            status,
            provenance: Some(provenance),
            findings,
        });
    }
    let status = GateResult::status_of(&layers, &overdue);
    let head_hash = state
        .record
        .head_hash()
        .unwrap_or_else(|| Hash::of_bytes(b""));
    let packet = staged_packet(ctx, args, &layers, &overdue, &state)?;
    let subject_hash = packet.as_ref().map_or(head_hash, |(h, _)| *h);
    Ok(Outcome {
        result: GateResult {
            gate: Gate::G5,
            mode: None,
            subject,
            subject_hash,
            status,
            overdue,
            layers,
        },
        packet,
        warnings: state.warnings,
        recipes_run: state.runs,
    })
}

fn continue_not_run(layers: &mut Vec<LayerResult>, name: &str, kind: LayerKind) {
    layers.push(LayerResult {
        name: name.to_owned(),
        kind,
        status: Status::NotRun,
        provenance: None,
        findings: Vec::new(),
    });
}

#[derive(Serialize, Deserialize)]
struct CachedArtifact {
    key: Hash,
    artifact: ArtifactRef,
}

#[derive(Serialize)]
struct PackageKey<'a> {
    head: Option<Hash>,
    env: &'a str,
    fingerprints: &'a BTreeMap<String, String>,
    codes: &'a BTreeMap<String, Hash>,
}

impl Hashed for PackageKey<'_> {
    const PURPOSE: &'static str = "g5-package/1";
}

fn package(
    ctx: &Release<'_>,
    args: Args<'_>,
    pack: &sherpa_pack::load::Pack,
    form: Form,
    roots: &Roots,
    state: &mut State,
) -> Result<Vec<Finding>, ReleaseError> {
    let suffix = format!("@{}", args.target);
    let codes: BTreeMap<String, Hash> = crate::gate::g4::codes(ctx.root, ctx.packs, args.app)?
        .into_iter()
        .filter(|(k, _)| k.ends_with(&suffix))
        .collect();
    let key = hash_of(&PackageKey {
        head: state.record.head_hash(),
        env: args.env.name(),
        fingerprints: &state.fingerprints,
        codes: &codes,
    })?;
    let cache = ctx.root.join(format!(
        ".sherpa/cache/release/{}-{}-{}-artifact.json",
        args.app,
        args.target,
        args.env.name()
    ));
    let cached: Option<CachedArtifact> = std::fs::read_to_string(&cache)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    if let Some(c) = cached
        && c.key == key
        && std::fs::read(ctx.root.join(&c.artifact.path))
            .is_ok_and(|b| Hash::of_bytes(&b) == c.artifact.hash)
    {
        state.artifact = Some(c.artifact);
        state.declared = read_declared(ctx, args, pack, form, roots, state, false);
        return Ok(Vec::new());
    }
    let role = match form {
        Form::App => "app.package",
        Form::Library => "library.package",
    };
    let fail = |why: &str| {
        let mut f = finding(PACKAGE.as_str(), &[args.target], args.app, true);
        why.clone_into(&mut f.evidence.why);
        vec![f]
    };
    let Some(id) = recipe::for_role(pack, role, Some(form.name())) else {
        return Ok(fail("no package recipe"));
    };
    let needed = target::recipe_settings(pack, id);
    let (mut values, _) =
        match super::settings::recipe_values(ctx, args.target, Some(args.app), args.env, &needed) {
            Ok(v) => v,
            Err(ReleaseError::Waits(ds)) => {
                return Ok(ds
                    .iter()
                    .map(|d| from_diag(d, id, args.app, false))
                    .collect());
            }
            Err(e) => return Err(e),
        };
    values.extend(state.identity.clone());
    let call = Call {
        pack,
        roots,
        environment: args.env,
        project: serde_json::json!({}),
        settings: values,
        secrets: BTreeMap::new(),
        inputs: Inputs::default(),
    };
    let o = run_recipe(ctx, &call, id, state);
    let (
        Ended::Done,
        RoleResult::Package {
            artifact: Some(artifact),
        },
    ) = (&o.ended, o.result)
    else {
        return Ok(fail("the package recipe failed or emitted no artifact"));
    };
    let Some(a) = artifact_ref(ctx.root, roots, &artifact.path) else {
        return Ok(fail("the artifact is not there"));
    };
    let text = serde_json::to_string(&CachedArtifact {
        key,
        artifact: a.clone(),
    })?;
    sherpa_store::write_atomic(&cache, text.as_bytes())?;
    state.artifact = Some(a);
    state.declared = read_declared(ctx, args, pack, form, roots, state, true);
    Ok(Vec::new())
}

/// The artifact at `path` as the packet names it: relative to the project when inside it, with the
/// hash of its bytes; `None` when it is not there. A recorded path names the work folder and the
/// root by their placeholders (10 FS-PACK-30).
fn artifact_ref(root: &std::path::Path, roots: &Roots, path: &str) -> Option<ArtifactRef> {
    let named = path
        .replace(sherpa_tools::Places::WORK, &roots.work.to_string_lossy())
        .replace(sherpa_tools::Places::ROOT, &roots.root.to_string_lossy());
    let full = if std::path::Path::new(&named).is_absolute() {
        std::path::PathBuf::from(&named)
    } else {
        root.join(&named)
    };
    let bytes = std::fs::read(&full).ok()?;
    let rel = full
        .strip_prefix(root)
        .map_or_else(|_| path.to_owned(), |p| p.to_string_lossy().into_owned());
    Some(ArtifactRef {
        path: rel,
        hash: Hash::of_bytes(&bytes),
    })
}

/// What the built product declares (FS-PACK-39), from the form's `declared` recipe; kept in a
/// machine file so a reused artifact reads them with no tool.
fn read_declared(
    ctx: &Release<'_>,
    args: Args<'_>,
    pack: &sherpa_pack::load::Pack,
    form: Form,
    roots: &Roots,
    state: &mut State,
    fresh: bool,
) -> Vec<Fact> {
    let cache = ctx.root.join(format!(
        ".sherpa/cache/release/{}-{}-declared.json",
        args.app, args.target
    ));
    if !fresh
        && let Some(f) = std::fs::read_to_string(&cache)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
    {
        return f;
    }
    let role = match form {
        Form::App => "app.declared",
        Form::Library => "library.declared",
    };
    let Some(id) = recipe::for_role(pack, role, Some(form.name())) else {
        return Vec::new();
    };
    let call = Call {
        pack,
        roots,
        environment: args.env,
        project: serde_json::json!({}),
        settings: state.identity.clone(),
        secrets: BTreeMap::new(),
        inputs: Inputs::default(),
    };
    state.runs.push(id.to_owned());
    let o = recipe::run(&call, id, ctx.tools, ctx.cancel);
    let facts: Vec<Fact> = match o.result {
        RoleResult::Facts { facts } => facts.into_iter().collect(),
        _ => Vec::new(),
    };
    if let Ok(text) = serde_json::to_string(&facts) {
        let _ = sherpa_store::write_atomic(&cache, text.as_bytes());
    }
    facts
}

fn packet_of(args: Args<'_>, state: &State, ctx: &Release<'_>) -> Option<ReleasePacket> {
    let head = state.record.head()?;
    let artifact = state.artifact.clone()?;
    Some(ReleasePacket {
        form: state.form?,
        composition: args.app.to_owned(),
        target: args.target.to_owned(),
        environment: args.env.name().to_owned(),
        head: HeadRef {
            number: head.number,
            hash: state.record.head_hash()?,
            author: head.act.author.clone(),
        },
        version: head.release.version.map(|v| v.to_string()),
        build: head.release.build,
        identity: state.identity.clone(),
        declared: state.declared.clone(),
        fingerprints: state.fingerprints.clone(),
        earliest_expiry: state.checks.iter().filter_map(|c| c.expires.clone()).min(),
        artifact,
        surface: state.surface,
        signing: ctx.config().signing,
        online: state.online_ran,
        warnings: state
            .warnings
            .iter()
            .map(|w| {
                let mut s = w.rule.to_string();
                for (k, v) in &w.params {
                    let _ = write!(s, " {k}={v}");
                }
                s
            })
            .collect(),
    })
}

/// The packet, staged when every layer before `approval` passed and no brief question is open
/// (FS-REL-41, FS-REL-35).
fn staged_packet(
    ctx: &Release<'_>,
    args: Args<'_>,
    layers: &[LayerResult],
    overdue: &[Finding],
    state: &State,
) -> Result<Option<(Hash, ReleasePacket)>, ReleaseError> {
    let earlier_pass = layers
        .iter()
        .filter(|l| l.name != "approval")
        .all(|l| l.status == Status::Pass);
    if !earlier_pass || overdue.iter().any(Finding::is_open_question) {
        return Ok(None);
    }
    let Some(packet) = packet_of(args, state, ctx) else {
        return Ok(None);
    };
    let hash = hash_of(&packet)?;
    let dir = ctx.root.join(packets_dir(args.app));
    let text = packet.text();
    let problems = crate::gate::LanguageRule::new().check_text(crate::gate::language::body(&text));
    if !problems.is_empty() {
        return Err(ReleaseError::Gate(crate::gate::GateError::Language(
            problems,
        )));
    }
    let json = sherpa_base::to_canonical_file(&packet)?;
    sherpa_store::write_atomic(
        &dir.join(format!("{}.json", hash.short(64))),
        json.as_bytes(),
    )?;
    sherpa_store::write_atomic(&dir.join(format!("{}.md", hash.short(64))), text.as_bytes())?;
    Ok(Some((hash, packet)))
}

fn approval_layer(
    ctx: &Release<'_>,
    args: Args<'_>,
    subject: &str,
    state: &State,
) -> Result<Vec<Finding>, ReleaseError> {
    let Some(packet) = packet_of(args, state, ctx) else {
        return Ok(vec![finding(
            APPROVAL.as_str(),
            &[args.app],
            args.app,
            false,
        )]);
    };
    let hash = hash_of(&packet)?;
    let given = approvals(ctx).into_iter().any(|a| {
        a.packet == hash && a.gate == Gate::G5 && super::acts::counts(ctx, &a.act).is_ok()
    });
    let _ = subject;
    Ok(if given {
        Vec::new()
    } else {
        vec![finding(APPROVAL.as_str(), &[args.app], args.app, false)]
    })
}

/// Every approval record that reads.
#[must_use]
pub fn approvals(ctx: &Release<'_>) -> Vec<Approval> {
    let Ok(dir) = std::fs::read_dir(ctx.root.join(APPROVALS)) else {
        return Vec::new();
    };
    let mut out: Vec<Approval> = dir
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            let yaml = std::path::Path::new(&name)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("yaml"));
            if !name.starts_with("RL-") || !yaml {
                return None;
            }
            let rel = format!("{APPROVALS}/{name}");
            sherpa_sign::read_yaml::<Approval>(&e.path(), &rel, &RuleId::new("record/unreadable"))
                .ok()
                .flatten()
                .map(|(a, _)| a)
        })
        .collect();
    out.sort_by_key(|a| a.id.to_string());
    out
}

/// `gate.approve {gate: G5, artifact, packet}` (FS-REL-42): the release approval of the staged
/// packet `packet` of `args`'s subject, an act of the person (signed with `ssh`).
///
/// # Errors
///
/// `packet/stale` (exit 5) when `packet` is not staged or its head or artifact moved; the act's
/// refusals.
pub fn approve(ctx: &Release<'_>, args: Args<'_>, packet: &Hash) -> Result<RecordId, ReleaseError> {
    let stale =
        || ReleaseError::refused(Diagnostic::error(STALE).with("packet", packet.to_string()));
    let path = ctx
        .root
        .join(packets_dir(args.app))
        .join(format!("{}.json", packet.short(64)));
    let staged: ReleasePacket = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(stale)?;
    if hash_of(&staged)? != *packet
        || staged.target != args.target
        || staged.environment != args.env.name()
    {
        return Err(stale());
    }
    let record = record::read(ctx, args.app);
    if record.head_hash() != Some(staged.head.hash) {
        return Err(stale());
    }
    let on_disk = std::fs::read(ctx.root.join(&staged.artifact.path)).map(|b| Hash::of_bytes(&b));
    if on_disk.ok() != Some(staged.artifact.hash) {
        return Err(stale());
    }
    let act = super::acts::give(ctx, ActKind::ReleaseApproval, &args.subject(), *packet)?;
    let id = RecordId::draw(RecordKind::Release, ctx.ids);
    let approval = Approval {
        id,
        gate: Gate::G5,
        composition: args.app.to_owned(),
        target: args.target.to_owned(),
        environment: args.env.name().to_owned(),
        packet: *packet,
        head: staged.head.hash,
        fingerprints: staged.fingerprints,
        artifact: staged.artifact.hash,
        act,
    };
    let text = sherpa_sign::yaml_text(&approval)?;
    sherpa_store::write_atomic(
        &ctx.root.join(format!("{APPROVALS}/{id}.yaml")),
        text.as_bytes(),
    )?;
    Ok(id)
}

/// `gate approve {gate, artifact, packet}` (FS-GATE-06, FS-REL-42): refused with `gate/flow-only`
/// on any gate but G5, before anything is read or written.
///
/// # Errors
///
/// `gate/flow-only` (exit 5); as [`approve`].
pub fn gate_approve(
    ctx: &Release<'_>,
    gate: Gate,
    args: Args<'_>,
    packet: &Hash,
) -> Result<RecordId, ReleaseError> {
    crate::gate::approvable(gate)?;
    approve(ctx, args, packet)
}

/// `target.check {target, app, env}` (FS-REL-43): the `record`, `floors` and `local` layers of G5
/// and the resolution of every setting; writes only machine files. Exit 0 when every layer
/// passes, 3 when a value or a question waits, 1 when a check fails.
///
/// # Errors
///
/// As [`run`].
pub fn check_target(ctx: &Release<'_>, args: Args<'_>) -> Result<(u8, Vec<Finding>), ReleaseError> {
    let out = run(ctx, args)?;
    let mut findings: Vec<Finding> = out.result.overdue.clone();
    let mut status = Status::Pass;
    for l in &out.result.layers {
        if !matches!(l.name.as_str(), "record" | "floors" | "local") {
            continue;
        }
        findings.extend(l.findings.iter().cloned());
        status = match (status, l.status) {
            (Status::Fail, _) | (_, Status::Fail) => Status::Fail,
            (Status::Waits, _) | (_, Status::Waits) => Status::Waits,
            _ => Status::Pass,
        };
    }
    if status == Status::Pass && out.result.overdue.iter().any(Finding::is_open_question) {
        status = Status::Waits;
    }
    Ok((status.exit(), findings))
}
