//! The method table and what is derived from it (14-protocol.md FS-PROTO-01 to FS-PROTO-04,
//! FS-PROTO-10, -12, -19, -30, -32, -41; 15-diagrams.md FS-UML-23). No engine call is made.

#![expect(clippy::unwrap_used, reason = "tests fail by panicking")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::json;
use sherpa_protocol::cli::{self, Parsed};
use sherpa_protocol::outcome::Outcome;
use sherpa_protocol::table::{self, METHODS, Ty};
use sherpa_protocol::{catalogue, params, reference};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_owned()).collect()
}

/// FS-PROTO-02's table as the spec writes it: method → flags.
fn spec_table() -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(repo().join("docs/rewrite/spec/14-protocol.md")).unwrap();
    let start = text.find("#### FS-PROTO-02").unwrap();
    let end = text[start..].find("#### FS-PROTO-03").unwrap() + start;
    let mut out = BTreeMap::new();
    for line in text[start..end].lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() < 5 || !cells[2].contains('`') {
            continue;
        }
        let groups: Vec<&str> = cells[2].split(" · ").collect();
        let kinds: Vec<&str> = cells[3].split(" · ").collect();
        for (i, g) in groups.iter().enumerate() {
            let kind = kinds.get(i).or(kinds.first()).unwrap();
            for name in g.split('`').skip(1).step_by(2) {
                out.insert(name.to_owned(), (*kind).to_owned());
            }
        }
    }
    out
}

// spec: FS-PROTO-02
#[test]
fn fs_proto_02_table_lists_exactly_these_methods() {
    let spec = spec_table();
    let ours: BTreeMap<String, String> = METHODS
        .iter()
        .map(|m| (m.name.to_owned(), m.flags()))
        .collect();
    assert_eq!(ours, spec);
    let unique: std::collections::BTreeSet<&str> = METHODS.iter().map(|m| m.name).collect();
    assert_eq!(unique.len(), METHODS.len(), "a method is declared twice");
}

// spec: FS-PROTO-01, FS-PROTO-21
#[test]
fn fs_proto_01_every_front_comes_from_the_table() {
    let described = table::described();
    let names: Vec<&str> = described
        .methods
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    let table_names: Vec<&str> = METHODS.iter().map(|m| m.name).collect();
    assert_eq!(names, table_names);
    // The command line: every method but the four rpc.* has exactly one command naming it.
    let help = cli::every_help();
    for m in METHODS {
        let command = format!("sherpa {}", m.command().join(" "));
        if m.is_rpc() {
            assert!(
                described
                    .methods
                    .iter()
                    .any(|d| d["name"] == m.name && d["command"].is_null())
            );
            continue;
        }
        assert!(help.contains(&format!("usage: {command}")), "{command}");
        let mut args = m.command();
        args.push("--help".to_owned());
        let parsed = cli::parse(&args);
        assert!(
            matches!(parsed, Parsed::Help(ref t) if t.contains(m.name)),
            "{}",
            m.name
        );
    }
    // The reference: one section per method, with the same parameters.
    let generated = reference::generate();
    for m in METHODS {
        assert!(
            generated.contains(&format!("### `{}`", m.name)),
            "{}",
            m.name
        );
        for p in m.params() {
            assert!(described.methods.iter().any(|d| {
                d["name"] == m.name
                    && d["params"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|q| q["name"] == p.name)
            }));
        }
    }
}

// spec: FS-PROTO-03
#[test]
fn fs_proto_03_unknown_parameter_is_usage() {
    let m = table::method("flow.status").unwrap();
    let id = "CH-01900000-0000-7000-8000-000000000001";
    let o = params::check(m, Some(&json!({"id": id, "verbose": true}))).unwrap_err();
    assert_eq!(o.exit, 2);
    assert_eq!(o.rule.as_deref(), Some("rpc/params"));
    assert_eq!(o.params["param"], "verbose");
    let o = params::check(m, Some(&json!([id]))).unwrap_err();
    assert_eq!(o.rule.as_deref(), Some("rpc/params"));
    let o = params::check(m, Some(&json!({"id": "CH-nope"}))).unwrap_err();
    assert_eq!((o.exit, o.rule.as_deref()), (2, Some("id/malformed")));
    let o = params::check(m, Some(&json!({}))).unwrap_err();
    assert_eq!(o.params["param"], "id");
}

