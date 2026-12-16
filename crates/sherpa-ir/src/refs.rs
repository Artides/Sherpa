//! Where an element of an IR is named (`refsOf`, src/core/ir/rename.ts): its declaration, the references in its file and in
//! the files that require it, and the prose. Only a top-level element: an item of a file's collections.

use crate::js::{Part, arr, i, k};
use crate::workspace::{IrFile, Workspace};
use serde_json::{Value as Json, json};
use std::path::Path;

const PROSE: &[&str] = &[
    "title",
    "description",
    "rationale",
    "statement",
    "reason",
    "question",
    "text",
    "summary",
];
const SKIP: &[&str] = &["origin", "annotations", "snapshot"];
const COLLECTIONS: &[&[&str]] = &[
    &["types"],
    &["errors"],
    &["events"],
    &["stateMachines"],
    &["operations"],
    &["useCases"],
    &["screens"],
    &["hooks"],
    &["navigation", "entries"],
    &["navigation", "exits"],
];

fn word_char(u: u16) -> bool {
    u < 128 && ((u as u8).is_ascii_alphanumeric() || u == u16::from(b'_'))
}

/// `word(name).test(text)`: the name as a whole word, not part of a longer name, not a member after a dot.
pub fn has_word(text: &str, name: &str) -> bool {
    let t: Vec<u16> = text.encode_utf16().collect();
    let n: Vec<u16> = name.encode_utf16().collect();
    if n.len() > t.len() {
        return false;
    }
    (0..=t.len() - n.len()).any(|at| {
        t[at..at + n.len()] == n[..]
            && (at == 0 || !(word_char(t[at - 1]) || t[at - 1] == u16::from(b'.')))
            && t.get(at + n.len()).is_none_or(|u| !word_char(*u))
    })
}

fn walk(
    value: &Json,
    path: &mut Vec<Part>,
    prose: bool,
    visit: &mut dyn FnMut(&str, &[Part], bool),
) {
    match value {
        Json::String(s) => visit(s, path, prose),
        Json::Array(a) => {
            for (n, v) in a.iter().enumerate() {
                path.push(i(n));
                walk(v, path, prose, visit);
                path.pop();
            }
        }
        Json::Object(o) => {
            for (key, item) in sherpa_js::js_entries(o) {
                if SKIP.contains(&key.as_str()) {
                    continue;
                }
                path.push(k(key));
                walk(item, path, prose || PROSE.contains(&key.as_str()), visit);
                path.pop();
            }
        }
        _ => {}
    }
}

fn get_in<'a>(data: &'a Json, path: &[&str]) -> Option<&'a Json> {
    let mut v = Some(data);
    for key in path {
        v = match v {
            Some(Json::Object(o)) => o.get(*key),
            _ => None,
        };
    }
    v
}

/// The path of the element's declaration, when it is a top-level element of the file.
fn declaration_of(file: &IrFile, element: &str) -> Option<Vec<Part>> {
    for collection in COLLECTIONS {
        let items = arr(get_in(file.data(), collection));
        if let Some(n) = items.iter().position(|e| {
            crate::js::truthy(Some(e)) && crate::js::is(crate::js::at(e, "id"), element)
        }) {
            let mut p: Vec<Part> = collection.iter().map(|c| k(c)).collect();
            p.push(i(n));
            return Some(p);
        }
    }
    if crate::js::is(crate::js::get(file.get("stateMachine"), "id"), element) {
        return Some(vec![k("stateMachine")]);
    }
    None
}

fn part_json(p: &Part) -> Json {
    match p {
        Part::Key(s) => json!(s),
        Part::Index(n) => sherpa_js::json_number(*n),
    }
}

fn reference(f: &IrFile, path: &[Part], kind: &str, text: &str) -> Json {
    let line = sherpa_schema::range_at(&f.source.doc, path)
        .pointer("/start/line")
        .and_then(Json::as_f64)
        .unwrap_or(0.0)
        + 1.0;
    json!({
        "file": f.path,
        "ir": f.id,
        "path": path.iter().map(part_json).collect::<Vec<_>>(),
        "line": sherpa_js::json_number(line),
        "kind": kind,
        "frozen": crate::js::is(f.get("status"), "frozen"),
        "text": text,
    })
}

