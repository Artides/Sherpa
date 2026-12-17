//! Instantiating a pack's unit declarations on a project (FS-PACK-14…18, FS-GEN-04): one unit per
//! target, per IR file or per element, each with its scope, its condition record and its path.

use std::collections::BTreeMap;

use serde_json::Value;
use sherpa_base::{Diagnostic, RuleId};
use sherpa_expr::{Expected, Primitive, Ty};
use sherpa_ir::catalogue::Catalogue;
use sherpa_ir::link::Links;
use sherpa_ir::model::IrFile;
use sherpa_ir::project::{Entry, Snapshot};

use crate::load::Pack;
use crate::model::{DataSet, From, UnitDecl, UnitKind, Writer};
use crate::scope::{
    AppMember, DataMember, ElementMember, FileRef, Item, LaunchMember, Lowered, PackMember,
    PortMember, ProfileMember, ProjectMember, Scope, UnitRecord, file_member, requirements,
    uses_wire, wire_scope,
};

/// The delivery form a composition takes on a target ([13-targets-release.md]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// An app.
    App,
    /// A library.
    Library,
    /// Neither: its units are those of every composition only.
    None,
}

impl Delivery {
    const fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Library => "library",
            Self::None => "none",
        }
    }
}

/// The project as the planner reads it on one target.
#[derive(Debug)]
pub struct Project<'a> {
    /// The snapshot the files are read from.
    pub snapshot: &'a Snapshot,
    /// Their requirements, resolved.
    pub links: &'a Links<'a>,
    /// The files of the plan, by ID.
    pub files: Vec<&'a Entry>,
    /// Every target of the project.
    pub targets: Vec<String>,
    /// Whether view tests are on for this target.
    pub view_tests: bool,
    /// Each string catalog, by asset ID.
    pub catalogs: BTreeMap<String, Catalogue>,
    /// The delivery form of each composition on this target, by ID; `None` when absent.
    pub delivery: BTreeMap<String, Delivery>,
    /// The resolved `identity` and `project` settings.
    pub settings: BTreeMap<String, Value>,
    /// The profiles of each file, by file ID.
    pub profiles: BTreeMap<String, BTreeMap<String, ProfileMember>>,
}

/// A planned unit: a declaration instantiated, before its key and state are known.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    /// `<ir>/<declaration>/<element>`, `<ir>/<declaration>` or `workspace/<declaration>`.
    pub id: String,
    /// The declaration it instantiates.
    pub decl: UnitDecl,
    /// The IR file it is made from, with its version; none for a workspace unit.
    pub ir: Option<(String, String)>,
    /// Its path under `generated/<target>/`.
    pub path: String,
    /// Its scope.
    pub scope: Scope,
    /// Its condition record.
    pub record: UnitRecord,
}

/// What planning gives: the units, or the problems that refuse the target.
#[derive(Debug, Default)]
pub struct Planned {
    /// The units, in plan order (by ID).
    pub units: Vec<Unit>,
    /// Every problem; any error refuses the target and leaves `units` empty.
    pub diagnostics: Vec<Diagnostic>,
}

/// The kind name of a unit declaration.
const fn kind_name(k: UnitKind) -> &'static str {
    match k {
        UnitKind::Project => "project",
        UnitKind::Domain => "domain",
        UnitKind::Port => "port",
        UnitKind::Feature => "feature",
        UnitKind::Composition => "composition",
    }
}

fn pack_member(pack: &Pack) -> PackMember {
    PackMember {
        target: pack.manifest.target.clone(),
        version: pack.manifest.version.clone(),
        platform: pack
            .manifest
            .platform
            .values
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    }
}

fn project_member(project: &Project<'_>) -> ProjectMember {
    let mut targets = project.targets.clone();
    targets.sort();
    targets.dedup();
    ProjectMember {
        targets,
        view_tests: project.view_tests,
        files: project
            .files
            .iter()
            .map(|e| {
                let h = e.ir.header();
                FileRef {
                    id: h.id.clone(),
                    kind: h.kind.name().to_owned(),
                    requires: requirements(e, project.links),
                }
            })
            .collect(),
    }
}

