//! test/checks.test.ts, moved (S7-R2): each defect seeded into a copy of the sample, and the rule that must report it.

mod support;

use serde_json::{Value, json};
use support::*;

type Change = fn(&mut Value);

/// DEFECTS: [name, rule, file, change].
const DEFECTS: &[(&str, &str, &str, Change)] = &[
    (
        "a state machine that is not total",
        "machine/total",
        DOMAIN,
        |d| *at(d, "/stateMachines/0/ignored") = json!([]),
    ),
    (
        "a transition to a state that does not exist",
        "machine/unknown-state",
        DOMAIN,
        |d| *at(d, "/stateMachines/0/transitions/0/to") = json!("stored"),
    ),
    (
        "a transition out of a terminal state",
        "machine/terminal",
        DOMAIN,
        |d| {
            at(d, "/stateMachines/0/transitions").as_array_mut().unwrap().push(json!({"id": "back", "from": "archived", "event": "save", "to": "saved", "title": "Back", "description": "Back."}))
        },
    ),
    (
        "a state nothing reaches",
        "machine/unreachable",
        DOMAIN,
        |d| {
            at(d, "/stateMachines/0/states").as_array_mut().unwrap().push(json!({"id": "lost", "title": "Lost", "description": "Lost.", "terminal": true}))
        },
    ),
    (
        "an ID used twice in one collection",
        "ids/unique",
        DOMAIN,
        |d| *at(d, "/types/1/fields/2/id") = json!("title"),
    ),
    (
        "a CEL expression that does not type-check",
        "cel/type",
        DOMAIN,
        |d| *at(d, "/types/1/invariants/1/expr") = json!("note.title + 1 <= 120"),
    ),
    (
        "a CEL expression that names a field that does not exist",
        "cel/type",
        DOMAIN,
        |d| *at(d, "/types/1/invariants/1/expr") = json!("size(note.titel) <= 120"),
    ),
    (
        "a field of a type nobody defines",
        "type/unknown",
        DOMAIN,
        |d| *at(d, "/types/1/fields/3/type") = json!("NoteState"),
    ),
    (
        "an origin that names a decision the log does not have",
        "origin/unresolved",
        DOMAIN,
        |d| *at(d, "/types/0/origin/ref") = json!("D-999"),
    ),
    (
        "a decision origin in a file that names no log",
        "origin/log",
        DOMAIN,
        |d| {
            d.as_object_mut().unwrap().remove("log");
        },
    ),
    (
        "an inference from a premise that does not exist",
        "origin/premise",
        DOMAIN,
        |d| {
            *at(d, "/types/0/origin") =
                json!({"type": "inference", "premises": ["D-003", "nowhere"]})
        },
    ),
    (
        "a documented fact without a citation",
        "origin/unresolved",
        DOMAIN,
        |d| *at(d, "/types/0/origin") = json!({"type": "documentation", "ref": "cite1"}),
    ),
    (
        "a citation without a stored snapshot",
        "citation/snapshot",
        DOMAIN,
        |d| d["citations"] = json!([{"id": "cite1", "url": "https://example.org/doc", "version": "1", "excerpt": "x", "retrieved": "2026-12-10"}]),
    ),
    (
        "a version range the provider is outside of",
        "link/version",
        FEATURE,
        |d| *at(d, "/requires/0/version") = json!("^2.0.0"),
    ),
    (
        "a requirement on an IR that does not exist",
        "link/unknown-ir",
        FEATURE,
        |d| *at(d, "/requires/0/ir") = json!("notes.nothing"),
    ),
    (
        "an interface snapshot that is not the provider's",
        "link/snapshot",
        FEATURE,
        |d| *at(d, "/requires/0/snapshot/hash") = json!(format!("sha256:{}", "0".repeat(64))),
    ),
    (
        "a use of something the provider does not provide",
        "link/not-provided",
        FEATURE,
        |d| {
            at(d, "/requires/0/uses")
                .as_array_mut()
                .unwrap()
                .push(json!("Notebook"))
        },
    ),
    (
        "a use case without a scenario",
        "scenario/coverage",
        FEATURE,
        |d| without_cover(d, "archiveNote"),
    ),
    (
        "an error without a scenario",
        "scenario/coverage",
        FEATURE,
        |d| without_cover(d, "NotEditable"),
    ),
    (
        "a scenario the reference semantics does not pass",
        "scenario/fails",
        FEATURE,
        |d| *at(d, "/scenarios/0/steps/0/expect/state") = json!("failed"),
    ),
    (
        "an error without handling",
        "schema/required",
        FEATURE,
        |d| {
            at(d, "/errors/0")
                .as_object_mut()
                .unwrap()
                .remove("handling");
        },
    ),
    (
        "a port error no use case maps",
        "usecase/unmapped-error",
        FEATURE,
        |d| {
            let steps = at(d, "/useCases/0/steps").as_array_mut().unwrap();
            let step = steps.iter_mut().find(|s| s.get("call").is_some()).unwrap();
            step["call"]["errors"] = json!({});
        },
    ),
    (
        "a platform API name in the core IR",
        "l0/platform-name",
        FEATURE,
        |d| *at(d, "/useCases/0/description") = json!("Reads the notes with CoreData."),
    ),
    (
        "a profile no pack lowers",
        "ladder/lowering",
        FEATURE,
        |_| {},
    ),
    (
        "a move down the ladder without its decision",
        "origin/unresolved",
        FEATURE,
        |d| *at(d, "/ladder/0/decision") = json!("D-999"),
    ),
    (
        "a text key the catalog does not have",
        "strings/missing",
        FEATURE,
        |d| {
            at(d, "/strings/keys")
                .as_array_mut()
                .unwrap()
                .push(json!({"id": "unknownText", "description": "Nowhere."}))
        },
    ),
    (
        "a file above the context budget",
        "budget/size",
        FEATURE,
        |d| d["rationale"] = json!("x ".repeat(90000)),
    ),
    ("a port without an owner", "schema/required", PORT, |d| {
        d.as_object_mut().unwrap().remove("owner");
    }),
    (
        "a port without an approval request",
        "schema/required",
        PORT,
        |d| {
            d.as_object_mut().unwrap().remove("approval");
        },
    ),
    (
        "a port without an implementation on a target",
        "port/implementation",
        PORT,
        |d| {
            at(d, "/implementations")
                .as_object_mut()
                .unwrap()
                .remove("android");
        },
    ),
    (
        "a port the composition does not wire",
        "composition/unwired",
        APP,
        |d| d["wiring"] = json!([]),
    ),
    (
        "a file that says it is frozen without a freeze record",
        "freeze/record",
        DOMAIN,
        |d| d["status"] = json!("frozen"),
    ),
];

