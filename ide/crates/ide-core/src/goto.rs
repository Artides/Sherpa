//! Go to anything (plan 5.1.12, 7.2): fuzzy matching over the files of the project, its briefs, IR files and flows. IR
//! elements join in I4, with the IR view.

use crate::project::Project;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    Brief,
    Ir,
    Flow,
    File,
}

impl HitKind {
    pub fn word(self) -> &'static str {
        match self {
            HitKind::Brief => "brief",
            HitKind::Ir => "IR",
            HitKind::Flow => "flow",
            HitKind::File => "file",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub kind: HitKind,
    pub label: String,
    pub detail: String,
    /// The tree row it selects.
    pub key: String,
    pub path: Option<String>,
    pub score: i64,
}

/// Everything Go to anything searches.
pub fn candidates(project: &Project) -> Vec<Hit> {
    let mut out = Vec::new();
    let hit = |kind, label: String, detail: String, key: String, path: Option<String>| Hit { kind, label, detail, key, path, score: 0 };
    for b in &project.state.briefs {
        out.push(hit(HitKind::Brief, b.id.clone(), b.path.clone(), format!("brief:{}", b.id), Some(b.path.clone())));
    }
    for ir in &project.state.irs {
        out.push(hit(
            HitKind::Ir,
            ir.id.clone(),
            format!("{} {} · {}", ir.kind, ir.version, ir.status),
            format!("ir:{}", ir.id),
            Some(ir.path.clone()),
        ));
    }
    for c in &project.state.changes {
        let phase = project.flows.get(&c.id).map(|f| f.phase.clone()).unwrap_or_else(|| c.status.clone());
        out.push(hit(HitKind::Flow, c.id.clone(), phase, format!("flow:{}", c.id), None));
    }
    for path in project.generated.values().chain(project.native.values()).flatten() {
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        out.push(hit(HitKind::File, name.to_string(), dir.to_string(), format!("file:{path}"), Some(path.clone())));
    }
    out
}

/// The hits for a query, best first. An empty query gives nothing.
pub fn search(project: &Project, query: &str, limit: usize) -> Vec<Hit> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = candidates(project)
        .into_iter()
        .filter_map(|mut h| {
            let on_label = score(query, &h.label).map(|s| s + 20);
            let on_full = h.path.as_deref().and_then(|p| score(query, p));
            let best = on_label.max(on_full)?;
            h.score = best;
            Some(h)
        })
        .collect();
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.label.len().cmp(&b.label.len())).then(a.label.cmp(&b.label)));
    hits.truncate(limit);
    hits
}

/// A subsequence match, case ignored, scored: consecutive characters and characters at the start of a word count more.
/// `None` when the query is not a subsequence of the text.
pub fn score(query: &str, text: &str) -> Option<i64> {
    let text: Vec<char> = text.chars().collect();
    let lower: Vec<char> = text.iter().flat_map(|c| c.to_lowercase()).collect();
    if lower.len() != text.len() {
        // A character that lowers to several: compare plainly.
        return text.iter().collect::<String>().to_lowercase().contains(&query.to_lowercase()).then_some(1);
    }
    let mut total = 0;
    let mut at = 0;
    let mut previous: Option<usize> = None;
    for q in query.chars().flat_map(char::to_lowercase) {
        if q.is_whitespace() {
            continue;
        }
        let found = (at..lower.len()).find(|&i| lower[i] == q)?;
        let boundary = found == 0
            || matches!(text[found - 1], '/' | '.' | '-' | '_' | ' ')
            || (text[found].is_uppercase() && text[found - 1].is_lowercase());
        total += 1;
        if boundary {
            total += 8;
        }
        if previous.is_some_and(|p| p + 1 == found) {
            total += 5;
        }
        total -= (found - at).min(10) as i64 / 3;
        previous = Some(found);
        at = found + 1;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WorkspaceState;
    use serde_json::json;

    #[test]
    fn subsequences_and_word_starts() {
        assert!(score("nap", "NotesApp.swift").is_some());
        assert!(score("xyz", "NotesApp.swift").is_none());
        assert!(score("notesapp", "NotesApp.swift") > score("notesapp", "generated/ios/n/o/t/e/s/a/p/p"));
        assert!(score("NA", "NotesApp") > score("NA", "Nana"));
    }

    #[test]
    fn search_ranks_and_limits() {
        let project = Project {
            state: serde_json::from_value::<WorkspaceState>(json!({
                "irs": [{"id": "notes.feature", "kind": "feature", "version": "0.2.0", "status": "frozen", "path": ".sherpa/ir/notes.feature.yaml"}],
                "changes": [{"id": "CH-1", "status": "open"}],
            }))
            .unwrap(),
            generated: [("ios".to_string(), vec!["generated/ios/App/Notes/NotesApp.swift".into(), "generated/ios/Feature/NoteList.swift".into()])].into(),
            ..Default::default()
        };
        let hits = search(&project, "notesapp", 10);
        assert_eq!(hits[0].label, "NotesApp.swift");
        assert_eq!(hits[0].key, "file:generated/ios/App/Notes/NotesApp.swift");
        assert_eq!(search(&project, "feature", 1)[0].kind, HitKind::Ir);
        assert_eq!(search(&project, "ch1", 5)[0].key, "flow:CH-1");
        assert!(search(&project, "  ", 5).is_empty());
    }
}