fn name_of<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The languages of the string catalogs of the features `c` composes, sorted.
fn app_languages(
    project: &Project<'_>,
    id: &str,
    c: &sherpa_ir::Doc<sherpa_ir::model::CompositionBody>,
) -> Vec<String> {
    let mut languages: Vec<String> = Vec::new();
    for f in &c.body.features {
        if let Some(r) = project.links.get(id, &f.feature)
            && let IrFile::Feature(feature) = &r.provider.ir
            && let Some(strings) = &feature.body.strings
            && let Some(catalog) = project.catalogs.get(&strings.catalog)
        {
            languages.extend(catalog.languages.iter().cloned());
        }
    }
    languages.sort();
    languages.dedup();
    languages
}

/// What the pack lowers the neutral name `name` to, in `block`.
fn lowered(
    block: &BTreeMap<String, crate::model::Lowered>,
    name: &str,
) -> BTreeMap<String, Vec<String>> {
    block
        .get(name)
        .map_or_else(BTreeMap::new, |l| l.declares.clone())
}

/// The wired ports of a composition, with the capabilities and data of those that have a module on
/// the target.
#[derive(Default)]
struct Wired {
    ports: BTreeMap<String, PortMember>,
    capabilities: BTreeMap<String, Lowered>,
    data: BTreeMap<String, DataMember>,
}

fn wired(
    pack: &Pack,
    project: &Project<'_>,
    id: &str,
    c: &sherpa_ir::Doc<sherpa_ir::model::CompositionBody>,
) -> Wired {
    let target = &pack.manifest.target;
    let deliver = &pack.manifest.deliver;
    let mut out = Wired::default();
    for w in &c.body.wiring {
        let Some(r) = project.links.get(id, &w.port) else {
            continue;
        };
        let IrFile::Port(port) = &r.provider.ir else {
            continue;
        };
        let module = port
            .body
            .implementations
            .get(target)
            .map(|i| i.module.clone());
        out.ports.insert(
            w.port.clone(),
            PortMember {
                ir: r.provider.ir.header().id.clone(),
                scope: wire_scope(w.scope).to_owned(),
                consumers: w.consumers.clone(),
                module: module.clone(),
                optional: port.body.optional,
            },
        );
        if module.is_none() {
            // An optional port's default declares nothing (FS-IR-60).
            continue;
        }
        for cap in &port.body.capabilities {
            let name = name_of(&cap.capability);
            let entry = out
                .capabilities
                .entry(name.clone())
                .or_insert_with(|| Lowered {
                    declares: lowered(&deliver.capabilities, &name),
                    name,
                    purpose: BTreeMap::new(),
                });
            entry.purpose.extend(cap.purpose.clone());
        }
        for use_ in &port.body.data {
            let name = name_of(&use_.kind);
            let entry = out.data.entry(name.clone()).or_insert_with(|| DataMember {
                declares: lowered(&deliver.data, &name),
                name,
                leaves: false,
                linked: false,
                tracking: false,
            });
            entry.leaves |= use_.leaves;
            entry.linked |= use_.linked;
            entry.tracking |= use_.tracking;
        }
    }
    out
}

/// Every kind the lowered capabilities and data declare, with its sorted values.
fn all_declares(w: &Wired) -> BTreeMap<String, Vec<String>> {
    let mut declares: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for d in w
        .capabilities
        .values()
        .map(|l| &l.declares)
        .chain(w.data.values().map(|d| &d.declares))
    {
        for (kind, values) in d {
            declares
                .entry(kind.clone())
                .or_default()
                .extend(values.iter().cloned());
        }
    }
    for values in declares.values_mut() {
        values.sort();
        values.dedup();
    }
    declares
}

/// The app's icon assets, by role.
fn icon_of(app: &sherpa_ir::model::composition::App) -> BTreeMap<String, String> {
    let mut icon = BTreeMap::new();
    if let Some(i) = &app.icon {
        icon.insert("flat".to_owned(), i.flat.clone());
        if let Some(f) = &i.foreground {
            icon.insert("foreground".to_owned(), f.clone());
        }
        if let Some(m) = &i.monochrome {
            icon.insert("monochrome".to_owned(), m.clone());
        }
    }
    icon
}