/// The files that require this IR, with the alias they name it by and the index of the requirement.
fn dependents_of(
    ws: &Workspace,
    id: &str,
) -> Result<Vec<(std::rc::Rc<IrFile>, String, usize)>, String> {
    let mut out = Vec::new();
    for f in &ws.files {
        for (index, r) in arr(f.get("requires")).iter().enumerate() {
            if r.is_null() {
                return Err("Cannot read properties of null (reading 'ir')".into());
            }
            if crate::js::is(crate::js::at(r, "ir"), id) && f.id != id {
                let alias = match crate::js::at(r, "as") {
                    None | Some(Json::Null) => String::new(),
                    other => crate::js::text(other),
                };
                out.push((f.clone(), alias, index));
            }
        }
    }
    Ok(out)
}

/// `refsOf`: `{ir, element, declaration, references}`.
pub fn refs_of(ws: &Workspace, id: &str, element: &str) -> Result<Json, String> {
    let file = ws.file(id).ok_or_else(|| format!("there is no IR {id}"))?;
    let declared = declaration_of(&file, element);
    let mut references = Vec::new();
    walk(
        file.data(),
        &mut Vec::new(),
        false,
        &mut |text, path, prose| {
            if let Some(d) = &declared
                && path.len() == d.len() + 1
                && path.last() == Some(&k("id"))
                && d.iter().zip(path).all(|(a, b)| a == b)
            {
                return;
            }
            if has_word(text, element) {
                references.push(reference(
                    &file,
                    path,
                    if prose { "prose" } else { "reference" },
                    text,
                ));
            }
        },
    );
    for (dependent, alias, index) in dependents_of(ws, id)? {
        let requirement = arr(dependent.get("requires"))
            .get(index)
            .cloned()
            .unwrap_or(json!({}));
        for (j, u) in arr(crate::js::at(&requirement, "uses")).iter().enumerate() {
            if u.as_str() == Some(element) {
                references.push(reference(
                    &dependent,
                    &[k("requires"), i(index), k("uses"), i(j)],
                    "dependent",
                    element,
                ));
            }
        }
        let aliased = format!("{alias}.{element}");
        walk(
            dependent.data(),
            &mut Vec::new(),
            false,
            &mut |text, path, prose| {
                if path.first() == Some(&k("requires")) {
                    return;
                }
                if has_word(text, &aliased) || (prose && has_word(text, element)) {
                    references.push(reference(
                        &dependent,
                        path,
                        if prose { "prose" } else { "dependent" },
                        text,
                    ));
                }
            },
        );
    }
    let declaration = match &declared {
        Some(d) => {
            let mut p = d.clone();
            p.push(k("id"));
            reference(&file, &p, "declaration", element)
        }
        None => Json::Null,
    };
    Ok(json!({"ir": id, "element": element, "declaration": declaration, "references": references}))
}

// The rename (renameElement): made by the engine for its own steps (S1-18), never by a person.

/// A refusal with its rule (`RenameRefused`): the message is `<rule>: <text>`.
#[derive(Debug)]
pub struct Refused {
    pub rule: Option<String>,
    pub message: String,
}

impl Refused {
    fn rule(rule: &str, text: String) -> Refused {
        Refused {
            rule: Some(rule.into()),
            message: format!("{rule}: {text}"),
        }
    }
}

impl From<String> for Refused {
    fn from(message: String) -> Refused {
        Refused {
            rule: None,
            message,
        }
    }
}

/// `text.replace(word(name), with)`: every whole-word occurrence, left to right.
pub fn replace_word(text: &str, name: &str, with: &str) -> String {
    let t: Vec<u16> = text.encode_utf16().collect();
    let n: Vec<u16> = name.encode_utf16().collect();
    let w: Vec<u16> = with.encode_utf16().collect();
    let mut out = Vec::with_capacity(t.len());
    let mut at = 0;
    while at < t.len() {
        let hit = at + n.len() <= t.len()
            && !n.is_empty()
            && t[at..at + n.len()] == n[..]
            && (at == 0 || !(word_char(t[at - 1]) || t[at - 1] == u16::from(b'.')))
            && t.get(at + n.len()).is_none_or(|u| !word_char(*u));
        if hit {
            out.extend_from_slice(&w);
            at += n.len();
        } else {
            out.push(t[at]);
            at += 1;
        }
    }
    String::from_utf16_lossy(&out)
}

fn path_text(path: &[Part]) -> String {
    path.iter()
        .map(|p| crate::js::text(Some(&part_json(p))))
        .collect::<Vec<_>>()
        .join("/")
}

