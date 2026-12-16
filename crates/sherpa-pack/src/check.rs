//! The checks of a whole pack, made when it is loaded (FS-PACK-03 and the load-time rules of
//! FS-PACK-01 to FS-PACK-42). Recipe expressions are checked in their place by the recipe runner.

use std::collections::{BTreeMap, BTreeSet};

use sherpa_base::{Diagnostic, RuleId};
use sherpa_expr::{Expected, ExprEnv, Primitive, Record, Schema, Scope, Ty};

use crate::load::{Files, MANIFEST};
use crate::model::{
    Action, Arg, EnvValue, Form, Manifest, Recipe, SettingScope, SettingType, Step, UnitDecl,
    UnitKind, Writer,
};
use crate::spell::missing_forms;
use crate::template::{Templates, references};

/// The roles a recipe may have (FS-PACK-29).
pub const ROLES: &[&str] = &[
    "format",
    "lint",
    "build",
    "test",
    "testHooks",
    "contract",
    "app.build",
    "app.release",
    "app.declared",
    "library.declared",
    "app.viewTests",
    "app.viewTestsHooks",
    "library.build",
    "library.stage",
    "library.consumer",
    "library.override",
    "app.package",
    "library.package",
    "app.launch",
    "check",
];

struct Ctx<'a> {
    m: &'a Manifest,
    files: &'a Files,
    templates: &'a Templates,
    out: Vec<Diagnostic>,
    reached: BTreeSet<String>,
}

impl Ctx<'_> {
    fn error(&mut self, rule: &'static str, pointer: &str, params: &[(&str, &str)]) {
        let mut d = Diagnostic::error(RuleId::new(rule))
            .at(MANIFEST, None)
            .pointer(pointer);
        for (k, v) in params {
            d = d.with(*k, *v);
        }
        self.out.push(d);
    }

    fn push(&mut self, d: Diagnostic) {
        self.out.push(d);
    }
}

/// Every diagnostic of the pack `m` with `files`, installed in the folder `folder` when given.
#[must_use]
pub fn check(
    m: &Manifest,
    files: &Files,
    templates: &Templates,
    folder: Option<&str>,
) -> Vec<Diagnostic> {
    let mut c = Ctx {
        m,
        files,
        templates,
        out: Vec::new(),
        reached: BTreeSet::from([MANIFEST.to_owned()]),
    };
    if let Some(f) = folder
        && f != m.target
    {
        c.error(
            "pack/target",
            "/target",
            &[("folder", f), ("target", &m.target)],
        );
    }
    words(&mut c);
    for form in missing_forms(&m.types) {
        c.error("pack/type-missing", "/types", &[("form", form)]);
    }
    units(&mut c);
    referenced_files(&mut c);
    inline_templates(&mut c);
    patterns(&mut c);
    settings(&mut c);
    recipes(&mut c);
    hooks(&mut c);
    pack_paths(&mut c);
    unused(&mut c);
    c.out
}

fn words(c: &mut Ctx<'_>) {
    for (i, w) in c.m.platform.words.iter().enumerate() {
        if w.chars().count() < 3 {
            c.error("pack/word", &format!("/platform/words/{i}"), &[("word", w)]);
        }
    }
}

/// Every unit declaration with its pointer and whether it belongs to a delivery form.
fn all_units(m: &Manifest) -> Vec<(String, &UnitDecl, bool)> {
    let mut out: Vec<(String, &UnitDecl, bool)> = m
        .units
        .iter()
        .enumerate()
        .map(|(i, u)| (format!("/units/{i}"), u, false))
        .collect();
    for (name, form) in forms(m) {
        out.extend(
            form.units
                .iter()
                .enumerate()
                .map(|(i, u)| (format!("/deliver/{name}/units/{i}"), u, true)),
        );
    }
    out
}

fn forms(m: &Manifest) -> Vec<(&'static str, &Form)> {
    [("app", &m.deliver.app), ("library", &m.deliver.library)]
        .into_iter()
        .filter_map(|(n, f)| f.as_ref().map(|f| (n, f)))
        .collect()
}

