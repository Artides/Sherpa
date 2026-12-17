//! Generation on the reference app: the frozen view, keys, the lock, states and drift
//! (FS-GEN-02, 03, 07…17).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};
use sherpa_base::Hash;
use sherpa_engine::generate::lock::{self as lockfile, Lock};
use sherpa_ir::version::Level;

use sherpa_engine::generate::drift::drift;
use sherpa_engine::generate::hook;
use sherpa_engine::generate::key::Process;
use sherpa_engine::generate::lock::Provenance;
use sherpa_engine::generate::plan::{Plan, Settings, State, plan};
use sherpa_engine::generate::replay::replay;
use sherpa_engine::generate::restore::restore;
use sherpa_engine::generate::reuse::reuse;
use sherpa_engine::generate::write::{Written, commit};
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::Pack;
use sherpa_testkit::{lend, pack};

struct Gen {
    dir: tempfile::TempDir,
    pack: Pack,
    settings: Settings,
}

impl Gen {
    fn new() -> Self {
        Self {
            dir: lend::frozen().expect("Lend freezes"),
            pack: pack::default().expect("the test pack loads"),
            settings: Settings {
                targets: vec!["ios".to_owned(), "android".to_owned()],
                process: Process {
                    model: "claude-opus-5-5".to_owned(),
                    prompts: BTreeMap::from([("implementer".to_owned(), "1".to_owned())]),
                    team: None,
                },
                ..Settings::default()
            },
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn plan(&self) -> Plan {
        let snapshot = Snapshot::read(self.root()).expect("the project reads");
        plan(self.root(), &snapshot, "ios", &self.pack, &self.settings)
    }

    fn plan_on(&self, target: &str) -> Plan {
        let snapshot = Snapshot::read(self.root()).expect("the project reads");
        plan(self.root(), &snapshot, target, &self.pack, &self.settings)
    }

    fn with(dir: tempfile::TempDir) -> Self {
        Self { dir, ..Self::new() }
    }

    fn lock(&self) -> Lock {
        lockfile::read(self.root(), "ios")
            .expect("the lock reads")
            .expect("there is a lock")
    }

    fn file(&self, path: &str) -> std::path::PathBuf {
        self.root().join("generated/ios").join(path)
    }

    fn path_of(p: &Plan, unit: &str) -> String {
        p.units
            .iter()
            .find(|u| u.unit.id == unit)
            .map_or_else(|| panic!("no unit {unit}"), |u| u.unit.path.clone())
    }

    fn keys(p: &Plan) -> BTreeMap<String, Hash> {
        p.units.iter().map(|u| (u.unit.id.clone(), u.key)).collect()
    }

    fn new_version(&self, id: &str, level: Level, change: impl FnOnce(&mut Value)) {
        lend::new_version(self.root(), id, level, change).expect("the new version freezes");
    }

    fn generate(&self) -> Plan {
        let p = self.plan();
        assert!(!p.refused(), "{:#?}", p.diagnostics);
        let bodies = p
            .units
            .iter()
            .filter(|u| u.stub.is_some())
            .map(|u| {
                (
                    u.unit.path.clone(),
                    Written {
                        body: format!("public func {}() {{}}\n", u.unit.id.replace('/', "_")),
                        provenance: Provenance {
                            model: "claude-opus-5-5".to_owned(),
                            provider: "scripted".to_owned(),
                            effort: "medium".to_owned(),
                            call: sherpa_base::Hash::of_bytes(b"call"),
                            repairs: 0,
                        },
                    },
                )
            })
            .collect();
        commit(self.root(), &p, &self.pack, &bodies).expect("the plan writes");
        p
    }

    fn states(p: &Plan) -> BTreeMap<String, State> {
        p.units
            .iter()
            .map(|u| (u.unit.id.clone(), u.state))
            .collect()
    }
}

#[test]
fn smoke_generate_then_current() {
    let g = Gen::new();
    let first = g.generate();
    assert!(
        first.units.len() > 10,
        "{:#?} {:#?} {:#?}",
        Gen::states(&first),
        first.waiting,
        first.diagnostics
    );
    assert!(
        first.units.iter().all(|u| u.state == State::New),
        "{:#?}",
        Gen::states(&first)
    );
    let second = g.plan();
    let not_current: Vec<_> = Gen::states(&second)
        .into_iter()
        .filter(|(_, s)| *s != State::Current)
        .collect();
    assert_eq!(not_current, vec![], "{:?}", second.unknown);
    assert_eq!(second.unknown.len(), 0, "{:?}", second.unknown);
    assert!(!drift(&second).blocking);
}

fn changed(a: &BTreeMap<String, Hash>, b: &BTreeMap<String, Hash>) -> BTreeSet<String> {
    a.iter()
        .filter(|(k, v)| b.get(*k).is_some_and(|w| w != *v))
        .map(|(k, _)| k.clone())
        .collect()
}

fn of(ids: &BTreeSet<String>, prefix: &str) -> BTreeSet<String> {
    ids.iter()
        .filter(|i| i.starts_with(prefix))
        .cloned()
        .collect()
}

// spec: FS-GEN-02
#[test]
fn fs_gen_02_draft_is_not_generated() {
    let g = Gen::new();
    g.generate();
    lend::draft_version(g.root(), "lend.loans", Level::Minor, |d| {
        d["screens"][2]["description"] = json!("A changed form.");
    })
    .expect("the draft records");
    let p = g.plan();
    let loans: Vec<_> = p
        .units
        .iter()
        .filter(|u| u.unit.id.starts_with("lend.loans/"))
        .collect();
    assert!(!loans.is_empty());
    for u in loans {
        assert_eq!(
            u.unit.ir.as_ref().map(|(_, v)| v.as_str()),
            Some("0.1.0"),
            "{}",
            u.unit.id
        );
        assert_eq!(u.state, State::Current, "{}", u.unit.id);
    }
}

// spec: FS-GEN-02
#[test]
fn fs_gen_02_out_of_range_provider_waits() {
    let g = Gen::new();
    g.generate();
    g.new_version("lend.loans", Level::Minor, |_| {});
    let p = g.plan();
    let w = p
        .waiting
        .iter()
        .find(|d| d.params.get("ir").map(String::as_str) == Some("lend.app"))
        .expect("lend.app waits");
    assert_eq!(w.rule.as_str(), "gen/waiting");
    assert_eq!(
        w.params.get("requirement").map(String::as_str),
        Some("lend.loans")
    );
    assert!(p.units.iter().all(|u| !u.unit.id.starts_with("lend.app/")));
}

// spec: FS-GEN-03
#[test]
fn fs_gen_03_composition_only_on_its_targets() {
    let g = Gen::with(
        lend::frozen_with(|id, d| {
            if id == "lend.app" {
                d["app"]["targets"] = json!(["ios"]);
            }
        })
        .expect("Lend freezes"),
    );
    let ios = g.plan_on("ios");
    assert!(ios.units.iter().any(|u| u.unit.id.starts_with("lend.app/")));
    let android = g.plan_on("android");
    assert!(
        android
            .units
            .iter()
            .all(|u| !u.unit.id.starts_with("lend.app/"))
    );
    let files: BTreeSet<&str> = android
        .units
        .iter()
        .filter_map(|u| u.unit.ir.as_ref().map(|(i, _)| i.as_str()))
        .collect();
    assert!(
        files.contains("lend.loans") && files.contains("lend.domain"),
        "{files:?}"
    );
}

// spec: FS-GEN-07
#[test]
fn fs_gen_07_header_edit_is_not_drift() {
    let g = Gen::new();
    let p = g.generate();
    let path = g.file(&Gen::path_of(&p, "lend.domain/type/Loan"));
    let text = std::fs::read_to_string(&path).expect("the unit reads");
    let (_, body) = text.split_once('\n').expect("a header line");
    std::fs::write(&path, format!("// another header\n{body}")).expect("the edit writes");
    let d = drift(&g.plan());
    assert!(!d.blocking, "{:#?}", d.diagnostics);
    assert_eq!(d.diagnostics.len(), 0, "{:#?}", d.diagnostics);
}

// spec: FS-GEN-07
// spec: FS-GEN-17
#[test]
fn fs_gen_07_body_edit_is_drift() {
    let g = Gen::new();
    let p = g.generate();
    let rel = Gen::path_of(&p, "lend.domain/type/Loan");
    let path = g.file(&rel);
    let text = std::fs::read_to_string(&path).expect("the unit reads");
    std::fs::write(&path, text.replace("struct", "class")).expect("the edit writes");
    let d = drift(&g.plan());
    assert!(d.blocking);
    let hit = d
        .diagnostics
        .iter()
        .find(|x| x.params.get("path") == Some(&rel))
        .expect("the file is reported");
    assert_eq!(hit.rule.as_str(), "gen/drift");
    assert_eq!(hit.params.get("state").map(String::as_str), Some("edited"));
}

// spec: FS-GEN-08
// spec: FS-GEN-09
#[test]
fn fs_gen_08_patch_version_keeps_test_data() {
    let g = Gen::new();
    let before = g.generate();
    let bytes = std::fs::read(g.file(&Gen::path_of(&before, "lend.domain/domainVectors")))
        .expect("the vectors read");
    g.new_version("lend.domain", Level::Patch, |d| {
        d["description"] = json!("A changed description.");
    });
    let after = g.plan();
    let k0 = Gen::keys(&before);
    let k1 = Gen::keys(&after);
    assert_eq!(
        k0.get("lend.domain/domainVectors"),
        k1.get("lend.domain/domainVectors")
    );
    let unit = after
        .units
        .iter()
        .find(|u| u.unit.id == "lend.domain/domainVectors")
        .expect("the unit is planned");
    assert_eq!(unit.bytes.as_deref(), Some(bytes.as_slice()));
}

// spec: FS-GEN-09
// spec: FS-GEN-15
#[test]
fn fs_gen_09_version_is_not_in_the_key() {
    let g = Gen::new();
    let before = g.generate();
    let snapshot = Snapshot::read(g.root()).expect("reads");
    let view = sherpa_engine::generate::view::frozen_view(&snapshot);
    let hash0 = sherpa_engine::generate::write::code_hash(
        g.root(),
        &view.snapshot,
        &g.pack,
        &g.lock(),
        "lend.domain",
    )
    .expect("a code hash");
    g.new_version("lend.domain", Level::Patch, |_| {});
    let after = g.plan();
    let domain = |p: &Plan| -> BTreeMap<String, Hash> {
        Gen::keys(p)
            .into_iter()
            .filter(|(k, _)| k.starts_with("lend.domain/"))
            .collect()
    };
    assert_eq!(domain(&before), domain(&after));
    assert!(
        after
            .units
            .iter()
            .filter(|u| u.unit.id.starts_with("lend.domain/"))
            .all(|u| {
                u.unit.ir.as_ref().map(|(_, v)| v.as_str()) == Some("0.1.1")
                    && u.state == State::Current
            })
    );
    g.generate();
    let snapshot = Snapshot::read(g.root()).expect("reads");
    let view = sherpa_engine::generate::view::frozen_view(&snapshot);
    let hash1 = sherpa_engine::generate::write::code_hash(
        g.root(),
        &view.snapshot,
        &g.pack,
        &g.lock(),
        "lend.domain",
    )
    .expect("a code hash");
    assert_eq!(hash0, hash1);
    let text = std::fs::read_to_string(g.file(&Gen::path_of(&after, "lend.domain/type/Loan")))
        .expect("reads");
    assert!(
        text.lines()
            .next()
            .is_some_and(|h| h.contains("lend.domain@0.1.1")),
        "{text}"
    );
}

// spec: FS-GEN-09
#[test]
fn fs_gen_09_template_change_moves_the_key() {
    let g = Gen::new();
    let before = g.plan();
    let mut templates: Vec<(&str, &str)> = pack::TEMPLATES.to_vec();
    let changed_text = "public struct {{ element.id }}Contract { }\n";
    for t in &mut templates {
        if t.0 == "templates/Screen.tpl" {
            t.1 = changed_text;
        }
    }
    let g2 = Gen {
        pack: pack::load_files(pack::files(pack::UNITS, "", &templates)).expect("loads"),
        ..Gen::with(lend::frozen().expect("freezes"))
    };
    let after = g2.plan();
    let moved = changed(&Gen::keys(&before), &Gen::keys(&after));
    assert!(!moved.is_empty());
    assert!(
        moved.iter().all(|k| k.contains("/screenContract/")),
        "{moved:?}"
    );
    let all: BTreeSet<String> = before
        .units
        .iter()
        .filter(|u| u.unit.decl.id == "screenContract")
        .map(|u| u.unit.id.clone())
        .collect();
    assert_eq!(moved, all);
}

// spec: FS-GEN-10
#[test]
fn fs_gen_10_new_model_moves_process_only() {
    let mut g = Gen::new();
    let before = g.generate();
    g.settings.process.model = "claude-opus-5-6".to_owned();
    let after = g.plan();
    let models: Vec<_> = after.units.iter().filter(|u| u.halves.is_some()).collect();
    assert!(!models.is_empty());
    for u in &models {
        let old = before
            .units
            .iter()
            .find(|b| b.unit.id == u.unit.id)
            .and_then(|b| b.halves)
            .expect("halves");
        let new = u.halves.expect("halves");
        assert_eq!(old.inputs, new.inputs, "{}", u.unit.id);
        assert_ne!(old.process, new.process, "{}", u.unit.id);
        assert_eq!(u.state, State::Revalidate, "{}", u.unit.id);
    }
    assert!(
        after
            .units
            .iter()
            .filter(|u| u.halves.is_none())
            .all(|u| u.state == State::Current)
    );
}

// spec: FS-GEN-10
#[test]
fn fs_gen_10_effort_moves_nothing() {
    let g = Gen::new();
    let before = g.generate();
    let p = g.plan();
    let bodies = p
        .units
        .iter()
        .filter(|u| u.stub.is_some())
        .map(|u| {
            (
                u.unit.path.clone(),
                Written {
                    body: "public func other() {}\n".to_owned(),
                    provenance: Provenance {
                        model: "claude-opus-5-5".to_owned(),
                        provider: "another".to_owned(),
                        effort: "high".to_owned(),
                        call: Hash::of_bytes(b"other"),
                        repairs: 2,
                    },
                },
            )
        })
        .collect();
    // The units are current: the different provenance writes nothing new.
    commit(g.root(), &p, &g.pack, &bodies).expect("writes");
    assert_eq!(Gen::keys(&before), Gen::keys(&g.plan()));
    assert!(g.plan().units.iter().all(|u| u.state == State::Current));
}

// spec: FS-GEN-11
#[test]
fn fs_gen_11_unrelated_change_keeps_key() {
    let g = Gen::new();
    let before = g.generate();
    g.new_version("lend.loans", Level::Patch, |d| {
        let screens = d["screens"].as_array_mut().expect("screens");
        let add = screens
            .iter_mut()
            .find(|s| s["id"] == "AddLoan")
            .expect("AddLoan");
        add["description"] = json!("Records a thing lent to one friend, with a due date.");
    });
    let after = g.plan();
    let moved = changed(&Gen::keys(&before), &Gen::keys(&after));
    assert!(
        !moved.contains("lend.loans/screenModel/LoanList"),
        "{moved:?}"
    );
    assert!(
        moved.contains("lend.loans/screenModel/AddLoan"),
        "{moved:?}"
    );
}

// spec: FS-GEN-11
#[test]
fn fs_gen_11_referenced_interface_moves_key() {
    let g = Gen::new();
    let before = g.generate();
    g.new_version("lend.domain", Level::Major, |d| {
        let types = d["types"].as_array_mut().expect("types");
        let loan = types
            .iter_mut()
            .find(|t| t["entity"]["id"] == "Loan")
            .expect("Loan");
        loan["entity"]["fields"]
            .as_array_mut()
            .expect("fields")
            .push(json!({"id": "remark", "title": "Remark", "description": "A remark on the loan.", "origin": [{"brief": "R-2"}], "type": "optional<string>"}));
    });
    // Every dependent of the domain takes the new major version, providers first.
    for id in [
        "lend.clock",
        "lend.contacts",
        "lend.loan-store",
        "lend.reminders",
        "lend.friends",
        "lend.loans",
    ] {
        let snapshot = Snapshot::read(g.root()).expect("reads");
        if !snapshot.working[id]
            .ir
            .header()
            .requires
            .iter()
            .any(|r| r.ir == "lend.domain")
        {
            continue;
        }
        g.new_version(id, Level::Patch, |d| {
            for r in d["requires"].as_array_mut().expect("requires") {
                if r["ir"] == "lend.domain" {
                    r["version"] = json!("^1.0.0");
                }
            }
        });
    }
    let after = g.plan();
    let moved = of(
        &changed(&Gen::keys(&before), &Gen::keys(&after)),
        "lend.loans/",
    );
    let models: BTreeSet<String> = after
        .units
        .iter()
        .filter(|u| u.halves.is_some() && u.unit.id.starts_with("lend.loans/"))
        .map(|u| u.unit.id.clone())
        .collect();
    let reads_loan: BTreeSet<String> = after
        .units
        .iter()
        .filter(|u| models.contains(&u.unit.id))
        .filter(|u| {
            let element = u
                .unit
                .scope
                .element
                .as_ref()
                .map_or_else(String::new, |e| e.data.to_string());
            element.contains("domain.Loan")
        })
        .map(|u| u.unit.id.clone())
        .collect();
    assert!(!reads_loan.is_empty());
    let moved_models: BTreeSet<String> = moved.intersection(&models).cloned().collect();
    assert_eq!(moved_models, reads_loan);
}

// spec: FS-GEN-12
#[test]
fn fs_gen_12_plan_names_removals() {
    let g = Gen::new();
    g.generate();
    let mut lock = g.lock();
    let mut ghost = lock.files.values().next().expect("an entry").clone();
    ghost.unit = "lend.loans/screenContract/Gone".to_owned();
    lock.files
        .insert("Sources/LendLoans/GoneContract.swift".to_owned(), ghost);
    std::fs::write(
        g.root().join(lockfile::path("ios")),
        lockfile::bytes(&lock).expect("canonical"),
    )
    .expect("writes");
    let p = g.plan();
    assert!(
        p.removals
            .iter()
            .any(|r| r.path == "Sources/LendLoans/GoneContract.swift")
    );
}

fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("lists").flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p
                    .strip_prefix(root)
                    .expect("inside")
                    .to_string_lossy()
                    .into_owned();
                out.insert(rel, std::fs::read(&p).expect("reads"));
            }
        }
    }
    out
}

