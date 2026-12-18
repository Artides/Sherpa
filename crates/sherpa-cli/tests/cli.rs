//! The binary's front (14-protocol.md FS-PROTO-13, -31, -32): the root found upwards, no project,
//! the version, and `serve` refusing a host or a port. No model is configured or called.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn sherpa(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sherpa"))
        .args(args)
        .current_dir(cwd)
        .env_remove("SHERPA_RECORDING")
        .env_remove("SHERPA_NOW")
        .output()
        .unwrap()
}

fn lend() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    sherpa_testkit::lend::write(dir.path()).unwrap();
    dir
}

// spec: FS-PROTO-31
#[test]
fn fs_proto_31_root_is_found_upwards() {
    let p = lend();
    let deep = p.path().join("generated/ios");
    std::fs::create_dir_all(&deep).unwrap();
    let o = sherpa(&deep, &["workspace", "state", "--json"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    let root = std::fs::canonicalize(p.path()).unwrap();
    assert_eq!(
        std::fs::canonicalize(v["root"].as_str().unwrap()).unwrap(),
        root
    );
    assert_eq!(v["ir"].as_array().unwrap().len(), 8);
}

// spec: FS-PROTO-31
#[test]
fn fs_proto_31_no_project_is_usage() {
    let empty = tempfile::tempdir().unwrap();
    let o = sherpa(
        empty.path(),
        &[
            "flow",
            "status",
            "CH-01900000-0000-7000-8000-000000000001",
            "--json",
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["rule"], "project/none");
}

// spec: FS-PROTO-32
#[test]
fn fs_proto_32_version_names_the_commit() {
    let p = lend();
    let o = sherpa(p.path(), &["--version"]);
    assert_eq!(o.status.code(), Some(0));
    let text = String::from_utf8(o.stdout).unwrap();
    // The same version and commit as `rpc.hello` (the binary's server is built with them)…
    assert_eq!(
        text.trim(),
        format!("sherpa {} ({})", sherpa_cli::VERSION, sherpa_cli::COMMIT)
    );
    // …and as a live server of the same binary answers.
    let answers = serve_stdio(
        p.path(),
        &[
            serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "rpc.hello",
            "params": {"protocol": "1.0.0", "client": {"name": "test", "version": "1"}}}),
        ],
    );
    let hello = answers
        .iter()
        .find(|a| a["id"] == 1)
        .unwrap_or_else(|| panic!("{answers:?}"));
    assert_eq!(
        text.trim(),
        format!(
            "sherpa {} ({})",
            hello["result"]["engine"].as_str().unwrap(),
            hello["result"]["commit"].as_str().unwrap()
        )
    );
    assert_eq!(sherpa_cli::VERSION, env!("CARGO_PKG_VERSION"));
    let o = sherpa(p.path(), &["flow", "--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(
        String::from_utf8(o.stdout)
            .unwrap()
            .contains("  flow green-light ")
    );
    let o = sherpa(p.path(), &["no-such-command"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        String::from_utf8(o.stderr)
            .unwrap()
            .contains("usage: sherpa")
    );
}

// spec: FS-PROTO-13
#[test]
fn fs_proto_13_port_option_is_usage() {
    let p = lend();
    for args in [
        &["serve", "--port", "8080"][..],
        &["serve", "--host", "127.0.0.1"],
        &["serve", "--listen", "0.0.0.0:80"],
    ] {
        let o = sherpa(p.path(), args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
    }
    assert!(!p.path().join(".sherpa/run/server.sock").exists());
}

/// `sherpa serve --stdio` in its own process, given `lines`; its answers, one per line.
fn serve_stdio(cwd: &Path, lines: &[Value]) -> Vec<Value> {
    use std::io::Write as _;
    let mut child = Command::new(env!("CARGO_BIN_EXE_sherpa"))
        .args(["serve", "--stdio"])
        .current_dir(cwd)
        .env_remove("SHERPA_RECORDING")
        .env_remove("SHERPA_NOW")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut input = child.stdin.take().unwrap();
        for l in lines {
            writeln!(input, "{l}").unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

// spec: FS-UML-21
#[test]
fn fs_uml_21_same_bytes_in_two_processes() {
    let p = lend();
    let o = sherpa(p.path(), &["ir", "diagrams", "--json"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let listed: Value = serde_json::from_slice(&o.stdout).unwrap();
    let ids: Vec<String> = listed["diagrams"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .map(|d| d["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.len() > 5, "{listed}");
    for id in &ids {
        let first = sherpa(p.path(), &["ir", "diagram", id, "--json"]);
        let second = sherpa(p.path(), &["ir", "diagram", id, "--json"]);
        assert_eq!(first.status.code(), Some(0), "{id}");
        assert_eq!(second.status.code(), Some(0), "{id}");
        assert!(!first.stdout.is_empty(), "{id}");
        assert!(first.stdout == second.stdout, "{id}: two processes differ");
    }
}
