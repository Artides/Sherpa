//! Spike: verifying `ssh-keygen -Y sign` signatures in process with `ssh-key` (plan §1.3, sherpa-sign).

use std::process::Command;

use ssh_key::{PublicKey, SshSig};

#[test]
fn verifies_ssh_keygen_signatures() {
    let dir = std::env::temp_dir().join(format!("m0-ssh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let key = dir.join("key");
    let _ = std::fs::remove_file(&key);
    let _ = std::fs::remove_file(dir.join("key.pub"));
    assert!(Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-C", "throwaway", "-f"]).arg(&key).status().unwrap().success());
    let msg = dir.join("packet");
    std::fs::write(&msg, b"sha256:abc packet shown to the person").unwrap();
    assert!(Command::new("ssh-keygen").args(["-Y", "sign", "-n", "sherpa", "-f"]).arg(&key).arg(&msg).status().unwrap().success());
    let sig = SshSig::from_pem(std::fs::read_to_string(dir.join("packet.sig")).unwrap()).unwrap();
    let public = PublicKey::from_openssh(&std::fs::read_to_string(dir.join("key.pub")).unwrap()).unwrap();
    let data = std::fs::read(&msg).unwrap();
    public.verify("sherpa", &data, &sig).unwrap();
    println!("verified; fingerprint {}", public.fingerprint(Default::default()));
    assert!(public.verify("other", &data, &sig).is_err());
    assert!(public.verify("sherpa", b"tampered", &sig).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