fn without_cover(d: &mut Value, id: &str) {
    at(d, "/scenarios")
        .as_array_mut()
        .unwrap()
        .retain(|s| !s["covers"].as_array().unwrap().iter().any(|c| c == id));
}

// ts: "checks.test.ts > the deterministic layer of G2 > accepts the sample"
#[test]
fn accepts_the_sample() {
    let copy = sample_copy(true, false);
    assert_eq!(check(copy.root())["diagnostics"], json!([]));
}

// ts: "checks.test.ts > the deterministic layer of G2 > without packs, refuses only the use of the motion profile"
#[test]
fn without_packs_refuses_only_the_use_of_the_motion_profile() {
    let copy = sample_copy(false, false);
    let mut rules = rules_of(copy.root());
    rules.dedup();
    assert_eq!(rules, ["ladder/lowering"]);
}

// ts: "checks.test.ts > the deterministic layer of G2 > refuses <name>: <rule>" (each defect)
#[test]
fn refuses_each_defect() {
    for (name, rule, file, change) in DEFECTS {
        let copy = sample_copy(*rule != "ladder/lowering", false);
        edit(copy.root(), file, change);
        let rules = rules_of(copy.root());
        assert!(
            rules.iter().any(|r| r == rule),
            "refuses {name}: {rule}; reported {rules:?}"
        );
    }
}

// ts: "checks.test.ts > the deterministic layer of G2 > refuses a dependency cycle"
#[test]
fn refuses_a_dependency_cycle() {
    let copy = sample_copy(true, false);
    edit(copy.root(), DOMAIN, |d| {
        at(d, "/requires")
            .as_array_mut()
            .unwrap()
            .push(json!({"ir": "notes.feature", "version": "^0.1.0", "as": "feature", "uses": []}))
    });
    assert!(rules_of(copy.root()).contains(&"link/cycle".to_string()));
}

