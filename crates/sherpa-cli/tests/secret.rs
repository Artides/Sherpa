//! `target.secret --prompt` (13-targets-release.md FS-REL-12): on the command line the value is
//! read from the terminal without echo and stored in the credential store, and only its
//! `keychain:` reference is recorded; without a terminal, or over JSON-RPC, it is refused before
//! anything runs. The terminal and the store are stand-ins here; the keychain is never touched.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sherpa_base::Cancel;
use sherpa_cli::host::ProcessHost;
use sherpa_protocol::cli::Globals;
use sherpa_protocol::dispatch::{self, Host, Prompt, SecretStore, Terminal};
use sherpa_protocol::params;

const VALUE: &str = "correct horse \"battery\" staple";

const CONFIG: &str = "sherpa: \"1.0\"
targets: [android]
providers:
  sub: {kind: claude-code}
models:
  m-big: {inputPerMTok: 4, outputPerMTok: 20}
  m-mid: {inputPerMTok: 2, outputPerMTok: 10}
  m-small: {inputPerMTok: 1, outputPerMTok: 5}
tiers:
  top: {provider: sub, model: m-big, effort: high}
  balanced: {provider: sub, model: m-mid, effort: medium}
  low: {provider: sub, model: m-small, effort: low}
";

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &target);
        } else {
            std::fs::copy(e.path(), target).unwrap();
        }
    }
}

/// Lend with the engine's Android pack installed and a settings folder beside it.
fn project() -> (tempfile::TempDir, PathBuf, BTreeMap<String, String>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lend");
    std::fs::create_dir_all(&root).unwrap();
    sherpa_testkit::lend::write(&root).unwrap();
    std::fs::write(root.join(".sherpa/config.yaml"), CONFIG).unwrap();
    copy(
        &sherpa_testkit::pack::engine_folder("android"),
        &root.join(".sherpa/packs/android"),
    );
    let home = dir.path().join("settings");
    std::fs::create_dir_all(&home).unwrap();
    let env = BTreeMap::from([("SHERPA_HOME".to_owned(), home.display().to_string())]);
    (dir, root, env)
}

struct Term {
    terminal: bool,
    read: Mutex<Vec<String>>,
}

impl Terminal for Term {
    fn is_terminal(&self) -> bool {
        self.terminal
    }
    fn read_hidden(&self, prompt: &str) -> std::io::Result<String> {
        self.read.lock().unwrap().push(prompt.to_owned());
        Ok(VALUE.to_owned())
    }
}

#[derive(Default)]
struct Store {
    items: Mutex<Vec<(String, String, String)>>,
}

impl SecretStore for Store {
    fn store(&self, service: &str, account: &str, value: &str) -> Result<(), String> {
        self.items
            .lock()
            .unwrap()
            .push((service.to_owned(), account.to_owned(), value.to_owned()));
        Ok(())
    }
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                out.insert(e.path(), std::fs::read(e.path()).unwrap());
            }
        }
    }
    out
}

fn run(root: &Path, env: &BTreeMap<String, String>, prompt: Prompt<'_>) -> (u8, Value) {
    let env = env.clone();
    let make = move |r: &Path, g: &Globals| {
        ProcessHost::with_vars(r, g, env.clone()).map(|h| Arc::new(h) as Arc<dyn Host>)
    };
    let mut out = Vec::new();
    let mut err = Vec::new();
    let args: Vec<String> = [
        "target",
        "secret",
        "android",
        "storePassword",
        "--prompt",
        "--json",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    let exit = sherpa_cli::run_with(
        &args,
        root,
        &make,
        prompt,
        &Cancel::new(),
        &mut out,
        &mut err,
    );
    (exit, serde_json::from_slice(&out).unwrap())
}

// spec: FS-REL-12
#[test]
fn fs_rel_12_prompt_stores_the_value_and_records_its_reference() {
    let (dir, root, env) = project();
    let term = Term {
        terminal: true,
        read: Mutex::new(Vec::new()),
    };
    let store = Store::default();
    let (exit, v) = run(
        &root,
        &env,
        Prompt {
            terminal: &term,
            store: &store,
        },
    );
    assert_eq!(exit, 0, "{v}");
    let (service, account) = dispatch::prompted_item(&root, "android", "storePassword");
    let reference = format!("keychain:{service}/{account}");
    assert_eq!(v["ref"], json!(reference));
    assert!(service.starts_with("sherpa."), "{service}");
    assert_eq!(account, "android.storePassword");
    // The value went from the terminal to the store, once, and nowhere else.
    assert_eq!(term.read.lock().unwrap().len(), 1);
    assert_eq!(
        *store.items.lock().unwrap(),
        [(service, account, VALUE.to_owned())]
    );
    assert!(!v.to_string().contains(VALUE));
    let settings = std::fs::read_to_string(dir.path().join("settings/settings.yaml")).unwrap();
    assert!(settings.contains(&reference), "{settings}");
    for (path, bytes) in files(dir.path()) {
        assert!(
            !String::from_utf8_lossy(&bytes).contains(VALUE),
            "{} holds the value",
            path.display()
        );
    }
}

// spec: FS-REL-12
#[test]
fn fs_rel_12_prompt_needs_a_terminal() {
    // The binary, with its standard input from a pipe.
    let (dir, root, env) = project();
    let o = Command::new(env!("CARGO_BIN_EXE_sherpa"))
        .args([
            "target",
            "secret",
            "android",
            "storePassword",
            "--prompt",
            "--json",
        ])
        .current_dir(&root)
        .envs(&env)
        .env_remove("SHERPA_RECORDING")
        .stdin(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{o:?}");
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["rule"], "secret/no-terminal");
    assert!(!dir.path().join("settings/settings.yaml").exists());

    // A stand-in that is no terminal: nothing is read or stored.
    let before = files(dir.path());
    let term = Term {
        terminal: false,
        read: Mutex::new(Vec::new()),
    };
    let store = Store::default();
    let (exit, v) = run(
        &root,
        &env,
        Prompt {
            terminal: &term,
            store: &store,
        },
    );
    assert_eq!((exit, v["rule"].clone()), (2, json!("secret/no-terminal")));
    assert!(term.read.lock().unwrap().is_empty());
    assert!(store.items.lock().unwrap().is_empty());
    assert_eq!(files(dir.path()), before);
}

// spec: FS-REL-12
#[test]
fn fs_rel_12_rpc_cannot_prompt() {
    let (dir, root, env) = project();
    let host = ProcessHost::with_vars(&root, &Globals::default(), env).unwrap();
    let method = sherpa_protocol::table::method("target.secret").unwrap();
    let before = files(dir.path());
    for given in [
        json!({"target": "android", "field": "storePassword", "prompt": true}),
        json!({"target": "android", "field": "storePassword"}),
        json!({"target": "android", "field": "storePassword", "prompt": true, "ref": "env:X"}),
    ] {
        let checked = params::check(method, Some(&given)).unwrap();
        // The server's call lends no terminal.
        let o = dispatch::call(&host, method, &checked, &Cancel::new());
        assert_eq!(o.exit, 2, "{given}: {:?}", o.rule);
    }
    let checked = params::check(
        method,
        Some(&json!({"target": "android", "field": "storePassword", "prompt": true})),
    )
    .unwrap();
    let o = dispatch::call(&host, method, &checked, &Cancel::new());
    assert_eq!(o.rule.as_deref(), Some("secret/no-terminal"));
    assert_eq!(files(dir.path()), before);
}