/// The record a unit's condition reads (FS-PACK-15), and the scope that names it `unit`.
pub(crate) fn unit_env() -> (ExprEnv, Scope) {
    let b = || Ty::Primitive(Primitive::Bool);
    let s = || Ty::Primitive(Primitive::String);
    let fields = vec![
        ("usesWire".to_owned(), b()),
        ("viewTests".to_owned(), b()),
        ("hasHooks".to_owned(), b()),
        ("optional".to_owned(), b()),
        ("hasInvariants".to_owned(), b()),
        ("delivery".to_owned(), s()),
        ("hasIcon".to_owned(), b()),
        ("hasLaunchMark".to_owned(), b()),
        ("hasPrivacy".to_owned(), b()),
        (
            "declares".to_owned(),
            Ty::Map(Box::new(s()), Box::new(Ty::list(s()))),
        ),
    ];
    let schema = Schema {
        records: BTreeMap::from([("Unit".to_owned(), Record { fields })]),
        enums: BTreeMap::new(),
    };
    (
        ExprEnv::new(schema),
        Scope::default().with("unit", Ty::Record("Unit".to_owned())),
    )
}

fn condition(c: &mut Ctx<'_>, env: &(ExprEnv, Scope), text: &str, pointer: &str) {
    let expected = Expected::Is(Ty::Primitive(Primitive::Bool));
    if let Err(errors) = env.0.check(text, &env.1, &expected) {
        let first = errors.first().map_or("expr/type", |e| e.rule);
        c.error("pack/expr", pointer, &[("kind", first)]);
    }
}

fn units(c: &mut Ctx<'_>) {
    let env = unit_env();
    let mut seen = BTreeSet::new();
    for (at, u, in_form) in all_units(c.m) {
        if !seen.insert(u.id.clone()) {
            c.error("pack/duplicate-id", &format!("{at}/id"), &[("id", &u.id)]);
        }
        let fits = match u.writer {
            Writer::Template => u.template.is_some() && u.data.is_none() && u.stub.is_none(),
            Writer::Data => {
                u.data.is_some()
                    && u.template.is_none()
                    && u.stub.is_none()
                    && (u.asset.is_some() == (u.data == Some(crate::model::DataSet::Asset)))
            }
            Writer::Model => u.stub.is_some() && u.template.is_none() && u.data.is_none(),
        };
        let model_misused = u.writer == Writer::Model
            && (u.kind == UnitKind::Project
                || u.from == crate::model::From::Project
                || u.test
                || u.release
                || in_form);
        if !fits || model_misused {
            c.error("pack/unit", &at, &[("unit", &u.id)]);
        }
        if let Some(w) = &u.when {
            condition(c, &env, w, &format!("{at}/when"));
        }
    }
    for (i, s) in c.m.skills.iter().enumerate() {
        if let Some(w) = &s.when {
            condition(c, &env, w, &format!("/skills/{i}/when"));
        }
    }
    let unit_templates: BTreeSet<&str> = all_units(c.m)
        .into_iter()
        .filter_map(|(_, u, _)| u.template.as_deref())
        .collect();
    let lowerings: Vec<(String, String)> =
        c.m.lowering
            .iter()
            .filter(|(_, l)| l.path.is_none() && !unit_templates.contains(l.template.as_str()))
            .map(|(rule, l)| (rule.clone(), l.template.clone()))
            .collect();
    for (rule, template) in lowerings {
        c.error(
            "pack/lowering",
            &format!("/lowering/{rule}/template"),
            &[("template", &template)],
        );
    }
}

/// A pack path is relative, has no `..`, no empty segment and no backslash.
fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path.split('/').all(|s| !s.is_empty() && s != "..")
}

/// Every file the manifest names, with its pointer and whether it is a template.
fn named_files(m: &Manifest) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    for (at, u, _) in all_units(m) {
        if let Some(t) = &u.template {
            out.push((format!("{at}/template"), t.clone(), true));
        }
        if let Some(t) = &u.stub {
            out.push((format!("{at}/stub"), t.clone(), true));
        }
    }
    for (rule, l) in &m.lowering {
        out.push((
            format!("/lowering/{rule}/template"),
            l.template.clone(),
            true,
        ));
    }
    for (key, value) in [
        ("architecture", &m.architecture),
        ("rules", &m.rules),
        ("checklist", &m.checklist),
    ] {
        if let Some(p) = value {
            out.push((format!("/{key}"), p.clone(), false));
        }
    }
    if let Some(p) = &m.deliver.marks {
        out.push(("/deliver/marks".to_owned(), p.clone(), false));
    }
    for (i, s) in m.skills.iter().enumerate() {
        out.push((format!("/skills/{i}/file"), s.file.clone(), false));
    }
    out
}

