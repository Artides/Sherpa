//! `ide.ts`: what an IDE reads from the engine (M15): versions of artifacts, files of the project, and the stamps by which the
//! server tells a client that something changed. Nothing here writes. `releaseDeadlines` needs G5's floors and the approvals,
//! and comes with the gates (S7-R6).

use base64::Engine as _;
use serde_json::{Map, Value as Json, json};
use sherpa_store::store::{Paths, list_files, read_lines};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

type R<T> = Result<T, String>;

/// Larger files are not sent over the server: the IDE opens them from the disk.
pub const MAX_READ: u64 = 4 * 1024 * 1024;

/// `path.resolve`: an absolute path, with `.` and `..` worked out on the text.
fn resolve(base: &Path, given: &str) -> PathBuf {
    let joined = if Path::new(given).is_absolute() {
        PathBuf::from(given)
    } else {
        base.join(given)
    };
    let mut out = PathBuf::from("/");
    for c in joined.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(p) => out.push(p),
            _ => {}
        }
    }
    out
}

/// `path.relative(from, to)` between two absolute paths: `""` when they are the same.
fn relative(from: &Path, to: &Path) -> String {
    let names = |p: &Path| -> Vec<String> {
        resolve(Path::new("/"), &p.to_string_lossy())
            .components()
            .skip(1)
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let (a, b) = (names(from), names(to));
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".into(); a.len() - common];
    parts.extend(b[common..].iter().cloned());
    parts.join("/")
}

/// `sha256:` of a file's bytes, or nothing when it is absent.
pub fn version_of_file(root: &Path, rel: &str) -> Option<String> {
    let path = root.join(rel);
    match fs::metadata(&path) {
        Ok(m) if m.is_file() => fs::read(&path).ok().map(|b| sherpa_js::sha256(&b)),
        _ => None,
    }
}

/// The file that holds an artifact, relative to the root: an IR (by ID, or `<IR>@<target>` for its code at G3), a brief, a
/// change. Nothing when nothing holds it. The project is loaded first, as the TypeScript default argument does.
pub fn artifact_file(root: &Path, artifact: &str) -> R<Option<String>> {
    let ws = sherpa_ir::load(root)?;
    let is_change = artifact
        .strip_prefix("CH-")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if is_change {
        return Ok(Some(relative(
            root,
            &root
                .join(".sherpa")
                .join("changes")
                .join(format!("{artifact}.yaml")),
        )));
    }
    let head = artifact.split('@').next().unwrap_or_default();
    if let Some(ir) = ws.file(head) {
        return Ok(Some(ir.path.clone()));
    }
    let brief = Paths::new(root).brief(artifact);
    Ok(brief.exists().then(|| relative(root, &brief)))
}

/// The version of an artifact: the version of the file that holds it, or nothing.
pub fn artifact_version(root: &Path, artifact: &str) -> R<Option<String>> {
    Ok(artifact_file(root, artifact)?.and_then(|f| version_of_file(root, &f)))
}

/// Why a path may not be read over the server; else the path and its form relative to the root.
fn refused_path(root: &Path, given: &str) -> R<(PathBuf, String)> {
    let root = resolve(Path::new("/"), &root.to_string_lossy());
    let path = resolve(&root, given);
    let rel = relative(&root, &path);
    if rel.is_empty() || rel.starts_with("..") {
        return Err(format!("{given} is not under the project's root"));
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if parts[0] == ".git" {
        return Err(format!(
            "{given} is in .git: the server does not read the repository's own store"
        ));
    }
    if parts[0] == ".sherpa" && parts.get(1) == Some(&"cache") {
        return Err(format!(
            "{given} is in the engine's cache, which is per machine"
        ));
    }
    if !path.exists() {
        return Err(format!("there is no file {rel}"));
    }
    // A link may point anywhere: what it points at must be under the root too.
    let real = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    let real_root = fs::canonicalize(&root).map_err(|e| e.to_string())?;
    if relative(&real_root, &real).starts_with("..") {
        return Err(format!(
            "{rel} is a link to a file outside the project's root"
        ));
    }
    let is_dir = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
    if is_dir || !fs::metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err(format!("{rel} is not a file"));
    }
    Ok((path, rel))
}

/// A file of the project, as an IDE shows it: its text (or base64 when it is not text), its version and its size.
pub fn read_project_file(root: &Path, given: &str) -> R<Json> {
    let (path, rel) = refused_path(root, given)?;
    let size = fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_READ {
        return Err(format!(
            "{rel} has {size} bytes, more than the {MAX_READ} the server sends; open it from the disk"
        ));
    }
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let binary = bytes.contains(&0);
    let text = if binary {
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok(json!({
        "path": rel,
        "version": sherpa_js::sha256(&bytes),
        "size": size,
        "encoding": if binary { "base64" } else { "utf8" },
        "text": text,
    }))
}

/// The folders of `.sherpa/` the server does not watch: per machine, or written at every model call.
const UNWATCHED: [&str; 3] = ["cache", "runs", ".lock"];

/// A cheap stamp of every file the server watches (`.sherpa/` but its caches and run logs), by path relative to the root:
/// `<mtimeMs>:<size>`, with the modification time in milliseconds as Node gives it.
pub fn stamps_of(root: &Path) -> BTreeMap<String, String> {
    fn visit(root: &Path, abs: &Path, depth: usize, out: &mut BTreeMap<String, String>) {
        let Ok(entries) = fs::read_dir(abs) else {
            return;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if (depth == 0 && UNWATCHED.contains(&name.as_str())) || name.ends_with(".sherpa-tmp") {
                continue;
            }
            let child = abs.join(&name);
            let Ok(meta) = fs::metadata(&child) else {
                continue;
            };
            if meta.is_dir() {
                visit(root, &child, depth + 1, out);
            } else if meta.is_file() {
                let ms = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as f64 * 1000.0 + d.subsec_nanos() as f64 / 1e6)
                    .unwrap_or(0.0);
                out.insert(
                    relative(root, &child),
                    format!("{}:{}", sherpa_js::js_number(ms), meta.len()),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    visit(root, &root.join(".sherpa"), 0, &mut out);
    out
}

/// The paths whose stamp changed, appeared or went away, in JavaScript's default order.
pub fn changed_stamps(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut out: Vec<String> = after
        .iter()
        .filter(|(p, s)| before.get(*p) != Some(*s))
        .map(|(p, _)| p.clone())
        .collect();
    out.extend(before.keys().filter(|p| !after.contains_key(*p)).cloned());
    out.sort_by(|a, b| sherpa_js::compare_utf16(a, b));
    out
}

/// `String(x)` of a value read from a log line.
fn text(v: Option<&Json>) -> String {
    match v {
        None => "undefined".into(),
        Some(Json::String(s)) => s.clone(),
        Some(Json::Null) => "null".into(),
        Some(Json::Bool(b)) => b.to_string(),
        Some(Json::Number(n)) => sherpa_js::js_number(n.as_f64().unwrap_or(f64::NAN)),
        Some(Json::Array(a)) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    text(Some(x))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Json::Object(_)) => "[object Object]".into(),
    }
}

/// The last run of each gate on each artifact, from the run logs.
pub fn last_gates(root: &Path) -> R<Vec<Json>> {
    let mut order: Vec<String> = Vec::new();
    let mut last: BTreeMap<String, Json> = BTreeMap::new();
    for path in list_files(&root.join(".sherpa").join("runs"), ".jsonl") {
        for entry in read_lines(&path)? {
            if entry.get("event") != Some(&json!("gate")) {
                continue;
            }
            let key = format!(
                "{} {}",
                text(entry.get("gate")),
                text(entry.get("artifact"))
            );
            let newer = match last.get(&key) {
                None => {
                    order.push(key.clone());
                    true
                }
                Some(seen) => {
                    sherpa_js::compare_utf16(&text(seen.get("at")), &text(entry.get("at"))).is_le()
                }
            };
            if newer {
                last.insert(key, entry);
            }
        }
    }
    let mut out: Vec<(String, Json)> = order
        .into_iter()
        .map(|k| {
            let e = &last[&k];
            let mut o = Map::new();
            for f in ["gate", "artifact", "status", "at", "run"] {
                if let Some(v) = e.get(f) {
                    o.insert(f.into(), v.clone());
                }
            }
            (
                format!("{} {}", text(e.get("gate")), text(e.get("artifact"))),
                Json::Object(o),
            )
        })
        .collect();
    // `compareText`: by code point, which is the order of Rust's strings.
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out.into_iter().map(|(_, o)| o).collect())
}

/// Every findings file of the project: gate, artifact and its path (the findings themselves are read on demand).
pub fn all_findings(root: &Path) -> Vec<Json> {
    let dir = root.join(".sherpa").join("findings");
    list_files(&dir, ".yaml")
        .into_iter()
        .map(|path| {
            let file = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let name: Vec<u16> = file.encode_utf16().collect();
            let name = &name[..name.len() - ".yaml".len()];
            // `name.indexOf("-")`: with none, `slice(0, -1)` drops the last unit and `slice(0)` keeps all.
            let (gate, artifact) = match name.iter().position(|&u| u == u16::from(b'-')) {
                Some(d) => (&name[..d], &name[d + 1..]),
                None => (&name[..name.len().saturating_sub(1)], name),
            };
            json!({
                "gate": String::from_utf16_lossy(gate),
                "artifact": String::from_utf16_lossy(artifact),
                "path": relative(root, &path),
                "findings": [],
            })
        })
        .collect()
}

/// `irRead` (api.ts): an IR as an IDE shows it, its YAML or its Markdown view, with its versions.
pub fn ir_read(root: &Path, id: &str, markdown: bool) -> R<Json> {
    let ws = sherpa_ir::load(root)?;
    let file = ws.file(id).ok_or_else(|| format!("there is no IR {id}"))?;
    let name = Path::new(&file.path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let view_path = relative(root, &Paths::new(root).view(&name));
    let shown = read_project_file(root, if markdown { &view_path } else { &file.path })?;
    let frozen: Vec<Json> = ws
        .frozen
        .iter()
        .find(|(k, _)| *k == file.id)
        .map(|(_, copies)| copies.iter().map(|c| json!(c.version)).collect())
        .unwrap_or_default();
    let mut out = Map::new();
    out.insert("id".into(), json!(file.id));
    out.insert("kind".into(), json!(file.kind));
    out.insert("version".into(), json!(file.version));
    if let Some(status) = file.data().get("status") {
        out.insert("status".into(), status.clone());
    }
    out.insert("path".into(), json!(file.path));
    out.insert(
        "fileVersion".into(),
        version_of_file(root, &file.path).map_or(Json::Null, Json::String),
    );
    out.insert("view".into(), json!(view_path));
    out.insert(
        "shown".into(),
        json!(if markdown { "markdown" } else { "yaml" }),
    );
    out.insert("text".into(), shown["text"].clone());
    out.insert("frozenVersions".into(), Json::Array(frozen));
    Ok(Json::Object(out))
}
