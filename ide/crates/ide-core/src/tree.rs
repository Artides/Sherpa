//! The project tree (plan 7.2) as rows: briefs, IR files by kind, flows, generated code per target with drift marks,
//! `native/` modules, hand code. A view-model: the UI draws the rows and sends back toggles.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::Ir;
use crate::project::Project;
use crate::theme::Token;

/// A glyph of section 6.1: colour never carries a state alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Check,
    Cross,
    Person,
    Pause,
    DashedRing,
    Spinner,
    Pencil,
    Lock,
    Warning,
    Dot,
}

impl Glyph {
    /// A character drawn for the glyph until icons are bundled.
    pub fn symbol(self) -> &'static str {
        match self {
            Glyph::Check => "✓",
            Glyph::Cross => "✕",
            Glyph::Person => "●",
            Glyph::Pause => "॥",
            Glyph::DashedRing => "◌",
            Glyph::Spinner => "◐",
            Glyph::Pencil => "✎",
            Glyph::Lock => "▣",
            Glyph::Warning => "▲",
            Glyph::Dot => "•",
        }
    }
}

/// A state shown on a row: glyph, word and colour together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub glyph: Glyph,
    pub word: String,
    pub tone: Token,
}

impl Mark {
    fn new(glyph: Glyph, word: impl Into<String>, tone: Token) -> Self {
        Self { glyph, word: word.into(), tone }
    }

    /// A gate's last status in the engine's words.
    fn gate(name: &str, status: &str) -> Self {
        match status {
            "pass" | "passed" | "approved" => Mark::new(Glyph::Check, format!("{name} passed"), Token::Ok),
            "fail" | "failed" => Mark::new(Glyph::Cross, format!("{name} failed"), Token::Bad),
            "needs-human" => Mark::new(Glyph::Person, format!("{name} needs a person"), Token::Human),
            "running" => Mark::new(Glyph::Spinner, format!("{name} running"), Token::Accent),
            "blocked" | "paused" => Mark::new(Glyph::Pause, format!("{name} {status}"), Token::Blocked),
            other => Mark::new(Glyph::DashedRing, format!("{name} {other}"), Token::NotRun),
        }
    }

    fn drift(state: &str) -> Self {
        let tone = match state {
            "stale" | "revalidate" => Token::Blocked,
            _ => Token::Bad,
        };
        Mark::new(Glyph::Warning, state.to_string(), tone)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Section,
    Group,
    Brief,
    Ir,
    Flow,
    Target,
    Folder,
    File,
    Hand,
    Message,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Stable across reloads: what toggles and selection name.
    pub key: String,
    pub depth: usize,
    pub kind: RowKind,
    pub label: String,
    pub detail: Option<String>,
    pub marks: Vec<Mark>,
    /// A file the row opens, from the root.
    pub path: Option<String>,
    /// `Some(open)` for a row with children.
    pub open: Option<bool>,
    /// `ios`, `android`, … for rows under a target.
    pub target: Option<String>,
}

/// Which rows are open. Sections are open by default; targets and folders closed.
#[derive(Debug, Clone, Default)]
pub struct TreeState {
    overrides: BTreeMap<String, bool>,
}

impl TreeState {
    pub fn is_open(&self, key: &str, kind: RowKind) -> bool {
        self.overrides.get(key).copied().unwrap_or(matches!(kind, RowKind::Section | RowKind::Group))
    }

    pub fn toggle(&mut self, key: &str, kind: RowKind) {
        let open = self.is_open(key, kind);
        self.overrides.insert(key.to_string(), !open);
    }

    pub fn set_open(&mut self, key: &str, open: bool) {
        self.overrides.insert(key.to_string(), open);
    }

    /// Opens every row above a file, so it shows (Go to anything, a drift reported for it).
    pub fn reveal(&mut self, path: &str) {
        for key in ancestors(path) {
            self.overrides.insert(key, true);
        }
    }
}

/// The keys of the rows above a file under `generated/` or `native/`.
fn ancestors(path: &str) -> Vec<String> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() < 3 || !matches!(parts[0], "generated" | "native") {
        return Vec::new();
    }
    let mut keys = vec![format!("section:{}", parts[0]), format!("{}:{}", parts[0], parts[1])];
    for i in 3..parts.len() {
        keys.push(format!("{}:{}", parts[0], parts[1..i].join("/")));
    }
    keys
}

