//! The compiled files one run reads: a root file and every provider it reaches (FS-SEM-02).

use std::collections::{BTreeMap, VecDeque};

use sherpa_ir::IrFile;
use sherpa_ir::catalogue::Catalogue;
use sherpa_ir::check::{Compiled, compile};
use sherpa_ir::link::Links;
use sherpa_ir::model::feature::FeatureBody;
use sherpa_ir::project::{Entry, Snapshot};

/// The compiled providers a root reaches, by IR ID, each compiled as its own root.
#[must_use]
pub fn providers<'s>(
    snapshot: &'s Snapshot,
    links: &'s Links<'s>,
    root: &Entry,
) -> BTreeMap<String, Compiled<'s>> {
    let mut out = BTreeMap::new();
    let mut queue: VecDeque<String> = VecDeque::from([root.ir.header().id.clone()]);
    while let Some(id) = queue.pop_front() {
        for resolution in links.of(&id).into_iter().flat_map(BTreeMap::values) {
            let provider = resolution.provider;
            let pid = provider.ir.header().id.clone();
            if pid != root.ir.header().id && !out.contains_key(&pid) {
                out.insert(pid.clone(), compile(snapshot, links, provider));
                queue.push_back(pid);
            }
        }
    }
    out
}

/// The path of a feature's catalogue asset, relative to the project root.
#[must_use]
pub fn catalogue_path(entry: &Entry) -> Option<&str> {
    let IrFile::Feature(f) = &entry.ir else {
        return None;
    };
    let id = &f.body.strings.as_ref()?.catalog;
    entry
        .ir
        .header()
        .assets
        .iter()
        .find(|a| &a.meta.id == id)
        .map(|a| a.path.as_str())
}

/// What a run reads.
#[derive(Clone, Copy)]
pub struct Program<'p> {
    /// The root file, compiled.
    pub root: &'p Compiled<'p>,
    /// Its providers, compiled, by IR ID.
    pub files: &'p BTreeMap<String, Compiled<'p>>,
    /// The root's string catalogue, when it is a feature that has one.
    pub catalogue: Option<&'p Catalogue>,
}

impl<'p> Program<'p> {
    /// The root's entry.
    #[must_use]
    pub const fn entry(&self) -> &'p Entry {
        self.root.typing.root()
    }

    /// The root's IR ID.
    #[must_use]
    pub fn id(&self) -> &'p str {
        &self.entry().ir.header().id
    }

    /// The root's feature body, when it is a feature.
    #[must_use]
    pub const fn feature(&self) -> Option<&'p FeatureBody> {
        match &self.entry().ir {
            IrFile::Feature(f) => Some(&f.body),
            _ => None,
        }
    }

    /// A compiled file of the program, the root included.
    #[must_use]
    pub fn file(&self, id: &str) -> Option<&'p Compiled<'p>> {
        if id == self.id() {
            Some(self.root)
        } else {
            self.files.get(id)
        }
    }
}

/// What a journey reads: the composition and each composed feature by alias (FS-SEM-59).
#[derive(Clone)]
pub struct JourneyProgram<'p> {
    /// The composition, compiled with its providers.
    pub composition: Program<'p>,
    /// Each composed feature's program, by the composition's alias, in written order.
    pub features: Vec<(String, Program<'p>)>,
}

impl JourneyProgram<'_> {
    /// The composition's body.
    #[must_use]
    pub const fn body(&self) -> Option<&sherpa_ir::model::composition::CompositionBody> {
        match &self.composition.entry().ir {
            IrFile::Composition(c) => Some(&c.body),
            _ => None,
        }
    }
}
