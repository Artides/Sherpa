//! The template scope and unit planning on the reference app (FS-PACK-08…10, 14…18; FS-GEN-04).

#![expect(
    clippy::expect_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Value, json};
use sherpa_base::Diagnostic;
use sherpa_ir::catalogue::Catalogue;
use sherpa_ir::link::{Links, link};
use sherpa_ir::model::header::AssetFormat;
use sherpa_ir::project::Snapshot;
use sherpa_pack::load::{Files, Pack, load};
use sherpa_pack::scope::Item;
use sherpa_pack::units::{Delivery, Planned, Project, Unit, plan_units, serialize};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sherpa-ir/tests/fixtures/lend")
}

const HEAD: &str = r#"sherpa: "1.0"
target: ios
version: 1.0.0
title: Test
language: test
release:
  buildMax: 2100000000
platform:
  words: [zorbo]
  os: "17.0"
header: "// sherpa {{ stamp.unit }}"
types: {string: String, int: Int, double: Double, bool: Bool, bytes: Data, timestamp: Date, duration: Duration, unit: Void, list: "[{0}]", optional: "{0}?", map: "[{0}: {1}]"}
reserved: [default]
quoting: {open: '"', close: '"', escapes: {"\"": "\\\""}}
stubMarker: "not implemented: generated stub"
read:
  sources: '\.swift$'
  problems: ['^error: (?<message>.*)$']
  test: "Test (?<name>\\w+) (?<result>passed|failed)"
  passed: passed
  testName: "test_{{ scenario }}"
  public: '^public (?<kind>func|struct) (?<name>\w+)'
  import: '^import (?<module>\S+)'
  moduleImport: "{{ file.id | pascal }}"
  mark: '^// trace:(?<id>\S+)'
settings:
  destination: {scope: machine, type: string, group: build, description: The simulator.}
"#;

/// A pack whose units are `units` (YAML list items), with template files `files`.
fn pack(units: &str, more: &str, files: &[(&str, &str)]) -> Pack {
    let mut all: Files = BTreeMap::new();
    all.insert(
        "pack.yaml".to_owned(),
        format!("{HEAD}units:\n{units}{more}").into_bytes(),
    );
    for (p, t) in files {
        all.insert((*p).to_owned(), t.as_bytes().to_vec());
    }
    let loaded = load(all, Some("ios"));
    let errors: Vec<&Diagnostic> = loaded
        .diagnostics
        .iter()
        .filter(|d| d.severity == sherpa_base::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "the test pack does not load: {errors:?}");
    loaded.pack.expect("the pack loads")
}

const T: &str = "templates/T.tpl";

/// The Lend snapshot, linked.
struct Lend {
    snapshot: Snapshot,
}

impl Lend {
    fn read() -> Self {
        Self {
            snapshot: Snapshot::read(&root()).expect("the fixture reads"),
        }
    }

    fn from_texts(texts: Vec<(String, String)>) -> Self {
        Self {
            snapshot: Snapshot::from_texts(texts),
        }
    }

    fn texts() -> Vec<(String, String)> {
        let dir = root().join(".sherpa/ir");
        let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
            .expect("the fixture lists")
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "yaml"))
            .map(|e| {
                (
                    format!(".sherpa/ir/{}", e.file_name().to_string_lossy()),
                    std::fs::read_to_string(e.path()).expect("the file reads"),
                )
            })
            .collect();
        out.sort();
        out
    }

    fn plan(&self, pack: &Pack, only: Option<&[&str]>, view_tests: bool) -> Planned {
        let mut out = Vec::new();
        let links: Links<'_> = link(&self.snapshot, &mut out);
        let files: Vec<_> = self
            .snapshot
            .working
            .values()
            .filter(|e| only.is_none_or(|o| o.contains(&e.ir.header().id.as_str())))
            .collect();
        let mut catalogs = BTreeMap::new();
        for e in &files {
            for a in &e.ir.header().assets {
                if a.format == AssetFormat::Strings
                    && let Ok(text) = std::fs::read_to_string(root().join(&a.path))
                {
                    catalogs.insert(a.meta.id.clone(), Catalogue::parse(&text));
                }
            }
        }
        let project = Project {
            snapshot: &self.snapshot,
            links: &links,
            files,
            targets: vec!["ios".to_owned(), "android".to_owned()],
            view_tests,
            catalogs,
            delivery: BTreeMap::from([("lend.app".to_owned(), Delivery::App)]),
            settings: BTreeMap::new(),
            profiles: BTreeMap::new(),
        };
        plan_units(pack, &project)
    }
}

