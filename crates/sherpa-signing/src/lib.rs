//! Signatures of people, with their SSH keys and nothing else (`signing.ts`): `ssh-keygen -Y sign` on their machine,
//! `ssh-keygen -Y verify` against the keys the project lists. The engine never holds a private key; it names the file, or the
//! agent holds it. A signature proves the key, not the hand.

use base64::Engine as _;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub const NAMESPACES: &[(&str, &str)] = &[
    ("approval", "sherpa-approval"),
    ("approvers", "sherpa-approvers"),
    ("ratification", "sherpa-ratification"),
    ("baseline", "sherpa-baseline"),
    ("answer", "sherpa-answer"),
    ("release", "sherpa-release"),
];

/// A refusal a client can act on, named by a rule (exit 5).
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub rule: String,
    pub message: String,
}

/// What is signed: the JSON of the value with its keys in order, so two programs sign the same bytes.
pub fn canonical(value: &Value) -> String {
    sherpa_js::canonical_json(value)
}

/// `SHA256:<base64>` of a public key line, as `ssh-keygen -l` prints it.
pub fn fingerprint_of(public_key: &str) -> Result<String, String> {
    let blob = public_key.split_whitespace().nth(1);
    let bytes = blob.and_then(|b| {
        base64::engine::general_purpose::STANDARD
            .decode(b.trim_end_matches('='))
            .ok()
            .or_else(|| {
                base64::engine::general_purpose::STANDARD_NO_PAD
                    .decode(b.trim_end_matches('='))
                    .ok()
            })
    });
    match bytes {
        Some(bytes) => Ok(format!(
            "SHA256:{}",
            base64::engine::general_purpose::STANDARD_NO_PAD.encode(Sha256::digest(&bytes))
        )),
        None => Err(format!(
            "not an SSH public key: {}",
            public_key.chars().take(40).collect::<String>()
        )),
    }
}

fn run_with_input(
    program: &str,
    args: &[&str],
    input: &str,
) -> std::io::Result<std::process::Output> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child.stdin.take().unwrap().write_all(input.as_bytes())?;
    child.wait_with_output()
}

/// Signs on the person's machine. `key` is the private key file, or the public key of a key the SSH agent holds.
pub fn sign(data: &str, namespace: &str, key: &str) -> Result<String, String> {
    if !Path::new(key).exists() {
        return Err(format!("there is no key file {key}"));
    }
    let run = run_with_input(
        "ssh-keygen",
        &["-Y", "sign", "-f", key, "-n", namespace],
        data,
    )
    .map_err(|e| format!("ssh-keygen could not start: {e}"))?;
    let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
    if !run.status.success() || !stdout.contains("BEGIN SSH SIGNATURE") {
        let stderr = String::from_utf8_lossy(&run.stderr).into_owned();
        let said = if stderr.is_empty() {
            stdout.trim().to_string()
        } else {
            stderr.trim().to_string()
        };
        return Err(format!(
            "ssh-keygen did not sign: {}",
            said.chars().take(300).collect::<String>()
        ));
    }
    Ok(stdout.trim().to_string())
}

static VERIFIED: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

/// Whether the signature is of these bytes, in this namespace, by this public key. The same question is answered once (S0-09).
pub fn verify(data: &str, signature: &str, namespace: &str, public_key: &str) -> bool {
    let key = sherpa_js::sha256(
        serde_json::to_string(&[data, signature, namespace, public_key])
            .unwrap()
            .as_bytes(),
    );
    if let Some(&known) = VERIFIED
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .get(&key)
    {
        return known;
    }
    let answer = verify_once(data, signature, namespace, public_key);
    let mut cache = VERIFIED.lock().unwrap();
    let cache = cache.get_or_insert_with(HashMap::new);
    if cache.len() >= 10_000 {
        cache.clear();
    }
    cache.insert(key, answer);
    answer
}

fn verify_once(data: &str, signature: &str, namespace: &str, public_key: &str) -> bool {
    let Ok(dir) = tempfile::Builder::new().prefix("sherpa-verify-").tempdir() else {
        return false;
    };
    let mut parts = public_key.split_whitespace();
    let (kind, blob) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let allowed = dir.path().join("allowed");
    let sig = dir.path().join("sig");
    if std::fs::write(
        &allowed,
        format!("signer namespaces=\"{namespace}\" {kind} {blob}\n"),
    )
    .is_err()
        || std::fs::write(&sig, format!("{}\n", signature.trim())).is_err()
    {
        return false;
    }
    let (a, s) = (allowed.display().to_string(), sig.display().to_string());
    run_with_input(
        "ssh-keygen",
        &[
            "-Y", "verify", "-f", &a, "-I", "signer", "-n", namespace, "-s", &s,
        ],
        data,
    )
    .is_ok_and(|o| o.status.success())
}

