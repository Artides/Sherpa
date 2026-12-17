//! Loading the records: read strictly, validate against the generated schema, deserialize, and
//! compare with the canonical form (FS-BRIEF-08, FS-BRIEF-09). Loading is a read: it writes nothing.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use sherpa_base::{Diagnostic, RuleId, Span};
use sherpa_text::Node;

use crate::check::{self, Context};
use crate::id::LinkId;
use crate::model::{Brief, Conventions, DecisionLog, Link, LinkKind};
use crate::schema::{self, Record};
use crate::write::{self, BRIEFS_DIR, WriteError};

/// A committed record whose bytes are not the canonical form of its data ([01-records.md] FS-REC-07).
pub const NOT_CANONICAL: RuleId = RuleId::new("record/not-canonical");
/// A record that validated but did not deserialize (the schema and the type disagree).
pub const DESERIALIZE: RuleId = RuleId::new("record/deserialize");
/// A file that could not be read.
pub const UNREADABLE: RuleId = RuleId::new("record/unreadable");

/// What reading one record gave.
#[derive(Debug, Clone)]
pub struct Read<T> {
    /// The value, when the text read, validated and deserialized. It may still carry
    /// `record/not-canonical`; a value with any error diagnostic is not input to any step.
    pub value: Option<T>,
    /// The tree read, to locate later diagnostics.
    pub tree: Option<Node>,
    /// What was found.
    pub diagnostics: Vec<Diagnostic>,
}

impl<T> Read<T> {
    /// The span of the value at `pointer`, or of its key.
    #[must_use]
    pub fn locate(&self, pointer: &str) -> Option<Span> {
        let tree = self.tree.as_ref()?;
        tree.at_pointer(pointer)
            .map(|n| n.span)
            .or_else(|| tree.key_at_pointer(pointer).map(|k| k.span))
    }
}

/// Reads the text of a record of kind `record`; `path` is put on the diagnostics.
#[must_use]
pub fn read<T: DeserializeOwned + Serialize>(text: &str, path: &str, record: Record) -> Read<T> {
    let source = sherpa_text::read(text, path);
    let mut out = Read {
        value: None,
        tree: source.root,
        diagnostics: source.diagnostics,
    };
    let Some(tree) = &out.tree else {
        if out.diagnostics.is_empty() {
            out.diagnostics.push(
                Diagnostic::error(sherpa_text_syntax())
                    .at(path, None)
                    .with("reason", "empty file"),
            );
        }
        return out;
    };
    if !out.diagnostics.is_empty() {
        return out;
    }
    let data = tree.to_json();
    let failures = schema::validator(record).map_or_else(
        || {
            vec![(
                String::new(),
                "schema".to_owned(),
                vec![(
                    "reason".to_owned(),
                    "the schema does not compile".to_owned(),
                )],
            )]
        },
        |v| sherpa_ir::load::validate_with(v, &data),
    );
    for (pointer, keyword, params) in failures {
        let span = out.locate(&pointer);
        let mut d = Diagnostic::error(RuleId::owned(format!("schema/{keyword}")))
            .at(path, span)
            .pointer(pointer);
        for (k, v) in params {
            d = d.with(k, v);
        }
        out.diagnostics.push(d);
    }
    if !out.diagnostics.is_empty() {
        return out;
    }
    match serde_json::from_value::<T>(data) {
        Ok(value) => {
            if write::to_text(&value).ok().as_deref() != Some(text) {
                out.diagnostics
                    .push(Diagnostic::error(NOT_CANONICAL).at(path, None));
            }
            out.value = Some(value);
        }
        Err(e) => out.diagnostics.push(
            Diagnostic::error(DESERIALIZE)
                .at(path, out.tree.as_ref().map(|t| t.span))
                .with("reason", e.to_string()),
        ),
    }
    out
}

const fn sherpa_text_syntax() -> RuleId {
    RuleId::new("yaml/syntax")
}

/// Reads a link and runs its own checks: `link/numbering` and `link/kind` (FS-BRIEF-08).
#[must_use]
pub fn read_link(text: &str, path: &str) -> Read<Link> {
    let mut out = read::<Link>(text, path, Record::Link);
    if let Some(link) = &out.value {
        let found = check::link(link);
        let located: Vec<Diagnostic> = found
            .into_iter()
            .map(|d| {
                let span = d.pointer.as_deref().and_then(|p| out.locate(p));
                d.at(path, span)
            })
            .collect();
        out.diagnostics.extend(located);
    }
    out
}

