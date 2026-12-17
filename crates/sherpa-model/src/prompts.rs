//! The engine's prompt files, built into the binary and versioned by their bytes (FS-MODEL-16).

use serde::Serialize;
use sherpa_base::{Hash, Hashed, hash_of};

use crate::role::Role;

/// One prompt file.
#[derive(Clone, Copy, Debug)]
pub struct PromptFile {
    /// Its name under `prompts/`.
    pub name: &'static str,
    /// Its text.
    pub text: &'static str,
}

#[derive(Serialize)]
struct Bytes<'a>(&'a str);

impl Hashed for Bytes<'_> {
    const PURPOSE: &'static str = "prompt-file/1";
}

impl PromptFile {
    /// The file's version: the value hash of its text.
    #[must_use]
    pub fn version(&self) -> Hash {
        // A string always has a canonical form; the fallback is never taken.
        hash_of(&Bytes(self.text)).unwrap_or_else(|_| Hash::of_bytes(self.text.as_bytes()))
    }
}

/// The prompt files and which roles use them, in order.
#[derive(Clone, Copy, Debug)]
pub struct Registry {
    /// The files.
    pub files: &'static [PromptFile],
    /// Each role's files, by name, in the order they enter its system part.
    pub roles: &'static [(Role, &'static [&'static str])],
}

/// The engine's registry. Milestones M6–M8 fill it as they write each role's instructions.
pub const ENGINE: Registry = Registry {
    files: &[],
    roles: &[],
};

/// A fault of a registry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RegistryFault {
    /// A role names a file that does not exist.
    Missing(Role, &'static str),
    /// A file no role uses.
    Unused(&'static str),
}

impl Registry {
    /// The registry's faults; none for a sound registry.
    #[must_use]
    pub fn faults(&self) -> Vec<RegistryFault> {
        let mut out = Vec::new();
        for (role, names) in self.roles {
            for name in *names {
                if !self.files.iter().any(|f| f.name == *name) {
                    out.push(RegistryFault::Missing(*role, name));
                }
            }
        }
        for f in self.files {
            if !self.roles.iter().any(|(_, names)| names.contains(&f.name)) {
                out.push(RegistryFault::Unused(f.name));
            }
        }
        out
    }

    /// The files of `role` with their versions, in order.
    #[must_use]
    pub fn of(&self, role: Role) -> Vec<(PromptFile, Hash)> {
        self.roles
            .iter()
            .filter(|(r, _)| *r == role)
            .flat_map(|(_, names)| names.iter())
            .filter_map(|n| self.files.iter().find(|f| f.name == *n))
            .map(|f| (*f, f.version()))
            .collect()
    }
}