// spec: FS-GEN-12
// spec: FS-GEN-17
#[test]
fn fs_gen_12_plan_writes_nothing() {
    let g = Gen::new();
    g.generate();
    g.new_version("lend.domain", Level::Patch, |d| {
        d["description"] = json!("Changed.");
    });
    let t0 = tree(g.root());
    let p = g.plan();
    let d = drift(&p);
    assert_eq!(t0, tree(g.root()));
    assert!(!d.blocking, "{:#?}", d.diagnostics);
}

// spec: FS-GEN-13
#[test]
fn fs_gen_13_model_entry_fields() {
    let g = Gen::new();
    let p = g.generate();
    let path = Gen::path_of(&p, "lend.loans/useCase/lendThing");
    let entry = g.lock().files.get(&path).cloned().expect("an entry");
    assert_eq!(entry.writer, "model");
    assert_eq!(entry.ir.as_deref(), Some("lend.loans"));
    assert_eq!(entry.version.as_deref(), Some("0.1.0"));
    assert_eq!(entry.origin, lockfile::Origin::Engine);
    assert!(entry.inputs.is_some() && entry.process.is_some() && entry.provenance.is_some());
    assert_eq!(entry.key, entry.validated_under);
    let bytes = std::fs::read(g.file(&path)).expect("reads");
    let body = sherpa_engine::generate::plan::body(&bytes, true);
    assert_eq!(entry.content, Hash::of_bytes(body));
    let lock = g.lock();
    assert!(lock.files.keys().all(|k| !k.starts_with(".sherpa")));
}

