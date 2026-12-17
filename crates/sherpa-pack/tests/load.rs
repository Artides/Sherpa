//! Loading packs and their load-time checks (`docs/rewrite/spec/10-packs.md`).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::collections::BTreeMap;

use serde_json::json;
use sherpa_base::{Diagnostic, Severity};
use sherpa_pack::{Files, Loaded, load, pack_hash};

mod common;

use common::MANIFEST;

const PORT: &str = "{% for op in file.operations %}\nfunc {{ op | camel }}()\n{% endfor %}\n";

/// A valid pack, edited by each test.
struct Pack(BTreeMap<String, String>);

impl Pack {
    fn new() -> Self {
        Self(BTreeMap::from([
            ("pack.yaml".to_owned(), MANIFEST.to_owned()),
            ("templates/Port.tpl".to_owned(), PORT.to_owned()),
        ]))
    }

    /// Replaces `from`, which must occur once, in `file`.
    fn edit(mut self, file: &str, from: &str, to: &str) -> Self {
        let text = self.0.get_mut(file).expect("the file exists");
        assert_eq!(text.matches(from).count(), 1, "{from:?} once in {file}");
        *text = text.replacen(from, to, 1);
        self
    }

    /// Appends `text` to the manifest.
    fn add(self, text: &str) -> Self {
        let mut s = self;
        s.0.get_mut("pack.yaml").expect("manifest").push_str(text);
        s
    }

    fn file(mut self, path: &str, text: &str) -> Self {
        self.0.insert(path.to_owned(), text.to_owned());
        self
    }

    fn files(&self) -> Files {
        self.0
            .iter()
            .map(|(k, v)| (k.clone(), v.as_bytes().to_vec()))
            .collect()
    }

    fn load(&self) -> Loaded {
        load(self.files(), Some("ios"))
    }
}

fn errors(l: &Loaded) -> Vec<String> {
    l.diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.rule.as_str(), d.pointer.as_deref().unwrap_or("")))
        .collect()
}

fn find<'a>(l: &'a Loaded, rule: &str) -> Option<&'a Diagnostic> {
    l.diagnostics.iter().find(|d| d.rule.as_str() == rule)
}

#[track_caller]
fn refused(l: &Loaded, rule: &str) -> Diagnostic {
    assert!(l.pack.is_none(), "the pack is used: {:?}", errors(l));
    find(l, rule)
        .unwrap_or_else(|| panic!("no {rule}: {:?}", errors(l)))
        .clone()
}

#[test]
fn the_fixture_loads_clean() {
    let l = Pack::new().load();
    assert_eq!(errors(&l), Vec::<String>::new());
    assert!(l.pack.is_some());
}

// spec: FS-PACK-01
#[test]
fn fs_pack_01_old_format_is_refused() {
    let l = Pack::new()
        .edit("pack.yaml", "sherpa: \"1.0\"", "sherpa: \"0.1\"")
        .load();
    refused(&l, "pack/format");
}

// spec: FS-PACK-01
#[test]
fn fs_pack_01_path_outside_the_pack_is_refused() {
    let l = Pack::new()
        .edit(
            "pack.yaml",
            "template: templates/Port.tpl",
            "template: ../other/Port.tpl",
        )
        .load();
    let d = refused(&l, "pack/path-outside");
    assert_eq!(d.pointer.as_deref(), Some("/units/0/template"));
}

// spec: FS-PACK-01
#[test]
fn fs_pack_01_unreached_file_warns() {
    let l = Pack::new().file("templates/Old.tpl", "old\n").load();
    let d = find(&l, "pack/unused-file").expect("a warning");
    assert_eq!(d.severity, Severity::Warning);
    assert_eq!(d.file.as_deref(), Some("templates/Old.tpl"));
    assert!(l.pack.is_some());
}

// spec: FS-PACK-03
#[test]
fn fs_pack_03_duplicate_key_is_refused() {
    let l = Pack::new()
        .edit(
            "pack.yaml",
            "version: 1.0.0\n",
            "version: 1.0.0\nversion: 1.0.1\n",
        )
        .load();
    refused(&l, "ir/yaml/duplicate-key");
}

// spec: FS-PACK-03
#[test]
fn fs_pack_03_broken_template_makes_the_pack_invalid() {
    let l = Pack::new()
        .edit("templates/Port.tpl", "{% endfor %}\n", "")
        .load();
    let d = refused(&l, "pack/template-syntax");
    assert_eq!(d.file.as_deref(), Some("templates/Port.tpl"));
    assert!(d.params.contains_key("line"), "{d:?}");
    assert_eq!(
        l.first_error().map(|d| d.rule.as_str()),
        Some("pack/template-syntax")
    );
}

