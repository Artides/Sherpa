//! A signature made with a key verifies with its public key in its namespace only; the fingerprint is `ssh-keygen -l`'s.

use sherpa_signing::{fingerprint_of, sign, verify};
use std::process::Command;

#[test]
fn signs_verifies_and_names_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("id");
    let made = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f"])
        .arg(&key)
        .status()
        .unwrap();
    assert!(made.success());
    let public = std::fs::read_to_string(key.with_extension("pub")).unwrap();
    let key = key.to_str().unwrap();

    let signature = sign("{\"a\":1}", "sherpa-answer", key).unwrap();
    assert!(signature.starts_with("-----BEGIN SSH SIGNATURE-----"));
    assert!(verify("{\"a\":1}", &signature, "sherpa-answer", &public));
    assert!(!verify("{\"a\":2}", &signature, "sherpa-answer", &public));
    assert!(!verify("{\"a\":1}", &signature, "sherpa-approval", &public));

    let listed = Command::new("ssh-keygen")
        .args(["-l", "-f", key])
        .output()
        .unwrap();
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert_eq!(
        fingerprint_of(&public).unwrap(),
        listed.split_whitespace().nth(1).unwrap()
    );
    assert_eq!(
        sign("x", "sherpa-answer", "/no/such/key").unwrap_err(),
        "there is no key file /no/such/key"
    );
    assert!(
        fingerprint_of("ssh-ed25519")
            .unwrap_err()
            .starts_with("not an SSH public key")
    );
}