// ts: "checks.test.ts > the deterministic layer of G2 > fails the build when a bound asset changes, until the IR names the new hash"
#[test]
fn fails_the_build_when_a_bound_asset_changes_until_the_ir_names_the_new_hash() {
    let copy = sample_copy(true, false);
    let csv = copy.root().join(".sherpa/strings/notes.csv");
    let mut text = std::fs::read_to_string(&csv).unwrap();
    text.push_str("notes.extra,Extra,Extra\n");
    std::fs::write(&csv, text).unwrap();
    assert!(rules_of(copy.root()).contains(&"asset/hash".to_string()));
    assert_eq!(
        sherpa_ir::link_write::write_links(copy.root()).unwrap(),
        [FEATURE]
    );
    assert!(!rules_of(copy.root()).contains(&"asset/hash".to_string()));
}

// ts: "checks.test.ts > the deterministic layer of G2 > refuses an excerpt that is not in its stored snapshot, and accepts one that is"
#[test]
fn refuses_an_excerpt_that_is_not_in_its_stored_snapshot_and_accepts_one_that_is() {
    let copy = sample_copy(true, false);
    let root = copy.root();
    std::fs::write(root.join("page.txt"), "A title has at most 120 characters.").unwrap();
    // `sourceHash(root, "page.txt")`.
    let snapshot = json!({"path": "page.txt", "hash": sherpa_ir::js::sha256(b"A title has at most 120 characters.")});
    let cite = |excerpt: &str| {
        let s = snapshot.clone();
        let e = excerpt.to_string();
        edit(
            root,
            DOMAIN,
            move |d| d["citations"] = json!([{"id": "cite1", "url": "https://example.org/doc", "version": "1", "excerpt": e, "retrieved": "2026-12-10", "snapshot": s}]),
        );
    };
    cite("at most 200 characters");
    assert!(rules_of(root).contains(&"citation/excerpt".to_string()));
    cite("at most 120 characters");
    let on_domain: Vec<Value> = check(root)["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["file"] == DOMAIN)
        .cloned()
        .collect();
    assert_eq!(on_domain, Vec::<Value>::new());
}

// ts: "checks.test.ts > the deterministic layer of G2 > reports findings in the shape of a language server, on the line of the defect"
#[test]
fn reports_findings_in_the_shape_of_a_language_server_on_the_line_of_the_defect() {
    let copy = sample_copy(true, false);
    edit(copy.root(), DOMAIN, |d| {
        *at(d, "/stateMachines/0/ignored") = json!([])
    });
    let result = check(copy.root());
    let finding = result["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ruleId"] == "machine/total")
        .unwrap();
    assert_eq!(finding["file"], DOMAIN);
    assert_eq!(finding["severity"], "error");
    assert!(finding["range"]["start"]["line"].as_f64().unwrap() > 0.0);
    let message = finding["message"].as_str().unwrap();
    let draft = message.find("draft");
    let archive = message.find("archive");
    assert!(draft.is_some() && archive.is_some(), "{message}");
}

const MOTION: fn() -> Value = || json!({"capability": "motion", "purpose": {"en": "Counts your steps while you write.", "it": "Conta i passi mentre scrivi."}});

/// `marked(mark)`: a mark on the store's first operation, with the ladder entry that says why the lower rungs do not say it.
fn marked(d: &mut Value, mark: Value) {
    at(d, "/operations/0")["annotations"] = json!({"marks": {"ios": mark}});
    let element = d["operations"][0]["id"].clone();
    let mut ladder: Vec<Value> = d
        .get("ladder")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    ladder.push(json!({"element": element, "rung": "L3", "decision": "D-004", "rejected": [
        {"rung": "L0", "reason": "The core IR says what the store does and has no vocabulary for why the platform lets it read a setting."},
        {"rung": "L1", "reason": "No profile says it either."},
        {"rung": "L2", "reason": "No asset says it either."}]}));
    d["ladder"] = Value::Array(ladder);
}

// ts: "checks.test.ts > the app's facts at G2 (M16) > accepts a capability with its purpose in every language, and a mark the pack lowers"
#[test]
fn accepts_a_capability_with_its_purpose_in_every_language_and_a_mark_the_pack_lowers() {
    let copy = sample_copy(true, true);
    edit(copy.root(), PORT, |d| {
        d["capabilities"] = json!([MOTION()]);
        marked(d, json!({"reasons": {"userDefaults": ["CA92.1"]}}));
    });
    assert_eq!(rules_of(copy.root()), Vec::<String>::new());
}

