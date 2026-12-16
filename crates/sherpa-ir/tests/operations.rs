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
