//! The committed schemas and field reference are fresh (FS-IR-08). `SHERPA_BLESS=1` rewrites them.

#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::path::{Path, PathBuf};

use sherpa_ir::Kind;
use sherpa_ir::schema::{reference, schema};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(path: &Path, fresh: &str, stale: &mut Vec<String>) {
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, fresh).unwrap();
        return;
    }
    if std::fs::read_to_string(path).ok().as_deref() != Some(fresh) {
        stale.push(path.display().to_string());
    }
}

// spec: FS-IR-08
#[test]
fn fs_ir_08_committed_schemas_are_fresh() {
    let mut stale = Vec::new();
    for kind in [Kind::Domain, Kind::Port, Kind::Feature, Kind::Composition] {
        let fresh = sherpa_base::to_canonical_file(&schema(kind)).unwrap();
        check(
            &root().join(format!("schemas/ir/{}.schema.json", kind.name())),
            &fresh,
            &mut stale,
        );
    }
    check(
        &root().join("docs/ir-reference.md"),
        &reference(),
        &mut stale,
    );
    assert!(
        stale.is_empty(),
        "stale, regenerate with SHERPA_BLESS=1: {stale:?}"
    );
}

// spec: FS-IR-08
#[test]
fn fs_ir_08_every_element_map_is_closed() {
    fn walk(v: &serde_json::Value, open: &mut Vec<String>, at: &str) {
        match v {
            serde_json::Value::Object(m) => {
                if m.contains_key("properties")
                    && m.get("additionalProperties") != Some(&serde_json::Value::Bool(false))
                {
                    open.push(at.to_owned());
                }
                for (k, c) in m {
                    walk(c, open, &format!("{at}/{k}"));
                }
            }
            serde_json::Value::Array(a) => a
                .iter()
                .enumerate()
                .for_each(|(i, c)| walk(c, open, &format!("{at}/{i}"))),
            _ => {}
        }
    }
    for kind in [Kind::Domain, Kind::Port, Kind::Feature, Kind::Composition] {
        let mut open = Vec::new();
        walk(&schema(kind), &mut open, "");
        assert!(open.is_empty(), "{}: {open:?}", kind.name());
    }
}