fn referenced_files(c: &mut Ctx<'_>) {
    for (at, path, is_template) in named_files(c.m) {
        if !inside(&path) {
            c.error("pack/path-outside", &at, &[("path", &path)]);
            continue;
        }
        if !c.files.contains_key(&path) {
            c.error("pack/missing-file", &at, &[("path", &path)]);
            continue;
        }
        if is_template {
            template_file(c, &path);
        } else {
            c.reached.insert(path);
        }
    }
    code_rules(c);
    architecture(c);
}

/// Checks a template file and everything it includes, marking them reached.
fn template_file(c: &mut Ctx<'_>, path: &str) {
    if !c.reached.insert(path.to_owned()) {
        return;
    }
    if let Err(e) = c.templates.check_file(path) {
        let d = e.diagnostic(c.templates.source(path));
        c.push(d);
        return;
    }
    let source = c.templates.source(path).unwrap_or_default().to_owned();
    for name in references(&source) {
        if inside(&name) && c.files.contains_key(&name) {
            template_file(c, &name);
        } else {
            c.push(
                Diagnostic::error(RuleId::new("pack/template-syntax"))
                    .at(path, None)
                    .with("template", path)
                    .with("include", name),
            );
        }
    }
}

/// The text templates of the manifest, with their pointers (FS-PACK-07 applies to each).
fn inline_texts(m: &Manifest) -> Vec<(String, String)> {
    let mut out = vec![("/header".to_owned(), m.header.clone())];
    for (at, u, _) in all_units(m) {
        out.push((format!("{at}/path"), u.path.clone()));
    }
    for (rule, l) in &m.lowering {
        if let Some(p) = &l.path {
            out.push((format!("/lowering/{rule}/path"), p.clone()));
        }
    }
    out.push(("/read/testName".to_owned(), m.read.test_name.clone()));
    out.push((
        "/read/moduleImport".to_owned(),
        m.read.module_import.clone(),
    ));
    if let Some(f) = &m.read.factory {
        out.push(("/read/factory".to_owned(), f.clone()));
    }
    if let Some(h) = &m.hooks {
        out.push(("/hooks/dir".to_owned(), h.dir.clone()));
    }
    for (name, t) in &m.tools {
        out.push((format!("/tools/{name}/url"), t.url.clone()));
    }
    for (at, recipe) in all_recipes(m) {
        for (i, step) in recipe.steps.iter().enumerate() {
            step_texts(step, &format!("{at}/steps/{i}"), &mut out);
        }
    }
    for (name, form) in forms(m) {
        for (kind, names) in &form.surface {
            for (i, s) in names.iter().enumerate() {
                let text = match s {
                    crate::model::Surface::Name(t)
                    | crate::model::Surface::When { name: t, .. } => t,
                };
                out.push((format!("/deliver/{name}/surface/{kind}/{i}"), text.clone()));
            }
        }
    }
    out
}

/// The text templates of a step and its nested steps.
fn step_texts(step: &Step, at: &str, out: &mut Vec<(String, String)>) {
    for action in step.actions() {
        match action {
            Action::Run(r) => {
                out.push((format!("{at}/run/program"), r.program.clone()));
                for (i, a) in r.args.iter().enumerate() {
                    if let Arg::Text(t) = a {
                        out.push((format!("{at}/run/args/{i}"), t.clone()));
                    }
                }
                if let Some(cwd) = &r.cwd {
                    out.push((format!("{at}/run/cwd"), cwd.clone()));
                }
                for (k, v) in &r.env {
                    if let EnvValue::Text(t) = v {
                        out.push((format!("{at}/run/env/{k}"), t.clone()));
                    }
                }
            }
            Action::Read(r) => out.push((format!("{at}/read/path"), r.path.clone())),
            Action::Files(f) => out.push((format!("{at}/files/in"), f.folder.clone())),
            Action::Scan(s) => out.push((format!("{at}/scan/in"), s.folder.clone())),
            Action::Copy(x) => {
                out.push((format!("{at}/copy/from"), x.from.clone()));
                out.push((format!("{at}/copy/to"), x.to.clone()));
            }
            Action::Remove(x) => out.push((format!("{at}/remove/path"), x.path.clone())),
            Action::Write(x) => {
                out.push((format!("{at}/write/path"), x.path.clone()));
                if let Some(t) = &x.text {
                    out.push((format!("{at}/write/text"), t.clone()));
                }
            }
            Action::Each(e) => {
                for (i, s) in e.steps.iter().enumerate() {
                    step_texts(s, &format!("{at}/each/steps/{i}"), out);
                }
            }
            Action::Let(_)
            | Action::Require(_)
            | Action::Emit(_)
            | Action::Call(_)
            | Action::Fail(_) => {}
        }
    }
}