// spec: FS-GEN-13
#[test]
fn fs_gen_13_lock_is_canonical() {
    let g = Gen::new();
    g.generate();
    let on_disk = std::fs::read_to_string(g.root().join(lockfile::path("ios"))).expect("reads");
    assert_eq!(lockfile::bytes(&g.lock()).expect("canonical"), on_disk);
}

// spec: FS-GEN-14
#[test]
fn fs_gen_14_old_lock_is_refused() {
    let g = Gen::new();
    g.generate();
    let mut value: Value = serde_json::from_str(
        &std::fs::read_to_string(g.root().join(lockfile::path("ios"))).expect("reads"),
    )
    .expect("json");
    value["format"] = json!(2);
    std::fs::write(g.root().join(lockfile::path("ios")), value.to_string()).expect("writes");
    let t0 = tree(g.root());
    let p = g.plan();
    assert!(p.refused());
    assert!(
        p.diagnostics
            .iter()
            .any(|d| d.rule.as_str() == "gen/lock-format")
    );
    assert_eq!(t0, tree(g.root()));
}

// spec: FS-GEN-15
#[test]
fn fs_gen_15_native_change_moves_port_hash() {
    let g = Gen::new();
    g.generate();
    let module = g.root().join("native/ios/LoanStore");
    std::fs::create_dir_all(&module).expect("mkdir");
    std::fs::write(module.join("Store.swift"), "struct Store {}\n").expect("writes");
    let hashes = |g: &Gen| -> BTreeMap<String, Hash> {
        let snapshot = Snapshot::read(g.root()).expect("reads");
        let view = sherpa_engine::generate::view::frozen_view(&snapshot);
        let lock = g.lock();
        view.snapshot
            .working
            .keys()
            .filter_map(|id| {
                sherpa_engine::generate::write::code_hash(
                    g.root(),
                    &view.snapshot,
                    &g.pack,
                    &lock,
                    id,
                )
                .ok()
                .map(|h| (id.clone(), h))
            })
            .collect()
    };
    let h0 = hashes(&g);
    std::fs::write(module.join("Store.swift"), "struct Store { }\n").expect("writes");
    let h1 = hashes(&g);
    assert_eq!(
        changed(&h0, &h1),
        BTreeSet::from(["lend.loan-store".to_owned()])
    );
}