fn settings_path() -> String {
    format!("{}/settings.yaml", sherpa_settings::settings_dir())
}

fn read_yaml_map(path: &str) -> Map<String, Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| sherpa_yaml::document::SourceDocument::parse(&t).ok())
        .map(|d| d.value)
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// The person's settings, outside every repository: `key`, `trustedRoots` (with `SHERPA_TRUSTED_ROOTS` added), `notify`.
pub fn load_settings() -> Map<String, Value> {
    let mut data = read_yaml_map(&settings_path());
    let mut roots: Vec<Value> = data
        .get("trustedRoots")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let extra = std::env::var("SHERPA_TRUSTED_ROOTS").unwrap_or_default();
    roots.extend(
        extra
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(|s| Value::String(s.into())),
    );
    data.insert("trustedRoots".into(), Value::Array(roots));
    data
}

/// Writes the person's settings over those on file; gives the file.
pub fn save_settings(settings: &Map<String, Value>) -> std::io::Result<String> {
    let path = settings_path();
    let mut merged = read_yaml_map(&path);
    for (k, v) in settings {
        merged.insert(k.clone(), v.clone());
    }
    let text = format!(
        "# sherpa: this person's settings. Never in a repository.\n{}",
        sherpa_yaml::write::stringify(&Value::Object(merged))
    );
    sherpa_store::store::write_text(Path::new(&path), text.as_bytes())?;
    Ok(path)
}

/// Whether a project signs its acts (P-D, OD-10, 0179): `signing: ssh` in `.sherpa/config.yaml`, else none.
pub fn signs(root: &str) -> bool {
    read_yaml_map(&format!("{root}/.sherpa/config.yaml"))
        .get("signing")
        .and_then(Value::as_str)
        == Some("ssh")
}

/// The key that signs: the one given, else the one in the person's settings; never one the person did not name (OD-10).
pub fn signing_key(given: Option<&str>) -> Result<String, Refused> {
    let path = settings_path();
    let key = given.map(String::from).or_else(|| {
        load_settings()
            .get("key")
            .and_then(Value::as_str)
            .map(String::from)
    });
    let refuse = |m: String| Refused {
        rule: "signing/no-key".into(),
        message: m,
    };
    match key {
        None => Err(refuse(format!(
            "this is signed with an SSH key, and none was named: pass --key <file>, or set key in {path}"
        ))),
        Some(k) if !Path::new(&k).exists() => Err(refuse(format!(
            "no key to sign with: {k} does not exist; pass --key <file>, or set key in {path}"
        ))),
        Some(k) => Ok(k),
    }
}

/// The key an act of a person is signed with: none when the project does not sign (S1-17).
pub fn act_key(root: &str, given: Option<&str>) -> Result<Option<String>, Refused> {
    if !signs(root) {
        return Ok(None);
    }
    signing_key(given).map(Some).map_err(|e| Refused {
        rule: e.rule,
        message: format!(
            "{} (this project signs its acts: signing: ssh in .sherpa/config.yaml)",
            e.message
        ),
    })
}

/// Where the key of an act came from: the one the person passed, or the one of their settings.
pub fn key_source(key: &str) -> &'static str {
    if load_settings().get("key").and_then(Value::as_str) == Some(key) {
        "settings"
    } else {
        "given"
    }
}

/// Who gives an act when the project does not sign: the git author of this machine (`git var GIT_AUTHOR_IDENT`). Refused when
/// git has none: nobody is guessed.
pub fn git_author(root: &str) -> Result<(String, String), Refused> {
    let mut git = Command::new("git");
    git.args(["var", "GIT_AUTHOR_IDENT"]);
    if Path::new(root).exists() {
        git.current_dir(root);
    }
    let out = git.output().ok();
    let text = out
        .as_ref()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let re = regex::Regex::new(r"^(.*) <([^>]*)> \d+ [+-]\d{4}$").unwrap();
    match (out.as_ref().is_some_and(|o| o.status.success()), re.captures(&text)) {
        (true, Some(c)) => Ok((c[1].to_string(), c[2].to_string())),
        _ => Err(Refused { rule: "act/no-author".into(), message: "an act records who gave it, and git does not say who you are: set git config user.name and user.email".into() }),
    }
}