/// The CEL texts of a step and its nested steps.
fn step_exprs(step: &Step, at: &str, out: &mut Vec<(String, String)>) {
    if let Some(w) = &step.when {
        out.push((format!("{at}/when"), w.clone()));
    }
    for action in step.actions() {
        match action {
            Action::Run(r) => {
                for (i, a) in r.args.iter().enumerate() {
                    if let Arg::Spread { spread } = a {
                        out.push((format!("{at}/run/args/{i}/spread"), spread.clone()));
                    }
                }
            }
            Action::Let(map) => {
                for (k, v) in map {
                    out.push((format!("{at}/let/{k}"), v.clone()));
                }
            }
            Action::Require(r) => out.push((format!("{at}/require/that"), r.that.clone())),
            Action::Emit(map) => {
                for (k, v) in map {
                    collect_strings(v, &format!("{at}/emit/{k}"), out);
                }
            }
            Action::Scan(s) => out.push((format!("{at}/scan/for"), s.literals.clone())),
            Action::Each(e) => {
                out.push((format!("{at}/each/in"), e.list.clone()));
                for (i, s) in e.steps.iter().enumerate() {
                    step_exprs(s, &format!("{at}/each/steps/{i}"), out);
                }
            }
            Action::Read(_)
            | Action::Files(_)
            | Action::Copy(_)
            | Action::Remove(_)
            | Action::Write(_)
            | Action::Call(_)
            | Action::Fail(_) => {}
        }
    }
}

fn collect_strings(v: &serde_json::Value, at: &str, out: &mut Vec<(String, String)>) {
    match v {
        serde_json::Value::String(s) => out.push((at.to_owned(), s.clone())),
        serde_json::Value::Object(map) => {
            for (k, x) in map {
                collect_strings(x, &format!("{at}/{k}"), out);
            }
        }
        _ => {}
    }
}

fn inline_templates(c: &mut Ctx<'_>) {
    for (at, text) in inline_texts(c.m) {
        let name = format!("{MANIFEST}#{at}");
        if let Err(e) = c.templates.check_inline(&name, &text) {
            c.push(e.diagnostic(None));
        }
    }
}

/// Compiles an RE2 pattern; look-around and backreferences do not compile (FS-PACK-06).
fn compile(c: &mut Ctx<'_>, pattern: &str, at: &str) -> Option<regex::Regex> {
    let compiled = regex::Regex::new(pattern).ok();
    if compiled.is_none() {
        c.error("pack/regex", at, &[("pattern", pattern)]);
    }
    compiled
}

fn groups(c: &mut Ctx<'_>, pattern: &str, at: &str, needed: &[&str]) {
    let Some(re) = compile(c, pattern, at) else {
        return;
    };
    let names: BTreeSet<&str> = re.capture_names().flatten().collect();
    for g in needed {
        if !names.contains(g) {
            c.error("pack/read-groups", at, &[("group", g)]);
        }
    }
}

