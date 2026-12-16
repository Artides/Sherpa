//! Spot checks; parity with the TypeScript engine is proven by `cargo xtask probe settings.resolve` (0199).

use sherpa_settings::{env_name, normalize, reference_problem, root_hash};

#[test]
fn variable_names_are_upper_snake() {
    assert_eq!(
        env_name("ios", "appId", Some("release")),
        "SHERPA_IOS_APP_ID_RELEASE"
    );
    assert_eq!(env_name("android", "sdk", None), "SHERPA_ANDROID_SDK");
    assert_eq!(
        env_name("web-app", "ascKeyId", None),
        "SHERPA_WEB_APP_ASC_KEY_ID"
    );
}

#[test]
fn paths_normalize_as_node_does() {
    assert_eq!(normalize("/home/a//b/../c/"), "/home/a/c/");
    assert_eq!(normalize("/home/./x"), "/home/x");
    assert_eq!(normalize("a/../.."), "..");
}

#[test]
fn a_project_is_named_by_the_hash_of_its_root() {
    assert_eq!(root_hash("/p").len(), 16);
    assert_ne!(root_hash("/p"), root_hash("/q"));
}

#[test]
fn a_secret_is_only_a_reference() {
    assert!(reference_problem("keychain:asc/key").is_none());
    assert_eq!(reference_problem("plain-secret-value"), Some("\"plain-secret…\" is not a reference: Sherpa stores no secret, only where it is (keychain:, env:, file:)".into()));
}
