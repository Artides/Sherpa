//! The project's own methods through the binary, on Lend's fixture (14-protocol.md FS-PROTO-35,
//! FS-PROTO-38, FS-PROTO-40; 01-records.md FS-REC-02). No model is configured or called.

#![expect(clippy::unwrap_used, clippy::panic, reason = "tests fail by panicking")]

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

const AUTHOR: &str = "Lend Developer <developer@lend.example>";

/// The configuration: Lend's targets and the model tiers a write's environment needs (no call is
/// made).
const CONFIG: &str = "targets: [ios, android]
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

fn sherpa(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sherpa"))
        .args(args)
        .current_dir(cwd)
        .env_remove("SHERPA_RECORDING")
        .env_remove("SHERPA_TOOLS")
        .env("SHERPA_NOW", "2027-03-01T09:00:00Z")
        .env("SHERPA_SEED", "11")
        .env("SHERPA_HOME", cwd.join("../home"))
        .env("GIT_AUTHOR_NAME", "Lend Developer")
        .env("GIT_AUTHOR_EMAIL", "developer@lend.example")
        .env("GIT_AUTHOR_DATE", "2027-03-01T09:00:00Z")
        .output()
        .unwrap()
}

fn json(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| {
        panic!(
            "{e}: {}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    })
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

/// Lend's IR and its brief (Q-1 open, closing at G5), in a git repository.
fn lend() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lend");
    std::fs::create_dir_all(&root).unwrap();
    sherpa_testkit::lend::write(&root).unwrap();
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../sherpa-brief/tests/fixtures/lend/.sherpa/briefs"),
        &root.join(".sherpa/briefs"),
    );
    std::fs::write(root.join(".sherpa/config.yaml"), CONFIG).unwrap();
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(git.success());
    (dir, root)
}

fn decisions(root: &Path) -> Value {
    let text = std::fs::read_to_string(root.join(".sherpa/decisions/lend.yaml")).unwrap();
    sherpa_text::read(&text, "d.yaml")
        .root
        .map_or(Value::Null, |n| n.to_json())
}

// spec: FS-PROTO-38
#[test]
fn fs_proto_38_q1_closed_before_g5() {
    let (_dir, root) = lend();
    let words = "Kept on the phone, never shown in the app.";
    let o = sherpa(
        &root,
        &[
            "brief", "answer", "lend", "Q-1", "--answer", words, "--json",
        ],
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let v = json(&o);
    assert_eq!(v["closes"], "Q-1");
    assert_eq!(v["repeated"], false);
    let log = decisions(&root);
    let entries = log["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    let d = &entries[0];
    assert_eq!(d["closes"], "Q-1");
    assert_eq!(d["decision"], words);
    assert_eq!(d["source"], "gate");
    assert_eq!(d["author"], AUTHOR);
    assert_eq!(d["at"], "2027-03-01T09:00:00Z");
    assert!(d.get("flow").is_none(), "{d}");
    assert_eq!(d["id"], v["decision"]);
    // FS-GATE-02: a closing decision is what makes the question no longer overdue at G5.
    let before = std::fs::read(root.join(".sherpa/decisions/lend.yaml")).unwrap();
    // The same words again change nothing; other words find the question closed.
    let again = sherpa(
        &root,
        &[
            "brief", "answer", "lend", "Q-1", "--answer", words, "--json",
        ],
    );
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(json(&again)["repeated"], true);
    let other = sherpa(
        &root,
        &[
            "brief",
            "answer",
            "lend",
            "Q-1",
            "--answer",
            "Shown for a year.",
            "--json",
        ],
    );
    assert_eq!(other.status.code(), Some(5));
    assert_eq!(json(&other)["rule"], "question/closed");
    assert_eq!(
        std::fs::read(root.join(".sherpa/decisions/lend.yaml")).unwrap(),
        before
    );
}

// spec: FS-PROTO-38
#[test]
fn fs_proto_38_held_brief_is_refused() {
    let (_dir, root) = lend();
    let start = sherpa(
        &root,
        &[
            "flow",
            "start",
            "--kind",
            "spec",
            "--brief",
            "lend",
            "--request",
            "Show returned loans for a year.",
            "--json",
        ],
    );
    let started = json(&start);
    let Some(flow) = started["id"].as_str().or(started["result"]["id"].as_str()) else {
        panic!("no flow started: {started}");
    };
    let o = sherpa(
        &root,
        &[
            "brief",
            "answer",
            "lend",
            "Q-1",
            "--answer",
            "Kept on the phone.",
            "--json",
        ],
    );
    assert_eq!(
        o.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let v = json(&o);
    assert_eq!(v["rule"], "brief/busy");
    assert_eq!(v["params"]["flow"], flow);
    assert!(!root.join(".sherpa/decisions/lend.yaml").exists());
}

// spec: FS-PROTO-35
#[test]
fn fs_proto_35_check_reports_every_area() {
    let (_dir, root) = lend();
    std::fs::write(root.join(".sherpa/notes.txt"), "mine\n").unwrap();
    // A record re-indented by hand: the brief's link, data unchanged.
    let link = root.join(".sherpa/briefs/lend.1.functional.yaml");
    let text = std::fs::read_to_string(&link).unwrap();
    std::fs::write(&link, text.replace("\n  ", "\n    ")).unwrap();
    let before = snapshot(&root);
    let o = sherpa(&root, &["check", "--json"]);
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let v = json(&o);
    let found: Vec<(String, String)> = v["result"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["rule"].as_str().unwrap_or_default().to_owned(),
                d["file"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert!(
        found.contains(&("record/unknown".to_owned(), ".sherpa/notes.txt".to_owned())),
        "{found:?}"
    );
    assert!(
        found.contains(&(
            "record/not-canonical".to_owned(),
            ".sherpa/briefs/lend.1.functional.yaml".to_owned()
        )),
        "{found:?}"
    );
    assert_eq!(snapshot(&root), before, "check writes nothing");
}

fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let p = e.path();
            if e.file_type().unwrap().is_dir() {
                walk(base, &p, out);
            } else {
                out.push((
                    p.strip_prefix(base).unwrap().display().to_string(),
                    std::fs::read(&p).unwrap(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

// spec: FS-PROTO-40
#[test]
fn fs_proto_40_reindented_record_is_normalized() {
    let (_dir, root) = lend();
    let link = root.join(".sherpa/briefs/lend.1.functional.yaml");
    let canonical = std::fs::read_to_string(&link).unwrap();
    std::fs::write(&link, canonical.replace("\n  ", "\n    ")).unwrap();
    let o = sherpa(&root, &["records", "normalize", "--json"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let v = json(&o);
    assert_eq!(
        v["paths"],
        serde_json::json!([".sherpa/briefs/lend.1.functional.yaml"])
    );
    assert_eq!(std::fs::read_to_string(&link).unwrap(), canonical);
    let check = json(&sherpa(&root, &["check", "--json"]));
    assert!(
        !check.to_string().contains("record/not-canonical"),
        "{check}"
    );
}

// spec: FS-PROTO-40
#[test]
fn fs_proto_40_draft_is_never_normalized() {
    let (_dir, root) = lend();
    let ir = std::fs::read_dir(root.join(".sherpa/ir"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "yaml"))
        .unwrap();
    let text = std::fs::read_to_string(&ir).unwrap();
    let edited = text.replace("\n  ", "\n    ");
    std::fs::write(&ir, &edited).unwrap();
    let o = sherpa(&root, &["records", "normalize", "--json"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    assert!(!json(&o)["paths"].to_string().contains(".sherpa/ir/"));
    assert_eq!(std::fs::read_to_string(&ir).unwrap(), edited);
}

// spec: FS-REC-02
#[test]
fn fs_rec_02_init_writes_the_machine_paths_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("new");
    std::fs::create_dir_all(&root).unwrap();
    let o = sherpa(&root, &["init", "--json"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let ignore = std::fs::read_to_string(root.join(".sherpa/.gitignore")).unwrap();
    assert_eq!(ignore, sherpa_engine::records::gitignore_text());
    for path in ["/lock", "/apply/", "/cache/calls/", "/runs/", "/run/"] {
        assert!(ignore.lines().any(|l| l == path), "{path}");
    }
    let config = std::fs::read(root.join(".sherpa/config.yaml")).unwrap();
    // FS-REC-03: a second init creates nothing and keeps the configuration's bytes.
    std::fs::write(root.join(".sherpa/config.yaml"), b"# mine\ntargets: []\n").unwrap();
    let again = sherpa(&root, &["init", "--json"]);
    assert_eq!(again.status.code(), Some(0));
    assert_eq!(json(&again)["written"], serde_json::json!([]));
    assert_ne!(
        std::fs::read(root.join(".sherpa/config.yaml")).unwrap(),
        config
    );
    assert_eq!(
        std::fs::read_to_string(root.join(".sherpa/config.yaml")).unwrap(),
        "# mine\ntargets: []\n"
    );
}

// spec: FS-UML-24
#[test]
fn fs_uml_24_preview_lists_node_ids() {
    let dir = sherpa_testkit::lend::frozen().unwrap();
    let root = dir.path();
    let o = sherpa(
        root,
        &[
            "flow",
            "preview",
            "--ir",
            "lend.loans",
            "--element",
            "LoanList",
            "--to",
            "LentList",
            "--json",
        ],
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let v = json(&o);
    let nodes = v["nodes"].as_array().unwrap();
    assert!(!nodes.is_empty(), "{v}");
    for n in nodes {
        let (before, after) = (n["before"].as_str().unwrap(), n["after"].as_str().unwrap());
        assert!(
            before.contains("LoanList") && !after.contains("LoanList"),
            "{n}"
        );
        assert_eq!(before.replace("LoanList", "LentList"), after);
    }
    // The screen's own node and at least one node nested under it (its states) move.
    let screen: Vec<&str> = nodes
        .iter()
        .map(|n| n["before"].as_str().unwrap())
        .collect();
    assert!(screen.iter().any(|b| b.ends_with("LoanList")), "{screen:?}");
    assert!(
        screen.iter().any(|b| !b.ends_with("LoanList")),
        "{screen:?}"
    );
}

// spec: FS-REL-15, FS-REL-19, FS-PROTO-38
#[test]
fn fs_rel_19_brief_answer_is_sealed_in_the_log() {
    let (_dir, root) = lend();
    std::fs::create_dir_all(root.join("../home")).unwrap();
    let simulated = sherpa(&root, &["approvers", "simulate", "--json"]);
    assert_eq!(
        simulated.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&simulated.stdout)
    );
    let key = json(&simulated)["key"].as_str().unwrap().to_owned();
    let words = "Kept on the phone, never shown in the app.";
    let answer = |words: &str| {
        sherpa(
            &root,
            &[
                "brief", "answer", "lend", "Q-1", "--answer", words, "--key", &key, "--json",
            ],
        )
    };
    let o = answer(words);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    // The decision's seal is in the log, signed under `sherpa-answer`, and it counts.
    let log = decisions(&root);
    let acts = log["acts"].as_array().unwrap();
    assert_eq!(acts.len(), 1, "{log}");
    let id = log["entries"][0]["id"].as_str().unwrap();
    assert_eq!(acts[0]["about"], format!("lend#decision:{id}"));
    assert_eq!(acts[0]["signature"]["namespace"], "sherpa-answer");
    let read = |root: &Path| {
        let path = ".sherpa/decisions/lend.yaml";
        let text = std::fs::read_to_string(root.join(path)).unwrap();
        let log = sherpa_brief::load::read_decisions(&text, path)
            .value
            .unwrap();
        sherpa_engine::flow::seal::log_counted(root, log)
    };
    assert_eq!(read(&root).entries.len(), 1);
    assert_eq!(json(&answer(words))["repeated"], true);
    // The decision's words altered on disk after it was sealed: its readers find Q-1 open, and
    // the question stops on it, since the log is append-only.
    let path = root.join(".sherpa/decisions/lend.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    let tampered = text.replacen("never shown in the app", "shown to friends", 1);
    assert_ne!(tampered, text);
    std::fs::write(&path, &tampered).unwrap();
    assert!(
        read(&root).entries.is_empty(),
        "a tampered decision was read"
    );
    let o = answer("Shown to friends.");
    assert_eq!(o.status.code(), Some(5));
    let v = json(&o);
    assert_eq!(v["rule"], "signing/invalid", "{v}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), tampered);
}