fn patterns(c: &mut Ctx<'_>) {
    let r = c.m.read.clone();
    compile(c, &r.sources, "/read/sources");
    for (i, p) in r.problems.iter().enumerate() {
        groups(c, p, &format!("/read/problems/{i}"), &["message"]);
    }
    groups(c, &r.test, "/read/test", &["name", "result"]);
    groups(c, &r.public, "/read/public", &["kind", "name"]);
    groups(c, &r.import, "/read/import", &["module"]);
    groups(c, &r.mark, "/read/mark", &["id"]);
    if let Some(p) = &r.dependency {
        groups(c, p, "/read/dependency", &["name"]);
    }
    if let Some(p) = &r.dependency_files {
        compile(c, p, "/read/dependencyFiles");
    }
    let mut others: Vec<(String, String)> = Vec::new();
    for (i, n) in c.m.platform.names.iter().enumerate() {
        others.push((format!("/platform/names/{i}"), n.clone()));
    }
    if let Some(h) = &c.m.hooks {
        for (i, p) in h.imports.iter().enumerate() {
            others.push((format!("/hooks/imports/{i}"), p.clone()));
        }
        for (i, p) in h.state_holder.iter().enumerate() {
            others.push((format!("/hooks/stateHolder/{i}"), p.clone()));
        }
    }
    for (name, s) in &c.m.settings {
        if let Some(p) = &s.pattern {
            others.push((format!("/settings/{name}/pattern"), p.clone()));
        }
    }
    for (block, map) in [
        ("capabilities", &c.m.deliver.capabilities),
        ("data", &c.m.deliver.data),
    ] {
        for (k, l) in map {
            for (i, p) in l.apis.iter().enumerate() {
                others.push((format!("/deliver/{block}/{k}/apis/{i}"), p.clone()));
            }
        }
    }
    for (k, r) in &c.m.deliver.reasons {
        for (i, p) in r.apis.iter().enumerate() {
            others.push((format!("/deliver/reasons/{k}/apis/{i}"), p.clone()));
        }
    }
    for (at, recipe) in all_recipes(c.m) {
        let mut found = Vec::new();
        for (i, step) in recipe.steps.iter().enumerate() {
            step_patterns(step, &format!("{at}/steps/{i}"), &mut found);
        }
        others.extend(found);
    }
    for (at, p) in others {
        compile(c, &p, &at);
    }
}

fn step_patterns(step: &Step, at: &str, out: &mut Vec<(String, String)>) {
    for action in step.actions() {
        match action {
            Action::Run(r) => {
                if let Some(p) = r.capture.as_ref().and_then(|x| x.pattern.as_ref()) {
                    out.push((format!("{at}/run/capture/pattern"), p.clone()));
                }
            }
            Action::Read(r) => {
                if let Some(p) = &r.pattern {
                    out.push((format!("{at}/read/pattern"), p.clone()));
                }
            }
            Action::Each(e) => {
                for (i, s) in e.steps.iter().enumerate() {
                    step_patterns(s, &format!("{at}/each/steps/{i}"), out);
                }
            }
            _ => {}
        }
    }
}

/// The settings every recipe and the form blocks declare, by name.
fn declared_settings(m: &Manifest) -> BTreeMap<String, (String, &crate::model::Setting)> {
    let mut out: BTreeMap<String, (String, &crate::model::Setting)> = m
        .settings
        .iter()
        .map(|(k, s)| (k.clone(), (format!("/settings/{k}"), s)))
        .collect();
    for (name, form) in forms(m) {
        for (k, s) in &form.settings {
            out.insert(k.clone(), (format!("/deliver/{name}/settings/{k}"), s));
        }
    }
    out
}

/// The setting names a text reads as `settings.<name>` or `settings["<name>"]`.
/// The settings an expression names.
fn setting_names(text: &str) -> Vec<String> {
    static PATTERN: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    let Some(re) = PATTERN
        .get_or_init(|| {
            regex::Regex::new(
                r#"\bsettings\s*(?:\.\s*([A-Za-z_][A-Za-z0-9_]*)|\[\s*["']([^"']+)["']\s*\])"#,
            )
            .ok()
        })
        .as_ref()
    else {
        return Vec::new();
    };
    re.captures_iter(text)
        .filter_map(|c| c.get(1).or_else(|| c.get(2)))
        .map(|m| m.as_str().to_owned())
        .collect()
}

/// The settings a template names: only its code (`{{ … }}`, `{% … %}`) reads them, so
/// `settings.gradle.kts` in its literal text is a file name, not a setting.
fn template_setting_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("{{").into_iter().chain(rest.find("{%")).min() {
        let close = if rest[open..].starts_with("{{") {
            "}}"
        } else {
            "%}"
        };
        let body = &rest[open + 2..];
        let end = body.find(close).unwrap_or(body.len());
        out.extend(setting_names(&body[..end]));
        rest = &body[end..];
    }
    out
}

#[cfg(test)]
mod setting_names_tests {
    use super::{setting_names, template_setting_names};

    #[test]
    fn literal_text_names_no_setting() {
        assert_eq!(
            template_setting_names("settings.gradle.kts"),
            Vec::<String>::new()
        );
        assert_eq!(
            template_setting_names("{{ settings.sdk }}/x and {% if settings['a b'] %}"),
            ["sdk", "a b"]
        );
        assert_eq!(setting_names("settings.sdk != ''"), ["sdk"]);
    }
}

