//! The committed schemas are fresh (FS-BRIEF-03), and the Lend fixture is canonical with its chain
//! hashes. `SHERPA_BLESS=1` rewrites both.

#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

mod common;

use std::path::{Path, PathBuf};

use sherpa_brief::Brief;
use sherpa_brief::merge::update_chain;
use sherpa_brief::model::Link;
use sherpa_brief::schema::{Record, schema};
use sherpa_brief::write::to_text;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn bless() -> bool {
    std::env::var_os("SHERPA_BLESS").is_some()
}

fn check(path: &Path, fresh: &str, stale: &mut Vec<String>) {
    if bless() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, fresh).unwrap();
        return;
    }
    if std::fs::read_to_string(path).ok().as_deref() != Some(fresh) {
        stale.push(path.display().to_string());
    }
}

// spec: FS-BRIEF-03
#[test]
fn fs_brief_03_committed_schemas_are_fresh() {
    let mut stale = Vec::new();
    for record in Record::ALL {
        let fresh = sherpa_base::to_canonical_file(&schema(record)).unwrap();
        check(
            &repository().join(format!("schemas/brief/{}.schema.json", record.name())),
            &fresh,
            &mut stale,
        );
    }
    assert!(
        stale.is_empty(),
        "stale, regenerate with SHERPA_BLESS=1: {stale:?}"
    );
}

fn read_any<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    let text = std::fs::read_to_string(path).unwrap();
    let source = sherpa_text::read(&text, &path.display().to_string());
    assert!(source.is_clean(), "{:?}", source.diagnostics);
    serde_json::from_value(source.root.unwrap().to_json()).unwrap()
}

/// The fixture as the engine's writer writes it, with each chain item's hash computed from its link.
// spec: FS-BRIEF-09
#[test]
fn lend_fixture_is_canonical() {
    let dir = common::root().join(".sherpa/briefs");
    let links: Vec<(PathBuf, Link)> = ["lend.1.functional.yaml", "lend.2.architecture.yaml"]
        .iter()
        .map(|name| (dir.join(name), read_any::<Link>(&dir.join(name))))
        .collect();
    let brief_path = dir.join("lend.brief.yaml");
    let mut brief: Brief = read_any(&brief_path);
    for (_, link) in &links {
        let last = brief
            .chain
            .iter()
            .find(|c| c.link == link.id)
            .map(|c| c.last)
            .unwrap();
        let mut cut = link.clone();
        cut.turns.retain(|t| t.n <= last);
        update_chain(&mut brief, &cut).unwrap();
    }
    let mut stale = Vec::new();
    for (path, link) in &links {
        check(path, &to_text(link).unwrap(), &mut stale);
    }
    check(&brief_path, &to_text(&brief).unwrap(), &mut stale);
    assert!(
        stale.is_empty(),
        "not canonical, regenerate with SHERPA_BLESS=1: {stale:?}"
    );
}