// spec: FS-GEN-16
#[test]
fn fs_gen_16_each_state_is_reached() {
    let mut g = Gen::new();
    let first = g.generate();
    let path = |u: &str| Gen::path_of(&first, u);
    // missing
    std::fs::remove_file(g.file(&path("lend.domain/type/Friend"))).expect("removes");
    // edited
    let edited = g.file(&path("lend.domain/type/Loan"));
    std::fs::write(
        &edited,
        std::fs::read_to_string(&edited).expect("reads") + "// x\n",
    )
    .expect("writes");
    // in-change
    let declared = path("lend.domain/type/LoanStatus");
    let in_change = g.file(&declared);
    std::fs::write(
        &in_change,
        std::fs::read_to_string(&in_change).expect("reads") + "// y\n",
    )
    .expect("writes");
    g.settings.declared.insert(declared);
    // stub: a model unit whose body is its stub
    let stub = g.file(&path("lend.loans/useCase/loseLoan"));
    let header = std::fs::read_to_string(&stub).expect("reads");
    let line = header.lines().next().expect("a header").to_owned();
    std::fs::write(
        &stub,
        format!(
            "{line}\npublic func loseLoan() {{ fatalError(\"not implemented: generated stub\") }}\n"
        ),
    )
    .expect("writes");
    // unknown
    std::fs::write(g.file("Sources/Stray.swift"), "x").expect("writes");
    let second = g.plan();
    let st = Gen::states(&second);
    assert_eq!(st["lend.domain/type/Friend"], State::Missing);
    assert_eq!(st["lend.domain/type/Loan"], State::Edited);
    assert_eq!(st["lend.domain/type/LoanStatus"], State::InChange);
    assert_eq!(second.unknown, vec!["Sources/Stray.swift".to_owned()]);
    // the stub's body differs from the lock: edited wins over stub (FS-GEN-16 order)
    assert_eq!(st["lend.loans/useCase/loseLoan"], State::Edited);
    assert_eq!(st["lend.loans/useCase/lendThing"], State::Current);
}

