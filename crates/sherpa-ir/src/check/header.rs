//! Checks every kind shares: origins (FS-IR-13, FS-IR-14), the ladder and profiles (FS-IR-77…79),
//! assets and string catalogues (FS-IR-80, FS-IR-49), platform words (FS-IR-81), variances (FS-IR-82),
//! unused requirements and pins (FS-IR-66, FS-IR-67).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sherpa_base::Hash;

use super::Checker;
use crate::hash::{interface_hash, interface_of};
use crate::model::common::Origin;
use crate::model::header::{AssetFormat, Header, Pin, Rung, Status};
use crate::model::{IrFile, Kind};
use crate::names::find;
use crate::profile::{self, Profile};
use crate::report::join;

/// Words that name a platform; none may appear in neutral prose or IDs (FS-IR-81). Packs add patterns.
const PLATFORM_WORDS: [&str; 14] = [
    "android", "appkit", "compose", "gradle", "ios", "ipad", "iphone", "jetpack", "kotlin",
    "macos", "swift", "swiftui", "uikit", "xcode",
];

pub(crate) fn check(c: &mut Checker<'_>) {
    let data = c.entry.data.clone();
    origins(c, &data);
    top_level_origins(c, &data);
    ladder(c, &data);
    assets(c);
    platform_words(c, &data, "");
    variances(c, &data);
}

/// Every top-level and every provided element has an `origin` (FS-IR-13).
fn top_level_origins(c: &mut Checker<'_>, data: &Value) {
    const LISTS: [&str; 16] = [
        "types",
        "lifecycles",
        "errors",
        "events",
        "operations",
        "useCases",
        "screens",
        "scenarios",
        "nonFunctional",
        "discretion",
        "hooks",
        "features",
        "wiring",
        "navigation",
        "entries",
        "routes",
    ];
    let check_item = |c: &mut Checker<'_>, at: String, item: &Value| {
        // A tagged element (`{entity: {...}}`) carries its keys one level down.
        let (at, element) = match item.as_object() {
            Some(m) if m.len() == 1 && !m.contains_key("id") => {
                let Some((k, v)) = m.iter().next() else {
                    return;
                };
                (join(&at, k), v)
            }
            _ => (at, item),
        };
        let has = element
            .get("origin")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty());
        if element.get("id").is_some() && !has {
            c.error("schema/required", &at, &[("property", "origin")]);
        }
    };
    let Some(map) = data.as_object() else { return };
    for (key, value) in map {
        match (key.as_str(), value) {
            ("navigation", Value::Object(nav)) => {
                for (sub, list) in nav {
                    for (i, item) in list.as_array().into_iter().flatten().enumerate() {
                        check_item(c, join(&join("/navigation", sub), i), item);
                    }
                }
            }
            ("entry", item @ Value::Object(_)) => check_item(c, "/entry".to_owned(), item),
            (k, Value::Array(items)) if LISTS.contains(&k) => {
                for (i, item) in items.iter().enumerate() {
                    check_item(c, join(&format!("/{k}"), i), item);
                }
            }
            _ => {}
        }
    }
}

/// FS-IR-14: each origin item names what exists. Frozen files are not checked against a later brief.
fn origins(c: &mut Checker<'_>, data: &Value) {
    if c.entry.ir.header().status == Status::Frozen {
        return;
    }
    let header = c.entry.ir.header();
    let citations: BTreeSet<String> = header.citations.iter().map(|x| x.id.clone()).collect();
    let assumptions: BTreeSet<String> = header.assumptions.iter().map(|x| x.id.clone()).collect();
    let own = super::feature_ids(data);
    let mut found = Vec::new();
    collect_origins(data, "", &mut found);
    for (pointer, item) in found {
        let Ok(origin) = serde_json::from_value::<Origin>(item) else {
            continue;
        };
        let known = match &origin {
            Origin::Brief(id) => c.context.brief.as_ref().is_none_or(|s| s.contains(id)),
            Origin::Decision(id) => c.context.decisions.as_ref().is_none_or(|s| s.contains(id)),
            Origin::Rule(id) => c.context.rules.as_ref().is_none_or(|s| s.contains(id)),
            Origin::Citation(id) => citations.contains(id),
            Origin::Assumption(id) => assumptions.contains(id),
            Origin::Inference(refs) => refs.iter().all(|r| {
                own.contains(r)
                    || r.split_once('.').is_some_and(|(alias, name)| {
                        c.provider(alias).is_some_and(|p| find(p, name).is_some())
                    })
            }),
        };
        if !known {
            c.error("ir/origin/unknown", &pointer, &[]);
        }
    }
}

