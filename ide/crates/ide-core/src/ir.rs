//! The IR view (plan 7.5): one IR file as the engine serves it, its structure, and the acts on it. The IDE never writes an
//! IR (rule 3.3): an edit of a draft is a list of `ir.edit` operations sent with `base`, a new version is `ir.bump`, a
//! rename is `ir.rename`. Every write goes through [`Acts`], one at a time with the flow acts.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::acts::{ActError, Acts};
use crate::yaml::Outline;

/// Where the engine keeps a frozen version's copy. `ir.read` serves only the working file, so an older version is read with
/// `file.read` at this path (follow-up F-16; the owner's choice, 2026-12-14).
pub fn frozen_copy_path(id: &str, version: &str) -> String {
    format!(".sherpa/ir/frozen/{id}/{version}.yaml")
}

/// What `ir.read` answers.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct IrRead {
    pub id: String,
    pub kind: String,
    pub version: String,
    pub status: String,
    pub path: String,
    pub file_version: Option<String>,
    pub view: String,
    pub shown: String,
    pub text: String,
    pub frozen_versions: Vec<String>,
}

/// Which text of the IR is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// The working file (`ir.read`): the draft, or the newest frozen version.
    Working,
    /// An older frozen version, read from its copy.
    Frozen(String),
}

/// One IR as the view shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct IrDoc {
    pub read: IrRead,
    pub shown: Shown,
    /// The YAML shown: the working file's or the older version's.
    pub text: String,
    pub outline: Outline,
}

/// The strip over a read-only or editable surface (plan 5.1.3): why, and the door beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strip {
    pub text: String,
    pub door: Door,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
    /// `ir.bump`: "Open next version…".
    OpenNextVersion,
    /// Back from an older version to the working file.
    BackToWorking,
    /// A draft: edit one element in the side buffer.
    EditElement,
}

impl Door {
    pub fn label(self) -> &'static str {
        match self {
            Door::OpenNextVersion => "Open next version…",
            Door::BackToWorking => "Back to the working file",
            Door::EditElement => "Edit element",
        }
    }
}

impl IrDoc {
    pub fn new(read: IrRead) -> Self {
        let outline = Outline::parse(&read.text);
        Self { text: read.text.clone(), read, shown: Shown::Working, outline }
    }

    /// The same IR showing an older frozen version's text.
    pub fn with_frozen(&self, version: &str, text: String) -> Self {
        Self { read: self.read.clone(), shown: Shown::Frozen(version.to_string()), outline: Outline::parse(&text), text }
    }

    /// Whether the text shown may be edited: only the working file of a draft.
    pub fn editable(&self) -> bool {
        self.shown == Shown::Working && self.read.status != "frozen"
    }

    pub fn strip(&self) -> Strip {
        match &self.shown {
            Shown::Frozen(v) => Strip {
                text: format!("Read-only: {} {v} is an older frozen version, kept as it was frozen", self.read.id),
                door: Door::BackToWorking,
            },
            Shown::Working if self.read.status == "frozen" => {
                Strip { text: "Read-only: a frozen version never changes".into(), door: Door::OpenNextVersion }
            }
            Shown::Working => Strip {
                text: "Draft: edit one element at a time; the engine writes the file and records the edit as yours".into(),
                door: Door::EditElement,
            },
        }
    }

    /// The versions the switcher offers, newest first: the working one, then the frozen copies.
    pub fn versions(&self) -> Vec<(Shown, String)> {
        let mut out = vec![(Shown::Working, format!("{} · {}", self.read.version, self.read.status))];
        let mut frozen = self.read.frozen_versions.clone();
        frozen.retain(|v| !(self.read.status == "frozen" && *v == self.read.version));
        frozen.sort_by(|a, b| compare_versions(b, a));
        out.extend(frozen.into_iter().map(|v| (Shown::Frozen(v.clone()), format!("{v} · frozen"))));
        out
    }
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parts(a).cmp(&parts(b))
}