/// The app facts of the composition `entry` on the pack's target (FS-IR-60, FS-PACK-39).
fn app_member(pack: &Pack, project: &Project<'_>, entry: &Entry) -> Option<AppMember> {
    let IrFile::Composition(c) = &entry.ir else {
        return None;
    };
    let id = &entry.ir.header().id;
    let w = wired(pack, project, id, c);
    let declares = all_declares(&w);
    Some(AppMember {
        name: c.body.app.name.clone(),
        languages: app_languages(project, id, c),
        ports: w.ports,
        capabilities: w.capabilities.into_values().collect(),
        data: w.data.into_values().collect(),
        declares,
        icon: icon_of(&c.body.app),
        launch: c.body.app.launch.as_ref().map(|l| LaunchMember {
            background: l.background.clone(),
            mark: l.mark.clone(),
        }),
    })
}

/// One instance of a declaration before its path is rendered.
struct Instance {
    id: String,
    ir: Option<(String, String)>,
    scope: Scope,
    record: UnitRecord,
}

/// The elements of a file's collection `key`, with their pointers and variants: a tagged element
/// (`{entity: {...}}`) is given as its variant's data.
fn elements(data: &Value, key: &str) -> Vec<(String, Option<String>, Value)> {
    let Some(items) = data.get(key).and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let path = format!("/{key}/{i}");
            match v.as_object() {
                Some(m) if m.len() == 1 && !m.contains_key("id") => {
                    let (tag, inner) = m.iter().next().map_or_else(
                        || (String::new(), Value::Null),
                        |(k, x)| (k.clone(), x.clone()),
                    );
                    (format!("{path}/{tag}"), Some(tag), inner)
                }
                _ => (path, None, v.clone()),
            }
        })
        .collect()
}

fn has_invariants(v: &Value) -> bool {
    v.get("invariants")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty())
}

/// The record and the base scope of a unit made from `entry`.
fn file_base(
    pack: &Pack,
    project: &Project<'_>,
    entry: &Entry,
    base: &Scope,
) -> (Scope, UnitRecord) {
    let mut scope = base.clone();
    let file = file_member(project.snapshot, project.links, entry);
    let id = file.id.clone();
    let app = app_member(pack, project, entry);
    let record = UnitRecord {
        uses_wire: uses_wire(entry, project.links),
        view_tests: project.view_tests && matches!(entry.ir, IrFile::Feature(_)),
        has_hooks: matches!(&entry.ir, IrFile::Feature(f) if !f.body.hooks.is_empty()),
        optional: matches!(&entry.ir, IrFile::Port(p) if p.body.optional),
        has_invariants: false,
        delivery: project
            .delivery
            .get(&id)
            .copied()
            .unwrap_or(Delivery::None)
            .name()
            .to_owned(),
        has_icon: app.as_ref().is_some_and(|a| !a.icon.is_empty()),
        has_launch_mark: app
            .as_ref()
            .and_then(|a| a.launch.as_ref())
            .is_some_and(|l| l.mark.is_some()),
        has_privacy: app.as_ref().is_some_and(|a| !a.data.is_empty()),
        declares: app
            .as_ref()
            .map_or_else(BTreeMap::new, |a| a.declares.clone()),
    };
    scope.profiles = project.profiles.get(&id).cloned();
    scope.app = app;
    scope.file = Some(file);
    (scope, record)
}

/// The one instance of a project declaration.
fn project_instance(project: &Project<'_>, decl: &UnitDecl, base: &Scope) -> Instance {
    Instance {
        id: format!("workspace/{}", decl.id),
        ir: None,
        scope: base.clone(),
        record: UnitRecord {
            uses_wire: project.files.iter().any(|e| uses_wire(e, project.links)),
            view_tests: project.view_tests,
            delivery: Delivery::None.name().to_owned(),
            ..UnitRecord::default()
        },
    }
}

