//! Recorded operations, replay, freezes and bumps on a temporary copy of Lend whose IR files were
//! written by the engine (FS-IR-70…76).
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sherpa_base::{Diagnostic, Hash};
use sherpa_ir::check::{Context, check};
use sherpa_ir::hash::{content_hash, data_hash};
use sherpa_ir::integrity;
use sherpa_ir::lifecycle::{Action, LifecycleError, bump, freeze, frozen_path};
use sherpa_ir::load::load;
use sherpa_ir::ops::{By, OpError, Provenance, log_path, record, working_path};
use sherpa_ir::project::Snapshot;
use sherpa_ir::version::Level;

const AT: &str = "2027-01-02T03:04:05Z";

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lend")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

/// A project holding Lend: its catalogues copied, its IR files written by the engine (`by: write`).
struct Project {
    dir: tempfile::TempDir,
}

impl Project {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["strings", "tokens"] {
            copy_dir(&fixtures().join(folder), &dir.path().join(folder));
        }
        let ir = fixtures().join(".sherpa/ir");
        let mut names: Vec<_> = fs::read_dir(&ir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| Path::new(n).extension().is_some_and(|e| e == "yaml"))
            .collect();
        names.sort();
        for name in names {
            let text = fs::read_to_string(ir.join(&name)).unwrap();
            let data = load(&text, &name).file.unwrap().to_json().unwrap();
            let id = name.trim_end_matches(".yaml");
            record(dir.path(), id, None, &data, By::Write, prov()).unwrap();
        }
        Self { dir }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot::read(self.root()).unwrap()
    }

    fn context(&self) -> Context {
        Context {
            root: Some(self.root().to_owned()),
            brief: Some(
                (1..=40)
                    .map(|i| format!("R-{i}"))
                    .chain(
                        ["G", "X", "N", "A"]
                            .iter()
                            .flat_map(|k| (1..=40).map(move |i| format!("{k}-{i}"))),
                    )
                    .collect(),
            ),
            decisions: None,
            rules: None,
            targets: Some(["ios", "android"].map(str::to_owned).into()),
            context_tokens: None,
        }
    }

    fn data(&self, id: &str) -> Value {
        self.snapshot().working[id].data.clone()
    }

    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.root().join(path), text).unwrap();
    }

    /// Records a revision of `id` made by `change` on its data.
    fn revise(&self, id: &str, change: impl FnOnce(&mut Value)) {
        let before = self.data(id);
        let mut after = before.clone();
        change(&mut after);
        record(self.root(), id, Some(&before), &after, By::Revise, prov()).unwrap();
    }

    fn freeze(&self, id: &str) -> Result<Hash, LifecycleError> {
        let snapshot = self.snapshot();
        let shown = content_hash(&snapshot.working[id].data).unwrap();
        freeze(
            self.root(),
            &snapshot,
            &self.context(),
            id,
            "A-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f",
            AT,
            &shown,
        )
    }

    /// Every file of the project and its bytes.
    fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            for e in fs::read_dir(dir).unwrap() {
                let e = e.unwrap();
                if e.file_type().unwrap().is_dir() {
                    walk(&e.path(), out);
                } else {
                    out.push((e.path(), fs::read(e.path()).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(self.root(), &mut out);
        out.sort();
        out
    }
}

fn prov() -> Provenance {
    Provenance {
        role: Some("ir-writer".into()),
        model: None,
        run: Some("CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f".into()),
        at: Some(AT.into()),
    }
}

fn rules(found: &[Diagnostic]) -> BTreeSet<String> {
    found.iter().map(|d| d.rule.as_str().to_owned()).collect()
}

fn find<'a>(found: &'a [Diagnostic], rule: &str) -> &'a Diagnostic {
    found
        .iter()
        .find(|d| d.rule.as_str() == rule)
        .unwrap_or_else(|| panic!("no {rule} in {:?}", rules(found)))
}

