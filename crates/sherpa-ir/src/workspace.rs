//! `workspace.ts`: everything the engine knows about a project, rebuilt from the files on disk.

use crate::js::*;
use serde_json::Value as Json;
use sherpa_cel::irtype::{DefKind, Resolver, TypeDef};
use sherpa_schema::Ajv;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};
use std::rc::{Rc, Weak};

pub const IR_KINDS: [&str; 4] = ["domain", "feature", "port", "composition"];

pub struct IrFile {
    pub source: Source,
    pub kind: String,
    pub id: String,
    pub version: String,
    /// Path relative to the root of the project.
    pub path: String,
}

impl IrFile {
    pub fn data(&self) -> &Json {
        &self.source.data
    }

    /// The same file with other data, as `{...file, data}` makes it: the text and its parse stay the file's own.
    pub fn with_data(&self, data: Json) -> Result<IrFile, String> {
        let mut source = crate::js::Source::new(&self.source.file, &self.source.text)?;
        source.data = data;
        Ok(IrFile {
            source,
            kind: self.kind.clone(),
            id: self.id.clone(),
            version: self.version.clone(),
            path: self.path.clone(),
        })
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        at(&self.source.data, key)
    }
}

pub struct Profile {
    pub id: String,
    pub version: String,
    pub manifest: Json,
    pub dir: PathBuf,
    pub annotation_schema: Json,
}

pub struct Pack {
    pub target: String,
    pub manifest: Json,
    pub dir: PathBuf,
}

#[derive(Clone)]
pub struct Rule {
    pub id: String,
    pub side: String,
    pub topic: String,
    pub mandatory: bool,
    pub irs: Option<Vec<String>>,
    pub targets: Option<Vec<String>>,
    pub statement: String,
    pub file: String,
}

pub struct Workspace {
    pub root: PathBuf,
    pub files: Vec<Rc<IrFile>>,
    /// The frozen copies of every IR, by ID, in the order they were read.
    pub frozen: Vec<(String, Vec<Rc<IrFile>>)>,
    /// Profiles by ID, in the order they were first set.
    pub profiles: Vec<(String, Profile)>,
    pub packs: Vec<(String, Pack)>,
    pub rules: Vec<Rule>,
    pub diagnostics: Vec<Diagnostic>,
    pub config: Option<Json>,
    me: Weak<Workspace>,
    /// The schema validator of the process.
    pub ajv: Rc<RefCell<Ajv>>,
}

type R<T> = Result<T, String>;

fn yaml_files(dir: &FsPath) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = rd
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".yaml"))
        .collect();
    names.sort_by(|a, b| sherpa_js::compare_utf16(a, b));
    names.into_iter().map(|n| dir.join(n)).collect()
}

