//! C2 (S7-R2): mutated copies of the sample, each asked `ir.check`, `link` and `interpreter.run`. Most edits keep a file
//! valid against its schema (a reference or a word swapped for another of the same place, an expression changed by one
//! token, an item removed, repeated or moved), so that the checks after the schema are the ones compared; some files turn
//! draft at another version, so that the version rules and the scenario interpreter run on the change.

use crate::generate::Rng;
use serde_json::{Value, json};
use std::path::Path;

/// The sample's folders `ir check` reads; the rest of `.sherpa/` is not copied.
const COPIED: &[&str] = &[
    "ir",
    "packs",
    "rules",
    "strings",
    "tokens",
    "tests",
    "decisions",
    "briefs",
    "config.yaml",
];

pub struct Base {
    pub file: String,
    pub data: Value,
}

/// Strings by the key that holds them, across the sample's IR files, to swap a value for another of the same place.
pub struct Pools {
    by_key: Vec<(String, Vec<String>)>,
    all: Vec<String>,
    words: Vec<String>,
}

fn collect(v: &Value, key: &str, pools: &mut Vec<(String, Vec<String>)>, all: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            match pools.iter_mut().find(|(k, _)| k == key) {
                Some((_, list)) => {
                    if !list.contains(s) {
                        list.push(s.clone());
                    }
                }
                None => pools.push((key.to_string(), vec![s.clone()])),
            }
            if !all.contains(s) {
                all.push(s.clone());
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect(x, key, pools, all)),
        Value::Object(o) => o.iter().for_each(|(k, x)| collect(x, k, pools, all)),
        _ => {}
    }
}

pub fn bases(repo: &Path) -> Vec<Base> {
    let dir = repo.join("examples/notes/.sherpa/ir");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.ends_with(".yaml"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
        .into_iter()
        .filter_map(|n| {
            let text = std::fs::read_to_string(dir.join(&n)).ok()?;
            let data = sherpa_yaml::document::SourceDocument::parse(&text)
                .ok()?
                .data
                .to_json();
            Some(Base { file: n, data })
        })
        .collect()
}

pub fn pools(bases: &[Base]) -> Pools {
    let (mut by_key, mut all) = (Vec::new(), Vec::new());
    for b in bases {
        collect(&b.data, "", &mut by_key, &mut all);
    }
    let word = regex::Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").expect("a fixed pattern");
    let mut words: Vec<String> = Vec::new();
    for s in &all {
        for m in word.find_iter(s) {
            if !words.iter().any(|w| w == m.as_str()) {
                words.push(m.as_str().to_string());
            }
        }
    }
    Pools { by_key, all, words }
}

/// Every path to a value, with the key that holds it (the parent's key for an item).
fn paths(v: &Value, key: &str, here: &mut Vec<Value>, out: &mut Vec<(Vec<Value>, String)>) {
    out.push((here.clone(), key.to_string()));
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                here.push(json!(k));
                paths(x, k, here, out);
                here.pop();
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                here.push(json!(i));
                paths(x, key, here, out);
                here.pop();
            }
        }
        _ => {}
    }
}

fn at<'a>(v: &'a mut Value, path: &[Value]) -> Option<&'a mut Value> {
    let mut node = v;
    for p in path {
        node = match (node, p) {
            (Value::Object(o), Value::String(k)) => o.get_mut(k)?,
            (Value::Array(a), Value::Number(n)) => a.get_mut(n.as_u64()? as usize)?,
            _ => return None,
        };
    }
    Some(node)
}

/// An expression or a word changed by one token.
fn tweak(rng: &mut Rng, s: &str, pools: &Pools) -> String {
    const SWAPS: &[(&str, &str)] = &[
        ("==", "!="),
        ("!=", "=="),
        ("&&", "||"),
        ("||", "&&"),
        ("<", ">="),
        (">", "<="),
        (".size()", ""),
        ("size(", "string("),
        ("true", "false"),
        ("false", "true"),
        ("'", "\""),
        ("[]", "[1]"),
        (" + ", " - "),
        ("!", ""),
    ];
    match rng.below(6) {
        0 => {
            let found: Vec<&(&str, &str)> = SWAPS.iter().filter(|(a, _)| s.contains(a)).collect();
            if found.is_empty() {
                return format!("!{s}");
            }
            let (a, b) = rng.pick(&found);
            s.replacen(a, b, 1)
        }
        1 | 2 => {
            let word = regex::Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").expect("a fixed pattern");
            let spans: Vec<(usize, usize)> =
                word.find_iter(s).map(|m| (m.start(), m.end())).collect();
            if spans.is_empty() {
                return rng.pick(&pools.words).clone();
            }
            let (a, b) = *rng.pick(&spans);
            format!("{}{}{}", &s[..a], rng.pick(&pools.words), &s[b..])
        }
        3 => format!("{s} + 1"),
        4 => {
            let chars: Vec<char> = s.chars().collect();
            if chars.is_empty() {
                return "x".into();
            }
            let n = rng.below(chars.len() as u64) as usize;
            chars
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != n)
                .map(|(_, c)| c)
                .collect()
        }
        _ => format!("({s}) && false"),
    }
}