/// One operation of `ir.edit` (`src/core/spec/reviser.ts`, `Patch`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOp {
    Replace {
        at: String,
        yaml: String,
    },
    /// Adds an item to the list at `at`.
    Add {
        at: String,
        yaml: String,
    },
    Remove {
        at: String,
    },
}

impl EditOp {
    pub fn to_json(&self, file: &str) -> Value {
        match self {
            EditOp::Replace { at, yaml } => json!({"file": file, "op": "replace", "at": at, "yaml": yaml}),
            EditOp::Add { at, yaml } => json!({"file": file, "op": "add", "at": at, "yaml": yaml}),
            EditOp::Remove { at } => json!({"file": file, "op": "remove", "at": at, "yaml": ""}),
        }
    }
}

/// The side buffer: the YAML of one element of a draft, as it was and as the person typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementEdit {
    pub address: String,
    pub original: String,
    pub text: String,
}

impl ElementEdit {
    /// Opens the buffer on one element of a draft; `None` for a frozen IR or an address the outline does not have.
    pub fn open(doc: &IrDoc, address: &str) -> Option<Self> {
        if !doc.editable() {
            return None;
        }
        let original = doc.outline.text_of(address)?;
        Some(Self { address: address.into(), text: original.clone(), original })
    }

    pub fn changed(&self) -> bool {
        self.text.trim_end() != self.original.trim_end()
    }

    /// The operations the buffer stands for, or why none can be sent. Nothing is sent for an unchanged buffer, and
    /// a text that is not YAML is said here, before the engine.
    pub fn operations(&self) -> Result<Vec<EditOp>, String> {
        if !self.changed() {
            return Err("nothing changed".into());
        }
        if self.text.trim().is_empty() {
            return Err("the element is empty: use Remove to take it away".into());
        }
        crate::yaml::check(&self.text)?;
        Ok(vec![EditOp::Replace { at: self.address.clone(), yaml: self.text.clone() }])
    }
}

/// What `ir.edit` answered, with `ir.check` run after it (plan 7.5).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditOutcome {
    pub applied: u64,
    pub refused: Vec<String>,
    /// `ir.edit`'s diagnostics, then `ir.check`'s on the same file.
    pub diagnostics: Vec<Diagnostic>,
    pub ok: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Diagnostic {
    pub file: String,
    pub severity: String,
    pub rule_id: String,
    pub message: String,
    pub range: Option<Range>,
}

