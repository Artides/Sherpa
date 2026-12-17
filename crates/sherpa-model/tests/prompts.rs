//! Prompt files (FS-MODEL-16).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sherpa_model::Role;
use sherpa_model::prompts::{ENGINE, PromptFile, Registry, RegistryFault};

const BROKEN: Registry = Registry {
    files: &[PromptFile {
        name: "orphan.md",
        text: "x",
    }],
    roles: &[(Role::Verifier, &["missing.md"])],
};

// spec: FS-MODEL-16
#[test]
fn fs_model_16_every_prompt_belongs_to_a_role() {
    assert_eq!(ENGINE.faults(), []);
    assert_eq!(
        BROKEN.faults(),
        [
            RegistryFault::Missing(Role::Verifier, "missing.md"),
            RegistryFault::Unused("orphan.md")
        ]
    );
}

const A: Registry = Registry {
    files: &[PromptFile {
        name: "check.md",
        text: "Check the fact.",
    }],
    roles: &[
        (Role::Verifier, &["check.md"]),
        (Role::Evaluator, &["check.md"]),
    ],
};

const B: Registry = Registry {
    files: &[PromptFile {
        name: "check.md",
        text: "Check the fact!",
    }],
    roles: A.roles,
};

// spec: FS-MODEL-16
#[test]
fn fs_model_16_prompt_version_is_its_hash() {
    for role in [Role::Verifier, Role::Evaluator] {
        let (a, b) = (A.of(role), B.of(role));
        assert_eq!(a.len(), 1);
        assert_ne!(a[0].1, b[0].1, "{role}");
        assert_eq!(a[0].1.short(12).len(), 12);
    }
}
