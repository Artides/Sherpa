//! The file-write audit of plan section 10: the project's files before and after a scenario, and the files the engine said
//! it wrote. A file that changed and that no `workspace` event of a call named was written by someone else: in a test, the
//! IDE. Only the engine writes the files it owns (rule 3.3).
//!
//! The engine reports what changed under `.sherpa/` after every call (`by`: the call's ID), and nothing for `cache/` and
//! `runs/`, which it does not watch (F-05); those two are left out of the audit. Run the engine with no periodic check
//! (`watch 0`), so that every change it reports belongs to a call.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use sherpa_client::Client;

const UNWATCHED: &[&str] = &[".sherpa/cache", ".sherpa/runs"];

fn snapshot(root: &Path) -> BTreeMap<String, u64> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, u64>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            if rel == ".git" || UNWATCHED.iter().any(|u| rel == *u) {
                continue;
            }
            match entry.file_type() {
                Ok(t) if t.is_dir() => walk(root, &path, out),
                Ok(t) if t.is_file() => {
                    let mut h = DefaultHasher::new();
                    std::fs::read(&path).unwrap_or_default().hash(&mut h);
                    out.insert(rel, h.finish());
                }
                _ => {}
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// Started before a scenario, on a connection whose events it follows.
pub struct Audit {
    root: PathBuf,
    before: BTreeMap<String, u64>,
    engine: Arc<Mutex<BTreeSet<String>>>,
}

impl Audit {
    pub fn start(root: &Path, client: &Client) -> Self {
        let engine: Arc<Mutex<BTreeSet<String>>> = Arc::default();
        let mut events = client.events();
        let seen = engine.clone();
        tokio::spawn(async move {
            while let Ok(event) = events.recv().await {
                if event["type"] == "workspace" && event["by"] != "outside" {
                    let mut s = seen.lock().expect("audit");
                    for c in event["changed"].as_array().into_iter().flatten() {
                        if let Some(p) = c["path"].as_str() {
                            s.insert(p.to_string());
                        }
                    }
                }
            }
        });
        Self { root: root.to_path_buf(), before: snapshot(root), engine }
    }

    /// The files that changed, appeared or went away with no call of the engine naming them. Waits a moment for the last
    /// events to arrive.
    pub async fn unexplained(&self) -> Vec<String> {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let after = snapshot(&self.root);
        let engine = self.engine.lock().expect("audit").clone();
        let mut changed: BTreeSet<&String> = BTreeSet::new();
        for (path, hash) in &after {
            if self.before.get(path) != Some(hash) {
                changed.insert(path);
            }
        }
        changed.extend(self.before.keys().filter(|p| !after.contains_key(*p)));
        changed.into_iter().filter(|p| !engine.contains(*p)).cloned().collect()
    }

    /// The files the engine said it wrote, for the test to read.
    pub fn engine_wrote(&self) -> BTreeSet<String> {
        self.engine.lock().expect("audit").clone()
    }
}

/// The value of a `workspace` event's change, for tests that read one.
pub fn changed_paths(event: &Value) -> Vec<String> {
    event["changed"].as_array().into_iter().flatten().filter_map(|c| c["path"].as_str().map(String::from)).collect()
}
