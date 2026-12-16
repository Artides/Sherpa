//! SR-1 (S7-R2): a chain of operations this engine records replays to this engine's own `to` hashes, from the frozen copy
//! it starts at, for random `set` and `remove` operations on every IR file of the sample and the fixtures.

use serde_json::{Value, json};
use sherpa_ir::operations::{Who, apply, read_log, record, replay};
use std::path::Path;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn paths(v: &Value, here: &mut Vec<Value>, out: &mut Vec<Vec<Value>>) {
    if !here.is_empty() {
        out.push(here.clone());
    }
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                here.push(json!(k));
                paths(x, here, out);
                here.pop();
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                here.push(json!(i));
                paths(x, here, out);
                here.pop();
            }
        }
        _ => {}
    }
}

fn values(rng: &mut Rng) -> Value {
    match rng.below(6) {
        0 => json!("a value # not a comment"),
        1 => json!(rng.below(100)),
        2 => json!(["x", {"k": "multi\nline"}]),
        3 => json!({"added": true, "list": [1, 2]}),
        4 => Value::Null,
        _ => json!("plain"),
    }
}

fn ir_files(repo: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for dir in ["examples/notes/.sherpa/ir", "test/fixtures"] {
        for e in walk(&repo.join(dir)) {
            if e.extension().is_some_and(|x| x == "yaml")
                && std::fs::read_to_string(&e).is_ok_and(|t| {
                    ["domain", "feature", "port", "composition"]
                        .iter()
                        .any(|k| t.contains(&format!("\nkind: {k}\n")))
                })
            {
                out.push(e);
            }
        }
    }
    out
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p))
        } else {
            out.push(p)
        }
    }
    out.sort();
    out
}

#[test]
fn a_recorded_chain_replays_to_its_own_hashes() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = ir_files(&repo);
    assert!(files.len() >= 10, "{files:?}");
    let mut rng = Rng(0x5eed);
    let mut operations = 0;
    for source in &files {
        let original = std::fs::read_to_string(source).unwrap();
        for round in 0..20 {
            let root = tempfile::tempdir().unwrap();
            let file = ".sherpa/ir/x.domain.yaml";
            // The chain starts from a frozen copy, as a version after a bump does, or from nothing (a writer's file).
            let mut text = original.clone();
            if round % 2 == 0 {
                let frozen = root.path().join(".sherpa/ir/frozen/x/0.1.0.yaml");
                std::fs::create_dir_all(frozen.parent().unwrap()).unwrap();
                std::fs::write(&frozen, &original).unwrap();
            } else {
                record(
                    root.path(),
                    file,
                    None,
                    Some(original.clone()),
                    &json!({"kind": "write", "text": original}),
                    &Who {
                        at: Some(0),
                        ..Who::default()
                    },
                )
                .unwrap();
            }
            for _ in 0..10 {
                let data = sherpa_yaml::document::SourceDocument::parse(&text)
                    .unwrap()
                    .value;
                let mut all = Vec::new();
                paths(&data, &mut Vec::new(), &mut all);
                let target = all[rng.below(all.len() as u64) as usize].clone();
                let op = if rng.below(3) == 0 {
                    json!({"kind": "set", "by": "edit", "set": [], "remove": [target]})
                } else {
                    let mut path = target.clone();
                    if rng.below(2) == 0 {
                        path.push(json!("added"));
                    }
                    json!({"kind": "set", "by": "edit", "set": [{"path": path, "value": values(&mut rng)}]})
                };
                let Ok(Some(after)) = apply(Some(&text), &op) else {
                    continue;
                };
                let reread = sherpa_yaml::document::SourceDocument::parse(&after).unwrap();
                assert!(
                    reread.syntax.is_empty(),
                    "the editor wrote YAML with errors for {op}:\n{after}"
                );
                record(
                    root.path(),
                    file,
                    Some(text.clone()),
                    Some(after.clone()),
                    &op,
                    &Who {
                        at: Some(0),
                        ..Who::default()
                    },
                )
                .unwrap();
                text = after;
                operations += 1;
            }
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &text).unwrap();
            let result = replay(root.path(), file).unwrap();
            assert_eq!(
                result["ok"],
                json!(true),
                "{} round {round}: {result}\nlog: {:?}",
                source.display(),
                read_log(root.path(), file).unwrap().len()
            );
        }
    }
    assert!(operations > 1000, "{operations}");
}

// test/operations.test.ts, moved (S7-R2): the parts the IR crate reaches. The writer's chain, G2's `ir/hand-edited` and the
// freeze and bump come with the gates (R4) and are ported there.

#[path = "support/mod.rs"]
mod support;

const DOMAIN: &str = support::DOMAIN;

fn hand_edit(root: &Path, path: &str, change: impl FnOnce(&mut Value)) {
    let full = root.join(path);
    let mut data =
        sherpa_yaml::document::SourceDocument::parse(&std::fs::read_to_string(&full).unwrap())
            .unwrap()
            .value;
    change(&mut data);
    std::fs::write(&full, sherpa_yaml::write::stringify(&data)).unwrap();
}

