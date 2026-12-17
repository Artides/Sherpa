//! Delivery forms (13 FS-REL-29…33): which form each composition takes on each target, the library
//! surface, and the least version of a library.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_brief::Brief;
use sherpa_brief::model::DeliveryForm;
use sherpa_ir::project::Snapshot;
use sherpa_ir::version::{Level, Version as SemVer};
use sherpa_pack::load::Pack;
use sherpa_pack::model::Surface as SurfaceDecl;

use super::config::ProjectConfig;
use super::record::{ReleaseRecord, Surface};
use super::{Release, ReleaseError};

/// Neither the configuration nor the brief settles the form (exit 3).
pub const UNSETTLED: RuleId = RuleId::new("delivery/unsettled");
/// The configuration and the brief name different forms (exit 5).
pub const MISMATCH: RuleId = RuleId::new("delivery/mismatch");
/// The target's pack does not offer the form (exit 5).
pub const UNSUPPORTED: RuleId = RuleId::new("delivery/unsupported");

/// A delivery form.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    /// An app.
    App,
    /// A library.
    Library,
}

impl Form {
    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Library => "library",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "app" => Some(Self::App),
            "library" => Some(Self::Library),
            _ => None,
        }
    }
}

/// The delivery of a composition on a target (`delivery.show`, FS-REL-30).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    /// The target.
    pub target: String,
    /// The form, when settled and without problem.
    pub form: Option<Form>,
    /// Where it comes from: `config`, or the brief entry.
    pub source: Option<String>,
    /// The forms the pack offers.
    pub offered: Vec<Form>,
    /// What the brief says.
    pub brief: Option<Form>,
    /// What the configuration says.
    pub config: Option<Form>,
    /// The problem, when there is one.
    pub problem: Option<Diagnostic>,
}

/// The delivery of `composition` on `target` (FS-REL-29, FS-REL-30): `delivery.<target>` in the
/// configuration, else the brief's architecture entry of topic `delivery`; never a default.
#[must_use]
pub fn of(
    config: &ProjectConfig,
    brief: Option<&Brief>,
    pack: Option<&Pack>,
    composition: &str,
    target: &str,
) -> Delivery {
    let from_config = config.delivery.get(target).and_then(|f| Form::parse(f));
    let from_brief = brief.and_then(|b| {
        b.architecture
            .iter()
            .filter(|e| {
                serde_json::to_value(e.topic)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .as_deref()
                    == Some("delivery")
            })
            .find_map(|e| {
                e.forms.get(target).map(|f| {
                    let form = match f {
                        DeliveryForm::App => Form::App,
                        DeliveryForm::Library => Form::Library,
                    };
                    (form, e.id.to_string())
                })
            })
    });
    let offered: Vec<Form> = pack.map_or_else(Vec::new, |p| {
        let mut v = Vec::new();
        if p.manifest.deliver.app.is_some() {
            v.push(Form::App);
        }
        if p.manifest.deliver.library.is_some() {
            v.push(Form::Library);
        }
        v
    });
    let (form, source) = match (from_config, &from_brief) {
        (Some(c), _) => (Some(c), Some("config".to_owned())),
        (None, Some((b, id))) => (Some(*b), Some(id.clone())),
        (None, None) => (None, None),
    };
    let base = |rule: RuleId| {
        Diagnostic::error(rule)
            .with("composition", composition)
            .with("target", target)
    };
    let problem = match (from_config, from_brief.as_ref().map(|(f, _)| *f), form) {
        (_, _, None) => {
            Some(base(UNSETTLED).with("settle", "the brief's architecture entry of topic delivery"))
        }
        (Some(c), Some(b), _) if c != b => Some(base(MISMATCH)),
        (_, _, Some(f)) if !offered.contains(&f) => Some(base(UNSUPPORTED).with("form", f.name())),
        _ => None,
    };
    Delivery {
        target: target.to_owned(),
        form: if problem.is_none() { form } else { None },
        source,
        offered,
        brief: from_brief.map(|(f, _)| f),
        config: from_config,
        problem,
    }
}

/// `delivery.show {app}` (FS-REL-30): per target of the project. A read.
#[must_use]
pub fn show(ctx: &Release<'_>, app: &str, brief: Option<&Brief>) -> Vec<Delivery> {
    let config = ctx.config();
    config
        .targets
        .iter()
        .map(|t| of(&config, brief, ctx.packs.get(t), app, t))
        .collect()
}

/// The closure of `composition` in the frozen view: it and every file it requires, at the
/// versions the view holds.
fn closure(snapshot: &Snapshot, composition: &str) -> BTreeMap<String, SemVer> {
    let view = crate::generate::view::frozen_view(snapshot);
    let mut out = BTreeMap::new();
    let mut todo = vec![composition.to_owned()];
    while let Some(id) = todo.pop() {
        if out.contains_key(&id) {
            continue;
        }
        let Some(e) = view.snapshot.working.get(&id) else {
            continue;
        };
        out.insert(id.clone(), e.ir.header().version);
        todo.extend(e.ir.header().requires.iter().map(|r| r.ir.clone()));
    }
    out
}