// spec: FS-PACK-03
#[test]
fn fs_pack_03_target_must_match_its_folder() {
    let l = Pack::new()
        .edit("pack.yaml", "target: ios", "target: android")
        .load();
    refused(&l, "pack/target");
}

// spec: FS-PACK-04
#[test]
fn fs_pack_04_hash_ignores_file_order() {
    let files = Pack::new().files();
    let reversed: Files = files
        .iter()
        .rev()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    assert_eq!(pack_hash(&files), pack_hash(&reversed));
    let edited = Pack::new().edit("templates/Port.tpl", "func", "fn").files();
    assert_ne!(pack_hash(&files), pack_hash(&edited));
}

// spec: FS-PACK-05
#[test]
fn fs_pack_05_short_word_is_refused() {
    let l = Pack::new()
        .edit("pack.yaml", "words: [zorbo]", "words: [zorbo, ui]")
        .load();
    let d = refused(&l, "pack/word");
    assert_eq!(d.pointer.as_deref(), Some("/platform/words/1"));
}

// spec: FS-PACK-06
#[test]
fn fs_pack_06_lookahead_is_refused() {
    let l = Pack::new()
        .edit(
            "pack.yaml",
            "problems: ['^error: (?<message>.*)$']",
            r"problems: ['warning: (?=\[)(?<message>.*)']",
        )
        .load();
    let d = refused(&l, "pack/regex");
    assert_eq!(d.pointer.as_deref(), Some("/read/problems/0"));
}

// spec: FS-PACK-06
#[test]
fn fs_pack_06_missing_group_is_refused() {
    let l = Pack::new()
        .edit("pack.yaml", "(?<result>passed|failed)", "(passed|failed)")
        .load();
    let d = refused(&l, "pack/read-groups");
    assert_eq!(d.params.get("group").map(String::as_str), Some("result"));
}

fn render(pack: &Pack, scope: &serde_json::Value) -> Result<String, sherpa_pack::RenderError> {
    let l = pack.load();
    let p = l.pack.expect("the pack loads");
    p.templates.render_file("templates/Port.tpl", scope)
}

// spec: FS-PACK-07
#[test]
fn fs_pack_07_missing_value_names_template_line_and_expression() {
    let pack = Pack::new().edit("templates/Port.tpl", PORT, "a\nb\nc\n{{ element.nope }}\n");
    let e = render(&pack, &json!({"element": {"id": "x"}})).expect_err("it fails");
    assert_eq!(e.rule, "pack/template-undefined");
    assert_eq!(e.template, "templates/Port.tpl");
    assert_eq!(e.line, Some(4));
    assert_eq!(e.expression.as_deref(), Some("element.nope"));
}

// spec: FS-PACK-07
#[test]
fn fs_pack_07_block_line_leaves_no_line() {
    let out = render(
        &Pack::new(),
        &json!({"file": {"operations": ["list-loans", "save"]}}),
    )
    .expect("it renders");
    assert_eq!(out, "func listLoans()\nfunc save()\n");
}

// spec: FS-PACK-07
#[test]
fn fs_pack_07_include_stays_in_the_pack() {
    let l = Pack::new()
        .edit("templates/Port.tpl", PORT, "{% include \"/etc/hosts\" %}\n")
        .load();
    let d = refused(&l, "pack/template-syntax");
    assert_eq!(
        d.params.get("include").map(String::as_str),
        Some("/etc/hosts")
    );
}

#[test]
fn an_included_template_is_reached() {
    let l = Pack::new()
        .edit(
            "templates/Port.tpl",
            PORT,
            "{% include \"templates/part.tpl\" %}\n",
        )
        .file("templates/part.tpl", "part\n")
        .load();
    assert_eq!(errors(&l), Vec::<String>::new());
    assert!(find(&l, "pack/unused-file").is_none());
}

fn filter(pack: &Pack, expr: &str, scope: &serde_json::Value) -> String {
    let p = pack
        .clone_with("templates/Port.tpl", &format!("{{{{ {expr} }}}}"))
        .load()
        .pack
        .expect("the pack loads");
    p.templates
        .render_file("templates/Port.tpl", scope)
        .expect("it renders")
}