// spec: FS-PROTO-03
#[test]
fn fs_proto_03_path_outside_root_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    for bad in ["../outside.txt", "/etc/passwd", "a/../../x"] {
        let o = params::inside(dir.path(), bad).unwrap_err();
        assert_eq!(
            (o.exit, o.rule.as_deref()),
            (2, Some("path/outside-root")),
            "{bad}"
        );
    }
    std::os::unix::fs::symlink("/tmp", dir.path().join("link")).unwrap();
    let o = params::inside(dir.path(), "link/x").unwrap_err();
    assert_eq!(o.rule.as_deref(), Some("path/outside-root"));
    assert!(params::inside(dir.path(), "a/./b/../c.txt").is_ok());
}

// spec: FS-PROTO-04
#[test]
fn fs_proto_04_key_material_is_refused() {
    let m = table::method("flow.answer").unwrap();
    let armour = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\n-----END OPENSSH PRIVATE KEY-----\n";
    let given =
        json!({"id": "CH-01900000-0000-7000-8000-000000000001", "text": "yes", "key": armour});
    let o = params::check(m, Some(&given)).unwrap_err();
    assert_eq!((o.exit, o.rule.as_deref()), (2, Some("rpc/key-material")));
    assert!(
        !serde_json::to_string(&o.data())
            .unwrap()
            .contains("b3BlbnNzaC1rZXktdjEAAAAA")
    );
    let line = json!({"id": "CH-01900000-0000-7000-8000-000000000001", "text": "ssh-ed25519 AAAAC3Nza me"});
    assert!(params::check(m, Some(&line)).is_err());
    let path = json!({"id": "CH-01900000-0000-7000-8000-000000000001", "text": "yes", "key": "~/.ssh/id_ed25519"});
    assert!(params::check(m, Some(&path)).is_ok());
}

// spec: FS-PROTO-04
#[test]
fn fs_proto_04_no_parameter_carries_content() {
    // A parameter's name says what it carries; none names IR or brief content, a secret's value
    // or key material. `key` is a path (Ty::KeyPath); `ref` names where a secret is kept.
    const FORBIDDEN: &[&str] = &[
        "content",
        "element",
        "entry",
        "value",
        "secret",
        "yaml",
        "material",
        "privateKey",
    ];
    for m in METHODS {
        for p in m.params() {
            if p.name == "element" {
                // An element's ID (a rename's subject, a reference lookup), never its content.
                assert_eq!(p.ty, Ty::Text, "{}", m.name);
                continue;
            }
            assert!(!FORBIDDEN.contains(&p.name), "{}.{}", m.name, p.name);
            if p.name == "key" {
                assert_eq!(p.ty, Ty::KeyPath, "{}", m.name);
            }
        }
    }
}

// spec: FS-PROTO-10
#[test]
fn fs_proto_10_error_code_follows_the_exit() {
    let id = json!(7);
    assert!(Outcome::ok(json!({})).answer(&id).get("result").is_some());
    for (exit, rule, code) in [
        (1, "drift/found", -32001),
        (2, "rpc/params", -32602),
        (3, "flow/waiting", -32003),
        (4, "write/locked", -32004),
        (5, "packet/stale", -32005),
        (2, "rpc/parse", -32700),
        (2, "rpc/request", -32600),
        (2, "rpc/method", -32601),
        (2, "id/malformed", -32002),
    ] {
        let a = Outcome::failed(exit, rule).answer(&id);
        assert_eq!(a["error"]["code"], code, "{rule}");
        assert_eq!(a["error"]["data"]["exit"], exit);
        assert_eq!(a["error"]["data"]["rule"], rule);
    }
    // A wait keeps what the call produced.
    let wait = Outcome::failed(3, "flow/waiting").producing(json!({"phase": "interview"}));
    assert_eq!(
        wait.answer(&id)["error"]["data"]["result"]["phase"],
        "interview"
    );
    assert_eq!(wait.json(), wait.data());
}

// spec: FS-PROTO-12
#[test]
fn fs_proto_12_every_rule_declares_its_exit() {
    let want: BTreeMap<&str, u8> = [
        ("rpc/parse", 2),
        ("rpc/request", 2),
        ("rpc/method", 2),
        ("rpc/params", 2),
        ("rpc/no-hello", 2),
        ("rpc/version", 2),
        ("rpc/key-material", 2),
        ("path/outside-root", 2),
        ("file/forbidden", 2),
        ("file/too-large", 2),
        ("call/cancelled", 4),
        ("server/running", 4),
        ("base/stale", 5),
        ("rpc/secret", 5),
        ("server/folder", 5),
    ]
    .into_iter()
    .collect();
    let mut seen = std::collections::BTreeSet::new();
    for (rule, exit, text) in catalogue::RULES {
        assert!(seen.insert(rule.as_str()), "{} twice", rule.as_str());
        assert!((1..=5).contains(exit));
        assert_ne!(*text, "");
        if let Some(w) = want.get(rule.as_str()) {
            assert_eq!(exit, w, "{}", rule.as_str());
        }
    }
    for rule in want.keys() {
        assert!(seen.contains(rule), "{rule} is not in the catalogue");
    }
}