type AppChange = fn(&std::path::Path);

const APP_DEFECTS: &[(&str, &str, AppChange)] = &[
    (
        "a capability no pack says how to declare",
        "app/lowering",
        |root| {
            edit(root, PORT, |d| d["capabilities"] = json!([MOTION()]));
            let pack = root.join(".sherpa/packs/android/pack.yaml");
            let text = std::fs::read_to_string(&pack).unwrap();
            // `replace(/\n    motion: \{[^\n]*/, "")`: the first such line.
            let start = text.find("\n    motion: {").unwrap();
            let end = text[start + 1..]
                .find('\n')
                .map_or(text.len(), |n| start + 1 + n);
            std::fs::write(&pack, format!("{}{}", &text[..start], &text[end..])).unwrap();
        },
    ),
    (
        "data that tracks a person without being linked to them",
        "app/lowering",
        |root| {
            edit(
                root,
                PORT,
                |d| {
                    d["data"] = json!([{"kind": "usage", "leaves": true, "linked": false, "tracking": true}])
                },
            )
        },
    ),
    ("a capability with no purpose", "app/purpose", |root| {
        edit(
            root,
            PORT,
            |d| {
                d["capabilities"] =
                    json!([{"capability": "motion", "purpose": {"en": "   ", "it": "   "}}])
            },
        )
    }),
    (
        "a purpose missing in a language of the app",
        "app/purpose",
        |root| {
            edit(
                root,
                PORT,
                |d| d["capabilities"] = json!([{"capability": "motion", "purpose": {"en": "Counts your steps while you write."}}]),
            )
        },
    ),
    ("a platform name in a purpose", "l0/platform-name", |root| {
        edit(
            root,
            PORT,
            |d| d["capabilities"] = json!([{"capability": "motion", "purpose": {"en": "Reads CMPedometer and UIKit.", "it": "Legge UIKit."}}]),
        )
    }),
    (
        "an icon that is not a png asset of the composition",
        "app/icon",
        |root| edit(root, APP, |d| d["app"]["icon"] = json!({"flat": "nowhere"})),
    ),
    (
        "a launch background that is no token",
        "app/launch",
        |root| {
            edit(root, APP, |d| {
                d["app"]["launch"] = json!({"background": "color.nowhere"})
            })
        },
    ),
    ("a mark the pack does not lower", "ladder/mark", |root| {
        edit(root, PORT, |d| {
            marked(d, json!({"reasons": {"userDefaults": ["ZZ99.9"]}}))
        })
    }),
    (
        "a mark of a shape the pack's schema refuses",
        "ladder/mark",
        |root| edit(root, PORT, |d| marked(d, json!({"color": "red"}))),
    ),
];

// ts: "checks.test.ts > the app's facts at G2 (M16) > refuses <name>: <rule>" (each defect)
#[test]
fn refuses_each_app_defect() {
    for (name, rule, change) in APP_DEFECTS {
        let copy = sample_copy(true, true);
        change(copy.root());
        let rules = rules_of(copy.root());
        assert!(
            rules.iter().any(|r| r == rule),
            "refuses {name}: {rule}; reported {rules:?}"
        );
    }
}

