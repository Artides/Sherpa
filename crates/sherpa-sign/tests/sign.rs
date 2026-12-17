//! Signed acts and the approvers chain with throwaway keys made by `ssh-keygen` in temporary
//! folders (FS-REL-16…21). No real key is read.

#![expect(
    clippy::expect_used,
    reason = "integration-test helpers fail the test by panicking"
)]

use std::path::Path;

use sherpa_base::{Cancel, Hash, Timestamp};
use sherpa_sign::approvers::{self, Chain, Next, Person};
use sherpa_sign::{Act, ActKind, Author, Key, KeySource, choose_key, keygen, sign, verify};
use sherpa_tools::ProcessRunner;

fn author() -> Author {
    Author {
        name: "Ada".into(),
        ident: "Ada <ada@example.org>".into(),
    }
}

fn at() -> Timestamp {
    "2027-01-02T03:04:05Z".parse().expect("time")
}

struct Keys {
    dir: tempfile::TempDir,
    tools: ProcessRunner,
}

impl Keys {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp");
        let tools = ProcessRunner::new(dir.path());
        Self { dir, tools }
    }

    fn make(&self, name: &str) -> (Key, String) {
        let path = self.dir.path().join("keys").join(name);
        let line = keygen(&path, name, &self.tools, &Cancel::new()).expect("ssh-keygen");
        (
            Key {
                path,
                source: KeySource::Given,
            },
            line,
        )
    }

    fn work(&self) -> std::path::PathBuf {
        self.dir.path().join("work")
    }

    fn signed(&self, kind: ActKind, key: &Key) -> Act {
        let mut act = Act::new(kind, "CH-x", Hash::of_bytes(b"packet"), &author(), at());
        sign(&mut act, key, &self.work(), &self.tools, &Cancel::new()).expect("signs");
        act
    }
}

fn public(line: &str) -> ssh_key::PublicKey {
    ssh_key::PublicKey::from_openssh(line).expect("public key")
}

// spec: FS-REL-17
#[test]
fn fs_rel_17_signed_act_names_its_key_source() {
    let k = Keys::new();
    let (key, line) = k.make("throwaway");
    let act = k.signed(ActKind::Answer, &key);
    let sig = act.signature.as_ref().expect("signed");
    assert_eq!(sig.namespace, "sherpa-answer");
    assert_eq!(sig.key_source, KeySource::Given);
    assert!(sig.fingerprint.starts_with("SHA256:"));
    assert_eq!(
        verify(&act, &[public(&line)]).expect("verifies"),
        sig.fingerprint
    );
}

// spec: FS-REL-17
#[test]
fn fs_rel_17_default_key_is_never_taken() {
    let e = choose_key(None, None).expect_err("no key");
    assert_eq!(e.rule(), Some("signing/no-key"));
    assert_eq!(e.exit(), 5);
    let e =
        choose_key(Some("-----BEGIN OPENSSH PRIVATE KEY-----\nabc"), None).expect_err("material");
    assert_eq!(e.rule(), Some("secret/value"));
    assert_eq!(e.exit(), 2);
    let k = choose_key(None, Some(Path::new("/k"))).expect("settings");
    assert_eq!(k.source, KeySource::Settings);
}

// spec: FS-REL-18
#[test]
fn fs_rel_18_wrong_namespace_does_not_verify() {
    let k = Keys::new();
    let (key, line) = k.make("throwaway");
    // A green light whose signature was made under `sherpa-answer`.
    let mut act = k.signed(ActKind::Answer, &key);
    act.kind = ActKind::GreenLight;
    let e = verify(&act, &[public(&line)]).expect_err("refused");
    assert_eq!(e.rule.as_str(), "signing/invalid");
    assert_eq!(ActKind::GreenLight.namespace().as_str(), "sherpa-approval");
    assert_eq!(
        ActKind::ReleaseApproval.namespace().as_str(),
        "sherpa-approval"
    );
    assert_eq!(ActKind::Release.namespace().as_str(), "sherpa-release");
    assert_eq!(ActKind::Approvers.namespace().as_str(), "sherpa-approvers");
    assert_eq!(ActKind::Baseline.namespace().as_str(), "sherpa-baseline");
}