// ts-partial: "operations.test.ts > the operation log: every draft is the end of a chain of recorded operations > records what the writer returned and what the links set, and the replay gives the same bytes with no model"
// (the links' half; the writer's moves with R4)
#[test]
fn the_links_are_a_program_operation_recorded_by_what_they_set() {
    let copy = support::sample_copy(true, false);
    let root = copy.root();
    assert_eq!(sherpa_ir::ir_replay(root, None).unwrap()["ok"], json!(true));
    support::edit(root, support::FEATURE, |f| {
        f["requires"][0].as_object_mut().unwrap().remove("snapshot");
    });
    sherpa_ir::link_write::write_links(root).unwrap();
    let last = read_log(root, support::FEATURE)
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(last["op"]["kind"], "set");
    assert_eq!(last["op"]["by"], "link");
    assert_eq!(
        last["op"]["set"][0]["path"],
        json!(["requires", 0, "snapshot"])
    );
    let replayed = sherpa_ir::ir_replay(root, Some("notes.feature")).unwrap();
    assert_eq!(replayed["ok"], json!(true));
    assert_eq!(replayed["files"][0]["operations"], json!(3));
}

// ts-partial: "operations.test.ts > the operation log: every draft is the end of a chain of recorded operations > a draft edited outside the engine fails G2 with ir/hand-edited, and the replay says where"
// (the replay's half; G2's moves with R4)
#[test]
fn a_draft_edited_outside_the_engine_the_replay_says_where() {
    let copy = support::sample_copy(true, false);
    let root = copy.root();
    hand_edit(root, DOMAIN, |d| {
        d["description"] = json!("Changed by hand.")
    });
    let text = std::fs::read_to_string(root.join(DOMAIN)).unwrap();
    assert!(
        sherpa_ir::operations::hand_edited(root, DOMAIN, &text)
            .unwrap()
            .is_some()
    );
    let replayed = sherpa_ir::ir_replay(root, Some("notes.domain")).unwrap();
    assert_eq!(replayed["ok"], json!(false));
    assert_eq!(replayed["files"][0]["file"], DOMAIN);
    assert_eq!(
        replayed["files"][0]["problem"],
        "the operations give other bytes than the file"
    );
    let other = support::sample_copy(true, false);
    support::edit(other.root(), DOMAIN, |d| {
        d["description"] = json!("Changed by an operation.")
    });
    assert_eq!(
        sherpa_ir::ir_replay(other.root(), Some("notes.domain")).unwrap()["ok"],
        json!(true)
    );
}

// ts-partial: "operations.test.ts > the operation log: every draft is the end of a chain of recorded operations > a log edited to match a hand edit is caught by the replay: the operation does not give the bytes it claims"
#[test]
fn a_log_edited_to_match_a_hand_edit_is_caught_by_the_replay() {
    let copy = support::sample_copy(true, false);
    let root = copy.root();
    support::edit(root, DOMAIN, |d| {
        d["title"] = json!("A step recorded by the engine.")
    });
    hand_edit(root, DOMAIN, |d| {
        d["description"] = json!("Changed by hand.")
    });
    let path = sherpa_ir::operations::log_path(root, DOMAIN);
    let mut lines = read_log(root, DOMAIN).unwrap();
    let disk = std::fs::read_to_string(root.join(DOMAIN)).unwrap();
    let n = lines.len();
    lines[n - 1]["to"] = json!(sherpa_ir::js::sha256(disk.as_bytes()));
    let write = |lines: &[Value]| {
        std::fs::write(
            &path,
            lines
                .iter()
                .map(|l| format!("{}\n", sherpa_js::stringify(l)))
                .collect::<String>(),
        )
        .unwrap()
    };
    write(&lines);
    assert!(
        sherpa_ir::operations::hand_edited(root, DOMAIN, &disk)
            .unwrap()
            .is_none()
    );
    let replayed = sherpa_ir::ir_replay(root, Some("notes.domain")).unwrap();
    assert_eq!(replayed["ok"], json!(false));
    let problem = replayed["files"][0]["problem"].as_str().unwrap();
    assert!(
        problem.starts_with(&format!("operation {n} gives sha256:"))
            && problem.contains(", and the log says sha256:"),
        "{problem}"
    );
    // The limit the decision states: a forged whole-file write of the bytes is not caught.
    lines[n - 1]["op"] = json!({"kind": "write", "text": disk});
    write(&lines);
    assert_eq!(
        sherpa_ir::ir_replay(root, Some("notes.domain")).unwrap()["ok"],
        json!(true)
    );
}

// ts-partial: "operations.test.ts > the operation log: every draft is the end of a chain of recorded operations > a draft with no log at all is hand-edited"
// (G2's rule moves with R4; here, the same finding as hand_edited gives it)
#[test]
fn a_draft_with_no_log_at_all_is_hand_edited() {
    let copy = support::sample_copy(true, false);
    let root = copy.root();
    std::fs::write(sherpa_ir::operations::log_path(root, DOMAIN), "").unwrap();
    let text = std::fs::read_to_string(root.join(DOMAIN)).unwrap();
    assert!(
        sherpa_ir::operations::hand_edited(root, DOMAIN, &text)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        sherpa_ir::ir_replay(root, Some("notes.domain")).unwrap()["files"][0]["problem"],
        "no operation is recorded for this file"
    );
}