fn collect_origins(v: &Value, pointer: &str, out: &mut Vec<(String, Value)>) {
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                let at = join(pointer, k);
                if k == "origin"
                    && let Value::Array(items) = child
                {
                    for (i, item) in items.iter().enumerate() {
                        out.push((join(&at, i), item.clone()));
                    }
                    continue;
                }
                collect_origins(child, &at, out);
            }
        }
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, child)| collect_origins(child, &join(pointer, i), out)),
        _ => {}
    }
}

const RUNGS: [Rung; 5] = [Rung::L0, Rung::L1, Rung::L2, Rung::L3, Rung::L4];

/// FS-IR-77…79: an element above L0 justifies every lower rung; profile annotations are declared,
/// known and on an element the profile applies to.
fn ladder(c: &mut Checker<'_>, data: &Value) {
    let header = c.entry.ir.header().clone();
    let own = super::feature_ids(data);
    for (i, entry) in header.ladder.iter().enumerate() {
        let at = join("/ladder", i);
        if let Some(el) = &entry.element
            && !own.contains(el)
        {
            c.error(
                "ir/ref/unresolved",
                &join(&at, "element"),
                &[("name", el), ("expected", "element")],
            );
        }
        let below: BTreeSet<Rung> = RUNGS.iter().copied().filter(|r| *r < entry.rung).collect();
        let given: Vec<Rung> = entry.rejected.iter().map(|r| r.rung).collect();
        let given_set: BTreeSet<Rung> = given.iter().copied().collect();
        if given_set != below || given.len() != below.len() {
            c.error("ir/ladder/justification", &join(&at, "rejected"), &[]);
        }
    }
    if header.kind == Kind::Port
        && !header
            .ladder
            .iter()
            .any(|e| e.element.is_none() && e.rung == Rung::L4)
    {
        c.error(
            "ir/ladder/justification",
            "/ladder",
            &[("reason", "a port sits at L4")],
        );
    }
    let mut annotated = Vec::new();
    collect_annotations(data, "", &mut annotated);
    for (pointer, element_id, profile_id) in annotated {
        let at = join(
            &join(&join(&pointer, "annotations"), "profiles"),
            &profile_id,
        );
        let Some(declared) = header.profiles.iter().find(|p| p.id == profile_id) else {
            c.error(
                "ir/ladder/unknown-profile",
                &at,
                &[("profile", &profile_id), ("reason", "not declared")],
            );
            continue;
        };
        let Some((profile, _)) =
            profile::resolve(c.context.root.as_deref(), &profile_id, declared.version)
        else {
            c.error(
                "ir/ladder/unknown-profile",
                &at,
                &[("profile", &profile_id)],
            );
            continue;
        };
        let container = pointer.rsplit('/').nth(1).unwrap_or_default();
        let kind = container.strip_suffix('s').unwrap_or(container);
        if !profile.applies_to.iter().any(|k| k == kind) {
            c.error("ir/ladder/applies-to", &at, &[("profile", &profile_id)]);
            continue;
        }
        let justified = header
            .ladder
            .iter()
            .any(|e| e.element.as_deref() == Some(element_id.as_str()) && e.rung == Rung::L1);
        if !justified {
            c.error(
                "ir/ladder/justification",
                &pointer,
                &[("element", &element_id), ("rung", "L1")],
            );
        }
        let annotation = data.pointer(&at).cloned().unwrap_or(Value::Null);
        annotation_rules(c, &at, &header, &profile, &annotation);
    }
}