// spec: FS-REL-19
#[test]
fn fs_rel_19_tampered_act_counts_as_absent() {
    let k = Keys::new();
    let (key, line) = k.make("throwaway");
    let mut act = k.signed(ActKind::GreenLight, &key);
    assert!(verify(&act, &[public(&line)]).is_ok());
    act.hash = Hash::of_bytes(b"another packet");
    let e = verify(&act, &[public(&line)]).expect_err("tampered");
    assert_eq!(
        e.params.get("reason").map(String::as_str),
        Some("signature")
    );
}

fn chain_with(k: &Keys, root: &Path, key: &Key, line: &str) {
    approvers::write_next(&Next {
        root,
        people: vec![Person {
            id: "owner".into(),
            name: "simulated-owner".into(),
            key: line.to_owned(),
        }],
        author: &author(),
        at: at(),
        key,
        work: &k.work(),
        tools: &k.tools,
        cancel: &Cancel::new(),
    })
    .expect("writes");
}

// spec: FS-REL-20
#[test]
fn fs_rel_20_unlisted_signer_is_refused() {
    let k = Keys::new();
    let project = tempfile::tempdir().expect("temp");
    let (key, line) = k.make("listed");
    chain_with(&k, project.path(), &key, &line);
    chain_with(&k, project.path(), &key, &line);
    let chain = Chain::read(project.path()).expect("clean").expect("exists");
    assert_eq!(chain.head_number(), 2);
    let (other, other_line) = k.make("other");
    let mut act = k.signed(ActKind::Answer, &other);
    act.approvers = Some(2);
    let e = chain.verify(&act).expect_err("unknown key");
    assert_eq!(e.rule.as_str(), "signing/invalid");
    assert_eq!(
        e.params.get("fingerprint"),
        Some(&sherpa_sign::ssh::fingerprint(&other_line))
    );
}

// spec: FS-REL-20
#[test]
fn fs_rel_20_broken_chain_stops_every_act() {
    let k = Keys::new();
    let project = tempfile::tempdir().expect("temp");
    let (key, line) = k.make("listed");
    chain_with(&k, project.path(), &key, &line);
    chain_with(&k, project.path(), &key, &line);
    let second = project.path().join(approvers::path(2));
    let text = std::fs::read_to_string(&second).expect("reads");
    let edited = text.replace(
        &Hash::of_bytes(&std::fs::read(project.path().join(approvers::path(1))).expect("reads"))
            .to_string(),
        &Hash::of_bytes(b"x").to_string(),
    );
    assert_ne!(text, edited);
    std::fs::write(&second, edited).expect("writes");
    let problems = Chain::read(project.path()).expect_err("broken");
    assert!(problems.iter().any(|d| d.rule.as_str() == "approvers/chain"
        && d.params.get("reason").map(String::as_str) == Some("previous")));
    // No version may be added to a broken chain.
    let refused = approvers::write_next(&Next {
        root: project.path(),
        people: Vec::new(),
        author: &author(),
        at: at(),
        key: &key,
        work: &k.work(),
        tools: &k.tools,
        cancel: &Cancel::new(),
    })
    .expect_err("refused");
    assert_eq!(refused.rule(), Some("approvers/chain"));
}

// spec: FS-REL-21
#[test]
fn fs_rel_21_untrusted_chain_refuses_acts() {
    let k = Keys::new();
    let project = tempfile::tempdir().expect("temp");
    let (key, line) = k.make("listed");
    chain_with(&k, project.path(), &key, &line);
    let chain = Chain::read(project.path()).expect("clean").expect("exists");
    let e = chain.check_trusted(&[]).expect_err("untrusted");
    assert_eq!(e.rule.as_str(), "approvers/untrusted");
    let root =
        Hash::of_bytes(&std::fs::read(project.path().join(approvers::path(1))).expect("reads"));
    assert_eq!(chain.root, root);
    assert!(chain.check_trusted(&[root.to_string()]).is_ok());
}