/// The library surface of `app` on `target` (FS-REL-32): the names the library block's surface
/// templates render for each element of the composition's closure, by kind, sorted by Unicode
/// scalar value. A file-level kind (`port`, `feature`, `domain`, `composition`) renders with
/// `element.id` the file's ID without its namespace; an element kind (`type`, `operation`,
/// `useCase`, `screen`, …) with the element's ID. Entries with a `when` condition are not
/// rendered yet. A read.
///
/// # Errors
///
/// `pack/template` naming the entry when a template does not render.
pub fn surface(ctx: &Release<'_>, app: &str, target: &str) -> Result<Vec<String>, ReleaseError> {
    let pack = ctx.pack(target)?;
    let Some(block) = &pack.manifest.deliver.library else {
        return Ok(Vec::new());
    };
    let snapshot = Snapshot::read(ctx.root)
        .map_err(|e| ReleaseError::Io(std::io::Error::other(e.to_string())))?;
    let view = crate::generate::view::frozen_view(&snapshot);
    let mut names: BTreeSet<String> = BTreeSet::new();
    let render = |kind: &str,
                  scope: &serde_json::Value,
                  names: &mut BTreeSet<String>|
     -> Result<(), ReleaseError> {
        for (i, entry) in block.surface.get(kind).into_iter().flatten().enumerate() {
            let SurfaceDecl::Name(source) = entry else {
                continue;
            };
            let name = format!("surface/{kind}/{i}");
            let out = pack
                .templates
                .render_inline(&name, source, scope)
                .map_err(|e| {
                    ReleaseError::refused(
                        Diagnostic::error(RuleId::new("pack/template"))
                            .with("entry", name.clone())
                            .with("detail", e.detail),
                    )
                })?;
            names.insert(out.trim().to_owned());
        }
        Ok(())
    };
    for id in closure(&snapshot, app).keys() {
        let Some(e) = view.snapshot.working.get(id) else {
            continue;
        };
        let short = id.split_once('.').map_or(id.as_str(), |(_, s)| s);
        let file = json!({"id": id});
        render(
            e.ir.kind().name(),
            &json!({"element": {"id": short, "file": id}, "file": file}),
            &mut names,
        )?;
        for n in sherpa_ir::names::nameables(&e.ir) {
            let kind = match n.kind {
                sherpa_ir::names::NameKind::UseCase => "useCase".to_owned(),
                other => other.name().to_owned(),
            };
            render(
                &kind,
                &json!({"element": {"id": n.id, "file": id}, "file": file}),
                &mut names,
            )?;
        }
    }
    Ok(names.into_iter().collect())
}

/// The least version of a library and why (FS-REL-33).
#[derive(Clone, Debug, PartialEq)]
pub struct Least {
    /// The least version.
    pub version: SemVer,
    /// The surface it would publish.
    pub surface: Surface,
    /// What raised it: the names removed or added, the files changed.
    pub reasons: Vec<String>,
}

/// The least next version of `app` delivered as a library (FS-REL-33): `0.1.0` for the first
/// release; after that, the highest level among the closure's version changes since the last
/// release and the surface's own difference (a name removed or a file gone is major, a name added
/// minor). One version covers every target.
///
/// # Errors
///
/// As [`surface`].
pub fn least_version(
    ctx: &Release<'_>,
    app: &str,
    record: &ReleaseRecord,
    brief: Option<&Brief>,
) -> Result<Least, ReleaseError> {
    let snapshot = Snapshot::read(ctx.root)
        .map_err(|e| ReleaseError::Io(std::io::Error::other(e.to_string())))?;
    let closure = closure(&snapshot, app);
    let config = ctx.config();
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for t in &config.targets {
        if of(&config, brief, ctx.packs.get(t), app, t).form == Some(Form::Library) {
            names.insert(t.clone(), surface(ctx, app, t)?);
        }
    }
    let surface = Surface {
        closure: closure
            .iter()
            .map(|(k, v)| (k.clone(), v.to_string()))
            .collect(),
        names: names.clone(),
    };
    let last = record
        .head()
        .and_then(|h| Some((h.release.version?, h.release.surface.clone()?)));
    let Some((head, published)) = last else {
        return Ok(Least {
            version: SemVer::new(0, 1, 0),
            surface,
            reasons: vec!["first release".to_owned()],
        });
    };
    let mut level = Level::Patch;
    let mut reasons = Vec::new();
    let raise = |level: &mut Level, to: Level| {
        let rank = |l: Level| match l {
            Level::Patch => 0,
            Level::Minor => 1,
            Level::Major => 2,
        };
        if rank(to) > rank(*level) {
            *level = to;
        }
    };
    for (id, was) in &published.closure {
        match (closure.get(id), was.parse::<SemVer>()) {
            (None, _) => {
                raise(&mut level, Level::Major);
                reasons.push(format!("file gone: {id}"));
            }
            (Some(now), Ok(was)) if now.major > was.major => {
                raise(&mut level, Level::Major);
                reasons.push(format!("major version of {id}"));
            }
            (Some(now), Ok(was)) if now.minor > was.minor || now.major > was.major => {
                raise(&mut level, Level::Minor);
                reasons.push(format!("minor version of {id}"));
            }
            _ => {}
        }
    }
    for (target, now) in &names {
        let before: BTreeSet<&String> = published.names.get(target).into_iter().flatten().collect();
        let after: BTreeSet<&String> = now.iter().collect();
        for gone in before.difference(&after) {
            raise(&mut level, Level::Major);
            reasons.push(format!("name removed: {gone}"));
        }
        for added in after.difference(&before) {
            raise(&mut level, Level::Minor);
            reasons.push(format!("name added: {added}"));
        }
    }
    Ok(Least {
        version: head.bump(level),
        surface,
        reasons,
    })
}