// spec: FS-GEN-16
#[test]
fn fs_gen_16_edited_wins_over_stale() {
    let mut g = Gen::new();
    let p = g.generate();
    let s = g.file(&Gen::path_of(&p, "lend.loans/useCase/lendThing"));
    std::fs::write(&s, std::fs::read_to_string(&s).expect("reads") + "// z\n").expect("writes");
    g.settings
        .process
        .prompts
        .insert("implementer".to_owned(), "2".to_owned());
    g.new_version("lend.domain", Level::Patch, |d| {
        d["description"] = json!("Changed.");
    });
    assert_eq!(
        Gen::states(&g.plan())["lend.loans/useCase/lendThing"],
        State::Edited
    );
}

// spec: FS-GEN-17
#[test]
fn fs_gen_17_stale_exits_0() {
    let g = Gen::new();
    g.generate();
    g.new_version("lend.domain", Level::Patch, |d| {
        let types = d["types"].as_array_mut().expect("types");
        types[0]["entity"]["description"] = json!("A thing lent, changed.");
    });
    let d = drift(&g.plan());
    assert!(!d.blocking, "{:#?}", d.diagnostics);
    assert!(
        d.diagnostics
            .iter()
            .any(|x| x.params.get("state").map(String::as_str) == Some("stale"))
    );
}

