//! What the TypeScript tests of the IR use (test/support/stand-in.ts): a copy of the sample as the spec-side tests take it,
//! an edit of a file as an engine operation would make it, the rules `ir check` reports.
#![allow(dead_code)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn ir(name: &str) -> String {
    format!(".sherpa/ir/{name}.yaml")
}

pub const DOMAIN: &str = ".sherpa/ir/notes.domain.yaml";
pub const FEATURE: &str = ".sherpa/ir/notes.feature.yaml";
pub const PORT: &str = ".sherpa/ir/note-store.port.yaml";
pub const APP: &str = ".sherpa/ir/app.composition.yaml";

fn copy(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().filter_map(Result::ok) {
        let p = e.path();
        if skip(&p) {
            continue;
        }
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&p, &dest, skip);
        } else {
            std::fs::copy(&p, &dest).unwrap();
        }
    }
}

/// `asDraft`: a frozen file of the sample as the draft it was.
pub fn as_draft(yaml: &str) -> String {
    let mut out = Vec::new();
    let mut lines = yaml.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line == "frozen:\n" {
            while lines.peek().is_some_and(|l| l.starts_with("  ")) {
                lines.next();
            }
            continue;
        }
        let l = match line {
            "status: frozen\n" => "status: draft\n".to_string(),
            "version: 0.2.0\n" => "version: 0.1.0\n".to_string(),
            "    version: ^0.2.0\n" => "    version: ^0.1.0\n".to_string(),
            "      version: 0.2.0\n" => "      version: 0.1.0\n".to_string(),
            other => other.to_string(),
        };
        out.push(l);
    }
    out.concat()
}

pub struct Copy {
    pub dir: tempfile::TempDir,
}

impl Copy {
    pub fn root(&self) -> &Path {
        self.dir.path()
    }
}

/// `sampleCopy`: the sample with its IR as drafts, each recorded as written. `real`: the repository's packs, no generated
/// code; else the stub packs of test/fixtures (none when `packs` is false), no generated or native code.
pub fn sample_copy(packs: bool, real: bool) -> Copy {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sample = repo().join("examples/notes");
    copy(&sample, root, &|p| {
        let s = p.to_string_lossy();
        s.ends_with(".sherpa/cache") || s.ends_with(".swiftpm") || s.ends_with(".build")
    });
    for made in [
        "views",
        "runs",
        "cache",
        "briefs",
        "approvals",
        "findings",
        "tests",
        "reports",
    ] {
        let _ = std::fs::remove_dir_all(root.join(".sherpa").join(made));
    }
    let _ = std::fs::remove_dir_all(root.join(".sherpa/ir/frozen"));
    for e in std::fs::read_dir(root.join(".sherpa/ir"))
        .unwrap()
        .filter_map(Result::ok)
    {
        if e.path().extension().is_some_and(|x| x == "yaml") {
            let text = std::fs::read_to_string(e.path()).unwrap();
            std::fs::write(e.path(), as_draft(&text)).unwrap();
        }
    }
    if real {
        let _ = std::fs::remove_dir_all(root.join("generated"));
        let _ = std::fs::remove_dir_all(root.join(".sherpa/packs"));
        copy(&repo().join("packs"), &root.join(".sherpa/packs"), &|_| {
            false
        });
    } else {
        for gone in [".sherpa/packs", "generated", "native"] {
            let _ = std::fs::remove_dir_all(root.join(gone));
        }
        if packs {
            copy(
                &repo().join("test/fixtures/packs"),
                &root.join(".sherpa/packs"),
                &|_| false,
            );
        }
    }
    for e in std::fs::read_dir(root.join(".sherpa/ir"))
        .unwrap()
        .filter_map(Result::ok)
    {
        if e.path().extension().is_some_and(|x| x == "yaml") {
            let rel = format!(".sherpa/ir/{}", e.file_name().to_string_lossy());
            let text = std::fs::read_to_string(e.path()).unwrap();
            let who = sherpa_ir::operations::Who {
                role: Some("sample".into()),
                ..Default::default()
            };
            sherpa_ir::operations::record(
                root,
                &rel,
                None,
                Some(text.clone()),
                &json!({"kind": "write", "text": text}),
                &who,
            )
            .unwrap();
        }
    }
    Copy { dir }
}