fn ok(p: &Planned) -> &[Unit] {
    assert!(
        p.diagnostics.is_empty(),
        "the plan has problems: {:?}",
        p.diagnostics
    );
    &p.units
}

fn ids(units: &[Unit]) -> Vec<&str> {
    units.iter().map(|u| u.id.as_str()).collect()
}

fn rule(p: &Planned) -> Vec<&str> {
    p.diagnostics.iter().map(|d| d.rule.as_str()).collect()
}

// spec: FS-PACK-14
// spec: FS-GEN-04
#[test]
fn fs_pack_14_one_unit_per_screen() {
    let p = pack(
        "  - {id: screenView, kind: feature, from: screens, path: \"Sources/{{ file.id | pascal }}/{{ element.id }}View.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, Some(&["lend.loans"]), false);
    let units = ok(&plan);
    assert_eq!(
        ids(units),
        [
            "lend.loans/screenView/AddLoan",
            "lend.loans/screenView/LoanDetail",
            "lend.loans/screenView/LoanList"
        ]
    );
    assert_eq!(units[2].path, "Sources/LendLoans/LoanListView.swift");
    assert_eq!(
        units[2].ir,
        Some(("lend.loans".to_owned(), "0.1.0".to_owned()))
    );
}

// spec: FS-PACK-16
#[test]
fn fs_pack_16_path_uses_filters() {
    let p = pack(
        "  - {id: type, kind: domain, from: types, path: \"Sources/{{ file.id | pascal }}/{{ element.id | pascal }}.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    let loan = ok(&plan)
        .iter()
        .find(|u| u.id == "lend.domain/type/Loan")
        .expect("a unit for Loan");
    assert_eq!(loan.path, "Sources/LendDomain/Loan.swift");
}

// spec: FS-PACK-16
// spec: FS-GEN-04
#[test]
fn fs_pack_16_escaping_path_is_refused() {
    let p = pack(
        "  - {id: x, kind: port, from: file, path: \"../native/{{ file.id }}.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    assert!(
        rule(&plan).contains(&"gen/path-outside"),
        "{:?}",
        plan.diagnostics
    );
    assert_eq!(plan.units.len(), 0);
}

// spec: FS-PACK-16
// spec: FS-GEN-04
#[test]
fn fs_pack_16_collision_is_refused() {
    let p = pack(
        "  - {id: a, kind: domain, from: types, path: \"Sources/LendDomain/{{ element.id }}.swift\", writer: template, template: templates/T.tpl}\n  - {id: b, kind: domain, from: types, path: \"Sources/LendDomain/{{ element.id }}.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    let d = plan
        .diagnostics
        .iter()
        .find(|d| {
            d.rule.as_str() == "gen/path-collision"
                && d.params.get("path").map(String::as_str) == Some("Sources/LendDomain/Loan.swift")
        })
        .expect("a collision on Loan");
    assert_eq!(
        d.params.get("units").map(String::as_str),
        Some("lend.domain/a/Loan, lend.domain/b/Loan")
    );
    assert!(plan.units.is_empty(), "nothing is planned");
}

// spec: FS-PACK-15
#[test]
fn fs_pack_15_wire_unit_only_when_used() {
    let p = pack(
        "  - {id: wire, kind: project, from: project, path: Sources/Wire.swift, writer: template, template: templates/T.tpl, when: unit.usesWire}\n",
        "",
        &[(T, "x\n")],
    );
    let lend = Lend::read();
    let without = lend.plan(&p, Some(&["lend.contacts"]), false);
    assert!(ok(&without).is_empty(), "contacts declares no wire type");
    let with = lend.plan(&p, None, false);
    assert_eq!(ids(ok(&with)), ["workspace/wire"]);
}

// spec: FS-PACK-15
#[test]
fn fs_pack_15_condition_on_a_lowered_kind() {
    let p = pack(
        "  - {id: entitlements, kind: composition, from: file, path: App.entitlements, writer: template, template: templates/T.tpl, when: '\"entitlement\" in unit.declares'}\n",
        "deliver:\n  capabilities:\n    contacts: {declares: {entitlement: [com.apple.contacts]}}\n  data:\n    name: {}\n",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    let units = ok(&plan);
    assert_eq!(ids(units), ["lend.app/entitlements"]);
    assert_eq!(
        units[0].record.declares.get("entitlement"),
        Some(&vec!["com.apple.contacts".to_owned()])
    );
    let without = pack(
        "  - {id: entitlements, kind: composition, from: file, path: App.entitlements, writer: template, template: templates/T.tpl, when: '\"entitlement\" in unit.declares'}\n",
        "deliver:\n  capabilities:\n    contacts: {declares: {usage: [NSContactsUsageDescription]}}\n",
        &[(T, "x\n")],
    );
    assert_eq!(ok(&Lend::read().plan(&without, None, false)).len(), 0);
}

// spec: FS-PACK-18
#[test]
fn fs_pack_18_stub_without_marker_is_refused() {
    let p = pack(
        "  - {id: useCase, kind: feature, from: useCases, path: \"Sources/{{ element.id | pascal }}.swift\", writer: model, stub: templates/T.tpl}\n",
        "",
        &[(T, "public func {{ element.id }}() {}\n")],
    );
    let plan = Lend::read().plan(&p, Some(&["lend.loans"]), false);
    assert!(
        rule(&plan).contains(&"pack/stub-marker"),
        "{:?}",
        plan.diagnostics
    );
    let marked = pack(
        "  - {id: useCase, kind: feature, from: useCases, path: \"Sources/{{ element.id | pascal }}.swift\", writer: model, stub: templates/T.tpl}\n",
        "",
        &[(
            T,
            "public func {{ element.id }}() { fatalError(\"not implemented: generated stub\") }\n",
        )],
    );
    assert_ne!(
        ok(&Lend::read().plan(&marked, Some(&["lend.loans"]), false)).len(),
        0
    );
}

// spec: FS-PACK-08
#[test]
fn fs_pack_08_absent_member_fails() {
    let p = pack(
        "  - {id: x, kind: port, from: file, path: \"{{ element.id }}.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    assert!(
        rule(&plan).contains(&"pack/template-undefined"),
        "{:?}",
        plan.diagnostics
    );
}

// spec: FS-PACK-08
#[test]
fn fs_pack_08_reference_is_current() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/pack-scope.md");
    let fresh = sherpa_pack::scope::reference();
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::write(&path, &fresh).expect("written");
        return;
    }
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some(fresh.as_str()),
        "stale, regenerate with SHERPA_BLESS=1"
    );
}

fn port_unit(id: &str) -> Unit {
    let p = pack(
        "  - {id: port, kind: port, from: file, path: \"{{ file.id }}.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    ok(&plan)
        .iter()
        .find(|u| u.id == format!("{id}/port"))
        .expect("the port's unit")
        .clone()
}

// spec: FS-PACK-09
#[test]
fn fs_pack_09_default_is_a_wire_value() {
    let unit = port_unit("lend.reminders");
    let data = &unit.scope.file.as_ref().expect("a file").data;
    let ops = data["operations"].as_array().expect("operations");
    let schedule = ops
        .iter()
        .find(|o| o.get("default").is_some())
        .expect("an operation with a default");
    assert_eq!(schedule["default"]["returns"], json!(false));
    assert_eq!(schedule["default"]["returnsJson"], json!("false"));
}

// spec: FS-PACK-09
#[test]
fn fs_pack_09_no_expression_in_the_scope() {
    let lend = Lend::read();
    let mut diags = Vec::new();
    let links = link(&lend.snapshot, &mut diags);
    let p = pack(
        "  - {id: f, kind: feature, from: file, path: \"{{ file.id }}.swift\", writer: template, template: templates/T.tpl}\n  - {id: d, kind: domain, from: file, path: \"{{ file.id }}.d.swift\", writer: template, template: templates/T.tpl}\n  - {id: p, kind: port, from: file, path: \"{{ file.id }}.p.swift\", writer: template, template: templates/T.tpl}\n  - {id: c, kind: composition, from: file, path: \"{{ file.id }}.c.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = lend.plan(&p, None, false);
    let mut checked = 0;
    for unit in ok(&plan) {
        let file = unit.scope.file.as_ref().expect("a file");
        let entry = &lend.snapshot.working[&file.id];
        let compiled = sherpa_ir::check::compile(&lend.snapshot, &links, entry);
        for pointer in compiled.exprs.keys() {
            checked += 1;
            let left = file.data.pointer(pointer);
            assert!(
                left.is_none_or(|v| !v.is_string()),
                "{} keeps the expression at {pointer}: {left:?}",
                file.id
            );
        }
    }
    assert!(
        checked > 100,
        "the reference app has many expressions: {checked}"
    );
}

// spec: FS-PACK-09
#[test]
fn fs_pack_09_machine_setting_is_not_in_scope() {
    let p = pack(
        "  - {id: x, kind: project, from: project, path: x.txt, writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "{{ settings.destination }}\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    let unit = &ok(&plan)[0];
    let e = p
        .templates
        .render_file(T, &serialize(&unit.scope))
        .expect_err("a machine setting is not in the scope");
    assert_eq!(e.rule, "pack/template-undefined");
}

// spec: FS-PACK-10
#[test]
fn fs_pack_10_map_order_is_by_key() {
    let p = pack(
        "  - {id: x, kind: composition, from: file, path: x.txt, writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "{% for alias in app.ports %}{{ alias }} {% endfor %}\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    let unit = &ok(&plan)[0];
    let out = p
        .templates
        .render_file(T, &serialize(&unit.scope))
        .expect("it renders");
    let order: Vec<&str> = out.split_whitespace().collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(order, sorted);
    let contacts = order.iter().position(|a| *a == "contacts");
    let store = order.iter().position(|a| *a == "store");
    assert!(contacts < store, "{order:?}");
}

// spec: FS-PACK-10
#[test]
fn fs_pack_10_read_order_does_not_matter() {
    let p = pack(
        "  - {id: f, kind: feature, from: screens, path: \"{{ file.id }}/{{ element.id }}.swift\", writer: template, template: templates/T.tpl}\n  - {id: c, kind: composition, from: features, path: \"{{ item.alias }}.swift\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let texts = Lend::texts();
    let mut reversed = texts.clone();
    reversed.reverse();
    let a = Lend::from_texts(texts).plan(&p, None, false);
    let b = Lend::from_texts(reversed).plan(&p, None, false);
    let scopes =
        |p: &Planned| -> Vec<Value> { ok(p).iter().map(|u| serialize(&u.scope)).collect() };
    assert_eq!(scopes(&a), scopes(&b));
    assert_ne!(scopes(&a).len(), 0);
}

#[test]
fn languages_and_features_are_items() {
    let p = pack(
        "  - {id: strings, kind: feature, from: languages, path: \"{{ file.id }}/{{ item.language }}.strings\", writer: template, template: templates/T.tpl}\n  - {id: appStrings, kind: composition, from: app.languages, path: \"app/{{ item.language }}.strings\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    assert_eq!(
        ids(ok(&plan)),
        [
            "lend.app/appStrings/en",
            "lend.app/appStrings/it",
            "lend.friends/strings/en",
            "lend.friends/strings/it",
            "lend.loans/strings/en",
            "lend.loans/strings/it"
        ]
    );
}

// spec: FS-PACK-08
#[test]
fn fs_pack_08_language_item_has_its_texts() {
    let p = pack(
        "  - {id: table, kind: feature, from: languages, path: \"{{ file.id }}/{{ item.language }}.txt\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "{{ item.texts.close }}|{{ item.texts.dueIn }}\n")],
    );
    let plan = Lend::read().plan(&p, Some(&["lend.loans"]), false);
    let units = ok(&plan);
    let it = units
        .iter()
        .find(|u| u.id == "lend.loans/table/it")
        .expect("the Italian table");
    let Some(Item::Language { texts, .. }) = &it.scope.item else {
        panic!("a language item")
    };
    assert_eq!(texts.get("close").map(String::as_str), Some("Chiudi"));
    assert_eq!(
        texts.get("dueIn").map(String::as_str),
        Some("Scade tra {days} giorni")
    );
}

// spec: FS-PACK-08
#[test]
fn fs_pack_08_feature_item_has_its_ports_and_scenarios() {
    let p = pack(
        "  - {id: e2e, kind: composition, from: features, path: \"{{ item.alias }}.txt\", writer: template, template: templates/T.tpl}\n",
        "",
        &[(T, "x\n")],
    );
    let plan = Lend::read().plan(&p, None, false);
    let units = ok(&plan);
    let loans = units
        .iter()
        .find(|u| u.id == "lend.app/e2e/loansFeature")
        .expect("the loans unit");
    let Some(Item::Feature {
        ports, scenarios, ..
    }) = &loans.scope.item
    else {
        panic!("a feature item")
    };
    assert_eq!(ports, &["store", "reminders", "clock"]);
    assert_eq!(scenarios.first().map(String::as_str), Some("lendOne"));
}

const MODEL_UNITS: &str = "  - {id: useCase, kind: feature, from: useCases, path: \"Sources/{{ file.id | pascal }}/{{ element.id | pascal }}.swift\", writer: model, stub: templates/S.tpl}\n  - {id: screenModel, kind: feature, from: screens, path: \"Sources/{{ file.id | pascal }}/{{ element.id }}Model.swift\", writer: model, stub: templates/S.tpl}\n";
const STUB: &str =
    "public func {{ element.id }}() { fatalError(\"not implemented: generated stub\") }\n";

fn guide_files(p: &Pack, u: &Unit) -> Vec<String> {
    sherpa_pack::units::guides(p, u, "implementer")
        .into_iter()
        .map(|(f, _)| f)
        .collect()
}

// spec: FS-PACK-25
#[test]
fn fs_pack_25_wire_guide_only_where_used() {
    let p = pack(
        MODEL_UNITS,
        "skills:\n  - {id: wire, file: skills/wire.md, roles: [implementer], when: unit.usesWire}\n  - {id: plain, file: skills/plain.md, roles: [implementer], when: '!unit.usesWire'}\n",
        &[
            ("templates/S.tpl", STUB),
            ("skills/wire.md", "Wire.\n"),
            ("skills/plain.md", "Plain.\n"),
        ],
    );
    let lend = Lend::read();
    let planned = lend.plan(&p, None, false);
    let cases: Vec<&Unit> = ok(&planned)
        .iter()
        .filter(|u| u.decl.id == "useCase")
        .collect();
    assert_ne!(cases.len(), 0, "Lend has use cases");
    for u in cases {
        let want = if u.record.uses_wire {
            "skills/wire.md"
        } else {
            "skills/plain.md"
        };
        assert_eq!(guide_files(&p, u), [want], "{}", u.id);
    }
}

// spec: FS-PACK-25
#[test]
fn fs_pack_25_kind_guide() {
    let p = pack(
        MODEL_UNITS,
        "skills:\n  - {id: views, file: skills/views.md, roles: [implementer], kinds: [screenView]}\n  - {id: models, file: skills/models.md, roles: [implementer], kinds: [screenModel]}\n  - {id: other, file: skills/other.md, roles: [verifier]}\n",
        &[
            ("templates/S.tpl", STUB),
            ("skills/views.md", "Views.\n"),
            ("skills/models.md", "Models.\n"),
            ("skills/other.md", "Other.\n"),
        ],
    );
    let lend = Lend::read();
    let planned = lend.plan(&p, Some(&["lend.loans"]), false);
    let model = ok(&planned)
        .iter()
        .find(|u| u.decl.id == "screenModel")
        .expect("a screen model");
    assert_eq!(guide_files(&p, model), ["skills/models.md"]);
}