/// One edit of an IR file's data.
fn edit(rng: &mut Rng, data: &mut Value, pools: &Pools) {
    let mut all = Vec::new();
    paths(data, "", &mut Vec::new(), &mut all);
    let (path, key) = rng.pick(&all).clone();
    // The top-level `id`, `kind` and `version` are left to the version edits.
    if path.len() == 1
        && ["id", "kind", "version", "status", "frozen"]
            .contains(&path[0].as_str().unwrap_or_default())
    {
        return;
    }
    let Some(node) = at(data, &path) else { return };
    match (rng.below(12), node) {
        (0..=3, Value::String(s)) => {
            let pool = pools
                .by_key
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, l)| l.as_slice())
                .filter(|l| l.len() > 1);
            *s = match pool {
                Some(list) if rng.below(5) != 0 => rng.pick(list).clone(),
                _ => rng.pick(&pools.all).clone(),
            };
        }
        (4..=6, Value::String(s)) => *s = tweak(rng, s, pools),
        (_, Value::Array(a)) if !a.is_empty() => match rng.below(4) {
            0 | 1 => {
                a.remove(rng.below(a.len() as u64) as usize);
            }
            2 => {
                let x = a[rng.below(a.len() as u64) as usize].clone();
                a.push(x);
            }
            _ => {
                let (i, j) = (
                    rng.below(a.len() as u64) as usize,
                    rng.below(a.len() as u64) as usize,
                );
                a.swap(i, j);
            }
        },
        (_, Value::Object(o)) if !o.is_empty() => {
            let keys: Vec<String> = o.keys().cloned().collect();
            let k = rng.pick(&keys).clone();
            if rng.below(4) == 0 {
                // A key of the object set to a value another place holds under that key.
                if let Some((_, list)) = pools.by_key.iter().find(|(x, _)| *x == k) {
                    o.insert(k, json!(rng.pick(list).clone()));
                }
            } else {
                o.shift_remove(&k);
            }
        }
        (_, Value::Bool(b)) => *b = !*b,
        (_, Value::Number(_)) => {
            let node = at(data, &path).expect("found above");
            *node = json!(rng.below(5));
        }
        (_, Value::String(s)) => *s = tweak(rng, s, pools),
        _ => {}
    }
}

/// Words the platform-name rule looks for, and some it must not take for one.
const PLATFORM: &[&str] = &[
    "SwiftUI",
    "UIViewController",
    "Jetpack Compose",
    "androidx.core",
    "Kotlin",
    "Room",
    "Rooms",
    "iOS",
    "NSObject",
    "Composable",
    "StateFlow",
    "UIButton",
    "swiftui",
    "Swifty",
    "Android",
    "Xcode",
];