impl Pack {
    fn clone_with(&self, file: &str, text: &str) -> Self {
        let mut files = self.0.clone();
        files.insert(file.to_owned(), text.to_owned());
        Self(files)
    }
}

// spec: FS-PACK-11
#[test]
fn fs_pack_11_spellings_of_an_ir_id() {
    let p = Pack::new();
    let s = json!({"id": "lend.loan-store"});
    assert_eq!(filter(&p, "id | pascal", &s), "LendLoanStore");
    assert_eq!(filter(&p, "id | kebab", &s), "lend-loan-store");
    assert_eq!(filter(&p, "id | segments('.')", &s), "lend.loanstore");
    assert_eq!(filter(&p, "id | segments('/')", &s), "lend/loanstore");
    assert_eq!(filter(&p, "'saveTapped' | pascal", &s), "SaveTapped");
    assert_eq!(filter(&p, "'saveTapped' | camel", &s), "saveTapped");
}

// spec: FS-PACK-11
#[test]
fn fs_pack_11_reserved_word_is_escaped() {
    let p = Pack::new();
    assert_eq!(filter(&p, "'default' | escape", &json!({})), "`default`");
    assert_eq!(filter(&p, "'defaults' | escape", &json!({})), "defaults");
}

// spec: FS-PACK-11
#[test]
fn fs_pack_11_literal_uses_the_pack_table() {
    let p = Pack::new();
    let out = filter(&p, "text | literal", &json!({"text": "a\"b\n"}));
    assert_eq!(out, "\"a\\\"b\\n\"");
}

// spec: FS-PACK-11
#[test]
fn fs_pack_11_stable_id_is_stable() {
    let p = Pack::new();
    let s = json!({"app": "lend.app"});
    let a = filter(&p, "[app, 'appTarget'] | stable_id(24)", &s);
    let b = filter(&p, "[app, 'appTarget'] | stable_id(24)", &s);
    let other = filter(&p, "[app, 'testTarget'] | stable_id(24)", &s);
    assert_eq!(a, b);
    assert_eq!(a.len(), 24);
    assert!(
        a.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase())
    );
    assert_ne!(a, other);
}

// spec: FS-PACK-12
#[test]
fn fs_pack_12_nested_type_is_spelled() {
    let p = Pack::new();
    let out = filter(&p, "'map<string, list<int>>' | native", &json!({}));
    assert_eq!(out, "[String: [Int]]");
    let named = filter(
        &p,
        "'list<domain.Loan>' | native",
        &json!({"file": {"id": "lend.loans", "requires": [{"alias": "domain", "ir": "lend.domain"}]}}),
    );
    assert_eq!(named, "[Loan]");
}

// spec: FS-PACK-12
#[test]
fn fs_pack_12_missing_form_is_refused() {
    let l = Pack::new()
        .edit("pack.yaml", "  optional: \"{0}?\"\n", "")
        .load();
    let d = refused(&l, "pack/type-missing");
    assert_eq!(d.params.get("form").map(String::as_str), Some("optional"));
}

// spec: FS-PACK-14
#[test]
fn fs_pack_14_model_test_is_refused() {
    let l = Pack::new()
        .edit(
            "pack.yaml",
            "\nread:\n",
            "\n  - {id: uc, kind: feature, from: useCases, path: x.swift, writer: model, stub: templates/Port.tpl, test: true}\nread:\n",
        )
        .load();
    let d = refused(&l, "pack/unit");
    assert_eq!(d.pointer.as_deref(), Some("/units/1"));
}

// spec: FS-PACK-14
#[test]
fn fs_pack_14_unknown_from_is_refused() {
    let l = Pack::new()
        .edit("pack.yaml", "from: file", "from: stateMachine")
        .load();
    let d = refused(&l, "schema/enum");
    assert_eq!(d.pointer.as_deref(), Some("/units/0/from"));
}

// spec: FS-PACK-15
#[test]
fn fs_pack_15_ill_typed_condition_is_refused() {
    let l = Pack::new()
        .edit(
            "pack.yaml",
            "writer: template, template:",
            "when: 'unit.optional + 1', writer: template, template:",
        )
        .load();
    let d = refused(&l, "pack/expr");
    assert_eq!(d.pointer.as_deref(), Some("/units/0/when"));
}

#[test]
fn a_well_typed_condition_loads() {
    let l = Pack::new()
        .edit(
            "pack.yaml",
            "writer: template, template:",
            "when: 'unit.optional && \"entitlement\" in unit.declares', writer: template, template:",
        )
        .load();
    assert_eq!(errors(&l), Vec::<String>::new());
}