// spec: FS-GEN-08
#[test]
fn fs_gen_08_rewritten_oracle_regenerates_test_data() {
    let g = Gen::new();
    g.generate();
    let stored = g.root().join(".sherpa/tests/lend.loans/0.1.0/vectors.json");
    let mut value: Value =
        serde_json::from_str(&std::fs::read_to_string(&stored).expect("reads")).expect("json");
    value["scenarios"].as_array_mut().expect("scenarios").pop();
    std::fs::write(
        &stored,
        sherpa_base::to_canonical_file(&value).expect("canonical"),
    )
    .expect("writes");
    let states = Gen::states(&g.plan());
    let loans: BTreeMap<&String, &State> = states
        .iter()
        .filter(|(k, _)| k.starts_with("lend.loans/"))
        .collect();
    for (id, state) in loans {
        let expected = if id.as_str() == "lend.loans/vectors" {
            State::Stale
        } else {
            State::Current
        };
        assert_eq!(*state, expected, "{id}");
    }
}

// spec: FS-GEN-18
#[test]
fn fs_gen_18_template_file_is_restored() {
    let g = Gen::new();
    let p = g.generate();
    let rel = Gen::path_of(&p, "lend.domain/type/Loan");
    let before = std::fs::read(g.file(&rel)).expect("reads");
    std::fs::write(g.file(&rel), "edited\n").expect("writes");
    let lock0 = std::fs::read(g.root().join(lockfile::path("ios"))).expect("reads");
    let r = restore(g.root(), &g.plan(), &g.pack, None).expect("restores");
    assert_eq!(r.restored, vec![rel.clone()]);
    assert!(!r.blocking);
    assert_eq!(std::fs::read(g.file(&rel)).expect("reads"), before);
    assert_eq!(
        std::fs::read(g.root().join(lockfile::path("ios"))).expect("reads"),
        lock0
    );
    assert!(!drift(&g.plan()).blocking);
}

// spec: FS-GEN-18
// spec: FS-GEN-23
#[test]
fn fs_gen_18_uncached_model_unit_is_left() {
    let g = Gen::new();
    let p = g.generate();
    let rel = Gen::path_of(&p, "lend.loans/useCase/lendThing");
    let path = g.file(&rel);
    let text = std::fs::read_to_string(&path).expect("reads");
    std::fs::write(&path, text.clone() + "// edited\n").expect("writes");
    let r = restore(g.root(), &g.plan(), &g.pack, None).expect("restores");
    assert!(r.blocking);
    assert!(r.left.iter().any(|d| d.params.get("path") == Some(&rel)));
    assert_ne!(std::fs::read_to_string(&path).expect("reads"), text);
    // With the body in the unit cache, the same restore puts it back with no model.
    let entry = g.lock().files[&rel].clone();
    let (_, original) = text.split_once('\n').expect("a header");
    sherpa_engine::generate::cache::store(
        g.root(),
        entry.validated_under,
        original,
        entry.provenance.as_ref().expect("provenance"),
    )
    .expect("caches");
    let r = restore(g.root(), &g.plan(), &g.pack, None).expect("restores");
    assert!(!r.blocking, "{:#?}", r.left);
    assert_eq!(std::fs::read_to_string(&path).expect("reads"), text);
}

// spec: FS-GEN-18
#[test]
fn fs_gen_18_unknown_file_is_never_removed() {
    let g = Gen::new();
    g.generate();
    std::fs::write(g.file("Sources/Stray.swift"), "x").expect("writes");
    let r = restore(g.root(), &g.plan(), &g.pack, None).expect("restores");
    assert!(g.file("Sources/Stray.swift").exists());
    assert!(r.blocking);
    assert!(
        r.left
            .iter()
            .any(|d| d.params.get("path").map(String::as_str) == Some("Sources/Stray.swift"))
    );
}

// spec: FS-GEN-19
#[test]
fn fs_gen_19_foreign_hook_is_kept() {
    let g = Gen::new();
    let hooks = g.root().join(".git/hooks");
    std::fs::create_dir_all(&hooks).expect("mkdir");
    std::fs::write(hooks.join("pre-commit"), "#!/bin/sh\necho mine\n").expect("writes");
    let err = hook::install(g.root()).expect_err("refused");
    assert_eq!(err.rule.as_str(), "hook/exists");
    assert_eq!(
        std::fs::read_to_string(hooks.join("pre-commit")).expect("reads"),
        "#!/bin/sh\necho mine\n"
    );
}

