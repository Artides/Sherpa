//! Lend's eight IR files (FS-APP-12): they load clean and each is its own canonical emission.

use std::path::{Path, PathBuf};

use sherpa_ir::load::load;

const FILES: [&str; 8] = [
    "lend.domain",
    "lend.loan-store",
    "lend.reminders",
    "lend.contacts",
    "lend.clock",
    "lend.loans",
    "lend.friends",
    "lend.app",
];

fn ir_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lend/.sherpa/ir")
}

// spec: FS-APP-12
#[test]
fn fs_app_12_lend_has_eight_files_that_load() {
    let mut found: Vec<String> = std::fs::read_dir(ir_dir())
        .unwrap()
        .filter_map(|e| {
            e.ok()?
                .file_name()
                .to_str()?
                .strip_suffix(".yaml")
                .map(str::to_owned)
        })
        .collect();
    found.sort();
    let mut expected: Vec<String> = FILES.iter().map(|s| (*s).to_owned()).collect();
    expected.sort();
    assert_eq!(found, expected);
    for id in FILES {
        let path = format!(".sherpa/ir/{id}.yaml");
        let text = std::fs::read_to_string(ir_dir().join(format!("{id}.yaml"))).unwrap();
        let loaded = load(&text, &path);
        assert_eq!(loaded.diagnostics, vec![], "{id}");
        assert_eq!(loaded.file.unwrap().header().id, id);
    }
}

// spec: FS-IR-09
#[test]
fn fs_ir_09_lend_files_are_canonical() {
    let mut stale = Vec::new();
    for id in FILES {
        let file = ir_dir().join(format!("{id}.yaml"));
        let text = std::fs::read_to_string(&file).unwrap();
        let Some(ir) = load(&text, id).file else {
            continue;
        };
        let emitted = sherpa_text::to_yaml(&ir.to_json().unwrap()).unwrap();
        if emitted != text {
            if std::env::var_os("SHERPA_BLESS").is_some() {
                std::fs::write(&file, emitted).unwrap();
            } else {
                stale.push(id);
            }
        }
    }
    assert_eq!(
        stale,
        Vec::<&str>::new(),
        "not canonical; SHERPA_BLESS=1 rewrites them"
    );
}

// spec: FS-APP-03
#[test]
fn fs_app_03_invariants_cite_their_guardrails() {
    let texts: Vec<(String, String)> = FILES
        .iter()
        .map(|f| {
            let path = ir_dir().join(format!("{f}.yaml"));
            (
                format!(".sherpa/ir/{f}.yaml"),
                std::fs::read_to_string(path).expect("the file reads"),
            )
        })
        .collect();
    let snapshot = sherpa_ir::project::Snapshot::from_texts(texts);
    let brief: std::collections::BTreeSet<String> =
        ["G-1", "G-2", "G-3", "G-4"].map(str::to_owned).into();
    let m = sherpa_ir::trace::matrix(&snapshot, &brief);
    assert!(m.uncited_entries.is_empty(), "{:?}", m.uncited_entries);
    assert!(
        m.entries["G-4"]
            .iter()
            .any(|e| e.ir == "lend.domain" && e.path == "/types/0/entity/invariants/2")
    );
}
