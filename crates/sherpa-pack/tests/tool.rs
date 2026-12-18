//! Pinned tools (`docs/rewrite/spec/10-packs.md` FS-PACK-28): fetched once into the person's cache
//! and refused unless the archive has the pinned SHA-256. `curl` and `tar` are answered by
//! recordings; no test reaches the network.

#![expect(
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use sherpa_base::Cancel;
use sherpa_pack::{Files, Pack, load, tool};
use sherpa_tools::{Exit, Recording, Replay, ToolCall, ToolOutcome};

const ARCHIVE: &[u8] = b"the archive";
const PARTIAL: &str = "{cache}/tools/ios/.partial/fmt-1.2.0";

fn pack() -> Pack {
    let sha = hex::encode(Sha256::digest(ARCHIVE));
    let manifest = format!(
        "{}tools:\n  fmt: {{version: 1.2.0, url: \"https://tools.example/fmt-{{{{ version }}}}.tar.gz\", sha256: {sha}, program: bin/fmt}}\nsettings:\n  formatter: {{scope: machine, type: path, group: build, provide: fmt, description: The formatter.}}\n",
        common::MANIFEST
    );
    let files: Files = BTreeMap::from([
        ("pack.yaml".to_owned(), manifest.into_bytes()),
        (
            "templates/Port.tpl".to_owned(),
            b"{% for op in file.operations %}\nfunc {{ op | camel }}()\n{% endfor %}\n".to_vec(),
        ),
    ]);
    let loaded = load(files, Some("ios"));
    loaded
        .pack
        .unwrap_or_else(|| panic!("the pack loads: {:?}", loaded.diagnostics))
}

fn recording(program: &str, args: &[&str], files: &[(&str, &[u8])]) -> Recording {
    Recording {
        call: ToolCall::new(program, args.iter().copied(), Duration::from_mins(30)),
        outcome: ToolOutcome {
            exit: Exit::Code(0),
            stdout: String::new(),
            stderr: String::new(),
            files: files
                .iter()
                .map(|(p, b)| ((*p).to_owned(), b.to_vec()))
                .collect(),
        },
        skipped: Vec::new(),
    }
}

fn download(bytes: &[u8]) -> Recording {
    let archive = format!("{PARTIAL}/archive");
    recording(
        "curl",
        &[
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--output",
            &archive,
            "https://tools.example/fmt-1.2.0.tar.gz",
        ],
        &[(&archive, bytes)],
    )
}

fn unpack() -> Recording {
    let archive = format!("{PARTIAL}/archive");
    let unpacked = format!("{PARTIAL}/unpacked");
    let program = format!("{unpacked}/bin/fmt");
    recording(
        "tar",
        &["-xf", &archive, "-C", &unpacked],
        &[(&program, b"#!fmt\n")],
    )
}

fn files_under(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.display().to_string());
            }
        }
    }
    out
}

// spec: FS-PACK-28
#[test]
fn fs_pack_28_fetched_tool_is_checked_and_put_in_place() {
    let cache = tempfile::tempdir().expect("a folder");
    let tools = Replay::new(vec![download(ARCHIVE), unpack()]);
    let program = tool::ensure(&pack(), "fmt", cache.path(), &tools, &Cancel::new())
        .expect("the tool is fetched");
    assert_eq!(program, cache.path().join("tools/ios/fmt/1.2.0/bin/fmt"));
    assert!(program.is_file());
    assert!(
        !cache.path().join("tools/ios/.partial/fmt-1.2.0").exists(),
        "the temporary folder is gone"
    );
}

// spec: FS-PACK-28
#[test]
fn fs_pack_28_wrong_hash_is_refused() {
    let cache = tempfile::tempdir().expect("a folder");
    let tools = Replay::new(vec![download(b"other bytes")]);
    let d = tool::ensure(&pack(), "fmt", cache.path(), &tools, &Cancel::new())
        .expect_err("a wrong hash is refused");
    assert_eq!(d.rule.as_str(), "tool/hash");
    assert_eq!(
        files_under(&cache.path().join("tools")),
        Vec::<String>::new()
    );
}

// spec: FS-PACK-28
#[test]
fn fs_pack_28_cached_tool_is_not_fetched() {
    let cache = tempfile::tempdir().expect("a folder");
    let program = cache.path().join("tools/ios/fmt/1.2.0/bin/fmt");
    std::fs::create_dir_all(program.parent().expect("a parent")).expect("folders");
    std::fs::write(&program, b"#!fmt\n").expect("written");
    let none = Replay::new(vec![]);
    let found = tool::resolve(
        &pack(),
        "formatter",
        None,
        cache.path(),
        &none,
        &Cancel::new(),
    )
    .expect("no fetch is needed");
    assert_eq!(found.as_deref(), Some(program.to_string_lossy().as_ref()));
}

// spec: FS-PACK-28
#[test]
fn fs_pack_28_set_value_wins() {
    let cache = tempfile::tempdir().expect("a folder");
    let none = Replay::new(vec![]);
    let found = tool::resolve(
        &pack(),
        "formatter",
        Some("/opt/fmt"),
        cache.path(),
        &none,
        &Cancel::new(),
    )
    .expect("the set value is used");
    assert_eq!(found.as_deref(), Some("/opt/fmt"));
    assert_eq!(files_under(cache.path()), Vec::<String>::new());
}

// spec: FS-PACK-28
#[test]
fn fs_pack_28_unanswered_fetch_is_unrecorded() {
    let cache = tempfile::tempdir().expect("a folder");
    let d = tool::ensure(
        &pack(),
        "fmt",
        cache.path(),
        &Replay::new(vec![]),
        &Cancel::new(),
    )
    .expect_err("no recording answers");
    assert_eq!(d.rule.as_str(), "tool/unrecorded");
}