fn settings(c: &mut Ctx<'_>) {
    let declared = declared_settings(c.m);
    for (name, (at, s)) in &declared {
        let secret_type = s.ty == SettingType::Secret;
        let secret_scope = s.scope == SettingScope::Secret;
        if secret_type != secret_scope || (secret_scope && s.default.is_some()) {
            c.error("pack/setting", at, &[("setting", name)]);
        }
    }
    let mut texts = inline_texts(c.m);
    let mut exprs = Vec::new();
    for (at, recipe) in all_recipes(c.m) {
        for (i, step) in recipe.steps.iter().enumerate() {
            step_exprs(step, &format!("{at}/steps/{i}"), &mut exprs);
        }
    }
    let template_files: Vec<String> = c
        .reached
        .iter()
        .filter(|p| c.templates.source(p).is_some() && p.as_str() != MANIFEST)
        .cloned()
        .collect();
    for path in template_files {
        let text = c.templates.source(&path).unwrap_or_default().to_owned();
        texts.push((format!("file:{path}"), text));
    }
    let named = texts
        .into_iter()
        .map(|(at, t)| (at, template_setting_names(&t)))
        .chain(exprs.into_iter().map(|(at, t)| (at, setting_names(&t))));
    for (at, names) in named {
        for name in names {
            match declared.get(&name) {
                None => setting_error(c, "pack/unknown-setting", &at, &name),
                Some((_, s)) if s.scope == SettingScope::Secret => {
                    setting_error(c, "pack/secret-out-of-env", &at, &name);
                }
                Some(_) => {}
            }
        }
    }
    for (at, recipe) in all_recipes(c.m) {
        for (i, step) in recipe.steps.iter().enumerate() {
            secret_refs(c, &declared, step, &format!("{at}/steps/{i}"));
        }
    }
}

fn setting_error(c: &mut Ctx<'_>, rule: &'static str, at: &str, name: &str) {
    match at.strip_prefix("file:") {
        Some(path) => c.push(
            Diagnostic::error(RuleId::new(rule))
                .at(path, None)
                .with("setting", name),
        ),
        None => c.error(rule, at, &[("setting", name)]),
    }
}

/// Every `{secret: <field>}` names a declared secret setting (FS-PACK-27).
fn secret_refs(
    c: &mut Ctx<'_>,
    declared: &BTreeMap<String, (String, &crate::model::Setting)>,
    step: &Step,
    at: &str,
) {
    if let Some(r) = &step.run {
        for (k, v) in &r.env {
            if let EnvValue::Secret { secret } = v {
                let p = format!("{at}/run/env/{k}");
                match declared.get(secret) {
                    None => c.error("pack/unknown-setting", &p, &[("setting", secret)]),
                    Some((_, s)) if s.scope != SettingScope::Secret => {
                        c.error("pack/setting", &p, &[("setting", secret)]);
                    }
                    Some(_) => {}
                }
            }
        }
    }
    if let Some(e) = &step.each {
        for (i, s) in e.steps.iter().enumerate() {
            secret_refs(c, declared, s, &format!("{at}/each/steps/{i}"));
        }
    }
}

/// Every recipe with its pointer, the pack's then each form's.
fn all_recipes(m: &Manifest) -> Vec<(String, &Recipe)> {
    let mut out: Vec<(String, &Recipe)> = m
        .recipes
        .iter()
        .map(|(id, r)| (format!("/recipes/{id}"), r))
        .collect();
    for (name, form) in forms(m) {
        out.extend(
            form.recipes
                .iter()
                .map(|(id, r)| (format!("/deliver/{name}/recipes/{id}"), r)),
        );
    }
    out
}

fn recipes(c: &mut Ctx<'_>) {
    let mut blocks: Vec<(String, &BTreeMap<String, Recipe>)> = vec![(String::new(), &c.m.recipes)];
    for (name, form) in forms(c.m) {
        blocks.push((format!("/deliver/{name}"), &form.recipes));
    }
    for (prefix, block) in blocks {
        let mut roles: BTreeMap<&str, &str> = BTreeMap::new();
        for (id, r) in block {
            let at = format!("{prefix}/recipes/{id}");
            if !ROLES.contains(&r.role.as_str()) {
                c.error(
                    "pack/unknown-role",
                    &format!("{at}/role"),
                    &[("role", &r.role)],
                );
            } else if r.role != "check" && roles.insert(&r.role, id).is_some() {
                c.error(
                    "pack/duplicate-id",
                    &format!("{at}/role"),
                    &[("role", &r.role)],
                );
            }
            for (i, step) in r.steps.iter().enumerate() {
                steps(c, step, &format!("{at}/steps/{i}"));
            }
        }
    }
    cycles(c);
}

