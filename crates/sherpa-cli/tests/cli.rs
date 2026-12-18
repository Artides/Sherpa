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
    // The same version and commit as `rpc.hello` (the binary's server is built with them).
    assert_eq!(
        text.trim(),
        format!("sherpa {} ({})", sherpa_cli::VERSION, sherpa_cli::COMMIT)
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
