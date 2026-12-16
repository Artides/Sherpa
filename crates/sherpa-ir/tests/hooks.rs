//! test/hooks.test.ts, moved (S7-R2): neutral hooks in the IR and optional ports (M14).

mod support;

use serde_json::{Value, json};
use std::path::Path;
use support::*;

/// HOOKS of test/support/hooks.ts.
fn hooks() -> Value {
    json!([
        {"id": "saveBounce", "title": "Save bounce", "description": "The save action springs when it is pressed.", "at": {"screen": "NoteEdit", "node": "save"}, "purpose": "animation", "reason": "How an action answers a press is each platform's own motion; the IR says only that it is pressed."},
        {"id": "listWarmUp", "title": "List warm-up", "description": "Prepares the rows before the list is shown.", "at": {"screen": "NoteList", "on": "appear"}, "purpose": "performance", "reason": "Preparing rows ahead is a measure of one platform's renderer; it changes nothing the user can observe."}
    ])
}

/// `optional` of test/support/hooks.ts.
fn optional(d: &mut Value) {
    d["optional"] = json!(true);
    d["operations"][0]["default"] = json!({"returns": "[]"});
    d["operations"][1]["default"] = json!({"fails": "Unavailable"});
    d["implementations"]
        .as_object_mut()
        .unwrap()
        .remove("android");
}

fn rules_on(root: &Path, file: &str) -> Vec<String> {
    check(root)["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["file"] == file)
        .map(|d| d["ruleId"].as_str().unwrap().to_string())
        .collect()
}

// ts: "hooks.test.ts > neutral hooks in the IR (M14) > a feature may declare hooks on a node or on a moment of a screen"
#[test]
fn a_feature_may_declare_hooks_on_a_node_or_on_a_moment_of_a_screen() {
    let copy = sample_copy(true, false);
    edit(copy.root(), FEATURE, |d| d["hooks"] = hooks());
    assert_eq!(rules_on(copy.root(), FEATURE), Vec::<String>::new());
}

type HookChange = fn(&mut Value);

const REFUSED_HOOKS: &[(&str, &str, HookChange)] = &[
    (
        "a platform API in the description of a hook",
        "l0/platform-name",
        |h| h[0]["description"] = json!("The save action springs with a UIKit spring animation."),
    ),
    (
        "a platform name in the reason of a hook",
        "l0/platform-name",
        |h| h[1]["reason"] = json!("Jetpack Compose prepares rows lazily."),
    ),
    (
        "a platform name inside the ID of a hook",
        "l0/platform-name",
        |h| h[0]["id"] = json!("swiftuiSaveBounce"),
    ),
    (
        "another platform name inside the ID of a hook",
        "l0/platform-name",
        |h| h[1]["id"] = json!("composeListWarmUp"),
    ),
    (
        "a hook on a screen the feature does not have",
        "hook/at",
        |h| h[1]["at"]["screen"] = json!("Settings"),
    ),
    ("a hook on a node of another screen", "hook/at", |h| {
        h[0]["at"]["screen"] = json!("NoteList")
    }),
    ("two hooks with one ID", "ids/unique", |h| {
        h[1]["id"] = h[0]["id"].clone()
    }),
    (
        "an attachment point outside the vocabulary",
        "schema/enum",
        |h| h[1]["at"]["on"] = json!("viewDidLoad"),
    ),
];

// ts: "hooks.test.ts > neutral hooks in the IR (M14) > refuses <name>: <rule>" (each)
#[test]
fn refuses_each_hook_defect() {
    for (name, rule, change) in REFUSED_HOOKS {
        let copy = sample_copy(true, false);
        edit(copy.root(), FEATURE, |d| {
            let mut h = hooks();
            change(&mut h);
            d["hooks"] = h;
        });
        let rules = rules_of(copy.root());
        assert!(
            rules.iter().any(|r| r == rule),
            "refuses {name}: {rule}; reported {rules:?}"
        );
    }
}

// ts: "hooks.test.ts > optional ports: hooks with a contract (M14) > an optional port needs no module on every target, and its defaults hold the contract"
#[test]
fn an_optional_port_needs_no_module_on_every_target_and_its_defaults_hold_the_contract() {
    let copy = sample_copy(true, false);
    edit(copy.root(), PORT, optional);
    assert_eq!(rules_on(copy.root(), PORT), Vec::<String>::new());
}

// ts: "hooks.test.ts > optional ports: hooks with a contract (M14) > a port that is not optional still needs a module on every target"
#[test]
fn a_port_that_is_not_optional_still_needs_a_module_on_every_target() {
    let copy = sample_copy(true, false);
    edit(copy.root(), PORT, |d| {
        d["implementations"]
            .as_object_mut()
            .unwrap()
            .remove("android");
    });
    assert!(rules_of(copy.root()).contains(&"port/implementation".to_string()));
}

const REFUSED_DEFAULTS: &[(&str, HookChange)] = &[
    ("an operation with a result and no default", |d| {
        d["operations"][0]
            .as_object_mut()
            .unwrap()
            .remove("default");
    }),
    ("a default that breaks a postcondition", |d| {
        d["operations"][0]["default"] =
            json!({"returns": r#"[{"id": "n1", "title": "A", "body": "", "status": "draft"}]"#})
    }),
    ("a default that reads its input", |d| {
        d["operations"][1]["default"] = json!({"returns": "note"})
    }),
    ("a default that is no value of the output type", |d| {
        d["operations"][0]["default"] = json!({"returns": "\"nothing\""})
    }),
    (
        "a default that fails with an error the operation does not declare",
        |d| d["operations"][1]["default"] = json!({"fails": "Gone"}),
    ),
];

// ts: "hooks.test.ts > optional ports: hooks with a contract (M14) > refuses <name>: port/optional-default" (each)
#[test]
fn refuses_each_bad_default() {
    for (name, change) in REFUSED_DEFAULTS {
        let copy = sample_copy(true, false);
        edit(copy.root(), PORT, |d| {
            optional(d);
            change(d);
        });
        let rules = rules_of(copy.root());
        assert!(
            rules.iter().any(|r| r == "port/optional-default"),
            "refuses {name}; reported {rules:?}"
        );
    }
}

// ts: "hooks.test.ts > optional ports: hooks with a contract (M14) > has its own risk class (D-15): high only for personal data, concurrency or security"
#[test]
fn has_its_own_risk_class() {
    let copy = sample_copy(true, false);
    let root = copy.root();
    edit(root, PORT, |d| {
        optional(d);
        d["risk"] = json!({"level": "medium", "reasons": ["l4-port"]});
    });
    assert!(!rules_of(root).contains(&"risk/port".to_string()));
    edit(root, PORT, |d| {
        d["risk"] = json!({"level": "medium", "reasons": ["personal-data"]})
    });
    assert!(rules_of(root).contains(&"risk/port".to_string()));
    edit(root, PORT, |d| {
        d.as_object_mut().unwrap().remove("optional");
        d["risk"] = json!({"level": "medium", "reasons": ["l4-port"]});
    });
    assert!(rules_of(root).contains(&"risk/port".to_string()));
}