fn steps(c: &mut Ctx<'_>, step: &Step, at: &str) {
    let actions = step.actions();
    if actions.len() != 1 {
        c.error("pack/step", at, &[("actions", &actions.len().to_string())]);
    }
    for action in actions {
        match action {
            Action::Run(r) => script(c, r, at),
            Action::Each(e) => {
                for (i, s) in e.steps.iter().enumerate() {
                    steps(c, s, &format!("{at}/each/steps/{i}"));
                }
            }
            Action::Call(id) => {
                let known = c.m.recipes.contains_key(id)
                    || forms(c.m).iter().any(|(_, f)| f.recipes.contains_key(id));
                if !known {
                    c.error(
                        "pack/unknown-recipe",
                        &format!("{at}/call"),
                        &[("recipe", id)],
                    );
                }
            }
            _ => {}
        }
    }
}

/// The pack path a text names as `{{ pack }}/<path>`, if it starts so.
fn pack_path(text: &str) -> Option<String> {
    let rest = text.trim_start().strip_prefix("{{")?;
    let rest = rest.trim_start().strip_prefix("pack")?;
    let rest = rest.trim_start().strip_prefix("}}")?;
    rest.strip_prefix('/').map(str::to_owned)
}

/// A pack file a step starts as a program is a POSIX shell script under `scripts/` (FS-PACK-36).
fn script(c: &mut Ctx<'_>, r: &crate::model::Run, at: &str) {
    let started = pack_path(&r.program).or_else(|| {
        if r.program == "sh" {
            r.args.first().and_then(|a| match a {
                Arg::Text(t) => pack_path(t),
                Arg::Spread { .. } => None,
            })
        } else {
            None
        }
    });
    let Some(path) = started else {
        return;
    };
    let is_script = path.starts_with("scripts/")
        && c.files
            .get(&path)
            .is_some_and(|b| b.starts_with(b"#!/bin/sh\n"));
    if !is_script {
        c.error("pack/script-kind", &format!("{at}/run"), &[("path", &path)]);
    }
}

fn calls(step: &Step, out: &mut Vec<String>) {
    if let Some(id) = &step.call {
        out.push(id.clone());
    }
    if let Some(e) = &step.each {
        for s in &e.steps {
            calls(s, out);
        }
    }
}

fn cycles(c: &mut Ctx<'_>) {
    let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, block) in std::iter::once(("", &c.m.recipes)).chain(
        forms(c.m)
            .into_iter()
            .map(|(n, f)| (n, &f.recipes))
            .collect::<Vec<_>>(),
    ) {
        for (id, r) in block {
            let mut out = Vec::new();
            for s in &r.steps {
                calls(s, &mut out);
            }
            graph.entry(id.clone()).or_default().extend(out);
        }
    }
    let mut reported = BTreeSet::new();
    for start in graph.keys() {
        let mut stack = vec![(start.clone(), vec![start.clone()])];
        while let Some((node, path)) = stack.pop() {
            for next in graph.get(&node).into_iter().flatten() {
                if next == start {
                    if reported.insert(start.clone()) {
                        c.error(
                            "pack/recipe-cycle",
                            &format!("/recipes/{start}"),
                            &[("recipes", &path.join(" → "))],
                        );
                    }
                } else if !path.contains(next) {
                    let mut p = path.clone();
                    p.push(next.clone());
                    stack.push((next.clone(), p));
                }
            }
        }
    }
}

fn hooks(c: &mut Ctx<'_>) {
    let Some(h) = &c.m.hooks else {
        return;
    };
    let scope = serde_json::json!({
        "pack": {"target": c.m.target, "version": c.m.version},
        "file": {"id": "x"},
    });
    let name = format!("{MANIFEST}#/hooks/dir");
    let ok = c
        .templates
        .render_inline(&name, &h.dir, &scope)
        .is_ok_and(|dir| dir.starts_with(&format!("native/{}/", c.m.target)) && inside(&dir));
    if !ok {
        c.error("pack/path-outside", "/hooks/dir", &[("dir", &h.dir)]);
    }
}