/// FS-IR-84: the file and the interfaces of every file it resolves to fit the implementer's context.
pub(super) fn size(c: &mut Checker<'_>) {
    let Some(limit) = c.context.context_tokens else {
        return;
    };
    let mut resolved = BTreeMap::new();
    super::cache::providers(c.links, &c.entry.ir.header().id, &mut resolved);
    let interfaces: u64 = resolved
        .values()
        .map(|e| sherpa_base::estimate_tokens(&interface_of(&e.data).to_string()))
        .sum();
    let estimate = sherpa_base::estimate_tokens(&c.entry.text) + interfaces;
    if estimate > limit {
        c.error(
            "ir/size/context",
            "",
            &[
                ("estimate", &estimate.to_string()),
                ("limit", &limit.to_string()),
            ],
        );
    }
}

/// FS-IR-79: the annotation is valid against its profile's schema, its inputs are present and its
/// constraints hold.
fn annotation_rules(
    c: &mut Checker<'_>,
    at: &str,
    header: &Header,
    profile: &Profile,
    annotation: &Value,
) {
    let valid =
        jsonschema::validator_for(&profile.annotation).is_ok_and(|v| v.is_valid(annotation));
    if !valid {
        c.error("ir/ladder/annotation", at, &[("profile", &profile.id)]);
        return;
    }
    let mut inputs = Vec::new();
    for input in &profile.inputs {
        let asset = header.assets.iter().find(|a| a.format == input.format);
        let file = asset.and_then(|a| {
            let root = c.context.root.as_ref()?;
            let text = std::fs::read_to_string(root.join(&a.path)).ok()?;
            serde_json::from_str::<Value>(&text).ok()
        });
        let Some(file) = file else {
            c.error(
                "ir/ladder/input",
                at,
                &[("profile", &profile.id), ("input", &input.id)],
            );
            return;
        };
        inputs.push((input.id.clone(), profile::dtcg_tokens(&file)));
    }
    for constraint in &profile.constraints {
        if !holds(profile, constraint, annotation, &inputs) {
            c.error(
                "ir/ladder/constraint",
                at,
                &[("profile", &profile.id), ("constraint", &constraint.id)],
            );
        }
    }
}

/// The annotation's fields as a record: each simple property of its schema, optional unless required.
fn annotation_fields(schema: &Value) -> Vec<(String, sherpa_expr::Ty)> {
    use sherpa_expr::Ty;
    let required: BTreeSet<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map_or_else(BTreeSet::new, |r| {
            r.iter().filter_map(Value::as_str).collect()
        });
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    props
        .iter()
        .filter_map(|(name, p)| {
            let ty = match p.get("type").and_then(Value::as_str)? {
                "string" => Ty::STRING,
                "integer" => Ty::INT,
                "number" => Ty::DOUBLE,
                "boolean" => Ty::BOOL,
                _ => return None,
            };
            let ty = if required.contains(name.as_str()) {
                ty
            } else {
                Ty::optional(ty)
            };
            Some((name.clone(), ty))
        })
        .collect()
}

/// Whether a profile constraint holds: the annotation is a record of its schema's simple
/// properties, each input a map from token type to token paths. A constraint that does not check
/// or evaluate does not hold.
fn holds(
    profile: &Profile,
    constraint: &profile::Constraint,
    annotation: &Value,
    inputs: &[(String, BTreeMap<String, Vec<String>>)],
) -> bool {
    use sherpa_expr::{Expected, ExprEnv, Key, Record, Schema, Scope, Ty, Val};
    let fields = annotation_fields(&profile.annotation);
    let mut schema = Schema::default();
    schema
        .records
        .insert("Annotation".into(), Record { fields });
    let tokens = Ty::Map(Box::new(Ty::STRING), Box::new(Ty::list(Ty::STRING)));
    let scope = inputs.iter().fold(
        Scope::new().with("annotation", Ty::Record("Annotation".into())),
        |s, (id, _)| s.with(id, tokens.clone()),
    );
    let Ok(value) = sherpa_expr::from_wire(annotation, &Ty::Record("Annotation".into()), &schema)
    else {
        return false;
    };
    let mut vars = vec![("annotation".to_owned(), value)];
    for (id, by_type) in inputs {
        let map = by_type
            .iter()
            .map(|(t, paths)| {
                (
                    Key::String(t.clone()),
                    Val::List(paths.iter().map(|p| Val::String(p.clone())).collect()),
                )
            })
            .collect();
        vars.push((id.clone(), Val::Map(map)));
    }
    let env = ExprEnv::new(schema);
    env.check(&constraint.expr, &scope, &Expected::Is(Ty::BOOL))
        .ok()
        .and_then(|checked| env.eval(&checked, vars).ok())
        == Some(Val::Bool(true))
}