fn folders(dir: &FsPath) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = rd
        .filter_map(Result::ok)
        .filter(|e| std::fs::metadata(e.path()).is_ok_and(|m| m.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_by(|a, b| sherpa_js::compare_utf16(a, b));
    names
}

/// `path.relative(root, path)` for a path under the root.
fn relative(root: &FsPath, path: &FsPath) -> String {
    match path.strip_prefix(root) {
        Ok(p) => p.to_string_lossy().into_owned(),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

/// `validateAgainst`, with the file's path.
pub fn validate_against(
    ajv: &Rc<RefCell<Ajv>>,
    source: &Source,
    schema: &str,
) -> R<Vec<Diagnostic>> {
    if !source.doc.syntax.is_empty() {
        return Ok(source.syntax());
    }
    let found = sherpa_schema::validate_against(&mut ajv.borrow_mut(), &source.doc, schema)?;
    Ok(found
        .into_iter()
        .map(|d| Diagnostic {
            file: source.file.clone(),
            range: d["range"].clone(),
            severity: "error",
            rule: d["ruleId"].as_str().unwrap_or_default().to_string(),
            message: d["message"].as_str().unwrap_or_default().to_string(),
        })
        .collect())
}

/// `validateIr`.
pub fn validate_ir(ajv: &Rc<RefCell<Ajv>>, source: &Source) -> R<Vec<Diagnostic>> {
    if !source.doc.syntax.is_empty() {
        return Ok(source.syntax());
    }
    let kind = str_at(&source.data, "kind");
    match kind {
        Some(kind) if IR_KINDS.contains(&kind) => {
            validate_against(ajv, source, &format!("ir/{kind}.schema.json"))
        }
        _ => Ok(vec![source.finding(
            &[k("kind")],
            "schema/kind",
            format!("\"kind\" must be one of {}", IR_KINDS.join(", ")),
        )]),
    }
}

impl Workspace {
    pub fn load(root: &FsPath, engine_root: &FsPath, ajv: Rc<RefCell<Ajv>>) -> R<Rc<Workspace>> {
        let mut error = None;
        let ws = Rc::new_cyclic(|me| {
            let mut ws = Workspace {
                root: root.to_path_buf(),
                files: Vec::new(),
                frozen: Vec::new(),
                profiles: Vec::new(),
                packs: Vec::new(),
                rules: Vec::new(),
                diagnostics: Vec::new(),
                config: None,
                me: me.clone(),
                ajv,
            };
            let loaded = ws
                .load_config()
                .and_then(|_| ws.load_ir())
                .and_then(|_| ws.load_profiles(engine_root))
                .and_then(|_| ws.load_packs())
                .and_then(|_| ws.load_rules());
            if let Err(e) = loaded {
                error = Some(e);
            }
            ws
        });
        match error {
            Some(e) => Err(e),
            None => Ok(ws),
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join(".sherpa")
    }

    pub fn rel(&self, path: &FsPath) -> String {
        relative(&self.root, path)
    }

    fn read(&self, path: &FsPath) -> R<Source> {
        Source::new(&self.rel(path), &read_text(path)?)
    }

    fn load_config(&mut self) -> R<()> {
        let path = self.dir().join("config.yaml");
        if !path.exists() {
            return Ok(());
        }
        let source = self.read(&path)?;
        let found = validate_against(&self.ajv, &source, "config.schema.json")?;
        let bad = !found.is_empty();
        self.diagnostics.extend(found);
        if bad {
            return Ok(());
        }
        self.config = Some(source.data.clone());
        let models: Vec<String> = entries(at(&source.data, "models"))
            .into_iter()
            .map(|(k, _)| k.clone())
            .collect();
        for (role, settings) in entries(at(&source.data, "roles")) {
            let model = at(settings, "model");
            let named = model
                .and_then(Json::as_str)
                .is_some_and(|m| models.iter().any(|x| x == m));
            if !named {
                self.diagnostics.push(source.finding(
                    &[k("roles"), k(role), k("model")],
                    "config/unknown-model",
                    format!(
                        "the role {role} names the model {}, which is not one of the pinned models",
                        text(model)
                    ),
                ));
                self.config = None;
            }
        }
        Ok(())
    }

    fn load_ir(&mut self) -> R<()> {
        for path in yaml_files(&self.dir().join("ir")) {
            let source = self.read(&path)?;
            let found = validate_ir(&self.ajv, &source)?;
            let bad = !found.is_empty();
            self.diagnostics.extend(found);
            let kind = str_at(&source.data, "kind").map(str::to_string);
            if bad || !kind.as_deref().is_some_and(|k| IR_KINDS.contains(&k)) {
                continue;
            }
            let id = text(at(&source.data, "id"));
            let version = text(at(&source.data, "version"));
            let path = source.file.clone();
            self.files.push(Rc::new(IrFile {
                source,
                kind: kind.unwrap_or_default(),
                id,
                version,
                path,
            }));
        }
        let frozen_dir = self.dir().join("ir").join("frozen");
        for id in folders(&frozen_dir) {
            for path in yaml_files(&frozen_dir.join(&id)) {
                let source = self.read(&path)?;
                let found = validate_ir(&self.ajv, &source)?;
                let bad = !found.is_empty();
                self.diagnostics.extend(found);
                if bad {
                    continue;
                }
                let kind = text(at(&source.data, "kind"));
                let version = text(at(&source.data, "version"));
                let record = at(&source.data, "frozen");
                let good = is(at(&source.data, "id"), &id)
                    && is(at(&source.data, "status"), "frozen")
                    && truthy(record)
                    && is(get(record, "hash"), &crate::link::ir_hash(&source.data));
                if !good {
                    self.diagnostics.push(source.finding(
                        &[],
                        "freeze/tampered",
                        format!("{} is not the frozen copy of {id} {version} that was written at freeze", source.file),
                    ));
                    continue;
                }
                let path = source.file.clone();
                let file = Rc::new(IrFile {
                    source,
                    kind,
                    id: id.clone(),
                    version,
                    path,
                });
                match self.frozen.iter_mut().find(|(i, _)| *i == id) {
                    Some((_, list)) => list.push(file),
                    None => self.frozen.push((id.clone(), vec![file])),
                }
            }
        }
        let mut seen: Vec<Rc<IrFile>> = Vec::new();
        for file in &self.files {
            match seen.iter().find(|o| o.id == file.id) {
                Some(other) => self.diagnostics.push(file.source.finding(
                    &[k("id")],
                    "ids/file",
                    format!("the ID {} is also the ID of {}", file.id, other.path),
                )),
                None => seen.push(file.clone()),
            }
        }
        Ok(())
    }

    fn load_profiles(&mut self, engine_root: &FsPath) -> R<()> {
        for base in [engine_root.join("profiles"), self.dir().join("profiles")] {
            for name in folders(&base) {
                let dir = base.join(&name);
                let manifest_path = dir.join("profile.yaml");
                if !manifest_path.exists() {
                    continue;
                }
                let shown = if base.starts_with(&self.root) {
                    self.rel(&manifest_path)
                } else {
                    manifest_path.to_string_lossy().into_owned()
                };
                let source = Source::new(&shown, &read_text(&manifest_path)?)?;
                let found = validate_against(&self.ajv, &source, "profile.schema.json")?;
                let bad = !found.is_empty();
                self.diagnostics.extend(found);
                if bad {
                    continue;
                }
                let annotation = dir.join(text(at(&source.data, "annotation")));
                let annotation_schema: Json =
                    serde_json::from_str(&read_text(&annotation)?).map_err(|e| e.to_string())?;
                let id = text(at(&source.data, "id"));
                let profile = Profile {
                    id: id.clone(),
                    version: text(at(&source.data, "version")),
                    manifest: source.data.clone(),
                    dir,
                    annotation_schema,
                };
                match self.profiles.iter_mut().find(|(i, _)| *i == id) {
                    Some(e) => e.1 = profile,
                    None => self.profiles.push((id, profile)),
                }
            }
        }
        Ok(())
    }

    fn load_packs(&mut self) -> R<()> {
        let base = self.dir().join("packs");
        for name in folders(&base) {
            let manifest_path = base.join(&name).join("pack.yaml");
            if !manifest_path.exists() {
                continue;
            }
            let source = self.read(&manifest_path)?;
            let found = validate_against(&self.ajv, &source, "pack.schema.json")?;
            let bad = !found.is_empty();
            self.diagnostics.extend(found);
            if bad {
                continue;
            }
            let target = text(at(&source.data, "target"));
            let pack = Pack {
                target: target.clone(),
                manifest: source.data.clone(),
                dir: base.join(&name),
            };
            match self.packs.iter_mut().find(|(t, _)| *t == target) {
                Some(e) => e.1 = pack,
                None => self.packs.push((target, pack)),
            }
        }
        Ok(())
    }

    fn load_rules(&mut self) -> R<()> {
        for path in yaml_files(&self.dir().join("rules")) {
            let source = self.read(&path)?;
            let found = validate_against(&self.ajv, &source, "rules.schema.json")?;
            let bad = !found.is_empty();
            self.diagnostics.extend(found);
            if bad {
                continue;
            }
            for (index, rule) in arr(at(&source.data, "rules")).iter().enumerate() {
                let id = text(at(rule, "id"));
                if self.rules.iter().any(|r| r.id == id) {
                    self.diagnostics.push(source.finding(
                        &[k("rules"), i(index), k("id")],
                        "rules/duplicate",
                        format!("the rule {id} is defined twice"),
                    ));
                    continue;
                }
                let list = |key: &str| {
                    get(at(rule, "scope"), key)
                        .filter(|v| truthy(Some(v)))
                        .map(|v| arr(Some(v)).iter().map(|x| text(Some(x))).collect())
                };
                self.rules.push(Rule {
                    id,
                    side: text(at(rule, "side")),
                    topic: text(at(rule, "topic")),
                    mandatory: at(rule, "mandatory") == Some(&Json::Bool(true)),
                    irs: list("irs"),
                    targets: list("targets"),
                    statement: text(at(rule, "statement")),
                    file: source.file.clone(),
                });
            }
        }
        let conflicts = rule_conflicts(&self.rules);
        self.diagnostics.extend(conflicts);
        Ok(())
    }

    pub fn rc(&self) -> Rc<Workspace> {
        self.me.upgrade().expect("a loaded workspace")
    }

    pub fn file(&self, id: &str) -> Option<Rc<IrFile>> {
        self.files.iter().find(|f| f.id == id).cloned()
    }

    pub fn frozen_of(&self, id: &str) -> Vec<Rc<IrFile>> {
        self.frozen
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, l)| l.clone())
            .unwrap_or_default()
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|(i, _)| i == id).map(|(_, p)| p)
    }

    pub fn pack(&self, target: &str) -> Option<&Pack> {
        self.packs.iter().find(|(t, _)| t == target).map(|(_, p)| p)
    }

    pub fn targets(&self) -> Vec<String> {
        arr(self.config.as_ref().and_then(|c| at(c, "targets")))
            .iter()
            .map(|t| text(Some(t)))
            .collect()
    }

    pub fn requirement<'a>(&self, file: &'a IrFile, alias: &str) -> Option<&'a Json> {
        arr(file.get("requires"))
            .iter()
            .find(|r| is(at(r, "as"), alias))
    }

    /// The IR file an alias of `requires` stands for.
    pub fn provider(&self, file: &IrFile, alias: &str) -> Option<Rc<IrFile>> {
        self.requirement(file, alias)
            .and_then(|r| self.provider_of(file, r))
    }

    fn sorted_copies(&self, id: &str) -> Vec<Rc<IrFile>> {
        let mut copies = self.frozen_of(id);
        copies.sort_by(|a, b| {
            let d = compare_versions(&b.version, &a.version);
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        copies
    }

    /// The version of a required IR a file is checked against.
    pub fn provider_of(&self, file: &IrFile, requirement: &Json) -> Option<Rc<IrFile>> {
        let ir = text(at(requirement, "ir"));
        let working = at(requirement, "ir")
            .and_then(Json::as_str)
            .and_then(|id| self.file(id));
        let copies = self.sorted_copies(&ir);
        if is(file.get("status"), "frozen") {
            let wanted = get(at(requirement, "snapshot"), "version");
            return copies
                .into_iter()
                .find(|c| is(wanted, &c.version))
                .or(working);
        }
        let range = text(at(requirement, "version"));
        if let Some(w) = &working
            && satisfies(&w.version, &range)
        {
            return working;
        }
        copies
            .into_iter()
            .find(|c| satisfies(&c.version, &range))
            .or(working)
    }

    /// The newest frozen copy of an IR below a version.
    pub fn previous_frozen(&self, id: &str, version: &str) -> Option<Rc<IrFile>> {
        self.sorted_copies(id)
            .into_iter()
            .find(|c| compare_versions(&c.version, version) < 0.0)
    }

    pub fn dependents(&self, id: &str) -> Vec<Rc<IrFile>> {
        self.files
            .iter()
            .filter(|f| arr(f.get("requires")).iter().any(|r| is(at(r, "ir"), id)))
            .cloned()
            .collect()
    }

    /// The resolver of named types as one file sees them.
    pub fn resolver(&self, file: &Rc<IrFile>) -> Rc<dyn Resolver> {
        Rc::new(FileTypes {
            ws: self.me.clone(),
            file: file.clone(),
        })
    }

    /// A named type's definition as a file sees it, with the file that declares it.
    pub fn type_def(
        &self,
        file: &Rc<IrFile>,
        alias: Option<&str>,
        name: &str,
    ) -> Option<(Json, Rc<IrFile>)> {
        let owner = match alias {
            Some(a) => self.provider(file, a)?,
            None => file.clone(),
        };
        let def = arr(owner.get("types"))
            .iter()
            .find(|t| is(at(t, "id"), name))?
            .clone();
        Some((def, owner))
    }
}

/// `ws.resolver(file)`.
pub struct FileTypes {
    ws: Weak<Workspace>,
    file: Rc<IrFile>,
}

impl Resolver for FileTypes {
    fn resolve(&self, alias: Option<&str>, name: &str) -> Option<TypeDef> {
        let ws = self.ws.upgrade()?;
        let (def, owner) = ws.type_def(&self.file, alias, name)?;
        Some(type_def_of(&ws, &def, &owner))
    }
}

pub fn type_def_of(ws: &Workspace, def: &Json, owner: &Rc<IrFile>) -> TypeDef {
    let kind = match str_at(def, "kind") {
        Some("enum") => DefKind::Enum,
        Some("value") => DefKind::Value,
        _ => DefKind::Entity,
    };
    TypeDef {
        id: text(at(def, "id")),
        kind,
        fields: at(def, "fields").map(|f| {
            arr(Some(f))
                .iter()
                .map(|x| (text(at(x, "id")), text(at(x, "type"))))
                .collect()
        }),
        values: at(def, "values").map(|v| arr(Some(v)).iter().map(|x| text(at(x, "id"))).collect()),
        resolve: ws.resolver(owner),
    }
}

fn overlaps(a: &Rule, b: &Rule) -> bool {
    let meet = |x: &Option<Vec<String>>, y: &Option<Vec<String>>| match (x, y) {
        (Some(x), Some(y)) => x.iter().any(|i| y.contains(i)),
        _ => true,
    };
    meet(&a.irs, &b.irs) && meet(&a.targets, &b.targets)
}

fn specificity(rule: &Rule) -> u8 {
    u8::from(rule.irs.is_some()) + u8::from(rule.targets.is_some())
}

/// `ruleConflicts`.
pub fn rule_conflicts(rules: &[Rule]) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for (n, a) in rules.iter().enumerate() {
        for b in &rules[n + 1..] {
            if a.side != b.side || a.topic != b.topic || !overlaps(a, b) {
                continue;
            }
            if a.mandatory && b.mandatory {
                found.push(Diagnostic::at_start(
                    &b.file,
                    "rules/mandatory-conflict",
                    format!(
                        "the mandatory rules {} and {} both decide {}; a person must fix the rules through G0",
                        a.id, b.id, a.topic
                    ),
                ));
            } else if a.mandatory == b.mandatory && specificity(a) == specificity(b) {
                found.push(Diagnostic::at_start(
                    &b.file,
                    "rules/conflict",
                    format!(
                        "the rules {} and {} both decide {} and neither is more specific",
                        a.id, b.id, a.topic
                    ),
                ));
            }
        }
    }
    found
}

/// A map of everything by key, for callers that look things up often.
pub type ById<T> = HashMap<String, T>;

/// `rulesFor`: the rules that reach one side of one IR (and target): of two on one topic, a mandatory one, or the more
/// specific of two of the same weight.
pub fn rules_for<'a>(
    rules: &'a [Rule],
    side: &str,
    ir: &str,
    target: Option<&str>,
) -> Vec<&'a Rule> {
    let applicable: Vec<&Rule> = rules
        .iter()
        .filter(|r| {
            r.side == side
                && r.irs.as_ref().is_none_or(|irs| irs.iter().any(|i| i == ir))
                && (r.targets.is_none()
                    || target.is_none()
                    || r.targets
                        .as_ref()
                        .is_some_and(|t| t.iter().any(|x| Some(x.as_str()) == target)))
        })
        .collect();
    applicable
        .iter()
        .copied()
        .filter(|rule| {
            !applicable.iter().any(|other| {
                !std::ptr::eq(*other, *rule)
                    && other.topic == rule.topic
                    && ((other.mandatory && !rule.mandatory)
                        || (other.mandatory == rule.mandatory
                            && specificity(other) > specificity(rule)))
            })
        })
        .collect()
}