// spec: FS-PROTO-19
#[test]
fn fs_proto_19_every_method_takes_flow() {
    for m in METHODS.iter().filter(|m| !m.is_rpc() && !m.is_flow()) {
        let p = m
            .param("flow")
            .unwrap_or_else(|| panic!("{} takes no flow", m.name));
        assert_eq!(p.ty, Ty::FlowId);
        assert!(!p.required || m.name == "finding.decide", "{}", m.name);
    }
}

// spec: FS-PROTO-30
#[test]
fn fs_proto_30_every_method_has_its_command() {
    assert_eq!(
        table::method("flow.greenLight").unwrap().command(),
        ["flow", "green-light"]
    );
    assert_eq!(
        table::method("generate.coldProof").unwrap().command(),
        ["generate", "cold-proof"]
    );
    assert_eq!(
        table::method("drift.restore").unwrap().command(),
        ["drift", "restore"]
    );
    assert_eq!(table::method("gc").unwrap().command(), ["gc"]);
    for m in METHODS.iter().filter(|m| !m.is_rpc()) {
        let mut args = m.command();
        args.push("--help".to_owned());
        match cli::parse(&args) {
            Parsed::Help(text) => assert!(text.contains(m.name), "{}", m.name),
            other => panic!("{}: {other:?}", m.name),
        }
    }
}

// spec: FS-PROTO-30
#[test]
fn fs_proto_30_options_map_to_parameters() {
    let id = "CH-01900000-0000-7000-8000-000000000001";
    let hash = format!("sha256:{}", "a".repeat(64));
    let Parsed::Call { method, params, .. } = cli::parse(&words(&[
        "flow", "accept", id, "--packet", &hash, "--named", "P-1,P-2", "--named", "P-3", "--named",
        "P-4",
    ])) else {
        panic!("not a call");
    };
    assert_eq!(method.name, "flow.accept");
    assert_eq!(
        params,
        json!({"id": id, "packet": hash, "named": ["P-1", "P-2", "P-3", "P-4"]})
    );
    let Parsed::Call { params, .. } =
        cli::parse(&words(&["flow", "intent", id, "--text", "x", "--neutral"]))
    else {
        panic!("not a call");
    };
    assert_eq!(params["neutral"], true);
    let Parsed::Call { params, .. } = cli::parse(&words(&[
        "diagram",
        "layout",
        "lend.loans#navigation",
        "--positions",
        r#"{"n": {"x": 1, "y": 2}}"#,
    ])) else {
        panic!("not a call");
    };
    assert_eq!(params["positions"]["n"]["x"], 1);
}

// spec: FS-PROTO-30
#[test]
fn fs_proto_30_unknown_option_is_usage() {
    let id = "CH-01900000-0000-7000-8000-000000000001";
    for args in [
        vec!["flow", "status", id, "--verbose"],
        vec!["flow", "status"],
        vec!["flow", "answer", id, "--text", "a", "--text", "b"],
        vec!["drift", "--restore"],
        vec!["eval", "run", "--case"],
    ] {
        match cli::parse(&words(&args)) {
            Parsed::Usage { usage, .. } => assert!(usage.starts_with("usage: sherpa"), "{args:?}"),
            other => panic!("{args:?}: {other:?}"),
        }
    }
}

// spec: FS-PROTO-32
#[test]
fn fs_proto_32_usage_snapshot() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/usage.txt");
    let text = cli::every_help();
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "rerun with SHERPA_BLESS=1 and review"
    );
}

// spec: FS-PROTO-41
#[test]
fn fs_proto_41_reference_matches_the_table() {
    let path = repo().join(reference::PATH);
    let text = reference::generate();
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "{} differs from the table: run `cargo xtask protocol`",
        reference::PATH
    );
}

// spec: FS-UML-23
#[test]
fn fs_uml_23_no_method_writes_a_diagram() {
    for m in METHODS.iter().filter(|m| m.kind == table::Kind::Write) {
        for p in m.params() {
            let diagramish = ["diagram", "node", "edge", "positions"].contains(&p.name);
            assert!(
                !diagramish || m.name == "diagram.layout",
                "{}.{}",
                m.name,
                p.name
            );
        }
    }
    let layout = table::method("diagram.layout").unwrap();
    let names: Vec<&str> = layout.params().iter().map(|p| p.name).collect();
    assert_eq!(names, ["diagram", "positions", "base", "flow"]);
}