fn collect_annotations(v: &Value, pointer: &str, out: &mut Vec<(String, String, String)>) {
    match v {
        Value::Object(m) => {
            if let (Some(Value::String(id)), Some(Value::Object(profiles))) = (
                m.get("id"),
                m.get("annotations").and_then(|a| a.get("profiles")),
            ) {
                for name in profiles.keys() {
                    out.push((pointer.to_owned(), id.clone(), name.clone()));
                }
            }
            for (k, child) in m {
                if k != "annotations" {
                    collect_annotations(child, &join(pointer, k), out);
                }
            }
        }
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, child)| collect_annotations(child, &join(pointer, i), out)),
        _ => {}
    }
}

/// FS-IR-80: an asset exists with its hash; FS-IR-49: a catalogue has a row per key in every language,
/// with the placeholders its key declares.
fn assets(c: &mut Checker<'_>) {
    let Some(root) = c.context.root.clone() else {
        return;
    };
    let header = c.entry.ir.header().clone();
    for (i, asset) in header.assets.iter().enumerate() {
        let at = join("/assets", i);
        let Ok(bytes) = std::fs::read(root.join(&asset.path)) else {
            c.error(
                "ir/asset/missing",
                &join(&at, "path"),
                &[("path", &asset.path)],
            );
            continue;
        };
        let actual = format!("sha256:{}", Hash::of_bytes(&bytes));
        let actual = actual
            .strip_prefix("sha256:sha256:")
            .map_or(actual.clone(), |h| format!("sha256:{h}"));
        if actual != asset.hash {
            c.error("ir/asset/hash", &join(&at, "hash"), &[("actual", &actual)]);
            continue;
        }
        if asset.format == AssetFormat::Strings
            && let IrFile::Feature(f) = &c.entry.ir
            && let Some(strings) = f
                .body
                .strings
                .as_ref()
                .filter(|s| s.catalog == asset.meta.id)
        {
            let keys: BTreeMap<String, BTreeSet<String>> = strings
                .keys
                .iter()
                .map(|k| (k.id.clone(), k.args.iter().cloned().collect()))
                .collect();
            let source = strings.language.clone();
            catalogue(c, &at, &String::from_utf8_lossy(&bytes), &keys, &source);
        }
    }
}

fn catalogue(
    c: &mut Checker<'_>,
    at: &str,
    text: &str,
    keys: &BTreeMap<String, BTreeSet<String>>,
    source: &str,
) {
    let rows = parse_csv(text);
    let Some((head, body)) = rows.split_first() else {
        c.error("ir/strings/missing", at, &[("reason", "empty catalogue")]);
        return;
    };
    let languages: Vec<&str> = head.iter().skip(1).map(String::as_str).collect();
    let mut by_key: BTreeMap<&str, &Vec<String>> = BTreeMap::new();
    for row in body {
        if let Some(k) = row.first() {
            by_key.insert(k, row);
            if !keys.contains_key(k) {
                c.warning("ir/strings/undeclared", at, &[("key", k)]);
            }
        }
    }
    for (key, args) in keys {
        for (li, lang) in languages.iter().enumerate() {
            let cell = by_key
                .get(key.as_str())
                .and_then(|r| r.get(li + 1))
                .filter(|t| !t.is_empty());
            match cell {
                None if *lang == source => c.error(
                    "ir/strings/missing",
                    at,
                    &[("key", key), ("language", lang)],
                ),
                None => c.warning(
                    "ir/strings/missing",
                    at,
                    &[("key", key), ("language", lang)],
                ),
                Some(text) => {
                    if placeholders(text) != *args {
                        c.error(
                            "ir/strings/placeholders",
                            at,
                            &[("key", key), ("language", lang)],
                        );
                    }
                }
            }
        }
    }
}

fn placeholders(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        out.insert(after[..close].to_owned());
        rest = &after[close + 1..];
    }
    out
}