/// Pack files a manifest text names as `{{ pack }}/<path>` are reached; a path outside the pack is
/// refused.
fn pack_paths(c: &mut Ctx<'_>) {
    let mut texts = inline_texts(c.m);
    for (at, recipe) in all_recipes(c.m) {
        for (i, step) in recipe.steps.iter().enumerate() {
            if let Some(w) = &step.write
                && let Some(f) = &w.file
            {
                texts.push((format!("{at}/steps/{i}/write/file"), f.clone()));
            }
        }
    }
    for (at, text) in texts {
        let found = pack_path(&text).or_else(|| {
            if at.ends_with("/write/file") {
                Some(text.clone())
            } else {
                None
            }
        });
        let Some(path) = found else {
            continue;
        };
        let path = path
            .split("{{")
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        if path.is_empty() {
            continue;
        }
        if !inside(path) {
            c.error("pack/path-outside", &at, &[("path", path)]);
        } else if c.files.contains_key(path) {
            c.reached.insert(path.to_owned());
        } else {
            let prefix = format!("{path}/");
            let under: Vec<String> = c
                .files
                .keys()
                .filter(|k| k.starts_with(&prefix))
                .cloned()
                .collect();
            if under.is_empty() {
                c.error("pack/missing-file", &at, &[("path", path)]);
            }
            c.reached.extend(under);
        }
    }
}

fn unused(c: &mut Ctx<'_>) {
    let unreached: Vec<String> = c
        .files
        .keys()
        .filter(|p| !c.reached.contains(*p))
        .cloned()
        .collect();
    for path in unreached {
        c.push(
            Diagnostic::warning(RuleId::new("pack/unused-file"))
                .at(path.clone(), None)
                .with("path", path),
        );
    }
}

/// A code rule (FS-PACK-24).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeRule {
    /// Unique across the pack.
    pub id: String,
    /// The statement the implementer writes under.
    pub statement: String,
    /// A pattern that must not match.
    pub pattern: String,
    /// The unit kinds it applies to; every kind when absent.
    #[serde(default)]
    pub units: Option<Vec<String>>,
}

/// Reads a YAML data file of the pack strictly.
fn yaml<T: serde::de::DeserializeOwned>(c: &mut Ctx<'_>, path: &str) -> Option<T> {
    let text = std::str::from_utf8(c.files.get(path)?).ok()?.to_owned();
    let source = sherpa_text::read(&text, path);
    if !source.diagnostics.is_empty() {
        c.out.extend(
            source
                .diagnostics
                .into_iter()
                .map(sherpa_ir::load::yaml_rule),
        );
        return None;
    }
    match serde_json::from_value(source.root?.to_json()) {
        Ok(v) => Some(v),
        Err(e) => {
            c.push(
                Diagnostic::error(RuleId::new("pack/deserialize"))
                    .at(path, None)
                    .with("reason", e.to_string()),
            );
            None
        }
    }
}

fn code_rules(c: &mut Ctx<'_>) {
    let Some(path) = c.m.rules.clone() else {
        return;
    };
    let Some(rules) = yaml::<Vec<CodeRule>>(c, &path) else {
        return;
    };
    let mut seen = BTreeSet::new();
    for r in &rules {
        if !seen.insert(r.id.clone()) {
            c.push(
                Diagnostic::error(RuleId::new("pack/duplicate-id"))
                    .at(path.clone(), None)
                    .with("id", r.id.clone()),
            );
        }
        if regex::Regex::new(&format!("(?m){}", r.pattern)).is_err() {
            c.push(
                Diagnostic::error(RuleId::new("pack/regex"))
                    .at(path.clone(), None)
                    .with("pattern", r.pattern.clone()),
            );
        }
    }
}

fn architecture(c: &mut Ctx<'_>) {
    let Some(path) = c.m.architecture.clone() else {
        return;
    };
    let Some(table) = yaml::<BTreeMap<String, Vec<String>>>(c, &path) else {
        return;
    };
    let models: BTreeSet<&str> =
        c.m.units
            .iter()
            .filter(|u| u.writer == Writer::Model)
            .map(|u| u.id.as_str())
            .collect();
    let unknown: Vec<String> = table
        .keys()
        .filter(|k| !models.contains(k.as_str()))
        .cloned()
        .collect();
    for kind in unknown {
        c.push(
            Diagnostic::error(RuleId::new("pack/architecture"))
                .at(path.clone(), None)
                .with("kind", kind),
        );
    }
}