const KIND_ORDER: [&str; 4] = ["composition", "feature", "port", "domain"];

fn kind_title(kind: &str) -> String {
    match kind {
        "composition" => "Compositions".into(),
        "feature" => "Features".into(),
        "port" => "Ports".into(),
        "domain" => "Domains".into(),
        other => {
            let mut c = other.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

fn target_tone(target: &str) -> Token {
    match target {
        "ios" => Token::Ios,
        "android" => Token::Android,
        _ => Token::Ink3,
    }
}

fn target_title(target: &str) -> String {
    match target {
        "ios" => "iOS".into(),
        "android" => "Android".into(),
        other => other.into(),
    }
}

struct Builder<'a> {
    state: &'a TreeState,
    rows: Vec<Row>,
}

impl Builder<'_> {
    /// Pushes a row and says whether its children are shown.
    fn push(&mut self, row: Row) -> bool {
        let open = row.open.unwrap_or(false);
        self.rows.push(row);
        open
    }

    // Every field of a row, positionally: the call sites read as the tree they build.
    #[allow(clippy::too_many_arguments)]
    fn parent(
        &mut self,
        key: String,
        depth: usize,
        kind: RowKind,
        label: String,
        detail: Option<String>,
        marks: Vec<Mark>,
        target: Option<String>,
    ) -> bool {
        let open = self.state.is_open(&key, kind);
        self.push(Row { key, depth, kind, label, detail, marks, path: None, open: Some(open), target })
    }

    #[allow(clippy::too_many_arguments)]
    fn leaf(
        &mut self,
        key: String,
        depth: usize,
        kind: RowKind,
        label: String,
        detail: Option<String>,
        marks: Vec<Mark>,
        path: Option<String>,
        target: Option<String>,
    ) {
        self.push(Row { key, depth, kind, label, detail, marks, path, open: None, target });
    }
}

/// The visible rows of the tree.
pub fn rows(project: &Project, state: &TreeState) -> Vec<Row> {
    let mut b = Builder { state, rows: Vec::new() };
    if !project.has_sherpa {
        b.leaf(
            "message:no-sherpa".into(),
            0,
            RowKind::Message,
            "Not a Sherpa project yet".into(),
            Some(format!("{} has no .sherpa/ folder. Starting a new app (Ask) creates it.", project.root.display())),
            Vec::new(),
            None,
            None,
        );
        return b.rows;
    }
    briefs(project, &mut b);
    irs(project, &mut b);
    flows(project, &mut b);
    files(project, &mut b, "generated", "Generated code");
    files(project, &mut b, "native", "Native code");
    hand(project, &mut b);
    b.rows
}

fn briefs(project: &Project, b: &mut Builder) {
    let briefs = &project.state.briefs;
    if !b.parent("section:briefs".into(), 0, RowKind::Section, "Briefs".into(), Some(briefs.len().to_string()), Vec::new(), None) {
        return;
    }
    for brief in briefs {
        let mut marks = Vec::new();
        let gate = project.state.gates.iter().find(|g| g.gate == "G1" && g.artifact == brief.id);
        match (gate, &brief.g1) {
            (Some(run), _) => marks.push(Mark::gate("G1", &run.status)),
            (None, Some(v)) if !v.is_null() => marks.push(Mark::gate("G1", "passed")),
            _ if project.state.approvals.iter().any(|a| a.gate == "G1" && a.artifact == brief.id) => {
                marks.push(Mark::gate("G1", "approved"))
            }
            _ => marks.push(Mark::gate("G1", "not run")),
        }
        if !brief.valid {
            marks.push(Mark::new(Glyph::Cross, "not valid", Token::Bad));
        }
        if !brief.open_questions.is_empty() {
            let n = brief.open_questions.len();
            marks.push(Mark::new(Glyph::Person, format!("{n} open question{}", if n == 1 { "" } else { "s" }), Token::Human));
        }
        b.leaf(format!("brief:{}", brief.id), 1, RowKind::Brief, brief.id.clone(), None, marks, Some(brief.path.clone()), None);
    }
}

fn ir_marks(project: &Project, ir: &Ir) -> Vec<Mark> {
    let mut marks = Vec::new();
    let last = project.state.gates.iter().find(|g| g.gate == "G2" && g.artifact == ir.id);
    match (last, &ir.g2) {
        (Some(run), _) if ir.is_draft() => marks.push(Mark::gate("G2", &run.status)),
        (_, Some(_)) if !ir.is_draft() => marks.push(Mark::gate("G2", "passed")),
        (Some(run), _) => marks.push(Mark::gate("G2", &run.status)),
        _ => marks.push(Mark::gate("G2", "not run")),
    }
    if ir.open_findings > 0 {
        let n = ir.open_findings;
        marks.push(Mark::new(Glyph::Warning, format!("{n} finding{}", if n == 1 { "" } else { "s" }), Token::Human));
    }
    // The risk class: the highest ladder level with elements on it.
    if let Some((level, _)) = ir.ladder.iter().rev().find(|(_, n)| **n > 0) {
        let tone = match level.as_str() {
            "L0" => Token::L0,
            "L1" => Token::L1,
            "L2" => Token::L2,
            "L3" => Token::L3,
            _ => Token::L4,
        };
        marks.push(Mark::new(Glyph::Dot, level.clone(), tone));
    }
    marks
}

fn irs(project: &Project, b: &mut Builder) {
    let irs = &project.state.irs;
    if !b.parent("section:ir".into(), 0, RowKind::Section, "IR".into(), Some(irs.len().to_string()), Vec::new(), None) {
        return;
    }
    if irs.iter().any(|i| i.kind == "feature") {
        b.leaf("story-view".into(), 1, RowKind::Hand, "Storyboard".into(), Some("read-only map".into()), Vec::new(), None, None);
    }
    let mut kinds: Vec<&str> = irs.iter().map(|i| i.kind.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
    kinds.sort_by_key(|k| KIND_ORDER.iter().position(|o| o == k).unwrap_or(KIND_ORDER.len()));
    for kind in kinds {
        let of_kind: Vec<&Ir> = irs.iter().filter(|i| i.kind == kind).collect();
        if !b.parent(format!("ir-kind:{kind}"), 1, RowKind::Group, kind_title(kind), Some(of_kind.len().to_string()), Vec::new(), None) {
            continue;
        }
        for ir in of_kind {
            let marks = ir_marks(project, ir);
            let detail = format!("{} · {}", ir.version, if ir.is_draft() { "draft" } else { "frozen" });
            b.leaf(format!("ir:{}", ir.id), 2, RowKind::Ir, ir.id.clone(), Some(detail), marks, Some(ir.path.clone()), None);
        }
    }
}

fn flows(project: &Project, b: &mut Builder) {
    let changes = &project.state.changes;
    if !b.parent("section:flows".into(), 0, RowKind::Section, "Flows".into(), Some(changes.len().to_string()), Vec::new(), None) {
        return;
    }
    if changes.is_empty() {
        b.leaf("message:no-flows".into(), 1, RowKind::Message, "No flow yet".into(), None, Vec::new(), None, None);
    }
    for change in changes.iter().rev() {
        let status = project.flows.get(&change.id);
        let mut detail = Vec::new();
        let mut marks = Vec::new();
        if let Some(s) = status {
            if let Some(mode) = &s.mode {
                detail.push(mode.clone());
            }
            if let Some(entry) = &s.entry {
                detail.push(entry.clone());
            }
            detail.push(s.phase.clone());
            if let Some(w) = &s.waiting {
                marks.push(Mark::new(Glyph::Person, format!("waits for {}", w.who), Token::Human));
            }
            if s.phase == "done" {
                marks.push(Mark::new(Glyph::Check, "done", Token::Ok));
            }
        } else {
            detail.push(change.status.clone());
            if let Some(outcome) = &change.outcome {
                detail.push(outcome.clone());
            }
        }
        b.leaf(
            format!("flow:{}", change.id),
            1,
            RowKind::Flow,
            change.id.clone(),
            Some(detail.join(" · ")),
            marks,
            None,
            change.target.clone(),
        );
    }
}

/// A target's files as nested folders.
fn files(project: &Project, b: &mut Builder, folder: &str, title: &str) {
    let by_target = if folder == "generated" { &project.generated } else { &project.native };
    let count: usize = by_target.values().map(Vec::len).sum();
    if !b.parent(format!("section:{folder}"), 0, RowKind::Section, title.into(), Some(count.to_string()), Vec::new(), None) {
        return;
    }
    if by_target.is_empty() {
        b.leaf(format!("message:no-{folder}"), 1, RowKind::Message, format!("No {folder}/ folder"), None, Vec::new(), None, None);
    }
    for (target, paths) in by_target {
        let mut marks = Vec::new();
        if folder == "generated" {
            let drifted = project.drift.iter().filter(|d| &d.target == target).count();
            if drifted > 0 {
                marks.push(Mark::new(Glyph::Warning, format!("{drifted} drifted"), Token::Bad));
            }
        }
        let units = if folder == "generated" {
            project.state.targets.get(target).and_then(|t| t.units.get("total")).map(|n| format!("{n} units"))
        } else {
            None
        };
        let key = format!("{folder}:{target}");
        let files = format!("{} file{}", paths.len(), if paths.len() == 1 { "" } else { "s" });
        if !b.parent(key, 1, RowKind::Target, target_title(target), units.or(Some(files)), marks, Some(target.clone())) {
            continue;
        }
        let prefix = format!("{folder}/{target}/");
        let relative: Vec<&str> = paths.iter().filter_map(|p| p.strip_prefix(&prefix)).collect();
        folder_rows(project, b, folder, target, "", &relative, 2);
    }
}

fn folder_rows(project: &Project, b: &mut Builder, folder: &str, target: &str, at: &str, paths: &[&str], depth: usize) {
    let mut folders: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut leaves = Vec::new();
    for path in paths {
        match path.split_once('/') {
            Some((head, rest)) => folders.entry(head).or_default().push(rest),
            None => leaves.push(*path),
        }
    }
    for (name, inner) in folders {
        let here = if at.is_empty() { name.to_string() } else { format!("{at}/{name}") };
        let full = format!("{folder}/{target}/{here}/");
        let drifted = project.drift.iter().filter(|d| d.path.starts_with(&full)).count();
        let marks = if drifted > 0 { vec![Mark::new(Glyph::Warning, format!("{drifted} drifted"), Token::Bad)] } else { Vec::new() };
        let key = format!("{folder}:{target}/{here}");
        if b.parent(key, depth, RowKind::Folder, name.to_string(), None, marks, Some(target.to_string())) {
            folder_rows(project, b, folder, target, &here, &inner, depth + 1);
        }
    }
    for leaf in leaves {
        let path = if at.is_empty() { format!("{folder}/{target}/{leaf}") } else { format!("{folder}/{target}/{at}/{leaf}") };
        let marks = project.drift_of(&path).map(|d| vec![Mark::drift(&d.state)]).unwrap_or_default();
        b.leaf(format!("file:{path}"), depth, RowKind::File, leaf.to_string(), None, marks, Some(path), Some(target.to_string()));
    }
}

fn hand(project: &Project, b: &mut Builder) {
    let hand = &project.state.hand;
    if !b.parent("section:hand".into(), 0, RowKind::Section, "Hand code".into(), Some(hand.len().to_string()), Vec::new(), None) {
        return;
    }
    b.leaf("hand-view".into(), 1, RowKind::Hand, "Hand code and drift".into(), Some("table by target".into()), Vec::new(), None, None);
    if hand.is_empty() {
        b.leaf("message:no-hand".into(), 1, RowKind::Message, "No code people write that stays".into(), None, Vec::new(), None, None);
    }
    for (i, record) in hand.iter().enumerate() {
        let label = ["unit", "path", "id"].iter().find_map(|k| record.get(k).and_then(|v| v.as_str())).unwrap_or("record").to_string();
        let detail =
            ["rung", "reason", "state"].iter().filter_map(|k| record.get(k).and_then(|v| v.as_str())).collect::<Vec<_>>().join(" · ");
        let path = record.get("path").and_then(|v| v.as_str()).map(String::from);
        let target = record.get("target").and_then(|v| v.as_str()).map(String::from);
        b.leaf(format!("hand:{i}:{label}"), 1, RowKind::Hand, label, (!detail.is_empty()).then_some(detail), Vec::new(), path, target);
    }
}

/// The colour of a target's mark.
pub fn tone_of_target(target: &str) -> Token {
    target_tone(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DriftEntry, WorkspaceState};
    use serde_json::json;

    fn project() -> Project {
        let state: WorkspaceState = serde_json::from_value(json!({
            "briefs": [{"id": "notes", "valid": true, "openQuestions": [{"id": "Q-1"}], "path": ".sherpa/briefs/notes.brief.yaml"}],
            "irs": [
                {"id": "notes.feature", "kind": "feature", "version": "0.2.0", "status": "frozen", "g2": "G2-x", "ladder": {"L0": 1, "L2": 3}, "openFindings": 2, "path": ".sherpa/ir/a.yaml"},
                {"id": "notes.app", "kind": "composition", "version": "0.1.0", "status": "draft", "ladder": {}, "path": ".sherpa/ir/b.yaml"},
            ],
            "approvals": [{"gate": "G1", "artifact": "notes"}],
            "targets": {"ios": {"units": {"total": 2}}},
        }))
        .unwrap();
        Project {
            has_sherpa: true,
            state,
            drift: vec![DriftEntry {
                target: "ios".into(),
                path: "generated/ios/App/Notes/NotesApp.swift".into(),
                state: "edited".into(),
                ..Default::default()
            }],
            generated: [(
                "ios".to_string(),
                vec!["generated/ios/App/Notes/NotesApp.swift".to_string(), "generated/ios/Package.swift".to_string()],
            )]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn sections_open_and_compositions_first() {
        let rows = rows(&project(), &TreeState::default());
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            &labels[..9],
            &["Briefs", "notes", "IR", "Storyboard", "Compositions", "notes.app", "Features", "notes.feature", "Flows"]
        );
        let brief = &rows[1];
        assert!(brief.marks.iter().any(|m| m.word == "G1 passed"));
        assert!(brief.marks.iter().any(|m| m.word == "1 open question" && m.glyph == Glyph::Person));
        let feature = rows.iter().find(|r| r.key == "ir:notes.feature").unwrap();
        let words: Vec<&str> = feature.marks.iter().map(|m| m.word.as_str()).collect();
        assert_eq!(words, vec!["G2 passed", "2 findings", "L2"]);
        assert_eq!(feature.detail.as_deref(), Some("0.2.0 · frozen"));
        let app = rows.iter().find(|r| r.key == "ir:notes.app").unwrap();
        assert_eq!(app.detail.as_deref(), Some("0.1.0 · draft"));
        assert_eq!(app.marks[0].word, "G2 not run");
    }

    #[test]
    fn drift_shows_on_the_target_and_on_the_file_once_revealed() {
        let project = project();
        let mut state = TreeState::default();
        let rows1 = rows(&project, &state);
        let target = rows1.iter().find(|r| r.key == "generated:ios").unwrap();
        assert_eq!(target.open, Some(false));
        assert_eq!(target.marks[0].word, "1 drifted");
        assert_eq!(target.detail.as_deref(), Some("2 units"));
        state.reveal("generated/ios/App/Notes/NotesApp.swift");
        let rows2 = rows(&project, &state);
        let file = rows2.iter().find(|r| r.key == "file:generated/ios/App/Notes/NotesApp.swift").unwrap();
        assert_eq!(file.depth, 4);
        assert_eq!(file.marks, vec![Mark::drift("edited")]);
        let folder = rows2.iter().find(|r| r.key == "generated:ios/App").unwrap();
        assert_eq!(folder.marks[0].word, "1 drifted");
        assert!(rows2.iter().any(|r| r.key == "file:generated/ios/Package.swift" && r.marks.is_empty()));
    }

    #[test]
    fn a_folder_without_sherpa_says_so() {
        let rows = rows(&Project { root: "/x".into(), ..Default::default() }, &TreeState::default());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].kind, RowKind::Message);
        assert!(rows[0].detail.as_deref().unwrap().contains("no .sherpa/"));
    }

    #[test]
    fn toggling_closes_a_section() {
        let mut state = TreeState::default();
        state.toggle("section:briefs", RowKind::Section);
        let rows = rows(&project(), &state);
        assert_eq!(rows[0].open, Some(false));
        assert_eq!(rows[1].label, "IR");
    }
}