/// RFC 4180 rows: commas, double-quoted fields with `""` escapes, LF or CRLF line ends.
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match (quoted, ch) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (false, '"') if field.is_empty() => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (_, _) => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// FS-IR-81: no platform word in IDs, titles, descriptions, rationales, reasons or purposes, outside
/// marks, `app.targets` and `implementations`.
fn platform_words(c: &mut Checker<'_>, v: &Value, pointer: &str) {
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                let at = join(pointer, k);
                match k.as_str() {
                    "marks" | "implementations" | "targets" | "path" | "module" | "requires"
                    | "provides" | "expr" | "guard" | "value" | "initial" | "with" | "params"
                    | "assign" => {}
                    "id" | "title" | "description" | "rationale" | "reason" | "statement" => {
                        if let Value::String(text) = child
                            && let Some(word) = platform_word(text)
                        {
                            c.error("ir/ladder/platform-name", &at, &[("word", &word)]);
                        }
                    }
                    "purpose" => {
                        for (lang, text) in child.as_object().into_iter().flatten() {
                            if let Some(word) = text.as_str().and_then(platform_word) {
                                c.error(
                                    "ir/ladder/platform-name",
                                    &join(&at, lang),
                                    &[("word", &word)],
                                );
                            }
                        }
                    }
                    _ => platform_words(c, child, &at),
                }
            }
        }
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, child)| platform_words(c, child, &join(pointer, i))),
        _ => {}
    }
}

/// The first platform word of `text`, its words split at non-letters and at lower-to-upper changes.
fn platform_word(text: &str) -> Option<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut prev_lower = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            if ch.is_uppercase() && prev_lower && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            prev_lower = ch.is_lowercase();
            word.push(ch);
        } else {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            prev_lower = false;
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
        .into_iter()
        .map(|w| w.to_lowercase())
        .find(|w| PLATFORM_WORDS.contains(&w.as_str()))
}

/// FS-IR-82: a variance names an element of the file.
fn variances(c: &mut Checker<'_>, data: &Value) {
    let own = super::feature_ids(data);
    let variances = c.entry.ir.header().variances.clone();
    for (i, v) in variances.iter().enumerate() {
        if !own.contains(&v.element) {
            c.error(
                "ir/ref/unresolved",
                &join(&join("/variances", i), "element"),
                &[("name", &v.element), ("expected", "element")],
            );
        }
    }
}

/// After the body: requirements nothing names (FS-IR-67), and pins (FS-IR-66).
pub(crate) fn check_usage(c: &mut Checker<'_>) {
    let header = c.entry.ir.header().clone();
    let id = header.id.clone();
    for (i, req) in header.requires.iter().enumerate() {
        let at = join("/requires", i);
        let names: Vec<String> = c
            .used
            .iter()
            .filter(|(a, n)| *a == req.alias && !n.is_empty())
            .map(|(_, n)| n.clone())
            .collect();
        let used = c.used.iter().any(|(a, _)| *a == req.alias);
        if !used && !c.links.failed(&id, &req.alias) {
            c.warning("ir/link/unused", &at, &[("alias", &req.alias)]);
        }
        let Some(resolution) = c.links.get(&id, &req.alias) else {
            continue;
        };
        let Some(expected) =
            pin_interface(&resolution.provider.ir, &resolution.provider.data, &names)
        else {
            continue;
        };
        let pinned = req
            .pinned
            .as_ref()
            .map(|p| (p.version, p.interface.clone()));
        c.pins.insert(
            req.alias.clone(),
            Pin {
                version: resolution.version,
                interface: expected.clone(),
            },
        );
        if pinned != Some((resolution.version, expected)) {
            c.error(
                "ir/link/pin",
                &join(&at, "pinned"),
                &[
                    ("ir", &req.ir),
                    ("version", &resolution.version.to_string()),
                ],
            );
        }
    }
}

/// The pin's interface hash: the interfaces of the provider's named elements, in ID order (FS-IR-66).
#[must_use]
pub fn pin_interface(provider: &IrFile, data: &Value, names: &[String]) -> Option<String> {
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    sorted.dedup();
    let mut items = Vec::new();
    for name in sorted {
        let element = data.pointer(&find(provider, name)?.pointer)?;
        items.push(Value::Array(vec![
            Value::String(name.clone()),
            interface_of(element),
        ]));
    }
    interface_hash(&Value::Array(items))
        .ok()
        .map(|h| h.to_string())
}