/// A unit made from one file, before it is made per element or item.
struct FileUnit<'a> {
    prefix: String,
    ir: Option<(String, String)>,
    scope: Scope,
    record: UnitRecord,
    entry: &'a Entry,
}

impl FileUnit<'_> {
    fn whole(&self) -> Instance {
        Instance {
            id: self.prefix.clone(),
            ir: self.ir.clone(),
            scope: self.scope.clone(),
            record: self.record.clone(),
        }
    }

    fn per_element(&self, key: &str, filter: fn(&Value) -> bool) -> Vec<Instance> {
        let data = self
            .scope
            .file
            .as_ref()
            .map_or(Value::Null, |f| f.data.clone());
        elements(&data, key)
            .into_iter()
            .filter(|(_, _, v)| filter(v))
            .map(|(path, variant, v)| {
                let eid = v.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
                let mut scope = self.scope.clone();
                let mut record = self.record.clone();
                record.has_invariants = has_invariants(&v);
                scope.element = Some(ElementMember {
                    id: eid.clone(),
                    path,
                    variant,
                    data: v,
                });
                Instance {
                    id: format!("{}/{eid}", self.prefix),
                    ir: self.ir.clone(),
                    scope,
                    record,
                }
            })
            .collect()
    }

    fn per_item(&self, items: Vec<(String, Item)>) -> Vec<Instance> {
        items
            .into_iter()
            .map(|(name, item)| {
                let mut scope = self.scope.clone();
                scope.item = Some(item);
                Instance {
                    id: format!("{}/{name}", self.prefix),
                    ir: self.ir.clone(),
                    scope,
                    record: self.record.clone(),
                }
            })
            .collect()
    }

    fn languages(langs: Vec<String>, catalog: Option<&Catalogue>) -> Vec<(String, Item)> {
        langs
            .into_iter()
            .map(|l| {
                let texts = catalog.map_or_else(BTreeMap::new, |c| {
                    c.texts
                        .iter()
                        .filter_map(|(k, by)| by.get(&l).map(|t| (k.clone(), t.clone())))
                        .collect()
                });
                (l.clone(), Item::Language { language: l, texts })
            })
            .collect()
    }

    fn catalog_languages(&self, project: &Project<'_>) -> Vec<(String, Item)> {
        let IrFile::Feature(f) = &self.entry.ir else {
            return Vec::new();
        };
        let catalog = f
            .body
            .strings
            .as_ref()
            .and_then(|s| project.catalogs.get(&s.catalog));
        Self::languages(
            catalog.map_or_else(Vec::new, |c| c.languages.clone()),
            catalog,
        )
    }

    fn features(&self, project: &Project<'_>) -> Vec<(String, Item)> {
        let IrFile::Composition(c) = &self.entry.ir else {
            return Vec::new();
        };
        let id = &self.entry.ir.header().id;
        c.body
            .features
            .iter()
            .map(|f| {
                let ports = c
                    .body
                    .wiring
                    .iter()
                    .filter(|w| w.consumers.contains(&f.feature))
                    .map(|w| w.port.clone())
                    .collect();
                let provider = project.links.get(id, &f.feature).map(|r| &r.provider.ir);
                let ir = provider.map_or_else(String::new, |p| p.header().id.clone());
                let scenarios = match provider {
                    Some(IrFile::Feature(feature)) => feature
                        .body
                        .scenarios
                        .iter()
                        .map(|s| s.meta.id.clone())
                        .collect(),
                    _ => Vec::new(),
                };
                (
                    f.meta.id.clone(),
                    Item::Feature {
                        alias: f.feature.clone(),
                        ir,
                        ports,
                        scenarios,
                    },
                )
            })
            .collect()
    }

    fn app_languages(&self) -> Vec<(String, Item)> {
        Self::languages(
            self.scope
                .app
                .as_ref()
                .map_or_else(Vec::new, |a| a.languages.clone()),
            None,
        )
    }

    fn app_icons(&self) -> Vec<(String, Item)> {
        self.scope
            .app
            .as_ref()
            .map_or_else(BTreeMap::new, |a| a.icon.clone())
            .into_iter()
            .map(|(role, asset)| (role.clone(), Item::Icon { role, asset }))
            .collect()
    }
}