// spec: FS-GEN-19
#[test]
fn fs_gen_19_own_hook_is_rewritten_and_names_no_machine_path() {
    let repo = tempfile::tempdir().expect("tmp");
    std::fs::create_dir_all(repo.path().join(".git/hooks")).expect("mkdir");
    let project = repo.path().join("apps/lend");
    std::fs::create_dir_all(&project).expect("mkdir");
    let path = hook::install(&project).expect("installs");
    let text = std::fs::read_to_string(&path).expect("reads");
    assert!(text.lines().any(|l| l == hook::MARK));
    assert!(text.contains("cd 'apps/lend'") && text.contains("sherpa drift"));
    assert!(!text.contains(&repo.path().display().to_string()));
    hook::install(&project).expect("rewrites its own hook");
    let outside = tempfile::tempdir().expect("tmp");
    let err = hook::install(outside.path()).expect_err("refused");
    assert_eq!(err.rule.as_str(), "hook/no-repository");
}

// spec: FS-GEN-21
#[test]
fn fs_gen_21_order_follows_requirements() {
    let g = Gen::new();
    let snapshot = Snapshot::read(g.root()).expect("reads");
    let view = sherpa_engine::generate::view::frozen_view(&snapshot);
    let order = view.order();
    assert_eq!(order.len(), 8, "{order:?}");
    let at = |id: &str| order.iter().position(|x| x == id).expect("listed");
    for (id, e) in &view.snapshot.working {
        for r in &e.ir.header().requires {
            assert!(at(&r.ir) < at(id), "{} before {id}", r.ir);
        }
    }
    // Ties go by ID: the first file is the smallest ID among those requiring nothing.
    let free: BTreeSet<&String> = view
        .snapshot
        .working
        .iter()
        .filter(|(_, e)| e.ir.header().requires.is_empty())
        .map(|(id, _)| id)
        .collect();
    assert_eq!(Some(&order[0]), free.first().copied());
}

// spec: FS-GEN-22
#[test]
fn fs_gen_22_restamp_writes_only_headers() {
    let g = Gen::new();
    let first = g.generate();
    let t0 = tree(&g.root().join("generated/ios"));
    let lock0 = g.lock();
    g.new_version("lend.domain", Level::Patch, |_| {});
    g.generate();
    let t1 = tree(&g.root().join("generated/ios"));
    let lock1 = g.lock();
    for (path, bytes) in &t1 {
        let old = &t0[path];
        let is_domain = first
            .units
            .iter()
            .any(|u| &u.unit.path == path && u.unit.id.starts_with("lend.domain/"));
        let body = |b: &[u8]| {
            sherpa_engine::generate::plan::body(
                b,
                Path::new(path).extension().is_none_or(|e| e != "json"),
            )
            .to_vec()
        };
        assert_eq!(body(bytes), body(old), "{path}");
        if !is_domain {
            assert_eq!(bytes, old, "{path}");
        }
    }
    for (path, e) in &lock1.files {
        let old = &lock0.files[path];
        if e.ir.as_deref() == Some("lend.domain") {
            assert_eq!(e.version.as_deref(), Some("0.1.1"));
            assert_eq!((e.key, e.content), (old.key, old.content));
        } else {
            assert_eq!(e, old);
        }
    }
}

// spec: FS-GEN-24
#[test]
fn fs_gen_24_reuse_fills_the_cache() {
    let a = Gen::new();
    a.generate();
    let b = Gen::new();
    let reused = reuse(b.root(), "ios", a.root(), &b.pack).expect("reuses");
    assert!(reused.skipped.is_empty(), "{:?}", reused.skipped);
    let models: Vec<_> = b
        .plan()
        .units
        .into_iter()
        .filter(|u| u.stub.is_some())
        .collect();
    assert!(!models.is_empty());
    for u in models {
        assert!(
            sherpa_engine::generate::cache::lookup(b.root(), &u.key).is_some(),
            "{}",
            u.unit.id
        );
    }
}

// spec: FS-GEN-24
#[test]
fn fs_gen_24_person_units_are_skipped() {
    let a = Gen::new();
    let p = a.generate();
    let rel = Gen::path_of(&p, "lend.loans/useCase/lendThing");
    let mut lock = a.lock();
    lock.files.get_mut(&rel).expect("entry").origin = lockfile::Origin::Person;
    std::fs::write(
        a.root().join(lockfile::path("ios")),
        lockfile::bytes(&lock).expect("canonical"),
    )
    .expect("writes");
    let b = Gen::new();
    let reused = reuse(b.root(), "ios", a.root(), &b.pack).expect("reuses");
    assert!(reused.skipped.contains(&rel));
    let key = lock.files[&rel].validated_under;
    assert!(sherpa_engine::generate::cache::lookup(b.root(), &key).is_none());
}