#[test]
fn written_project_is_clean() {
    let p = Project::new();
    let snapshot = p.snapshot();
    let errors: Vec<_> = check(&snapshot, &p.context())
        .into_iter()
        .chain(integrity::check(&snapshot))
        .filter(|d| d.severity == sherpa_base::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{:?}", rules(&errors));
}

// spec: FS-IR-74
#[test]
fn fs_ir_74_patch_reproduces_to() {
    let p = Project::new();
    p.revise("lend.domain", |d| {
        d["description"] = json!("Loans, friends and their rules.");
    });
    p.revise("lend.domain", |d| {
        d["provides"].as_array_mut().unwrap().pop();
    });
    let snapshot = p.snapshot();
    for log in snapshot.logs.values() {
        let mut data: Option<Value> = None;
        for line in &log.lines {
            let op = line.as_ref().unwrap();
            let next = op.apply(data.as_ref()).unwrap();
            assert_eq!(data_hash(&next).unwrap(), op.to);
            data = Some(next);
        }
    }
    assert_eq!(snapshot.logs["lend.domain"].lines.len(), 3);
}

// spec: FS-IR-74
#[test]
fn fs_ir_74_invalid_result_is_refused() {
    let p = Project::new();
    let before = p.data("lend.domain");
    let mut after = before.clone();
    after.as_object_mut().unwrap().remove("title");
    let (log, file) = (
        p.text(&log_path("lend.domain")),
        p.text(&working_path("lend.domain")),
    );
    let refused = record(
        p.root(),
        "lend.domain",
        Some(&before),
        &after,
        By::Revise,
        prov(),
    );
    assert!(
        matches!(refused, Err(OpError::Invalid(ref d)) if d.iter().any(|d| d.rule.as_str() == "schema/required"))
    );
    assert_eq!(p.text(&log_path("lend.domain")), log);
    assert_eq!(p.text(&working_path("lend.domain")), file);
}

// spec: FS-IR-75
#[test]
fn fs_ir_75_edited_value_is_hand_edited() {
    let p = Project::new();
    let path = working_path("lend.loan-store");
    p.write(
        &path,
        &p.text(&path)
            .replacen("expr: result.id != \"\"", "expr: result.id == \"\"", 1),
    );
    let found = integrity::check(&p.snapshot());
    assert_eq!(
        find(&found, "ir/hand-edited").file.as_deref(),
        Some(path.as_str())
    );
}

// spec: FS-IR-75
#[test]
fn fs_ir_75_reformatted_file_is_hand_edited() {
    let p = Project::new();
    let path = working_path("lend.loan-store");
    // Same data, other bytes: a quoted title and a blank line between two top-level keys.
    let wide = p
        .text(&path)
        .replacen("title: Loan store\n", "title: 'Loan store'\n\n", 1);
    p.write(&path, &wide);
    let snapshot = p.snapshot();
    assert_eq!(
        snapshot.working["lend.loan-store"].data,
        Project::new().data("lend.loan-store")
    );
    let found = integrity::check(&snapshot);
    assert_eq!(
        find(&found, "ir/hand-edited").file.as_deref(),
        Some(path.as_str())
    );
}

// spec: FS-IR-76
#[test]
fn fs_ir_76_replay_is_clean() {
    let p = Project::new();
    p.revise("lend.loans", |d| {
        d["description"] = json!("Lending things to friends.");
    });
    let before = p.files();
    assert_eq!(integrity::replay(&p.snapshot()), Vec::new());
    assert_eq!(p.files(), before);
}

// spec: FS-IR-76
#[test]
fn fs_ir_76_forged_line_is_found() {
    let p = Project::new();
    p.revise("lend.loans", |d| {
        d["description"] = json!("Lending things to friends.");
    });
    p.revise("lend.loans", |d| d["title"] = json!("Loans"));
    let path = log_path("lend.loans");
    let mut lines: Vec<Value> = p
        .text(&path)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    lines[1]["to"] = json!(Hash::of_bytes(b"forged").to_string());
    let text: String = lines
        .iter()
        .fold(String::new(), |out, l| out + &l.to_string() + "\n");
    p.write(&path, &text);
    let found = integrity::replay(&p.snapshot());
    let d = find(&found, "ir/replay/mismatch");
    assert_eq!(d.params.get("line").map(String::as_str), Some("2"));
    assert_eq!(found.len(), 1);
}

// spec: FS-IR-71
#[test]
fn fs_ir_71_freeze_needs_frozen_providers() {
    let p = Project::new();
    let before = p.files();
    let Err(LifecycleError::Refused(found)) = p.freeze("lend.loans") else {
        panic!("the freeze was not refused");
    };
    assert_eq!(
        find(&found, "ir/freeze/provider").pointer.as_deref(),
        Some("/requires/0")
    );
    assert_eq!(p.files(), before);
}

// spec: FS-IR-71
#[test]
fn fs_ir_71_frozen_copy_equals_file() {
    let p = Project::new();
    let hash = p.freeze("lend.domain").unwrap();
    let copy = p.text(&frozen_path("lend.domain", "0.1.0".parse().unwrap()));
    assert_eq!(copy, p.text(&working_path("lend.domain")));
    let snapshot = p.snapshot();
    let frozen = snapshot.working["lend.domain"]
        .ir
        .header()
        .frozen
        .clone()
        .unwrap();
    assert_eq!(frozen.hash, hash.to_string());
    assert_eq!(
        frozen.hash,
        content_hash(&snapshot.working["lend.domain"].data)
            .unwrap()
            .to_string()
    );
    assert!(
        integrity::check(&snapshot)
            .iter()
            .all(|d| d.file.as_deref() != Some(&working_path("lend.domain")[..]))
    );
}

// spec: FS-IR-72
#[test]
fn fs_ir_72_tampered_copy() {
    let p = Project::new();
    p.freeze("lend.domain").unwrap();
    let path = frozen_path("lend.domain", "0.1.0".parse().unwrap());
    p.write(
        &path,
        &p.text(&path)
            .replacen("description: ", "description: Changed. ", 1),
    );
    let found = integrity::check(&p.snapshot());
    assert_eq!(
        find(&found, "ir/freeze/tampered").file.as_deref(),
        Some(path.as_str())
    );
}

// spec: FS-IR-72
#[test]
fn fs_ir_72_frozen_working_file_changed() {
    let p = Project::new();
    p.freeze("lend.domain").unwrap();
    let path = working_path("lend.domain");
    p.write(
        &path,
        &p.text(&path)
            .replacen("description: ", "description: Changed. ", 1),
    );
    let found = integrity::check(&p.snapshot());
    assert_eq!(
        find(&found, "ir/freeze/changed").file.as_deref(),
        Some(path.as_str())
    );
}

// spec: FS-IR-73
#[test]
fn fs_ir_73_bump_opens_a_draft() {
    for (range, action) in [
        ("^0.1.0", Action::NewVersion),
        ("^0.2.0", Action::LinkAgain),
    ] {
        let p = Project::new();
        p.revise("lend.loans", |d| d["requires"][0]["version"] = json!(range));
        p.freeze("lend.domain").unwrap();
        let frozen = p.snapshot().frozen["lend.domain"][&"0.1.0".parse().unwrap()]
            .data
            .clone();
        let bumped = bump(p.root(), &p.snapshot(), "lend.domain", Level::Minor, prov()).unwrap();
        assert_eq!(bumped.version.to_string(), "0.2.0");
        let snapshot = p.snapshot();
        let header = snapshot.working["lend.domain"].ir.header();
        assert_eq!(
            (header.version.to_string().as_str(), header.frozen.is_none()),
            ("0.2.0", true)
        );
        assert_eq!(header.status, sherpa_ir::model::Status::Draft);
        let chain = snapshot.logs["lend.domain"].current();
        assert_eq!(chain.len(), 1);
        let op = chain[0].as_ref().unwrap();
        assert_eq!(
            (op.by, op.from),
            (By::Bump, Some(data_hash(&frozen).unwrap()))
        );
        let loans = bumped.impact.iter().find(|i| i.ir == "lend.loans").unwrap();
        assert_eq!(loans.action, action, "{range}");
    }
}

// spec: FS-IR-73
#[test]
fn fs_ir_73_bump_of_a_draft_is_refused() {
    let p = Project::new();
    let Err(LifecycleError::Refused(found)) =
        bump(p.root(), &p.snapshot(), "lend.domain", Level::Minor, prov())
    else {
        panic!("the bump was not refused");
    };
    find(&found, "ir/bump/draft");
}

// spec: FS-IR-70
#[test]
fn fs_ir_70_minor_cannot_change_provided() {
    let p = Project::new();
    p.freeze("lend.domain").unwrap();
    bump(p.root(), &p.snapshot(), "lend.domain", Level::Minor, prov()).unwrap();
    p.revise("lend.domain", |d| {
        let loan = d["types"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|t| t["entity"]["id"] == "Loan")
            .unwrap();
        loan["entity"]["fields"].as_array_mut().unwrap().push(json!({
            "id": "note", "title": "Note", "description": "A note on the loan.", "type": "string"
        }));
    });
    let found = integrity::check(&p.snapshot());
    let d = find(&found, "ir/version/minor");
    assert_eq!(d.params.get("element").map(String::as_str), Some("Loan"));
}

// spec: FS-IR-70
#[test]
fn fs_ir_70_major_may_change_provided() {
    let p = Project::new();
    p.freeze("lend.domain").unwrap();
    bump(p.root(), &p.snapshot(), "lend.domain", Level::Major, prov()).unwrap();
    p.revise("lend.domain", |d| {
        d["provides"]
            .as_array_mut()
            .unwrap()
            .retain(|n| n != "InvalidLoan");
    });
    let found = integrity::check(&p.snapshot());
    assert!(
        !rules(&found).iter().any(|r| r.starts_with("ir/version/")),
        "{:?}",
        rules(&found)
    );
}

// spec: FS-IR-68
#[test]
fn fs_ir_68_refs_cross_files() {
    use sherpa_ir::refs::{RefKind, refs};
    let p = Project::new();
    p.revise("lend.loans", |d| {
        d["description"] = json!("Lends things; a loan follows LoanLifecycle.");
    });
    let before = p.files();
    let found = refs(&p.snapshot(), "lend.domain", "LoanLifecycle").unwrap();
    let has = |ir: &str, kind: RefKind, pointer: &str| {
        found
            .iter()
            .any(|r| r.ir == ir && r.kind == kind && r.pointer == pointer && r.span.is_some())
    };
    assert!(
        has("lend.domain", RefKind::Declaration, "/lifecycles/0/id"),
        "{found:#?}"
    );
    assert!(
        has("lend.domain", RefKind::Provides, "/provides/3"),
        "{found:#?}"
    );
    let applies: Vec<_> = found
        .iter()
        .filter(|r| {
            r.ir == "lend.loans"
                && r.kind == RefKind::Value
                && r.pointer.ends_with("/apply/machine")
        })
        .collect();
    assert_eq!(applies.len(), 2, "{found:#?}");
    assert!(
        has("lend.loans", RefKind::Prose, "/description"),
        "{found:#?}"
    );
    assert!(
        found
            .iter()
            .all(|r| !r.frozen && r.version.to_string() == "0.1.0")
    );
    assert_eq!(p.files(), before, "a read writes nothing");
}

// spec: FS-IR-69
#[test]
fn fs_ir_69_rename_reaches_dependents() {
    use sherpa_ir::refs::rename;
    let p = Project::new();
    let changed = rename(
        p.root(),
        &p.snapshot(),
        &p.context(),
        "lend.domain",
        "LoanLifecycle",
        "LoanLife",
        &prov(),
    )
    .unwrap();
    assert_eq!(changed, ["lend.domain", "lend.loans"]);
    assert!(
        p.text(&working_path("lend.domain"))
            .contains("  - id: LoanLife\n")
    );
    assert!(
        p.text(&working_path("lend.loans"))
            .contains("machine: domain.LoanLife\n")
    );
    let snapshot = p.snapshot();
    for id in ["lend.domain", "lend.loans"] {
        let last = snapshot.logs[id].lines.last().unwrap().as_ref().unwrap();
        assert_eq!(last.by, By::Rename);
    }
    assert_eq!(integrity::replay(&snapshot), Vec::new());
    let errors: Vec<_> = check(&snapshot, &p.context())
        .into_iter()
        .chain(integrity::check(&snapshot))
        .filter(|d| d.severity == sherpa_base::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{:?}", rules(&errors));
}

// spec: FS-IR-69
#[test]
fn fs_ir_69_collision_is_refused() {
    use sherpa_ir::refs::{RenameError, rename};
    let p = Project::new();
    let before = p.files();
    let Err(RenameError::Refused(found)) = rename(
        p.root(),
        &p.snapshot(),
        &p.context(),
        "lend.domain",
        "Loan",
        "Friend",
        &prov(),
    ) else {
        panic!("the rename was not refused");
    };
    find(&found, "ir/rename/collision");
    assert_eq!(p.files(), before);
}

fn cached(p: &Project) -> sherpa_ir::check::Cached {
    sherpa_ir::check::check_cached(
        &p.snapshot(),
        &p.context(),
        &p.root().join(sherpa_ir::check::CACHE_DIR),
    )
}

// spec: FS-IR-83
#[test]
fn fs_ir_83_check_writes_nothing() {
    let p = Project::new();
    let outside = |p: &Project| -> Vec<(PathBuf, Vec<u8>)> {
        p.files()
            .into_iter()
            .filter(|(f, _)| !f.starts_with(p.root().join(sherpa_ir::check::CACHE_DIR)))
            .collect()
    };
    let before = outside(&p);
    let first = cached(&p);
    assert_eq!(first.diagnostics, check(&p.snapshot(), &p.context()));
    assert_eq!(outside(&p), before);
}

// spec: FS-IR-83
#[test]
fn fs_ir_83_cache_follows_providers() {
    let p = Project::new();
    assert_eq!(cached(&p).checked.len(), 8);
    let again = cached(&p);
    assert!(again.checked.is_empty(), "{:?}", again.checked);
    assert_eq!(again.diagnostics, check(&p.snapshot(), &p.context()));
    p.revise("lend.domain", |d| {
        d["description"] = json!("Loans and friends, and their rules.");
    });
    let after = cached(&p);
    let snapshot = p.snapshot();
    let dependents: BTreeSet<String> = snapshot
        .working
        .iter()
        .filter(|(_, e)| e.ir.header().requires.iter().any(|r| r.ir == "lend.domain"))
        .map(|(id, _)| id.clone())
        .collect();
    assert!(after.checked.contains("lend.domain"));
    assert!(
        dependents.is_subset(&after.checked),
        "{:?} {:?}",
        dependents,
        after.checked
    );
    for unrelated in ["lend.clock", "lend.contacts"] {
        assert!(
            !after.checked.contains(unrelated),
            "{unrelated}: {:?}",
            after.checked
        );
    }
    assert_eq!(after.diagnostics, check(&snapshot, &p.context()));
}

/// Freezes `lend.loans` 0.1.0 and its providers, then opens 0.2.0 as a draft.
fn loans_after_freeze() -> Project {
    let p = Project::new();
    for id in [
        "lend.domain",
        "lend.loan-store",
        "lend.reminders",
        "lend.clock",
        "lend.loans",
    ] {
        p.freeze(id).unwrap_or_else(|e| panic!("{id}: {e}"));
    }
    bump(p.root(), &p.snapshot(), "lend.loans", Level::Minor, prov()).unwrap();
    p
}

fn scenario(d: &mut Value, id: &str) -> usize {
    d["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .position(|s| s["id"] == id)
        .unwrap()
}

// spec: FS-IR-52
#[test]
fn fs_ir_52_changed_locked_scenario() {
    let p = loans_after_freeze();
    p.revise("lend.loans", |d| {
        let i = scenario(d, "saveTimesOut");
        let steps = d["scenarios"][i]["steps"].as_array_mut().unwrap();
        let expect = steps
            .iter_mut()
            .rev()
            .find(|s| s.get("expect").is_some())
            .unwrap();
        expect["expect"]["state"] = json!("editing");
    });
    let found = integrity::check(&p.snapshot());
    let d = find(&found, "ir/scenario/locked");
    assert_eq!(
        d.params.get("scenario").map(String::as_str),
        Some("saveTimesOut")
    );
}

// spec: FS-IR-52
#[test]
fn fs_ir_52_rename_keeps_the_lock() {
    // Lend's form screen is `AddLoan` (the spec's example calls it `NewLoan`).
    let p = loans_after_freeze();
    sherpa_ir::refs::rename(
        p.root(),
        &p.snapshot(),
        &p.context(),
        "lend.loans",
        "AddLoan",
        "LendScreen",
        &prov(),
    )
    .unwrap();
    assert!(
        p.text(&working_path("lend.loans"))
            .contains("screen: LendScreen\n")
    );
    let found = integrity::check(&p.snapshot());
    assert_eq!(found, Vec::new());
}