// spec: FS-PACK-20
#[test]
fn fs_pack_20_lowering_names_a_unit_template() {
    let l = Pack::new()
        .file("templates/Unused.tpl", "x\n")
        .add("lowering:\n  motion.route: {template: templates/Unused.tpl}\n")
        .load();
    let d = refused(&l, "pack/lowering");
    assert_eq!(
        d.pointer.as_deref(),
        Some("/lowering/motion.route/template")
    );
}

// spec: FS-PACK-24
#[test]
fn fs_pack_24_rule_ids_are_unique() {
    let rules = "- {id: noForce, statement: No force., pattern: '\\btry!'}\n- {id: noForce, statement: Again., pattern: 'x'}\n";
    let l = Pack::new()
        .file("rules/code.yaml", rules)
        .add("rules: rules/code.yaml\n")
        .load();
    let d = refused(&l, "pack/duplicate-id");
    assert_eq!(d.file.as_deref(), Some("rules/code.yaml"));
}

const SETTINGS: &str = "settings:\n  destination: {scope: machine, type: string, group: build, description: The simulator.}\n  keystorePassword: {scope: secret, type: secret, group: publish, description: The password.}\n";

// spec: FS-PACK-26
#[test]
fn fs_pack_26_secret_with_default_is_refused() {
    let l = Pack::new()
        .add(&SETTINGS.replace(
            "description: The password.}",
            "description: The password., default: x}",
        ))
        .load();
    let d = refused(&l, "pack/setting");
    assert_eq!(d.pointer.as_deref(), Some("/settings/keystorePassword"));
}

fn recipe(steps: &str) -> String {
    format!("{SETTINGS}recipes:\n  build:\n    role: build\n    steps:\n{steps}")
}

// spec: FS-PACK-26
#[test]
fn fs_pack_26_undeclared_setting_is_refused() {
    let l = Pack::new()
        .add(&recipe("      - run: {program: xcodebuild, args: [-destination, '{{ settings.simulator }}']}\n"))
        .load();
    let d = refused(&l, "pack/unknown-setting");
    assert_eq!(
        d.params.get("setting").map(String::as_str),
        Some("simulator")
    );
}

#[test]
fn a_declared_setting_and_a_secret_in_env_load() {
    let l = Pack::new()
        .add(&recipe("      - run: {program: xcodebuild, args: [-destination, '{{ settings.destination }}'], env: {STORE_PASSWORD: {secret: keystorePassword}}}\n"))
        .load();
    assert_eq!(errors(&l), Vec::<String>::new());
}

// spec: FS-PACK-27
#[test]
fn fs_pack_27_secret_in_an_argument_is_refused() {
    let l = Pack::new()
        .add(&recipe(
            "      - run: {program: jarsigner, args: ['{{ settings.keystorePassword }}']}\n",
        ))
        .load();
    let d = refused(&l, "pack/secret-out-of-env");
    assert_eq!(
        d.pointer.as_deref(),
        Some("/recipes/build/steps/0/run/args/0")
    );
}

// spec: FS-PACK-29
#[test]
fn fs_pack_29_unknown_role_is_refused() {
    let l = Pack::new()
        .add("recipes:\n  ship:\n    role: deploy\n    steps:\n      - fail: {message: no}\n")
        .load();
    refused(&l, "pack/unknown-role");
}

// spec: FS-PACK-29
#[test]
fn fs_pack_29_one_recipe_per_role() {
    let l = Pack::new()
        .add("recipes:\n  a:\n    role: build\n    steps: [{fail: {message: a}}]\n  b:\n    role: build\n    steps: [{fail: {message: b}}]\n")
        .load();
    let d = refused(&l, "pack/duplicate-id");
    assert_eq!(d.params.get("role").map(String::as_str), Some("build"));
}

// spec: FS-PACK-32
#[test]
fn fs_pack_32_secret_is_not_in_scope() {
    let l = Pack::new()
        .add(&recipe("      - let: {pw: settings.keystorePassword}\n"))
        .load();
    let d = refused(&l, "pack/secret-out-of-env");
    assert_eq!(d.pointer.as_deref(), Some("/recipes/build/steps/0/let/pw"));
}

// spec: FS-PACK-34
#[test]
fn fs_pack_34_call_cycle_is_refused() {
    let l = Pack::new()
        .add("recipes:\n  a:\n    role: build\n    steps: [{call: b}]\n  b:\n    role: test\n    steps: [{call: a}]\n")
        .load();
    refused(&l, "pack/recipe-cycle");
}