// spec: FS-GEN-26
#[test]
fn fs_gen_26_removed_declaration_removes_its_files() {
    let mut g = Gen::new();
    let first = g.generate();
    let gone: Vec<String> = first
        .units
        .iter()
        .filter(|u| u.unit.decl.id == "screenContract")
        .map(|u| u.unit.path.clone())
        .collect();
    assert_ne!(gone.len(), 0);
    let units: String = pack::UNITS
        .lines()
        .filter(|l| !l.contains("id: screenContract"))
        .fold(String::new(), |acc, l| acc + l + "\n");
    g.pack = pack::load_files(pack::files(&units, "", pack::TEMPLATES)).expect("loads");
    let p = g.plan();
    let listed: BTreeSet<&str> = p.removals.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(listed, gone.iter().map(String::as_str).collect());
    commit(g.root(), &p, &g.pack, &BTreeMap::new()).expect("writes");
    let lock = g.lock();
    for path in &gone {
        assert!(!g.file(path).exists(), "{path}");
        assert!(!lock.files.contains_key(path), "{path}");
    }
}

// spec: FS-GEN-42
#[test]
fn fs_gen_42_quiet_after_generate() {
    let g = Gen::new();
    g.generate();
    let t0 = tree(g.root());
    let snapshot = Snapshot::read(g.root()).expect("reads");
    let out = replay(g.root(), &snapshot, &g.plan(), &g.pack);
    assert_eq!(out, vec![]);
    assert_eq!(t0, tree(g.root()));
}

// spec: FS-GEN-42
#[test]
fn fs_gen_42_one_byte_off_is_a_write() {
    let g = Gen::new();
    let p = g.generate();
    let rel = Gen::path_of(&p, "lend.domain/type/Loan");
    let path = g.file(&rel);
    let mut bytes = std::fs::read(&path).expect("reads");
    let last = bytes.len() - 2;
    bytes[last] = b'X';
    std::fs::write(&path, bytes).expect("writes");
    let snapshot = Snapshot::read(g.root()).expect("reads");
    let out = replay(g.root(), &snapshot, &g.plan(), &g.pack);
    let kinds: BTreeSet<(String, String)> = out
        .iter()
        .filter(|d| d.params.get("path") == Some(&rel))
        .map(|d| {
            (
                d.rule.as_str().to_owned(),
                d.params
                    .get("kind")
                    .or(d.params.get("state"))
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert!(
        kinds.contains(&("replay/difference".to_owned(), "write".to_owned())),
        "{kinds:?}"
    );
    assert!(
        kinds.contains(&("gen/drift".to_owned(), "edited".to_owned())),
        "{kinds:?}"
    );
}

// spec: FS-GEN-42
#[test]
fn fs_gen_42_changed_stub_is_a_call() {
    let mut g = Gen::new();
    let first = g.generate();
    let mut templates: Vec<(&str, &str)> = pack::TEMPLATES.to_vec();
    for t in &mut templates {
        if t.0 == "templates/Stub.tpl" {
            t.1 = "public func {{ element.id }}() { fatalError(\"not implemented: generated stub\") } // v2\n";
        }
    }
    g.pack = pack::load_files(pack::files(pack::UNITS, "", &templates)).expect("loads");
    let snapshot = Snapshot::read(g.root()).expect("reads");
    let out = replay(g.root(), &snapshot, &g.plan(), &g.pack);
    let calls: BTreeSet<String> = out
        .iter()
        .filter(|d| d.params.get("kind").map(String::as_str) == Some("call"))
        .filter_map(|d| d.params.get("path").cloned())
        .collect();
    let models: BTreeSet<String> = first
        .units
        .iter()
        .filter(|u| u.stub.is_some())
        .map(|u| u.unit.path.clone())
        .collect();
    assert_eq!(calls, models);
}

// spec: FS-GEN-15
#[test]
fn fs_gen_15_hook_body_moves_feature_hash() {
    let g = Gen::new();
    g.generate();
    let dir = g.root().join("native/ios/hooks/LendLoans");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("dueBadgeStyle.swift"), "// style\n").expect("writes");
    std::fs::write(dir.join("notAHook.swift"), "// ignored\n").expect("writes");
    let hashes = |g: &Gen| -> BTreeMap<String, Hash> {
        let snapshot = Snapshot::read(g.root()).expect("reads");
        let view = sherpa_engine::generate::view::frozen_view(&snapshot);
        let lock = g.lock();
        view.snapshot
            .working
            .keys()
            .filter_map(|id| {
                sherpa_engine::generate::write::code_hash(
                    g.root(),
                    &view.snapshot,
                    &g.pack,
                    &lock,
                    id,
                )
                .ok()
                .map(|h| (id.clone(), h))
            })
            .collect()
    };
    let h0 = hashes(&g);
    std::fs::write(dir.join("notAHook.swift"), "// still ignored\n").expect("writes");
    assert_eq!(h0, hashes(&g));
    std::fs::write(dir.join("dueBadgeStyle.swift"), "// another style\n").expect("writes");
    assert_eq!(
        changed(&h0, &hashes(&g)),
        BTreeSet::from(["lend.loans".to_owned()])
    );
}
