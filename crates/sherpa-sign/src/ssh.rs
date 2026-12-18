//! SSH signatures (FS-REL-17, FS-REL-19): made by `ssh-keygen -Y sign` on the engine's machine,
//! verified in process (decision 0207).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sherpa_base::{Cancel, Diagnostic};
use sherpa_tools::{ToolCall, ToolRunner};
use ssh_key::{HashAlg, PublicKey, SshSig};

use crate::act::Act;
use crate::{FAILED, INVALID, NO_KEY, SECRET_VALUE, SignError};

/// Where the signing key came from (FS-REL-17).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum KeySource {
    /// The act's `key` parameter.
    Given,
    /// `signing.key` in the person's settings.
    Settings,
}

/// A key to sign with: a path to a private key, or to the public half of a key the SSH agent
/// holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Key {
    /// The path.
    pub path: PathBuf,
    /// Where it came from.
    pub source: KeySource,
}

/// A signature of an act (FS-REL-17).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Signature {
    /// The namespace it was made under.
    pub namespace: String,
    /// The signer's public key fingerprint (`SHA256:…`).
    pub fingerprint: String,
    /// Where the key came from.
    pub key_source: KeySource,
    /// The armoured SSH signature.
    pub armor: String,
}

/// Whether `text` is key material rather than a path: a private key's armour or a public key line.
fn is_key_material(text: &str) -> bool {
    let t = text.trim_start();
    t.contains("-----BEGIN")
        || t.starts_with("ssh-")
        || t.starts_with("ecdsa-")
        || t.starts_with("sk-")
        || t.contains('\n')
}

/// The key an act is signed with (FS-REL-17): the act's `key` parameter, else `signing.key` from
/// the person's settings; never a key found by default.
///
/// # Errors
///
/// `secret/value` (exit 2) when the parameter holds key material; `signing/no-key` (exit 5,
/// naming `signing.key`) when neither names a key.
pub fn choose_key(given: Option<&str>, settings: Option<&Path>) -> Result<Key, SignError> {
    if let Some(g) = given {
        if is_key_material(g) {
            return Err(SignError::refused(
                Diagnostic::error(SECRET_VALUE).with("parameter", "key"),
            ));
        }
        return Ok(Key {
            path: PathBuf::from(g),
            source: KeySource::Given,
        });
    }
    settings.map_or_else(
        || {
            Err(SignError::refused(
                Diagnostic::error(NO_KEY).with("setting", "signing.key"),
            ))
        },
        |p| {
            Ok(Key {
                path: p.to_owned(),
                source: KeySource::Settings,
            })
        },
    )
}

fn failed(reason: impl Into<String>) -> SignError {
    SignError::refused(Diagnostic::error(FAILED).with("reason", reason))
}

/// Signs `act` with `key` under its namespace (FS-REL-17, FS-REL-18), running `ssh-keygen -Y sign`
/// on the canonical JSON of its fields, written in `work` (a machine folder). Sets the act's
/// signature.
///
/// # Errors
///
/// [`SignError`] when the data cannot be written or `ssh-keygen` fails.
pub fn sign(
    act: &mut Act,
    key: &Key,
    work: &Path,
    tools: &dyn ToolRunner,
    cancel: &Cancel,
) -> Result<(), SignError> {
    let namespace = act.kind.namespace();
    let data = act.signed_bytes()?;
    std::fs::create_dir_all(work)?;
    let file = work.join(format!(
        "act-{}.json",
        sherpa_base::Hash::of_bytes(&data).short(16)
    ));
    std::fs::write(&file, &data)?;
    let sig_path = PathBuf::from(format!("{}.sig", file.display()));
    let _ = std::fs::remove_file(&sig_path);
    let call = ToolCall::new(
        "ssh-keygen",
        [
            "-Y".to_owned(),
            "sign".to_owned(),
            "-n".to_owned(),
            namespace.as_str().to_owned(),
            "-f".to_owned(),
            key.path.display().to_string(),
            file.display().to_string(),
        ],
        Duration::from_secs(60),
    );
    let outcome = tools.run(&call, cancel)?;
    let armor = std::fs::read_to_string(&sig_path);
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&sig_path);
    if !outcome.exit.success() {
        return Err(failed(outcome.stderr.trim().to_owned()));
    }
    let armor = armor.map_err(|_| failed("ssh-keygen wrote no signature"))?;
    let sig = SshSig::from_pem(armor.as_bytes()).map_err(|e| failed(e.to_string()))?;
    let fingerprint = sig.public_key().fingerprint(HashAlg::Sha256).to_string();
    act.signature = Some(Signature {
        namespace: namespace.as_str().to_owned(),
        fingerprint,
        key_source: key.source,
        armor,
    });
    Ok(())
}

