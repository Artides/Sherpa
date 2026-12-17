//! The deterministic checks on Lend, and the pins the engine writes into it.

use std::collections::BTreeSet;
use std::path::PathBuf;

use sherpa_ir::check::{Context, check};
use sherpa_ir::project::Snapshot;

fn lend_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lend")
}

fn context() -> Context {
    let ids = |prefix: &str, n: usize| {
        (1..=n)
            .map(|i| format!("{prefix}-{i}"))
            .collect::<BTreeSet<_>>()
    };
    let mut brief = ids("R", 40);
    for kind in ["G", "X", "N", "A"] {
        brief.extend(ids(kind, 40));
    }
    Context {
        root: Some(lend_root()),
        brief: Some(brief),
        decisions: None,
        rules: None,
        targets: Some(["ios", "android"].map(str::to_owned).into()),
        context_tokens: None,
    }
}

fn render(d: &[sherpa_base::Diagnostic]) -> String {
    d.iter()
        .map(|d| {
            format!(
                "{:?} {} {} {} {:?}",
                d.severity,
                d.rule.as_str(),
                d.file.as_deref().unwrap_or(""),
                d.pointer.as_deref().unwrap_or(""),
                d.params
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// spec: FS-APP-12
#[test]
fn lend_checks_clean() {
    let snapshot = Snapshot::read(&lend_root()).unwrap();
    assert_eq!(snapshot.working.len(), 8);
    let found = check(&snapshot, &context());
    assert!(found.is_empty(), "{}", render(&found));
}

// spec: FS-IR-66
#[test]
fn fs_ir_66_lend_pins_are_the_engines() {
    let snapshot = Snapshot::read(&lend_root()).unwrap();
    let pins = sherpa_ir::check::expected_pins(&snapshot, &context());
    let mut stale = Vec::new();
    for (id, entry) in &snapshot.working {
        let mut ir = entry.ir.clone();
        let Some(by_alias) = pins.get(id) else {
            continue;
        };
        for req in &mut ir.header_mut().requires {
            req.pinned = by_alias.get(&req.alias).cloned();
        }
        let emitted = sherpa_text::to_yaml(&ir.to_json().unwrap()).unwrap();
        if emitted != entry.text {
            if std::env::var_os("SHERPA_BLESS").is_some() {
                std::fs::write(lend_root().join(&entry.path), emitted).unwrap();
            } else {
                stale.push(id.clone());
            }
        }
    }
    assert_eq!(
        stale,
        Vec::<String>::new(),
        "pins differ; SHERPA_BLESS=1 writes the engine's"
    );
}