/// Reads a decision log.
#[must_use]
pub fn read_decisions(text: &str, path: &str) -> Read<DecisionLog> {
    read(text, path, Record::Decisions)
}

/// Reads the conventions.
#[must_use]
pub fn read_conventions(text: &str, path: &str) -> Read<Conventions> {
    read(text, path, Record::Conventions)
}

/// What loading a brief and its chain gave.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// The brief, when it read and deserialized.
    pub brief: Option<Brief>,
    /// The links of its chain that read, in chain order.
    pub links: Vec<Link>,
    /// Every diagnostic of the brief and its links.
    pub diagnostics: Vec<Diagnostic>,
}

impl Loaded {
    /// The brief, when nothing was found: only such a brief is input to a step (FS-BRIEF-08).
    #[must_use]
    pub fn usable(&self) -> Option<&Brief> {
        self.brief.as_ref().filter(|_| self.diagnostics.is_empty())
    }
}

/// Loads brief `id` and the links of its chain, reading files through `read_file` (a
/// project-relative path to its text, `None` when there is no such file), and runs every check of
/// FS-BRIEF-08. Writes nothing.
#[must_use]
pub fn load_with(
    id: &str,
    context: &Context,
    read_file: &dyn Fn(&str) -> Option<String>,
) -> Loaded {
    let path = write::brief_path(id);
    let Some(text) = read_file(&path) else {
        return Loaded {
            brief: None,
            links: Vec::new(),
            diagnostics: vec![Diagnostic::error(UNREADABLE).at(path, None)],
        };
    };
    let read_brief = read::<Brief>(&text, &path, Record::Brief);
    let mut diagnostics = read_brief.diagnostics.clone();
    let Some(brief) = read_brief.value.clone() else {
        return Loaded {
            brief: None,
            links: Vec::new(),
            diagnostics,
        };
    };
    let mut links = Vec::new();
    let mut missing = Vec::new();
    for (i, item) in brief.chain.iter().enumerate() {
        let link_path = write::link_path(&item.link, item.kind);
        match read_file(&link_path) {
            None => missing.push(i),
            Some(text) => {
                let read_link = read_link(&text, &link_path);
                diagnostics.extend(read_link.diagnostics);
                if let Some(link) = read_link.value {
                    links.push(link);
                }
            }
        }
    }
    for d in check::brief(&brief, &links, &missing, context) {
        let span = d.pointer.as_deref().and_then(|p| read_brief.locate(p));
        diagnostics.push(match d.file {
            Some(_) => d,
            None => d.at(path.clone(), span),
        });
    }
    if brief.id != id {
        diagnostics.push(
            Diagnostic::error(check::BRIEF_ID)
                .at(path.clone(), read_brief.locate("/id"))
                .pointer("/id")
                .with("file", id),
        );
    }
    Loaded {
        brief: Some(brief),
        links,
        diagnostics,
    }
}

/// Loads brief `id` of the project at `root` (FS-BRIEF-08). A read: no file changes.
#[must_use]
pub fn load(root: &Path, id: &str, context: &Context) -> Loaded {
    load_with(id, context, &|path| {
        std::fs::read_to_string(root.join(path)).ok()
    })
}

/// The link files of brief `brief` in the project at `root`, by link ID: their kind as named.
///
/// # Errors
///
/// [`WriteError::Io`] when the folder exists but cannot be read.
pub fn link_files(root: &Path, brief: &str) -> Result<BTreeMap<LinkId, LinkKind>, WriteError> {
    let dir = root.join(BRIEFS_DIR);
    let mut out = BTreeMap::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(WriteError::Io(dir.display().to_string(), e)),
    };
    for entry in entries {
        let entry = entry.map_err(|e| WriteError::Io(dir.display().to_string(), e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".yaml") else {
            continue;
        };
        let mut parts = stem.rsplitn(3, '.');
        let (Some(kind), Some(n), Some(owner)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let kind = match kind {
            "functional" => LinkKind::Functional,
            "architecture" => LinkKind::Architecture,
            "clarify" => LinkKind::Clarify,
            "amendment" => LinkKind::Amendment,
            _ => continue,
        };
        if owner != brief {
            continue;
        }
        if let Ok(id) = format!("{owner}.{n}").parse::<LinkId>() {
            out.insert(id, kind);
        }
    }
    Ok(out)
}
