//! Mutants a person declared equivalent (04 FS-SEM-36, 08 FS-FLOW-25):
//! `.sherpa/mutants/<ir>.yaml`, one record per file, each declaration bound to one version.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sherpa_base::{Hash, RuleId};
use sherpa_sem::mutants::Declaration;

use super::GateError;
use super::records::{read_yaml, write_yaml};

/// A declaration with no reason (exit 5).
pub const REASON: RuleId = RuleId::new("mutant/reason");

/// The folder of the records.
pub const MUTANTS_DIR: &str = ".sherpa/mutants";

/// The record of a file's declarations.
#[must_use]
pub fn path(ir: &str) -> String {
    format!("{MUTANTS_DIR}/{ir}.yaml")
}

/// One declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Declared {
    /// The mutant.
    pub mutant: String,
    /// The version of the file it holds for; another version's declaration is void.
    pub version: String,
    /// Why it changes nothing a person can see.
    pub reason: String,
    /// Who declared it.
    pub by: String,
    /// When.
    pub at: String,
    /// The hash of the packet the act was given on.
    pub packet: Hash,
}

/// The record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutantsRecord {
    /// The file.
    pub ir: String,
    /// The declarations, oldest first.
    #[serde(default)]
    pub declarations: Vec<Declared>,
}

/// The declarations of `ir`; none when the record is absent.
///
/// # Errors
///
/// [`GateError::Record`] when the record exists and does not read.
pub fn read(root: &Path, ir: &str) -> Result<Vec<Declared>, GateError> {
    Ok(read_yaml::<MutantsRecord>(root, &path(ir))?.map_or_else(Vec::new, |r| r.declarations))
}

/// Adds `new` to the record of `ir`; a later declaration of the same mutant and version
/// replaces the earlier one.
///
/// # Errors
///
/// [`GateError`] when the record does not read or cannot be written.
pub fn declare(root: &Path, ir: &str, new: Vec<Declared>) -> Result<(), GateError> {
    let mut declarations = read(root, ir)?;
    for d in new {
        declarations.retain(|x| !(x.mutant == d.mutant && x.version == d.version));
        declarations.push(d);
    }
    write_yaml(
        root,
        &path(ir),
        &MutantsRecord {
            ir: ir.to_owned(),
            declarations,
        },
    )
}

/// The declarations as the mutation report reads them.
#[must_use]
pub fn for_report(declared: &[Declared]) -> Vec<Declaration> {
    declared
        .iter()
        .map(|d| Declaration {
            mutant: d.mutant.clone(),
            version: d.version.clone(),
            reason: d.reason.clone(),
            by: d.by.clone(),
        })
        .collect()
}
