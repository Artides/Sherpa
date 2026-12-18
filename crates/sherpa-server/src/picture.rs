//! What the project looks like to the server: every watched file's version, each open flow's
//! status and the inbox's questions. Two pictures differ by the events FS-PROTO-25 lists.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::SystemTime;

use serde_json::{Value, json};
use sherpa_protocol::dispatch::Host;
use sherpa_protocol::event::Event;

/// Folders the watch skips (FS-PROTO-24).
const SKIPPED: &[&str] = &[
    ".git",
    ".sherpa/cache",
    ".sherpa/runs",
    ".sherpa/run",
    ".sherpa/apply",
    ".sherpa/lock",
];

/// One file as last seen.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    modified: Option<SystemTime>,
    len: u64,
    version: String,
}

/// The project as the server last saw it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picture {
    files: BTreeMap<String, Seen>,
    flows: BTreeMap<String, Value>,
    questions: BTreeMap<String, Value>,
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, std::fs::Metadata)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let path = e.path();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if SKIPPED
            .iter()
            .any(|s| rel == *s || rel.starts_with(&format!("{s}/")))
            || rel.ends_with(".sherpa-tmp")
        {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            walk(root, &path, out);
        } else {
            out.push((rel, meta));
        }
    }
}

impl Picture {
    /// The picture now, reusing `before`'s versions of files whose time and size are unchanged.
    #[must_use]
    pub fn take(host: &dyn Host, before: &Self) -> Self {
        let root = host.root();
        let mut found = Vec::new();
        walk(root, root, &mut found);
        let mut files = BTreeMap::new();
        for (rel, meta) in found {
            let modified = meta.modified().ok();
            let len = meta.len();
            let reused = before
                .files
                .get(&rel)
                .filter(|s| s.modified == modified && s.len == len && modified.is_some())
                .map(|s| s.version.clone());
            let version = reused.unwrap_or_else(|| {
                std::fs::read(root.join(&rel))
                    .map_or_default(|b| sherpa_base::Hash::of_bytes(&b).to_string())
            });
            files.insert(
                rel,
                Seen {
                    modified,
                    len,
                    version,
                },
            );
        }
        let changed = files.len() != before.files.len()
            || files
                .iter()
                .any(|(k, s)| before.files.get(k).is_none_or(|b| b.version != s.version));
        if !changed && !before.files.is_empty() {
            return Self {
                files,
                flows: before.flows.clone(),
                questions: before.questions.clone(),
            };
        }
        let mut flows = BTreeMap::new();
        for record in sherpa_engine::flow::all(root) {
            if let Ok(st) = sherpa_engine::flow::drive::status(root, &record, host.settings()) {
                let waiting = st.waiting.as_ref().map(|w| {
                    json!({"acts": serde_json::to_value(&w.acts).unwrap_or(Value::Null), "why": w.why})
                });
                flows.insert(
                    record.id.to_string(),
                    json!({
                        "flow": record.id.to_string(),
                        "title": record.title,
                        "kind": serde_json::to_value(record.kind).unwrap_or(Value::Null),
                        "entry": serde_json::to_value(record.entry).unwrap_or(Value::Null),
                        "state": serde_json::to_value(record.state).unwrap_or(Value::Null),
                        "phase": serde_json::to_value(st.phase).unwrap_or(Value::Null),
                        "step": st.next.as_ref().map(|n| serde_json::to_value(n).unwrap_or(Value::Null)),
                        "waiting": waiting,
                    }),
                );
            }
        }
        let mut questions = BTreeMap::new();
        if let Ok(groups) = sherpa_engine::flow::inbox::list(root, host.settings(), host.now()) {
            for g in groups {
                for item in g.items {
                    questions.insert(
                        item.question.id.clone(),
                        json!({
                            "id": item.question.id,
                            "flow": item.flow.to_string(),
                            "subject": g.subject,
                            "source": item.question.by,
                        }),
                    );
                }
            }
        }
        Self {
            files,
            flows,
            questions,
        }
    }

    /// The events that lead from `self` to `after`: `workspace`, then `flow`, then `inbox`
    /// (FS-PROTO-26), and `approval` for each new approval record.
    #[must_use]
    pub fn events(&self, after: &Self, by: &str) -> Vec<Event> {
        let mut out = Vec::new();
        let mut changed = Vec::new();
        let paths: BTreeSet<&String> = self.files.keys().chain(after.files.keys()).collect();
        let mut approvals = Vec::new();
        for p in paths {
            let was = self.files.get(p).map(|s| &s.version);
            let is = after.files.get(p).map(|s| &s.version);
            if was != is {
                changed.push(json!({"path": p, "version": is}));
                if was.is_none() && p.starts_with(".sherpa/approvals/") {
                    approvals.push(p.clone());
                }
            }
        }
        for p in approvals {
            let id = Path::new(&p)
                .file_stem()
                .map_or_default(|s| s.to_string_lossy().into_owned());
            let kind = if id.starts_with("RL-") {
                "release"
            } else {
                "green-light"
            };
            out.push(Event::new(
                "approval",
                json!({"kind": kind, "id": id, "by": by}),
            ));
        }
        if !changed.is_empty() {
            out.push(Event::new(
                "workspace",
                json!({"changed": changed, "by": by}),
            ));
        }
        for (id, status) in &after.flows {
            if self.flows.get(id) != Some(status) {
                out.push(Event::new("flow", status.clone()));
            }
        }
        let born: Vec<Value> = after
            .questions
            .iter()
            .filter(|(k, _)| !self.questions.contains_key(*k))
            .map(|(_, v)| v.clone())
            .collect();
        let closed: Vec<&String> = self
            .questions
            .keys()
            .filter(|k| !after.questions.contains_key(*k))
            .collect();
        if !born.is_empty() || !closed.is_empty() {
            out.push(Event::new("inbox", json!({"born": born, "closed": closed})));
        }
        out
    }
}