type Sets = Vec<(String, Vec<(Vec<Part>, String, String)>)>;

fn local_id(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic()) && c.all(|x| x.is_ascii_alphanumeric())
}

fn plan_rename(
    ws: &Workspace,
    id: &str,
    from: &str,
    to: &str,
) -> Result<(Sets, Vec<Json>), Refused> {
    let file = ws.file(id).ok_or_else(|| format!("there is no IR {id}"))?;
    let frozen = |f: &IrFile| crate::js::is(f.get("status"), "frozen");
    if frozen(&file) {
        return Err(Refused::rule(
            "rename/frozen",
            format!(
                "{id} {} is frozen: a frozen file never changes; \"sherpa ir bump {id} <level>\" opens a new version to rename in",
                file.version
            ),
        ));
    }
    if !local_id(to) {
        return Err(Refused::rule(
            "rename/name",
            format!("{to} is not an element ID: a letter, then letters and digits"),
        ));
    }
    if from == to {
        return Err(Refused::rule(
            "rename/name",
            format!("{from} is already its name"),
        ));
    }
    let Some(declared) = declaration_of(&file, from) else {
        return Err(Refused::rule(
            "rename/not-element",
            format!(
                "{from} is not a top-level element of {id} (a type, an error, an event, a state machine, an operation, a use case, a screen, a hook, an entry or an exit)"
            ),
        ));
    };
    let mut taken = Vec::new();
    let mut nested = Vec::new();
    walk(
        file.data(),
        &mut Vec::new(),
        false,
        &mut |text, path, prose| {
            if !prose && has_word(text, to) {
                taken.push(path_text(path));
            }
        },
    );
    walk(file.data(), &mut Vec::new(), false, &mut |text, path, _| {
        if path.last() == Some(&k("id")) && text == from && path.len() != declared.len() + 1 {
            nested.push(path_text(path));
        }
    });
    if !taken.is_empty() {
        let at: Vec<_> = taken.iter().take(3).cloned().collect();
        return Err(Refused::rule(
            "rename/collision",
            format!("{to} is already a name in {id} (at {})", at.join(", ")),
        ));
    }
    if !nested.is_empty() {
        let at: Vec<_> = nested.iter().take(3).cloned().collect();
        return Err(Refused::rule(
            "rename/ambiguous",
            format!(
                "{from} also names something below the top level of {id} (at {}): its references cannot be told apart",
                at.join(", ")
            ),
        ));
    }
    let mut sets: Sets = Vec::new();
    let add =
        |sets: &mut Sets, f: &IrFile, path: Vec<Part>, before: String, value: String| match sets
            .iter_mut()
            .find(|(p, _)| *p == f.path)
        {
            Some((_, list)) => list.push((path, before, value)),
            None => sets.push((f.path.clone(), vec![(path, before, value)])),
        };
    let mut prose = Vec::new();
    let mut own = Vec::new();
    walk(
        file.data(),
        &mut Vec::new(),
        false,
        &mut |text, path, is_prose| {
            if !has_word(text, from) {
                return;
            }
            if is_prose {
                let mut r = reference(&file, path, "prose", text);
                r["frozen"] = json!(false);
                prose.push(r);
            } else {
                own.push((
                    path.to_vec(),
                    text.to_string(),
                    replace_word(text, from, to),
                ));
            }
        },
    );
    for (path, before, value) in own {
        add(&mut sets, &file, path, before, value);
    }
    for (dependent, alias, index) in dependents_of(ws, id)? {
        let mut edits: Vec<(Vec<Part>, String, String)> = Vec::new();
        let requirement = arr(dependent.get("requires"))
            .get(index)
            .cloned()
            .unwrap_or(json!({}));
        for (j, u) in arr(crate::js::at(&requirement, "uses")).iter().enumerate() {
            if u.as_str() == Some(from) {
                edits.push((
                    vec![k("requires"), i(index), k("uses"), i(j)],
                    from.to_string(),
                    to.to_string(),
                ));
            }
        }
        let (old, new) = (format!("{alias}.{from}"), format!("{alias}.{to}"));
        let mut collision = false;
        walk(
            dependent.data(),
            &mut Vec::new(),
            false,
            &mut |text, path, is_prose| {
                if collision || path.first() == Some(&k("requires")) {
                    return;
                }
                if is_prose {
                    if has_word(text, from) {
                        prose.push(reference(&dependent, path, "prose", text));
                    }
                    return;
                }
                if has_word(text, &new) {
                    collision = true;
                    return;
                }
                if has_word(text, &old) {
                    edits.push((
                        path.to_vec(),
                        text.to_string(),
                        replace_word(text, &old, &new),
                    ));
                }
            },
        );
        if collision {
            return Err(Refused::rule(
                "rename/collision",
                format!("{new} is already a name in {}", dependent.id),
            ));
        }
        if edits.is_empty() {
            continue;
        }
        if frozen(&dependent) {
            return Err(Refused::rule(
                "rename/frozen-dependent",
                format!(
                    "{} {} is frozen and uses {from} of {id}: it would no longer match its provider",
                    dependent.id, dependent.version
                ),
            ));
        }
        for (path, before, value) in edits {
            add(&mut sets, &dependent, path, before, value);
        }
    }
    Ok((sets, prose))
}

