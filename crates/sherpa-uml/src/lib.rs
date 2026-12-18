//! UML diagrams of the IR (spec 15, plan §7): a typed model with stable IDs and purpose-tagged
//! hashes and no geometry; the mappers D1–D11 from the IR (and a brief) to that model; PlantUML and
//! Mermaid exports; the outline and the storyboards; and the checks behind layout positions. Every
//! function here is a pure read: it writes nothing and takes no lock.

pub mod activity;
pub mod build;
pub mod class;
pub mod component;
pub mod error;
pub mod layout;
pub mod model;
pub mod outline;
pub mod path;
pub mod rules;
pub mod state;
pub mod storyboard;
pub mod text;
pub mod trace;
pub mod usecase;

use std::path::Path;

use serde::Serialize;
use sherpa_base::Diagnostic;
use sherpa_base::hash::Hash;
use sherpa_ir::IrFile;
use sherpa_ir::link::Links;
use sherpa_ir::project::{Entry, IR_DIR, Snapshot};
use sherpa_ir::version::Version;
use sherpa_sem::scenarios::Prepared;
use sherpa_sem::walks::Walks;

pub use error::UmlError;
pub use model::{Diagram, DiagramKind, Subject};
pub use outline::Outline;
pub use storyboard::Storyboard;
pub use text::{Format, Text, export};
pub use trace::{TraceInput, TraceUnit};

/// A diagram in the list: what a client needs to decide whether to ask for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramRef {
    /// Its ID.
    pub id: String,
    /// What it draws.
    pub kind: DiagramKind,
    /// Its title.
    pub title: String,
    /// What it is about.
    pub subject: Subject,
    /// Its hash.
    pub hash: Hash,
}

impl From<&Diagram> for DiagramRef {
    fn from(d: &Diagram) -> Self {
        Self {
            id: d.id.clone(),
            kind: d.kind,
            title: d.title.clone(),
            subject: d.subject.clone(),
            hash: d.hash,
        }
    }
}

/// A file of the working snapshot that did not load, with what loading found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    /// The IR ID.
    pub ir: String,
    /// The diagnostics of its file.
    pub diagnostics: Vec<Diagnostic>,
}

/// What `ir.diagrams` answers (FS-UML-19).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listing {
    /// The diagrams, in FS-UML-02's order.
    pub diagrams: Vec<DiagramRef>,
    /// The files that did not load.
    pub problems: Vec<Problem>,
}

/// What `ir.diagram` answers (FS-UML-19): the diagram, or that the client's copy is current.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Fetched {
    /// The diagram.
    Diagram(Box<Diagram>),
    /// The diagram's hash equals the one the client knows.
    Unchanged {
        /// Always `true`.
        unchanged: bool,
        /// The current hash.
        hash: Hash,
    },
}

/// `diagram`, or `{unchanged: true, hash}` when `known` equals its hash (FS-UML-19).
#[must_use]
pub fn fetched(diagram: Diagram, known: Option<&Hash>) -> Fetched {
    if known == Some(&diagram.hash) {
        Fetched::Unchanged {
            unchanged: true,
            hash: diagram.hash,
        }
    } else {
        Fetched::Diagram(Box::new(diagram))
    }
}

/// The order of IR kinds in FS-UML-02's table.
const fn kind_rank(ir: &IrFile) -> u8 {
    match ir {
        IrFile::Domain(_) => 0,
        IrFile::Port(_) => 1,
        IrFile::Feature(_) => 2,
        IrFile::Composition(_) => 3,
    }
}

/// The project a read draws from: the snapshot, its links, the project folder (for the string
/// catalogues a scenario's labels read) and the trace inputs of its briefs.
#[derive(Clone, Copy)]
pub struct Project<'s> {
    /// The project snapshot.
    pub snapshot: &'s Snapshot,
    /// Its links.
    pub links: &'s Links<'s>,
    /// The project folder.
    pub root: Option<&'s Path>,
    /// One per brief: its entries and the units generated from its elements.
    pub briefs: &'s [TraceInput],
}

impl<'s> Project<'s> {
    /// A project with no brief.
    #[must_use]
    pub const fn new(snapshot: &'s Snapshot, links: &'s Links<'s>, root: Option<&'s Path>) -> Self {
        Self {
            snapshot,
            links,
            root,
            briefs: &[],
        }
    }

