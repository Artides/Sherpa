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
    /// Each role's files, by name. A role that makes several kinds of check (the verifier) lists
    /// every file its checks use; each call names the files of its check (see [`Registry::file`]).
    pub roles: &'static [(Role, &'static [&'static str])],
}

/// The engine's registry. Milestones M6–M8 fill it as they write each role's instructions.
pub const ENGINE: Registry = Registry {
    files: &[
        PromptFile {
            name: "g1-contradictions.md",
            text: include_str!("../prompts/g1-contradictions.md"),
        },
        PromptFile {
            name: "g1-trace.md",
            text: include_str!("../prompts/g1-trace.md"),
        },
        PromptFile {
            name: "g1-harmonise.md",
            text: include_str!("../prompts/g1-harmonise.md"),
        },
        PromptFile {
            name: "interviewer-functional.md",
            text: include_str!("../prompts/interviewer-functional.md"),
        },
        PromptFile {
            name: "interviewer-architecture.md",
            text: include_str!("../prompts/interviewer-architecture.md"),
        },
        PromptFile {
            name: "read-back.md",
            text: include_str!("../prompts/read-back.md"),
        },
        PromptFile {
            name: "brief-writer.md",
            text: include_str!("../prompts/brief-writer.md"),
        },
        PromptFile {
            name: "brief-delta-writer.md",
            text: include_str!("../prompts/brief-delta-writer.md"),
        },
        PromptFile {
            name: "architect.md",
            text: include_str!("../prompts/architect.md"),
        },
        PromptFile {
            name: "ir-semantics.md",
            text: include_str!("../prompts/ir-semantics.md"),
        },
        PromptFile {
            name: "ir-writer-clarify.md",
            text: include_str!("../prompts/ir-writer-clarify.md"),
        },
        PromptFile {
            name: "ir-writer.md",
            text: include_str!("../prompts/ir-writer.md"),
        },
        PromptFile {
            name: "ir-writer-repair.md",
            text: include_str!("../prompts/ir-writer-repair.md"),
        },
        PromptFile {
            name: "ir-reviser.md",
            text: include_str!("../prompts/ir-reviser.md"),
        },
        PromptFile {
            name: "scenario-writer.md",
            text: include_str!("../prompts/scenario-writer.md"),
        },
        PromptFile {
            name: "g2-fact.md",
            text: include_str!("../prompts/g2-fact.md"),
        },
        PromptFile {
            name: "g2-rule.md",
            text: include_str!("../prompts/g2-rule.md"),
        },
        PromptFile {
            name: "g2-coverage.md",
            text: include_str!("../prompts/g2-coverage.md"),
        },
        PromptFile {
            name: "g2-trace.md",
            text: include_str!("../prompts/g2-trace.md"),
        },
        PromptFile {
            name: "g2-probe.md",
            text: include_str!("../prompts/g2-probe.md"),
        },
        PromptFile {
            name: "g2-blind.md",
            text: include_str!("../prompts/g2-blind.md"),
        },
        PromptFile {
            name: "g2-intent.md",
            text: include_str!("../prompts/g2-intent.md"),
        },
        PromptFile {
            name: "g2-risk.md",
            text: include_str!("../prompts/g2-risk.md"),
        },
        PromptFile {
            name: "g3-skill.md",
            text: include_str!("../prompts/g3-skill.md"),
        },
        PromptFile {
            name: "g3-risk.md",
            text: include_str!("../prompts/g3-risk.md"),
        },
        PromptFile {
            name: "evaluator.md",
            text: include_str!("../prompts/evaluator.md"),
        },
        PromptFile {
            name: "diff-reader.md",
            text: include_str!("../prompts/diff-reader.md"),
        },
        PromptFile {
            name: "cross-platform.md",
            text: include_str!("../prompts/cross-platform.md"),
        },
        PromptFile {
            name: "implementer.md",
            text: include_str!("../prompts/implementer.md"),
        },
        PromptFile {
            name: "implementer-repair.md",
            text: include_str!("../prompts/implementer-repair.md"),
        },
    ],
    roles: &[
        (
            Role::Verifier,
            &[
                "g1-contradictions.md",
                "g1-trace.md",
                "g2-fact.md",
                "g2-rule.md",
                "g2-coverage.md",
                "g2-trace.md",
                "g3-skill.md",
            ],
        ),
        (Role::Probe, &["g2-probe.md"]),
        (Role::BlindScenarioJudge, &["g2-blind.md"]),
        (Role::IntentJudge, &["g2-intent.md"]),
        (Role::HighRiskReviewer, &["g2-risk.md", "g3-risk.md"]),
        (Role::Evaluator, &["evaluator.md"]),
        (Role::DiffReader, &["diff-reader.md", "cross-platform.md"]),
        (Role::HarmoniseJudge, &["g1-harmonise.md"]),
        (
            Role::Interviewer,
            &[
                "interviewer-functional.md",
                "interviewer-architecture.md",
                "read-back.md",
                "brief-writer.md",
                "brief-delta-writer.md",
            ],
        ),
        (Role::Architect, &["architect.md"]),
        (
            Role::IrWriter,
            &[
                "ir-writer-clarify.md",
                "ir-writer.md",
                "ir-writer-repair.md",
                "ir-semantics.md",
            ],
        ),
        (Role::IrReviser, &["ir-reviser.md", "ir-semantics.md"]),
        (
            Role::ScenarioWriter,
            &["scenario-writer.md", "ir-semantics.md"],
        ),
        (
            Role::Implementer,
            &["implementer.md", "implementer-repair.md"],
        ),
        (
            Role::EscalationImplementer,
            &["implementer.md", "implementer-repair.md"],
        ),
    ],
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

    /// The file `name` with its version, when the registry holds it.
    #[must_use]
    pub fn file(&self, name: &str) -> Option<(PromptFile, Hash)> {
        self.files
            .iter()
            .find(|f| f.name == name)
            .map(|f| (*f, f.version()))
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