fn apply_rename(root: &Path, sets: &Sets, at: i64) -> Result<Vec<String>, String> {
    let mut written = Vec::new();
    for (path, set) in sets {
        let op = json!({"kind": "set", "by": "rename", "set": set.iter().map(|(p, _, v)| json!({"path": p.iter().map(part_json).collect::<Vec<_>>(), "value": v})).collect::<Vec<_>>()});
        let after = crate::operations::apply_and_record(
            root,
            path,
            &op,
            &crate::operations::Who {
                at: Some(at),
                ..Default::default()
            },
        )?;
        let target =
            std::path::PathBuf::from(sherpa_settings::join(&[&root.display().to_string(), path]));
        sherpa_store::store::write_text(&target, after.as_bytes()).map_err(|e| e.to_string())?;
        written.push(path.clone());
    }
    Ok(written)
}

fn errors_of(root: &Path) -> Result<Vec<String>, String> {
    let ws = crate::load(root)?;
    let mut out: Vec<String> = Vec::new();
    for d in crate::checks::check_workspace(&ws)? {
        let key = format!("{} {}", d.file, d.rule);
        if d.severity == "error" && !out.contains(&key) {
            out.push(key);
        }
    }
    Ok(out)
}

/// Copies a folder, but the `.sherpa/cache` and `.sherpa/runs` below it.
fn copy_sherpa(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if from.file_name().is_some_and(|n| n == ".sherpa") && (name == "cache" || name == "runs") {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_sherpa(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

/// `renameElement`: renames a top-level element of a draft and its references in the drafts that require it, by recorded
/// operations, after a trial on a copy (a rename that makes a check fail that passed before is refused, nothing written).
pub fn rename_element(
    root: &Path,
    id: &str,
    from: &str,
    to: &str,
    at: i64,
) -> Result<Json, Refused> {
    let ws = crate::load(root)?;
    let (sets, prose) = plan_rename(&ws, id, from, to)?;
    let before = errors_of(root)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let trial = std::env::temp_dir().join(format!("sherpa-rename-{}-{stamp}", std::process::id()));
    let tried = (|| -> Result<Vec<String>, String> {
        copy_sherpa(&root.join(".sherpa"), &trial.join(".sherpa")).map_err(|e| e.to_string())?;
        apply_rename(&trial, &sets, at)?;
        crate::link_write::write_links(&trial)?;
        Ok(errors_of(&trial)?
            .into_iter()
            .filter(|e| !before.contains(e))
            .collect())
    })();
    let _ = std::fs::remove_dir_all(&trial);
    let fresh = tried?;
    if !fresh.is_empty() {
        let shown: Vec<_> = fresh.iter().take(5).cloned().collect();
        return Err(Refused::rule(
            "rename/breaks",
            format!(
                "renaming {from} to {to} would fail {}; nothing was written",
                shown.join("; ")
            ),
        ));
    }
    let files = apply_rename(root, &sets, at)?;
    let linked = crate::link_write::write_links(root)?;
    let mut all = files.clone();
    for l in &linked {
        if !all.contains(l) {
            all.push(l.clone());
        }
    }
    let changed: Vec<Json> = sets
        .iter()
        .flat_map(|(file, set)| {
            set.iter().map(move |(p, before, after)| json!({"file": file, "path": p.iter().map(part_json).collect::<Vec<_>>(), "before": before, "after": after}))
        })
        .collect();
    Ok(
        json!({"ir": id, "from": from, "to": to, "files": all, "changed": changed, "prose": prose, "linked": linked}),
    )
}