pub fn read_data(root: &Path, path: &str) -> Value {
    let text = std::fs::read_to_string(root.join(path)).unwrap();
    sherpa_yaml::document::SourceDocument::parse(&text)
        .unwrap()
        .value
}

/// `edit`: a file changed as an engine operation would change it (an IR draft's change is recorded).
pub fn edit(root: &Path, path: &str, change: impl FnOnce(&mut Value)) {
    let full = root.join(path);
    let before = std::fs::read_to_string(&full).unwrap();
    let mut data = sherpa_yaml::document::SourceDocument::parse(&before)
        .unwrap()
        .value;
    change(&mut data);
    let after = sherpa_yaml::write::stringify(&data);
    std::fs::write(&full, &after).unwrap();
    let is_ir =
        path.starts_with(".sherpa/ir/") && path.ends_with(".yaml") && !path[11..].contains('/');
    if is_ir && data.get("status") != Some(&json!("frozen")) && before != after {
        let who = sherpa_ir::operations::Who {
            role: Some("test".into()),
            ..Default::default()
        };
        sherpa_ir::operations::record(
            root,
            path,
            Some(before),
            Some(after.clone()),
            &json!({"kind": "write", "text": after}),
            &who,
        )
        .unwrap();
    }
}

/// `irCheck(root)`.
pub fn check(root: &Path) -> Value {
    sherpa_ir::ir_check(root).unwrap()
}

/// `rulesOf`: the rule IDs `ir check` reports.
pub fn rules_of(root: &Path) -> Vec<String> {
    check(root)["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["ruleId"].as_str().unwrap().to_string())
        .collect()
}

/// `value[pointer]`, mutable; panics when the path is not there, as a test's `d.a[0].b = …` would throw.
pub fn at<'a>(v: &'a mut Value, pointer: &str) -> &'a mut Value {
    v.pointer_mut(pointer)
        .unwrap_or_else(|| panic!("no {pointer}"))
}

/// `png(width, height, alpha)` of test/support/png.ts: one colour, RGB or RGBA, stored (uncompressed) deflate blocks.
pub fn png(width: u32, height: u32, alpha: bool) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for b in bytes {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        c ^ 0xffff_ffff
    }
    fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
        out
    }
    let mut ihdr = width.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, if alpha { 6 } else { 2 }, 0, 0, 0]);
    let pixel: &[u8] = if alpha {
        &[0x58, 0x56, 0xd6, 0xff]
    } else {
        &[0x58, 0x56, 0xd6]
    };
    let mut row = vec![0u8];
    row.extend(pixel.repeat(width as usize));
    let raw = row.repeat(height as usize);
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw {
        a = (a + u32::from(*x)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    out.extend(chunk(b"IHDR", &ihdr));
    out.extend(chunk(b"IDAT", &z));
    out.extend(chunk(b"IEND", &[]));
    out
}

/// `withIcon`: the composition's icon, a PNG asset bound to `app.icon.flat`.
pub fn with_icon(root: &Path, bytes: &[u8]) {
    let path = ".sherpa/assets/app-icon.png";
    std::fs::create_dir_all(root.join(".sherpa/assets")).unwrap();
    std::fs::write(root.join(path), bytes).unwrap();
    let hash = sherpa_ir::js::sha256(bytes);
    edit(root, APP, |d| {
        let mut assets: Vec<Value> = d
            .get("assets")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        assets.retain(|a| a.get("id") != Some(&json!("appIcon")));
        assets.push(json!({"id": "appIcon", "title": "The app's icon", "description": "The icon the stores and the home screen show.", "path": path, "format": "png", "formatVersion": "png-1", "hash": hash, "origin": {"type": "decision", "ref": "D-010"}}));
        d["assets"] = Value::Array(assets);
        d["app"]["icon"] = json!({"flat": "appIcon"});
    });
}