/// Every instance of `decl` on the project.
fn instances(pack: &Pack, project: &Project<'_>, decl: &UnitDecl, base: &Scope) -> Vec<Instance> {
    if decl.from == From::Project || decl.kind == UnitKind::Project {
        return vec![project_instance(project, decl, base)];
    }
    let mut out = Vec::new();
    for entry in &project.files {
        let h = entry.ir.header();
        if h.kind.name() != kind_name(decl.kind) {
            continue;
        }
        let (scope, record) = file_base(pack, project, entry, base);
        let u = FileUnit {
            prefix: format!("{}/{}", h.id, decl.id),
            ir: Some((h.id.clone(), h.version.to_string())),
            scope,
            record,
            entry,
        };
        out.extend(match decl.from {
            From::Project => Vec::new(),
            From::File => vec![u.whole()],
            From::Types => u.per_element("types", |_| true),
            From::Errors => u.per_element("errors", |_| true),
            From::Lifecycles => u.per_element("lifecycles", |_| true),
            From::UseCases => u.per_element("useCases", |_| true),
            From::Screens => u.per_element("screens", |_| true),
            From::Invariants => u.per_element("types", has_invariants),
            From::Languages => u.per_item(u.catalog_languages(project)),
            From::Features => u.per_item(u.features(project)),
            From::AppLanguages => u.per_item(u.app_languages()),
            From::AppIcons => u.per_item(u.app_icons()),
        });
    }
    out
}

/// Whether the declaration is active for a composition with delivery `delivery` (FS-PACK-40).
fn in_form(form: Option<Delivery>, record: &UnitRecord) -> bool {
    form.is_none_or(|f| record.delivery == f.name())
}

/// The guides a model in `role` is given for `unit` (FS-PACK-25): each skill whose roles name
/// `role`, whose kinds name the unit's kind (every kind when absent) and whose condition holds on
/// the unit's record, in the manifest's order, as `(file, text)`.
#[must_use]
pub fn guides(pack: &Pack, unit: &Unit, role: &str) -> Vec<(String, String)> {
    pack.manifest
        .skills
        .iter()
        .filter(|s| s.roles.iter().any(|r| r == role))
        .filter(|s| s.kinds.as_ref().is_none_or(|k| k.contains(&unit.decl.id)))
        .filter(|s| s.when.as_deref().is_none_or(|w| holds(w, &unit.record)))
        .filter_map(|s| Some((s.file.clone(), pack.text(&s.file)?.to_owned())))
        .collect()
}

/// Whether the condition `when` holds on `record`; an ill-typed or failing condition does not.
#[must_use]
pub fn holds(when: &str, record: &UnitRecord) -> bool {
    condition(when, record).unwrap_or(false)
}

/// Evaluates `when` on `record`.
fn condition(text: &str, record: &UnitRecord) -> Result<bool, String> {
    let (env, scope) = crate::check::unit_env();
    let checked = env
        .check(text, &scope, &Expected::Is(Ty::Primitive(Primitive::Bool)))
        .map_err(|e| e.first().map_or("expr/type", |x| x.rule).to_owned())?;
    let json = serde_json::to_value(record).map_err(|e| e.to_string())?;
    let value = sherpa_expr::wire::from_wire(&json, &Ty::Record("Unit".to_owned()), env.schema())
        .map_err(|e| format!("{e:?}"))?;
    let out = env
        .eval(&checked, [("unit".to_owned(), value)])
        .map_err(|e| format!("{e:?}"))?;
    Ok(matches!(out, sherpa_expr::value::Val::Bool(true)))
}