// ts: "checks.test.ts > the app's facts at G2 (M16) > reads an icon's PNG header: square, large enough, the flat one opaque"
#[test]
fn reads_an_icons_png_header_square_large_enough_the_flat_one_opaque() {
    let icon = |bytes: Vec<u8>| -> Vec<String> {
        let copy = sample_copy(true, true);
        with_icon(copy.root(), &bytes);
        check(copy.root())["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["ruleId"] == "app/icon")
            .map(|d| d["message"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(icon(png(1024, 1024, false)), Vec::<String>::new());
    let one = |m: Vec<String>, part: &str| {
        assert!(m.len() == 1 && m[0].contains(part), "{m:?} lacks {part}")
    };
    one(icon(png(1024, 512, false)), "1024×512; an icon is square");
    one(
        icon(png(512, 512, false)),
        "512 pixels wide; the flat icon is at least 1024",
    );
    one(
        icon(png(1024, 1024, true)),
        "alpha channel; the flat icon is opaque",
    );
    one(
        icon(b"not a png at all, just some text to be long enough".to_vec()),
        "it is not a PNG",
    );
}

// ts: "checks.test.ts > the app's facts at G2 (M16) > does not take the names of the app's targets for platform names"
#[test]
fn does_not_take_the_names_of_the_apps_targets_for_platform_names() {
    let copy = sample_copy(true, false);
    edit(copy.root(), APP, |d| {
        d["app"]["targets"] = json!(["ios", "android"])
    });
    assert!(!rules_of(copy.root()).contains(&"l0/platform-name".to_string()));
}

fn rule(id: &str, mandatory: bool, irs: Option<&[&str]>) -> sherpa_ir::workspace::Rule {
    sherpa_ir::workspace::Rule {
        id: id.into(),
        side: "spec".into(),
        topic: "texts".into(),
        mandatory,
        irs: irs.map(|i| i.iter().map(|s| s.to_string()).collect()),
        targets: None,
        statement: "s".into(),
        file: "rules.yaml".into(),
    }
}

fn ids(rules: Vec<&sherpa_ir::workspace::Rule>) -> Vec<String> {
    rules.iter().map(|r| r.id.clone()).collect()
}

// ts: "checks.test.ts > team rules > two mandatory rules in conflict block"
#[test]
fn two_mandatory_rules_in_conflict_block() {
    let found =
        sherpa_ir::workspace::rule_conflicts(&[rule("A-1", true, None), rule("A-2", true, None)]);
    assert_eq!(
        found.iter().map(|d| d.rule.clone()).collect::<Vec<_>>(),
        ["rules/mandatory-conflict"]
    );
}

// ts: "checks.test.ts > team rules > two rules of the same weight in conflict block; a mandatory rule or a more specific one wins"
#[test]
fn two_rules_of_the_same_weight_in_conflict_block_a_mandatory_rule_or_a_more_specific_one_wins() {
    use sherpa_ir::workspace::{rule_conflicts, rules_for};
    let found = rule_conflicts(&[rule("A-1", false, None), rule("A-2", false, None)]);
    assert_eq!(
        found.iter().map(|d| d.rule.clone()).collect::<Vec<_>>(),
        ["rules/conflict"]
    );
    assert!(rule_conflicts(&[rule("A-1", true, None), rule("A-2", false, None)]).is_empty());
    let specific = rule("A-2", false, Some(&["notes.feature"]));
    assert!(rule_conflicts(&[rule("A-1", false, None), specific.clone()]).is_empty());
    let both = [rule("A-1", false, None), specific.clone()];
    assert_eq!(
        ids(rules_for(&both, "spec", "notes.feature", None)),
        ["A-2"]
    );
    assert_eq!(ids(rules_for(&both, "spec", "notes.domain", None)), ["A-1"]);
    let mandatory = [rule("A-1", true, None), specific];
    assert_eq!(
        ids(rules_for(&mandatory, "spec", "notes.feature", None)),
        ["A-1"]
    );
}

// ts: "checks.test.ts > team rules > a rule reaches only its side"
#[test]
fn a_rule_reaches_only_its_side() {
    let copy = sample_copy(true, false);
    let ws = sherpa_ir::load(copy.root()).unwrap();
    assert_eq!(
        ids(sherpa_ir::workspace::rules_for(
            &ws.rules,
            "spec",
            "notes.feature",
            None
        )),
        ["TR-1", "TR-2"]
    );
    assert_eq!(
        ids(sherpa_ir::workspace::rules_for(
            &ws.rules,
            "code",
            "notes.feature",
            Some("ios")
        )),
        ["TR-3"]
    );
}

// ts-partial: "checks.test.ts > team rules > a conflict of mandatory rules in the project stops every gate"
// (the check half; the
// gates' refusal moves with the gates, R4)
#[test]
fn a_conflict_of_mandatory_rules_in_the_project_is_reported() {
    let copy = sample_copy(true, false);
    edit(copy.root(), ".sherpa/rules/spec.yaml", |d| {
        at(d, "/rules").as_array_mut().unwrap().push(json!({"id": "TR-9", "side": "spec", "topic": "texts", "mandatory": true, "statement": "Texts are written in the view."}))
    });
    assert!(rules_of(copy.root()).contains(&"rules/mandatory-conflict".to_string()));
}