impl Diagnostic {
    /// The 1-based line, for the margin.
    pub fn line(&self) -> Option<usize> {
        self.range.as_ref().map(|r| r.start.line + 1)
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Range {
    pub start: Position,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Position {
    /// 0-based, as the engine gives it.
    pub line: usize,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Check {
    pub ok: bool,
    pub files: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
}

/// The three levels of a new version, each in one line (plan 7.5), as the engine's checks hold them
/// (`src/core/ir/version.ts`).
pub const LEVELS: [(&str, &str); 3] = [
    ("patch", "Changes no behaviour: the test vectors must stay the same (wording, descriptions)."),
    ("minor", "Keeps everything the current version provides, and may add to it."),
    ("major", "May change or remove what it provides: the files that require it go back to G2."),
];

/// What `ir.bump` answered, with the report's text.
#[derive(Debug, Clone, PartialEq)]
pub struct Bumped {
    pub version: String,
    pub impact: Value,
    pub report: String,
    pub report_text: Option<String>,
}

impl Bumped {
    /// The impact report in lines: the dependents and what to do with each, the implementations, the tests.
    pub fn lines(&self) -> Vec<String> {
        let i = &self.impact;
        let mut out = vec![format!(
            "{} {} → {} ({})",
            i["ir"].as_str().unwrap_or_default(),
            i["from"].as_str().unwrap_or_default(),
            i["to"].as_str().unwrap_or(&self.version),
            i["level"].as_str().unwrap_or_default()
        )];
        for d in i["dependents"].as_array().into_iter().flatten() {
            out.push(format!(
                "Requires it: {} {} ({}): {}",
                d["ir"].as_str().unwrap_or_default(),
                d["version"].as_str().unwrap_or_default(),
                d["status"].as_str().unwrap_or_default(),
                d["action"].as_str().unwrap_or_default()
            ));
        }
        for m in i["implementations"].as_array().into_iter().flatten() {
            out.push(format!("Code: {} in {}", m["target"].as_str().unwrap_or_default(), m["path"].as_str().unwrap_or_default()));
        }
        for t in i["tests"].as_array().into_iter().flatten() {
            out.push(format!("Tests: {}", t.as_str().unwrap_or_default()));
        }
        out
    }
}

/// One place `ir.refs` found.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Reference {
    pub file: String,
    pub ir: String,
    pub path: Vec<Value>,
    pub line: usize,
    pub kind: String,
    pub frozen: bool,
    pub text: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Refs {
    pub ir: String,
    pub element: String,
    pub declaration: Option<Reference>,
    pub references: Vec<Reference>,
}

impl Refs {
    /// The rename's preview (plan 5.2): what will change, what is only told (prose), what is frozen and blocks it.
    pub fn preview(&self) -> RenamePreview {
        let mut p = RenamePreview::default();
        for r in self.declaration.iter().chain(&self.references) {
            match r.kind.as_str() {
                "prose" => p.prose.push(r.clone()),
                _ if r.frozen => p.frozen.push(r.clone()),
                _ => p.changes.push(r.clone()),
            }
        }
        p
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenamePreview {
    pub changes: Vec<Reference>,
    pub prose: Vec<Reference>,
    pub frozen: Vec<Reference>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Renamed {
    pub ir: String,
    pub from: String,
    pub to: String,
    pub files: Vec<String>,
    pub changed: Vec<Value>,
    pub prose: Vec<Reference>,
    pub linked: Vec<String>,
}

/// What the person can do after a refused rename.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameNext {
    OpenNextVersion,
    ChooseAnotherName,
    EditElement,
    KeepTheName,
}

impl RenameNext {
    pub fn label(self) -> &'static str {
        match self {
            RenameNext::OpenNextVersion => "Open next version (major)…",
            RenameNext::ChooseAnotherName => "Choose another name",
            RenameNext::EditElement => "Edit the element instead",
            RenameNext::KeepTheName => "Keep the name",
        }
    }
}

/// A refusal of `ir.rename`, with its own message and next act (plan 7.5, each `rename/*` rule).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameRefusal {
    pub rule: String,
    pub message: String,
    pub next: RenameNext,
    /// The engine's own words.
    pub engine: String,
}

pub fn rename_refusal(rule: &str, engine: &str) -> RenameRefusal {
    let (message, next) = match rule {
        "rename/frozen" => {
            ("A frozen version never changes. Open the next version (major) and rename in the draft.", RenameNext::OpenNextVersion)
        }
        "rename/collision" => ("Another element already has this name.", RenameNext::ChooseAnotherName),
        "rename/ambiguous" => {
            ("The name stands for more than one thing here, so the engine cannot tell which references to change.", RenameNext::EditElement)
        }
        "rename/frozen-dependent" => (
            "A frozen file that requires this IR uses the element, and a frozen file never changes. Open its next version first, or keep the name.",
            RenameNext::KeepTheName,
        ),
        "rename/not-element" => (
            "Only a top-level element can be renamed (a type, an error, an event, a state machine, an operation, a use case, a screen, a hook, an entry or an exit).",
            RenameNext::EditElement,
        ),
        "rename/name" => ("The new name is not a valid ID.", RenameNext::ChooseAnotherName),
        "rename/breaks" => ("The rename would make a check fail, so nothing was written.", RenameNext::ChooseAnotherName),
        _ => ("The engine refused the rename.", RenameNext::KeepTheName),
    };
    RenameRefusal { rule: rule.into(), message: message.into(), next, engine: engine.into() }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RenameError {
    #[error("{}", .0.message)]
    Refused(RenameRefusal),
    #[error(transparent)]
    Act(#[from] ActError),
}

/// One projection of `ir.graph`, with its nodes and edges read from the Mermaid text, for the list the view shows until the
/// canvas of I7 draws it (the owner's choice, 2026-12-14).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Graph {
    pub id: String,
    pub title: String,
    pub diagram: String,
    pub mermaid: String,
    pub nodes: Vec<(String, String)>,
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches(|c| matches!(c, '[' | ']' | '(' | ')' | '{' | '}')).trim().trim_matches('"').to_string()
}

/// Reads nodes and edges from the two Mermaid forms the engine writes: `flowchart` and `stateDiagram-v2`.
pub fn parse_mermaid(text: &str) -> (Vec<(String, String)>, Vec<Edge>) {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for line in text.lines().skip(1).map(str::trim).filter(|l| !l.is_empty()) {
        if let Some((from, rest)) = line.split_once("-->") {
            let rest = rest.trim();
            let (label, to) = if let Some(r) = rest.strip_prefix('|') {
                let (label, to) = r.split_once('|').unwrap_or((r, ""));
                (label.trim().trim_matches('"').to_string(), to.trim().to_string())
            } else if let Some((to, label)) = rest.split_once(':') {
                (label.trim().to_string(), to.trim().to_string())
            } else {
                (String::new(), rest.to_string())
            };
            edges.push(Edge { from: from.trim().to_string(), to, label });
        } else if let Some(i) = line.find(['[', '(', '{']) {
            nodes.push((line[..i].trim().to_string(), unquote(&line[i..])));
        } else if let Some((id, label)) = line.split_once(':') {
            nodes.push((id.trim().to_string(), label.trim().to_string()));
        }
    }
    (nodes, edges)
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct IrFinding {
    pub id: String,
    pub check: Option<String>,
    pub layer: Option<String>,
    pub severity: String,
    pub element: Option<String>,
    pub message: String,
    pub status: Option<String>,
}

impl IrFinding {
    /// The line the finding is shown at in the margin: its element's, or the top of the file when it is of the whole IR.
    pub fn line(&self, doc: &IrDoc) -> usize {
        self.element.as_deref().filter(|e| *e != doc.read.id).and_then(|e| doc.outline.named(e)).map(|e| e.line).unwrap_or(1)
    }

    /// A finding a person may still answer or decide.
    pub fn open(&self) -> bool {
        matches!(self.status.as_deref(), None | Some("open"))
    }
}

/// The IR acts. Each write sends `base`: the version of the IR file the view last read (rule 3.4).
impl Acts {
    pub async fn ir_read(&self, id: &str) -> Result<IrDoc, ActError> {
        let read: IrRead = self.read_as("ir.read", json!({"id": id})).await?;
        Ok(IrDoc::new(read))
    }

    pub async fn ir_markdown(&self, id: &str) -> Result<String, ActError> {
        let read: IrRead = self.read_as("ir.read", json!({"id": id, "view": "markdown"})).await?;
        Ok(read.text)
    }

    /// The same IR showing one of its frozen versions; the working file when `version` is the working one.
    pub async fn ir_show(&self, doc: &IrDoc, shown: &Shown) -> Result<IrDoc, ActError> {
        match shown {
            Shown::Working => self.ir_read(&doc.read.id).await,
            Shown::Frozen(version) => {
                let file = self.call_read("file.read", json!({"path": frozen_copy_path(&doc.read.id, version)})).await?;
                Ok(doc.with_frozen(version, file["text"].as_str().unwrap_or_default().to_string()))
            }
        }
    }

    /// Sends a person's edit of a draft: refused here when the IR shown is not an editable draft, or there is nothing to
    /// send. A refused edit changes nothing, and the caller keeps the buffer as typed.
    pub async fn ir_edit(&self, doc: &IrDoc, ops: &[EditOp]) -> Result<EditOutcome, ActError> {
        if doc.read.status == "frozen" {
            return Err(ActError::Refused(format!(
                "{} {} is frozen: open its next version first, then edit the draft",
                doc.read.id, doc.read.version
            )));
        }
        if doc.shown != Shown::Working {
            return Err(ActError::Refused("an older frozen version is shown: go back to the working file to edit".into()));
        }
        if ops.is_empty() {
            return Err(ActError::Refused("nothing to send".into()));
        }
        let operations: Vec<Value> = ops.iter().map(|o| o.to_json(&doc.read.path)).collect();
        let mut params = json!({"id": doc.read.id, "operations": operations});
        if let Some(base) = &doc.read.file_version {
            params["base"] = json!(base);
        }
        let answer = self.call_write("ir.edit", params).await?;
        let mut outcome = EditOutcome {
            applied: answer["applied"].as_u64().unwrap_or(0),
            refused: strings(&answer["refused"]),
            diagnostics: serde_json::from_value(answer["diagnostics"].clone()).unwrap_or_default(),
            ok: answer["ok"].as_bool().unwrap_or(false),
        };
        if outcome.applied > 0 {
            let check = self.ir_check().await?;
            outcome.diagnostics.extend(check.diagnostics.into_iter().filter(|d| d.file == doc.read.path));
        }
        Ok(outcome)
    }

    pub async fn ir_check(&self) -> Result<Check, ActError> {
        self.read_as("ir.check", json!({})).await
    }

    pub async fn ir_replay(&self, id: Option<&str>) -> Result<Value, ActError> {
        self.call_read("ir.replay", id.map(|i| json!({"id": i})).unwrap_or_else(|| json!({}))).await
    }

    /// Opens the next version of a frozen IR and reads its impact report.
    pub async fn ir_bump(&self, doc: &IrDoc, level: &str) -> Result<Bumped, ActError> {
        if doc.read.status != "frozen" {
            return Err(ActError::Refused(format!("{} {} is a draft: a draft is edited in place", doc.read.id, doc.read.version)));
        }
        if !LEVELS.iter().any(|(l, _)| *l == level) {
            return Err(ActError::Refused(format!("{level} is not a level: patch, minor or major")));
        }
        let mut params = json!({"id": doc.read.id, "level": level});
        if let Some(base) = &doc.read.file_version {
            params["base"] = json!(base);
        }
        let answer = self.call_write("ir.bump", params).await?;
        let report = answer["report"].as_str().unwrap_or_default().to_string();
        let report_text = if report.is_empty() {
            None
        } else {
            self.call_read("file.read", json!({"path": report})).await.ok().and_then(|f| f["text"].as_str().map(String::from))
        };
        Ok(Bumped { version: answer["version"].as_str().unwrap_or_default().into(), impact: answer["impact"].clone(), report, report_text })
    }

    pub async fn ir_refs(&self, id: &str, element: &str) -> Result<Refs, ActError> {
        self.read_as("ir.refs", json!({"id": id, "element": element})).await
    }

    /// Renames a top-level element of the draft shown. Each refusal comes back with its own message and next act.
    pub async fn ir_rename(&self, doc: &IrDoc, element: &str, to: &str) -> Result<Renamed, RenameError> {
        if to.trim().is_empty() || to == element {
            return Err(ActError::Refused("give the new name".into()).into());
        }
        let mut params = json!({"id": doc.read.id, "element": element, "to": to});
        if let Some(base) = &doc.read.file_version {
            params["base"] = json!(base);
        }
        match self.call_write("ir.rename", params).await {
            Ok(answer) => serde_json::from_value(answer)
                .map_err(|e| ActError::Connection(format!("ir.rename: the answer is not what the IDE reads: {e}")).into()),
            Err(ActError::Failed(f)) if f.rule.as_deref().is_some_and(|r| r.starts_with("rename/")) => {
                Err(RenameError::Refused(rename_refusal(f.rule.as_deref().unwrap_or_default(), &f.message)))
            }
            Err(e) => Err(e.into()),
        }
    }

    pub async fn ir_graph(&self, id: &str) -> Result<Vec<Graph>, ActError> {
        let answer = self.call_read("ir.graph", json!({"id": id})).await?;
        Ok(answer["graphs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|g| {
                let mermaid = g["mermaid"].as_str().unwrap_or_default().to_string();
                let (nodes, edges) = parse_mermaid(&mermaid);
                Graph {
                    id: g["id"].as_str().unwrap_or_default().into(),
                    title: g["title"].as_str().unwrap_or_default().into(),
                    diagram: g["diagram"].as_str().unwrap_or_default().into(),
                    mermaid,
                    nodes,
                    edges,
                }
            })
            .collect())
    }

    pub async fn ir_vectors(&self, id: &str) -> Result<Value, ActError> {
        self.call_read("ir.vectors", json!({"id": id})).await
    }

    pub async fn ir_views(&self, id: &str) -> Result<Value, ActError> {
        self.call_read("ir.views", json!({"id": id})).await
    }

    pub async fn ir_findings(&self, id: &str) -> Result<Vec<IrFinding>, ActError> {
        let answer = self.call_read("finding.list", json!({"gate": "G2", "artifact": id})).await?;
        Ok(serde_json::from_value(answer["findings"].clone()).unwrap_or_default())
    }

    /// Accepts or rejects a G2 finding of the IR shown, with evidence (`finding.answer`, based on the IR file's version).
    pub async fn finding_answer(&self, doc: &IrDoc, finding: &str, action: &str, evidence: &str) -> Result<Value, ActError> {
        if !matches!(action, "accept" | "reject") {
            return Err(ActError::Refused(format!("{action} is not an answer: accept or reject")));
        }
        let mut params = json!({"gate": "G2", "artifact": doc.read.id, "id": finding, "action": action});
        if !evidence.trim().is_empty() {
            params["evidence"] = json!(evidence);
        }
        if let Some(base) = &doc.read.file_version {
            params["base"] = json!(base);
        }
        self.call_write("finding.answer", params).await
    }

    /// Upholds or dismisses a G2 finding, with a reason, signed (`finding.decide`). The reason is the person's: never empty.
    pub async fn finding_decide(&self, doc: &IrDoc, finding: &str, action: &str, reason: &str) -> Result<Value, ActError> {
        if !matches!(action, "uphold" | "dismiss") {
            return Err(ActError::Refused(format!("{action} is not a decision: uphold or dismiss")));
        }
        if reason.trim().is_empty() {
            return Err(ActError::Refused("a decision needs your reason".into()));
        }
        let mut params = json!({"gate": "G2", "artifact": doc.read.id, "id": finding, "action": action, "reason": reason});
        if let Some(base) = &doc.read.file_version {
            params["base"] = json!(base);
        }
        self.call_write("finding.decide", params).await
    }

    /// Flow A from a person's edit of a draft (`flow.start {mode: spec, ir}`, plan 7.5 "After edits").
    pub async fn start_from_edit(&self, doc: &IrDoc) -> Result<Value, ActError> {
        if doc.read.status == "frozen" {
            return Err(ActError::Refused("a flow from an edit starts from a draft: open the next version and edit it first".into()));
        }
        self.start(json!({"mode": "spec", "ir": doc.read.id})).await
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(|s| s.as_str().map(String::from).unwrap_or_else(|| s.to_string())).collect()
}

/// The outline as the Structure tab lists it: indent, name, address, line.
pub fn structure(doc: &IrDoc) -> Vec<(usize, String, String, usize)> {
    doc.outline.entries().map(|e| (e.depth, e.name.clone(), e.address.clone(), e.line)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(status: &str, text: &str) -> IrDoc {
        IrDoc::new(IrRead {
            id: "notes.feature".into(),
            version: "0.3.0".into(),
            status: status.into(),
            path: ".sherpa/ir/notes.feature.yaml".into(),
            text: text.into(),
            frozen_versions: vec!["0.1.0".into(), "0.2.0".into()],
            ..Default::default()
        })
    }

    const TEXT: &str = "id: notes.feature\nscreens:\n  - id: NoteList\n    title: Note list\n";

    #[test]
    fn a_frozen_file_is_read_only_with_the_door_to_its_next_version() {
        let d = doc("frozen", TEXT);
        assert!(!d.editable());
        assert_eq!(d.strip().door, Door::OpenNextVersion);
        assert_eq!(d.strip().text, "Read-only: a frozen version never changes");
        assert!(ElementEdit::open(&d, "screens/NoteList").is_none());
        let old = d.with_frozen("0.1.0", TEXT.into());
        assert_eq!(old.strip().door, Door::BackToWorking);
    }

    #[test]
    fn the_switcher_lists_the_working_file_then_older_frozen_versions_newest_first() {
        let d = doc("draft", TEXT);
        let labels: Vec<_> = d.versions().into_iter().map(|(_, l)| l).collect();
        assert_eq!(labels, ["0.3.0 · draft", "0.2.0 · frozen", "0.1.0 · frozen"]);
    }

    #[test]
    fn an_element_edit_becomes_one_replace_operation_at_its_address() {
        let d = doc("draft", TEXT);
        let mut e = ElementEdit::open(&d, "screens/NoteList").unwrap();
        assert_eq!(e.text, "id: NoteList\ntitle: Note list");
        assert_eq!(e.operations(), Err("nothing changed".into()));
        e.text = "id: NoteList\ntitle: All notes".into();
        let ops = e.operations().unwrap();
        assert_eq!(ops, [EditOp::Replace { at: "screens/NoteList".into(), yaml: "id: NoteList\ntitle: All notes".into() }]);
        assert_eq!(
            ops[0].to_json(".sherpa/ir/notes.feature.yaml"),
            json!({"file": ".sherpa/ir/notes.feature.yaml", "op": "replace", "at": "screens/NoteList", "yaml": "id: NoteList\ntitle: All notes"})
        );
        e.text = "id: [NoteList".into();
        assert!(e.operations().unwrap_err().starts_with("this is not YAML"));
    }

    #[test]
    fn every_rename_rule_has_its_own_message_and_next_act() {
        let rules = [
            "rename/frozen",
            "rename/collision",
            "rename/ambiguous",
            "rename/frozen-dependent",
            "rename/not-element",
            "rename/name",
            "rename/breaks",
        ];
        let messages: std::collections::BTreeSet<_> = rules.iter().map(|r| rename_refusal(r, "").message).collect();
        assert_eq!(messages.len(), rules.len());
        assert_eq!(rename_refusal("rename/frozen", "").next, RenameNext::OpenNextVersion);
        assert_eq!(rename_refusal("rename/collision", "").next, RenameNext::ChooseAnotherName);
        assert_eq!(rename_refusal("rename/not-element", "x").engine, "x");
    }

    #[test]
    fn mermaid_flowcharts_and_statecharts_give_nodes_and_edges() {
        let (nodes, edges) = parse_mermaid(
            "flowchart LR\n  NoteList[\"Note list\"]\n  entry_main([\"Main entry\"])\n  entry_main -->|\"opens\"| NoteList\n",
        );
        assert_eq!(nodes, [("NoteList".into(), "Note list".into()), ("entry_main".into(), "Main entry".into())]);
        assert_eq!(edges, [Edge { from: "entry_main".into(), to: "NoteList".into(), label: "opens".into() }]);
        let (nodes, edges) = parse_mermaid("stateDiagram-v2\n  loading: Loading\n  [*] --> loading: initial\n");
        assert_eq!(nodes, [("loading".into(), "Loading".into())]);
        assert_eq!(edges, [Edge { from: "[*]".into(), to: "loading".into(), label: "initial".into() }]);
    }

    #[test]
    fn a_finding_lands_on_its_elements_line_or_the_top_of_the_file() {
        let d = doc("draft", TEXT);
        let f = |e: &str| IrFinding { element: Some(e.into()), ..Default::default() };
        assert_eq!(f("NoteList").line(&d), 3);
        assert_eq!(f("notes.feature").line(&d), 1);
    }
}