    /// The working file `ir`, or its frozen copy at `version` (FS-UML-20).
    ///
    /// # Errors
    ///
    /// [`UmlError::UnknownSubject`] when no file has that ID; [`UmlError::VersionUnknown`] when it
    /// never had that version.
    pub fn entry(&self, ir: &str, version: Option<Version>) -> Result<&'s Entry, UmlError> {
        let known = self.snapshot.working.contains_key(ir) || self.snapshot.frozen.contains_key(ir);
        if !known {
            return Err(UmlError::UnknownSubject(ir.to_owned()));
        }
        match version {
            None => self
                .snapshot
                .working
                .get(ir)
                .ok_or_else(|| UmlError::UnknownSubject(ir.to_owned())),
            Some(v) => self
                .snapshot
                .at(ir, v)
                .ok_or_else(|| UmlError::VersionUnknown {
                    ir: ir.to_owned(),
                    version: v.to_string(),
                }),
        }
    }

    fn brief(&self, subject: &str) -> Option<&'s TraceInput> {
        let name = subject.strip_prefix("brief:")?;
        self.briefs.iter().find(|b| b.brief == name)
    }

    /// Every diagram of the file `entry`, in FS-UML-02's order.
    #[must_use]
    pub fn diagrams_of_entry(&self, entry: &Entry) -> Vec<Diagram> {
        let mut out = Vec::new();
        match &entry.ir {
            IrFile::Domain(_) => {
                out.extend(class::domain(entry, self.links));
                out.extend(state::machines(entry));
            }
            IrFile::Port(_) => {
                out.extend(class::port(entry, self.links));
                out.extend(state::machines(entry));
            }
            IrFile::Feature(f) => {
                out.extend(state::machines(entry));
                out.extend(activity::activities(entry));
                let prepared = Prepared::new(self.snapshot, self.links, entry, self.root);
                let prog = prepared.program();
                for s in &f.body.scenarios {
                    out.extend(activity::sequence(&prog, &s.meta.id, None));
                }
                out.extend(state::navigation(entry));
                out.extend(usecase::use_cases(entry, self.links));
            }
            IrFile::Composition(_) => {
                out.extend(component::components(entry));
                out.extend(component::deployment(entry, self.links));
                out.extend(component::packages(entry, self.snapshot));
            }
        }
        out
    }

    /// Every diagram of a subject (an IR ID, at `version` when given, or `brief:<name>`).
    ///
    /// # Errors
    ///
    /// As [`Project::entry`]; [`UmlError::UnknownSubject`] for a brief the project has no input for.
    pub fn diagrams_of(
        &self,
        subject: &str,
        version: Option<Version>,
    ) -> Result<Vec<Diagram>, UmlError> {
        if subject.starts_with("brief:") {
            let input = self
                .brief(subject)
                .ok_or_else(|| UmlError::UnknownSubject(subject.to_owned()))?;
            return Ok(vec![trace::trace(self.snapshot, input)]);
        }
        let entry = self.entry(subject, version)?;
        Ok(self.diagrams_of_entry(entry))
    }

    /// The files of the working snapshot that did not load, with their diagnostics.
    fn problems(&self, only: Option<&str>) -> Vec<Problem> {
        self.snapshot
            .invalid
            .iter()
            .filter(|id| only.is_none_or(|o| o == id.as_str()))
            .map(|id| {
                let path = format!("{IR_DIR}/{id}.yaml");
                Problem {
                    ir: id.clone(),
                    diagnostics: self
                        .snapshot
                        .diagnostics
                        .iter()
                        .filter(|d| d.file.as_deref() == Some(path.as_str()))
                        .cloned()
                        .collect(),
                }
            })
            .collect()
    }

    /// `ir.diagrams`: the diagrams of the project, or of one subject, in FS-UML-02's order (domain
    /// files, ports, features, compositions, each by ID, then the briefs), with the files that did
    /// not load.
    ///
    /// # Errors
    ///
    /// As [`Project::diagrams_of`], for a subject that names neither a file nor a brief.
    pub fn list(
        &self,
        subject: Option<&str>,
        version: Option<Version>,
    ) -> Result<Listing, UmlError> {
        let problems = self.problems(subject);
        let diagrams = match subject {
            Some(_) if !problems.is_empty() => Vec::new(),
            Some(s) => self.diagrams_of(s, version)?,
            None => {
                let mut files: Vec<&Entry> = self.snapshot.working.values().collect();
                files.sort_by(|a, b| {
                    (kind_rank(&a.ir), &a.ir.header().id)
                        .cmp(&(kind_rank(&b.ir), &b.ir.header().id))
                });
                let mut out: Vec<Diagram> = files
                    .into_iter()
                    .flat_map(|e| self.diagrams_of_entry(e))
                    .collect();
                out.extend(self.briefs.iter().map(|b| trace::trace(self.snapshot, b)));
                out
            }
        };
        Ok(Listing {
            diagrams: diagrams.iter().map(DiagramRef::from).collect(),
            problems,
        })
    }

    /// One diagram by its ID, at `version` when given. A walk's sequence, which is not listed, is
    /// served here (Q-UML-5): from `walks` when given (a frozen version's stored walks), else from
    /// the walks computed in memory.
    ///
    /// # Errors
    ///
    /// [`UmlError::UnknownDiagram`] when the ID names no diagram; as [`Project::entry`] for its
    /// subject and version.
    pub fn diagram(
        &self,
        id: &str,
        version: Option<Version>,
        walks: Option<&Walks>,
    ) -> Result<Diagram, UmlError> {
        let unknown = || UmlError::UnknownDiagram(id.to_owned());
        let (subject, rest) = id.split_once('#').ok_or_else(unknown)?;
        if subject.starts_with("brief:") {
            let input = self.brief(subject).ok_or_else(unknown)?;
            let d = trace::trace(self.snapshot, input);
            return if d.id == id { Ok(d) } else { Err(unknown()) };
        }
        let entry = match self.entry(subject, version) {
            Err(UmlError::UnknownSubject(_)) => return Err(unknown()),
            other => other?,
        };
        if let Some(d) = self
            .diagrams_of_entry(entry)
            .into_iter()
            .find(|d| d.id == id)
        {
            return Ok(d);
        }
        let run = rest
            .strip_prefix(DiagramKind::Sequence.word())
            .and_then(|r| r.strip_prefix('/'))
            .ok_or_else(unknown)?;
        let prepared = Prepared::new(self.snapshot, self.links, entry, self.root);
        let prog = prepared.program();
        let computed;
        let walks = if walks.is_some() {
            walks
        } else {
            computed = sherpa_sem::walks::walks(&prog);
            computed.as_ref()
        };
        activity::sequence(&prog, run, walks).ok_or_else(unknown)
    }

    /// `ir.diagram`: the diagram, or `{unchanged: true, hash}` when `known` is its hash.
    ///
    /// # Errors
    ///
    /// As [`Project::diagram`].
    pub fn fetch(
        &self,
        id: &str,
        known: Option<&Hash>,
        version: Option<Version>,
    ) -> Result<Fetched, UmlError> {
        self.diagram(id, version, None).map(|d| fetched(d, known))
    }

    /// `ir.outline` (FS-UML-25).
    ///
    /// # Errors
    ///
    /// As [`Project::entry`].
    pub fn outline(&self, ir: &str, version: Option<Version>) -> Result<Outline, UmlError> {
        self.entry(ir, version).map(outline::outline)
    }

    /// `ir.storyboard` (FS-UML-26, FS-UML-27): a feature's frames and navigation, or a composition's
    /// frames across its features. `walks` are a frozen feature's stored walks; without them they
    /// are computed in memory.
    ///
    /// # Errors
    ///
    /// As [`Project::entry`]; [`UmlError::UnknownSubject`] for a domain or port file, which has no
    /// storyboard.
    pub fn storyboard(
        &self,
        ir: &str,
        version: Option<Version>,
        walks: Option<&Walks>,
    ) -> Result<Storyboard, UmlError> {
        let entry = self.entry(ir, version)?;
        storyboard::feature(self.snapshot, self.links, entry, self.root, walks)
            .map(Storyboard::Feature)
            .or_else(|| {
                storyboard::composition(self.snapshot, self.links, entry, self.root)
                    .map(Storyboard::Composition)
            })
            .ok_or_else(|| UmlError::UnknownSubject(ir.to_owned()))
    }
}