fn invalid(reason: &str) -> Box<Diagnostic> {
    Box::new(Diagnostic::error(INVALID).with("reason", reason))
}

/// Verifies `act`'s signature in process (FS-REL-19): made under the act's namespace, over the
/// canonical JSON of its fields, by one of `allowed`. Returns the signer's fingerprint.
///
/// # Errors
///
/// `signing/invalid` with a reason (`missing`, `armor`, `namespace`, `unknown-key` with the
/// fingerprint, `signature`): the act counts as never given.
pub fn verify(act: &Act, allowed: &[PublicKey]) -> Result<String, Box<Diagnostic>> {
    let Some(signature) = &act.signature else {
        return Err(invalid("missing"));
    };
    let sig = SshSig::from_pem(signature.armor.as_bytes()).map_err(|_| invalid("armor"))?;
    let namespace = act.kind.namespace().as_str();
    if sig.namespace() != namespace || signature.namespace != namespace {
        return Err(invalid("namespace"));
    }
    let fingerprint = sig.public_key().fingerprint(HashAlg::Sha256).to_string();
    let Some(signer) = allowed.iter().find(|k| k.key_data() == sig.public_key()) else {
        return Err(Box::new(
            Diagnostic::error(INVALID)
                .with("reason", "unknown-key")
                .with("fingerprint", fingerprint),
        ));
    };
    let data = act.signed_bytes().map_err(|_| invalid("data"))?;
    signer
        .verify(namespace, &data, &sig)
        .map_err(|_| invalid("signature"))?;
    Ok(fingerprint)
}

/// Makes a throwaway ed25519 key pair at `path` with `ssh-keygen` (no passphrase), for
/// `approvers.simulate` and tests; returns its public key line.
///
/// # Errors
///
/// [`SignError`] when `ssh-keygen` fails or the public half does not read.
pub fn keygen(
    path: &Path,
    comment: &str,
    tools: &dyn ToolRunner,
    cancel: &Cancel,
) -> Result<String, SignError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let call = ToolCall::new(
        "ssh-keygen",
        [
            "-q".to_owned(),
            "-t".to_owned(),
            "ed25519".to_owned(),
            "-N".to_owned(),
            String::new(),
            "-C".to_owned(),
            comment.to_owned(),
            "-f".to_owned(),
            path.display().to_string(),
        ],
        Duration::from_secs(60),
    );
    let outcome = tools.run(&call, cancel)?;
    if !outcome.exit.success() {
        return Err(failed(outcome.stderr.trim().to_owned()));
    }
    let line = std::fs::read_to_string(format!("{}.pub", path.display()))?;
    PublicKey::from_openssh(line.trim()).map_err(|e| failed(e.to_string()))?;
    Ok(line.trim().to_owned())
}

/// The public key of an OpenSSH public key line.
///
/// # Errors
///
/// `signing/invalid` when the line is not a public key.
pub fn public_key(line: &str) -> Result<PublicKey, Box<Diagnostic>> {
    PublicKey::from_openssh(line.trim()).map_err(|_| invalid("key"))
}

/// The SHA-256 fingerprint of a public key line, or the line when it does not parse.
#[must_use]
pub fn fingerprint(line: &str) -> String {
    public_key(line).map_or_else(
        |_| line.to_owned(),
        |k| k.fingerprint(HashAlg::Sha256).to_string(),
    )
}