/// What the sample's IR does not hold and the checks have rules for: hooks, an optional port and its defaults, the
/// capabilities a port asks for, a platform's name in a text, a scenario named as a random walk.
fn enrich(rng: &mut Rng, data: &mut Value) {
    let Value::Object(o) = data else { return };
    match o.get("kind").and_then(Value::as_str).unwrap_or_default() {
        "feature" => match rng.below(3) {
            0 | 1 => {
                let words = [
                    "saveBounce",
                    "listWarmUp",
                    "swiftuiSaveBounce",
                    "composeListWarmUp",
                    "androidBounce",
                    "iosGlow",
                    "save2Bounce",
                ];
                let hooks = json!([
                    {"id": rng.pick(&words), "title": "Save bounce", "description": "The save action springs when it is pressed.",
                     "at": {"screen": "NoteEdit", "node": "save"}, "purpose": "animation",
                     "reason": "How an action answers a press is each platform's own motion; the IR says only that it is pressed."},
                    {"id": rng.pick(&words), "title": "List warm-up", "description": "Prepares the rows before the list is shown.",
                     "at": {"screen": "NoteList", "on": "appear"}, "purpose": "performance",
                     "reason": "Preparing rows ahead is a measure of one platform's renderer; it changes nothing the user can observe."}
                ]);
                o.insert("hooks".into(), hooks);
            }
            _ => {
                if let Some(Value::Array(list)) = o.get_mut("scenarios")
                    && let Some(Value::Object(first)) = list.first_mut()
                {
                    first.insert("id".into(), json!(format!("walk{}", rng.below(20))));
                }
            }
        },
        "port" => {
            if rng.below(3) != 0 {
                o.insert("optional".into(), json!(true));
                let returns = ["[]", "[1]", "null", "x", "size([]) == 0", "\"a\""];
                let fails = ["Unavailable", "Nope", "NotFound"];
                if let Some(Value::Array(ops)) = o.get_mut("operations") {
                    for op in ops.iter_mut() {
                        if let Value::Object(op) = op {
                            match rng.below(4) {
                                0 => {}
                                1 => {
                                    op.insert("default".into(), json!({"fails": rng.pick(&fails)}));
                                }
                                _ => {
                                    op.insert(
                                        "default".into(),
                                        json!({"returns": rng.pick(&returns)}),
                                    );
                                }
                            }
                        }
                    }
                }
                if rng.below(2) == 0
                    && let Some(Value::Object(i)) = o.get_mut("implementations")
                {
                    i.shift_remove("android");
                }
            } else {
                let caps = [
                    "motion",
                    "camera",
                    "location.when-in-use",
                    "background.after-restart",
                    "contacts",
                ];
                o.insert(
                    "capabilities".into(),
                    json!([{"capability": rng.pick(&caps), "purpose": {"en": "Counts the steps you take each day."}},
                           {"capability": rng.pick(&caps), "purpose": {"en": " "}}]),
                );
            }
        }
        _ => {}
    }
    // A platform's name in a text.
    if rng.below(3) == 0 {
        let mut all = Vec::new();
        paths(data, "", &mut Vec::new(), &mut all);
        let strings: Vec<Vec<Value>> = all
            .into_iter()
            .map(|(p, _)| p)
            .filter(|p| p.len() > 1)
            .collect();
        if !strings.is_empty() {
            let path = rng.pick(&strings).clone();
            let word = *rng.pick(PLATFORM);
            if let Some(Value::String(s)) = at(data, &path) {
                *s = format!("{s} {word}");
            }
        }
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_file() {
        std::fs::copy(from, to)?;
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        copy_dir(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}

fn version_of(data: &Value) -> (u64, u64, u64) {
    let v = data
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("0.1.0");
    let p: Vec<u64> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    (
        p.first().copied().unwrap_or(0),
        p.get(1).copied().unwrap_or(0),
        p.get(2).copied().unwrap_or(0),
    )
}

/// One world: the sample's `.sherpa/` with one to three IR files edited, and sometimes the project around them. Returns
/// the IDs of the IR files, to ask `link` and `interpreter.run` of them.
pub fn world(
    rng: &mut Rng,
    repo: &Path,
    dir: &Path,
    bases: &[Base],
    pools: &Pools,
) -> anyhow::Result<Vec<String>> {
    let sample = repo.join("examples/notes/.sherpa");
    let sherpa = dir.join(".sherpa");
    std::fs::create_dir_all(&sherpa)?;
    for name in COPIED {
        copy_dir(&sample.join(name), &sherpa.join(name))?;
    }
    let ids: Vec<String> = bases
        .iter()
        .filter_map(|b| b.data.get("id").and_then(Value::as_str).map(String::from))
        .collect();
    let edited = rng.below(4);
    let mut chosen: Vec<usize> = (0..bases.len()).collect();
    for i in 0..chosen.len() {
        let j = i + rng.below((chosen.len() - i) as u64) as usize;
        chosen.swap(i, j);
    }
    for &b in chosen.iter().take(edited as usize) {
        let base = &bases[b];
        let mut data = base.data.clone();
        if rng.below(10) < 4 {
            enrich(rng, &mut data);
        }
        for _ in 0..1 + rng.below(4) {
            edit(rng, &mut data, pools);
        }
        // A draft at another version, so that the version rules and the interpreter run on the change.
        if rng.below(10) < 6
            && let Value::Object(o) = &mut data
        {
            let (a, m, p) = version_of(&base.data);
            let v = match rng.below(6) {
                0 => format!("{a}.{m}.{p}"),
                1 | 2 => format!("{a}.{m}.{}", p + 1),
                3 => format!("{a}.{}.0", m + 1),
                4 => format!("{}.0.0", a + 1),
                _ => "0.0.1".to_string(),
            };
            o.insert("version".into(), json!(v));
            o.insert("status".into(), json!("draft"));
            o.shift_remove("frozen");
        }
        std::fs::write(
            sherpa.join("ir").join(&base.file),
            sherpa_yaml::write::stringify(&data),
        )?;
    }
    // A draft with no other change: the patch rule's vectors are computed and compared with those stored.
    if edited == 0 && rng.below(2) == 0 {
        let base = rng.pick(bases);
        let mut data = base.data.clone();
        if let Value::Object(o) = &mut data {
            let (a, m, p) = version_of(&base.data);
            o.insert("version".into(), json!(format!("{a}.{m}.{}", p + 1)));
            o.insert("status".into(), json!("draft"));
            o.shift_remove("frozen");
        }
        std::fs::write(
            sherpa.join("ir").join(&base.file),
            sherpa_yaml::write::stringify(&data),
        )?;
    }
    // The project around the IR.
    match rng.below(14) {
        0 => {
            let path = sherpa.join("config.yaml");
            let text = std::fs::read_to_string(&path)?;
            std::fs::write(
                &path,
                text.replace(
                    "implementerContextTokens: 40000",
                    "implementerContextTokens: 3000",
                ),
            )?;
        }
        1 => {
            let path = sherpa.join("strings/notes.csv");
            let text = std::fs::read_to_string(&path)?;
            let mut lines: Vec<&str> = text.lines().collect();
            if lines.len() > 2 {
                lines.remove(1 + rng.below(lines.len() as u64 - 1) as usize);
            }
            std::fs::write(&path, lines.join("\n") + "\n")?;
        }
        2 => {
            let _ = std::fs::remove_file(sherpa.join("strings/notes.csv"));
        }
        3 => {
            let _ = std::fs::remove_dir_all(sherpa.join("decisions"));
        }
        4 => {
            let path = sherpa.join("config.yaml");
            let text = std::fs::read_to_string(&path)?;
            let delivery = if rng.below(2) == 0 { "library" } else { "app" };
            std::fs::write(&path, format!("{text}\ndelivery: {{ios: {delivery}}}\n"))?;
        }
        5 => {
            let path = sherpa.join("config.yaml");
            let text = std::fs::read_to_string(&path)?;
            std::fs::write(
                &path,
                text.replace("targets: [ios, android]", "targets: [ios]"),
            )?;
        }
        6 => {
            let _ = std::fs::remove_dir_all(sherpa.join("tests"));
        }
        _ => {}
    }
    Ok(ids)
}

/// The requests of a world, numbered from `first`.
/// R3's requests on a world: the oracles every IR would store, and for a feature its mutants, mutation report and views.
pub fn interp_requests(dir: &Path, ids: &[String], first: usize) -> Vec<Value> {
    let root = dir.to_string_lossy().to_string();
    let mut out = Vec::new();
    for id in ids {
        let mut verbs = vec!["oracle.compute", "oracle.problems", "markdown"];
        if id.ends_with(".feature") || id == "notes.feature" {
            verbs.extend(["interpreter.run", "mutants", "mutation", "views"]);
        }
        for verb in verbs {
            out.push(json!({"id": first + out.len(), "verb": verb, "root": root, "ir": id}));
        }
    }
    out
}

pub fn requests(dir: &Path, ids: &[String], first: usize) -> Vec<Value> {
    let root = dir.to_string_lossy().to_string();
    let mut out = vec![json!({"id": first, "verb": "ir.check", "root": root})];
    for id in ids {
        out.push(json!({"id": first + out.len(), "verb": "link", "root": root, "ir": id}));
        if id.ends_with(".feature") || id == "notes.feature" {
            out.push(
                json!({"id": first + out.len(), "verb": "interpreter.run", "root": root, "ir": id}),
            );
        }
    }
    out
}