#[test]
fn a_step_has_exactly_one_action() {
    let l = Pack::new()
        .add("recipes:\n  a:\n    role: build\n    steps: [{fail: {message: a}, call: b}]\n  b:\n    role: test\n    steps: [{fail: {message: b}}]\n")
        .load();
    refused(&l, "pack/step");
}

// spec: FS-PACK-36
#[test]
fn fs_pack_36_other_script_is_refused() {
    let l = Pack::new()
        .file("scripts/declared.mjs", "console.log(1)\n")
        .add("recipes:\n  d:\n    role: app.declared\n    steps:\n      - run: {program: '{{ pack }}/scripts/declared.mjs'}\n")
        .load();
    refused(&l, "pack/script-kind");
}

#[test]
fn a_shell_script_is_accepted_and_reached() {
    let l = Pack::new()
        .file("scripts/stage.sh", "#!/bin/sh\necho staged\n")
        .add("recipes:\n  s:\n    role: library.stage\n    steps:\n      - run: {program: sh, args: ['{{ pack }}/scripts/stage.sh', x]}\n")
        .load();
    assert_eq!(errors(&l), Vec::<String>::new());
    assert!(find(&l, "pack/unused-file").is_none());
}

// spec: FS-PACK-40
#[test]
fn fs_pack_40_model_unit_in_a_form_is_refused() {
    let l = Pack::new()
        .add("deliver:\n  app:\n    units:\n      - {id: appModel, kind: composition, from: file, path: App.swift, writer: model, stub: templates/Port.tpl}\n")
        .load();
    let d = refused(&l, "pack/unit");
    assert_eq!(d.pointer.as_deref(), Some("/deliver/app/units/0"));
}

// spec: FS-PACK-42
#[test]
fn fs_pack_42_dir_stays_under_native() {
    let l = Pack::new()
        .add("hooks:\n  dir: \"generated/{{ pack.target }}/hooks\"\n")
        .load();
    refused(&l, "pack/path-outside");
    let ok = Pack::new()
        .add("hooks:\n  dir: \"native/{{ pack.target }}/hooks/{{ file.id | pascal }}\"\n")
        .load();
    assert_eq!(errors(&ok), Vec::<String>::new());
}

// spec: FS-PACK-42
#[test]
fn fs_pack_42_dir_renders_per_feature() {
    let l = Pack::new()
        .add("hooks:\n  dir: \"native/{{ pack.target }}/hooks/{{ file.id | pascal }}\"\n")
        .load();
    let pack = l.pack.expect("the pack loads");
    assert_eq!(
        pack.hooks_dir("lend.loans").as_deref(),
        Some("native/ios/hooks/LendLoans")
    );
}

// spec: FS-PACK-01
#[test]
fn fs_pack_01_build_max_must_be_positive() {
    let l = Pack::new()
        .edit("pack.yaml", "buildMax: 2100000000", "buildMax: 0")
        .load();
    let d = l
        .diagnostics
        .iter()
        .find(|d| d.rule.as_str() == "schema/minimum")
        .expect("a schema/minimum diagnostic");
    assert_eq!(d.pointer.as_deref(), Some("/release/buildMax"));
    assert!(l.pack.is_none());
}

// spec: FS-PACK-01
#[test]
fn fs_pack_01_hidden_files_are_not_part_of_the_pack() {
    let write = |dir: &std::path::Path, hidden: bool| {
        std::fs::create_dir_all(dir.join("templates")).expect("folders");
        std::fs::write(dir.join("pack.yaml"), MANIFEST).expect("manifest");
        std::fs::write(dir.join("templates/Port.tpl"), "x").expect("template");
        if hidden {
            std::fs::write(dir.join(".DS_Store"), [0u8, 1, 2]).expect("hidden");
            std::fs::write(dir.join("templates/.DS_Store"), [3u8]).expect("hidden");
        }
    };
    let plain = tempfile::tempdir().expect("a folder");
    let finder = tempfile::tempdir().expect("a folder");
    write(plain.path(), false);
    write(finder.path(), true);
    let (a, da) = sherpa_pack::read_folder(plain.path()).expect("reads");
    let (b, db) = sherpa_pack::read_folder(finder.path()).expect("reads");
    assert_eq!((da.len(), db.len()), (0, 0));
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    assert_eq!(pack_hash(&a), pack_hash(&b));
}
