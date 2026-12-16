//! test/profile.test.ts, moved (S7-R2): the motion profile, the pack schema, the settings of a pack (M16, 0141).

mod support;

use serde_json::{Value, json};
use sherpa_schema::{Ajv, ajv::to_data};

fn json_at(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(support::repo().join(path)).unwrap()).unwrap()
}

fn yaml_at(path: &str) -> Value {
    sherpa_yaml::document::SourceDocument::parse(
        &std::fs::read_to_string(support::repo().join(path)).unwrap(),
    )
    .unwrap()
    .value
}

/// `ajv().compile(schema)(data)`: the errors, empty when it holds.
fn validate(schema: &Value, data: &Value) -> Vec<sherpa_schema::SchemaError> {
    Ajv::validate_once(schema, &to_data(data)).unwrap()
}

// ts: "profile.test.ts > the motion profile > has a manifest the profile schema accepts"
#[test]
fn has_a_manifest_the_profile_schema_accepts() {
    let errors = validate(
        &json_at("schemas/profile.schema.json"),
        &yaml_at("profiles/motion/profile.yaml"),
    );
    assert!(errors.is_empty(), "{errors:?}");
}

// ts: "profile.test.ts > the motion profile > accepts the annotations of the sample feature and their tokens exist"
#[test]
fn accepts_the_annotations_of_the_sample_feature_and_their_tokens_exist() {
    let schema = json_at("profiles/motion/annotation.schema.json");
    let tokens = json_at("examples/notes/.sherpa/tokens/motion.tokens.json");
    let feature = yaml_at("examples/notes/.sherpa/ir/notes.feature.yaml");
    let annotated: Vec<&Value> = feature["navigation"]["routes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r.pointer("/annotations/profiles/motion").is_some())
        .collect();
    assert_eq!(annotated.len(), 2);
    for route in annotated {
        let annotation = &route["annotations"]["profiles"]["motion"];
        let errors = validate(&schema, annotation);
        assert!(errors.is_empty(), "{errors:?}");
        let token = annotation["transition"]
            .as_str()
            .unwrap()
            .split('.')
            .try_fold(&tokens, |at, name| at.get(name));
        assert_eq!(
            token.and_then(|t| t.pointer("/$value/duration/unit")),
            Some(&json!("ms"))
        );
    }
}

// ts: "profile.test.ts > the motion profile > refuses an annotation that says what changes"
#[test]
fn refuses_an_annotation_that_says_what_changes() {
    let errors = validate(
        &json_at("profiles/motion/annotation.schema.json"),
        &json!({"transition": "motion.transition.listToEdit", "opacity": 0}),
    );
    assert!(!errors.is_empty());
}

// ts: "profile.test.ts > the pack schema > compiles, and refuses a template unit without a template"
#[test]
fn compiles_and_refuses_a_template_unit_without_a_template() {
    let schema = json_at("schemas/pack.schema.json");
    let mut pack = json!({
        "sherpa": "0.1", "target": "ios", "version": "0.1.0", "title": "SwiftUI", "platform": {"ios": "18.0"},
        "units": [{"id": "type", "from": "type", "path": "Domain/{Id}.swift", "writer": "template"}],
        "lowering": {}, "adapter": {"build": {"run": ["x"]}, "test": {"run": ["x"]}, "lint": {"run": ["x"]}, "format": {"run": ["x"]}},
        "dependencies": [], "names": [], "rules": "rules", "skills": "skills"
    });
    assert!(!validate(&schema, &pack).is_empty());
    pack["units"][0]["template"] = json!("templates/type.swift");
    let errors = validate(&schema, &pack);
    assert!(errors.is_empty(), "{errors:?}");
}

// ts: "profile.test.ts > the settings of a pack (M16, 0141) > accepts the packs of the engine, which name no secret in a command's arguments"
#[test]
fn accepts_the_packs_of_the_engine_which_name_no_secret_in_a_commands_arguments() {
    let schema = json_at("schemas/pack.schema.json");
    for target in ["ios", "android"] {
        let manifest = yaml_at(&format!("packs/{target}/pack.yaml"));
        let errors = validate(&schema, &manifest);
        assert!(errors.is_empty(), "{target}: {errors:?}");
        assert_eq!(
            sherpa_settings::pack_secret_problems(target, &manifest),
            Vec::<String>::new()
        );
    }
}

// ts: "profile.test.ts > the settings of a pack (M16, 0141) > refuses a setting of a scope the engine does not know"
#[test]
fn refuses_a_setting_of_a_scope_the_engine_does_not_know() {
    let mut manifest = yaml_at("packs/android/pack.yaml");
    manifest["settings"]["keystore"]["scope"] = json!("team");
    let errors = validate(&json_at("schemas/pack.schema.json"), &manifest);
    assert!(!errors.is_empty());
    assert!(
        errors
            .iter()
            .any(|e| e.instance_path.contains("/settings/keystore/scope")),
        "{errors:?}"
    );
}

// ts: "profile.test.ts > the settings of a pack (M16, 0141) > refuses a command that names a secret in its arguments (pack/secret-in-argv)"
// ts-partial: "settings.test.ts > pack settings > a pack command that puts a secret in its arguments is refused: pack/secret-in-argv"
#[test]
fn refuses_a_command_that_names_a_secret_in_its_arguments() {
    let mut manifest = yaml_at("packs/android/pack.yaml");
    manifest["deliver"]["app"]["adapter"]["package"]["run"]
        .as_array_mut()
        .unwrap()
        .push(json!("{secret:keystorePassword}"));
    manifest["release"]["checks"][0]["run"]
        .as_array_mut()
        .unwrap()
        .push(json!("{keystorePassword}"));
    let found = sherpa_settings::pack_secret_problems("android", &manifest);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with(
        "the package command of the pack android names the secret keystorePassword in its arguments"
    ));
    assert!(found[1].starts_with("the check upload-key command of the pack android puts the secret keystorePassword in its arguments"));
}