/// Whether a rendered path stays inside the target's root (FS-PACK-16).
fn path_inside(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path != "sherpa.lock.json"
        && path
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// Plans the units of `pack` on `project` (FS-PACK-14…18, FS-GEN-04).
#[must_use]
pub fn plan_units(pack: &Pack, project: &Project<'_>) -> Planned {
    let base = Scope {
        pack: pack_member(pack),
        project: project_member(project),
        file: None,
        element: None,
        item: None,
        app: None,
        profiles: None,
        settings: project.settings.clone(),
        stamp: None,
    };
    let mut decls: Vec<(Option<Delivery>, &UnitDecl)> =
        pack.manifest.units.iter().map(|u| (None, u)).collect();
    if let Some(f) = &pack.manifest.deliver.app {
        decls.extend(f.units.iter().map(|u| (Some(Delivery::App), u)));
    }
    if let Some(f) = &pack.manifest.deliver.library {
        decls.extend(f.units.iter().map(|u| (Some(Delivery::Library), u)));
    }
    let mut out = Planned::default();
    let mut units = Vec::new();
    for (form, decl) in decls {
        for inst in instances(pack, project, decl, &base) {
            if !in_form(form, &inst.record) {
                continue;
            }
            if let Some(w) = &decl.when {
                match condition(w, &inst.record) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(reason) => {
                        out.diagnostics.push(
                            Diagnostic::error(RuleId::new("pack/expr"))
                                .with("unit", inst.id.clone())
                                .with("reason", reason),
                        );
                        continue;
                    }
                }
            }
            let name = format!("pack.yaml#/units/{}/path", decl.id);
            let path =
                match pack
                    .templates
                    .render_inline(&name, &decl.path, &serialize(&inst.scope))
                {
                    Ok(p) => p,
                    Err(e) => {
                        out.diagnostics
                            .push(e.diagnostic(None).with("unit", inst.id.clone()));
                        continue;
                    }
                };
            if !path_inside(&path) {
                out.diagnostics.push(
                    Diagnostic::error(RuleId::new("gen/path-outside"))
                        .with("unit", inst.id.clone())
                        .with("path", path),
                );
                continue;
            }
            if decl.writer == Writer::Model {
                stub_marker(pack, decl, &inst, &mut out.diagnostics);
            }
            units.push(Unit {
                id: inst.id,
                decl: decl.clone(),
                ir: inst.ir,
                path,
                scope: inst.scope,
                record: inst.record,
            });
        }
    }
    collisions(&units, &mut out.diagnostics);
    if out
        .diagnostics
        .iter()
        .all(|d| d.severity != sherpa_base::Severity::Error)
    {
        units.sort_by(|a, b| a.id.cmp(&b.id));
        out.units = units;
    }
    out
}

/// The scope as the template library reads it.
#[must_use]
pub fn serialize(scope: &Scope) -> Value {
    serde_json::to_value(scope).unwrap_or(Value::Null)
}

/// A stub that renders no marker is refused (FS-PACK-18).
fn stub_marker(pack: &Pack, decl: &UnitDecl, inst: &Instance, out: &mut Vec<Diagnostic>) {
    let Some(stub) = &decl.stub else {
        return;
    };
    match pack.templates.render_file(stub, &serialize(&inst.scope)) {
        Ok(text) if text.contains(&pack.manifest.stub_marker) => {}
        Ok(_) => out.push(
            Diagnostic::error(RuleId::new("pack/stub-marker"))
                .at(stub.clone(), None)
                .with("unit", inst.id.clone()),
        ),
        Err(e) => out.push(
            e.diagnostic(pack.templates.source(stub))
                .with("unit", inst.id.clone()),
        ),
    }
}

/// Two units with one path refuse the target, naming both (FS-PACK-16, FS-GEN-04).
fn collisions(units: &[Unit], out: &mut Vec<Diagnostic>) {
    let mut by_path: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for u in units {
        by_path.entry(&u.path).or_default().push(&u.id);
    }
    for (path, ids) in by_path {
        if ids.len() > 1 {
            out.push(
                Diagnostic::error(RuleId::new("gen/path-collision"))
                    .with("path", path)
                    .with("units", ids.join(", ")),
            );
        }
    }
}

/// The data set a data unit writes, for the engine to compute (FS-PACK-17).
#[must_use]
pub const fn data_set(unit: &Unit) -> Option<DataSet> {
    unit.decl.data
}
