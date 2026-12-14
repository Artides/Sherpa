//! The embedded editor's model (plan, sections 7.6 and 8.1), with no toolkit types: the unified diff of the person's edit
//! against the engine's bytes, the snapshots those bytes are kept in, and the journal that keeps an unsaved buffer across a
//! crash. Highlighting is the toolkit's (gpui-component's tree-sitter grammars). The language-server client (`lsp`) is the
//! one S2 adopted: `sourcekit-lsp` for Swift, nothing for Kotlin (decision 0010).

pub mod diff;
pub mod journal;
pub mod lsp;
pub mod snapshot;

use std::path::Path;

use sha2::{Digest, Sha256};

/// The highlighting language of a file, by its name: Swift, Kotlin (and Gradle Kotlin script), YAML, JSON, Markdown.
pub fn language(path: &str) -> &'static str {
    match Path::new(path).extension().and_then(|e| e.to_str()) {
        Some("swift") => "swift",
        Some("kt" | "kts") => "kotlin",
        Some("yaml" | "yml") => "yaml",
        Some("json") => "json",
        Some("md") => "markdown",
        Some("patch" | "diff") => "diff",
        _ => "text",
    }
}

/// `sha256:` of some bytes, the way the engine writes versions.
pub fn version_of(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// A short, stable name for a path, for file names in the IDE's data folder.
pub(crate) fn key_of(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))[..24].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_of_the_files_a_project_holds() {
        assert_eq!(language("Sources/A/NoteEditModel.swift"), "swift");
        assert_eq!(language("notes-feature/build.gradle.kts"), "kotlin");
        assert_eq!(language("x/Flow.kt"), "kotlin");
        assert_eq!(language(".sherpa/ir/notes.feature.yaml"), "yaml");
        assert_eq!(language("Tests/vectors.json"), "json");
        assert_eq!(language("README.md"), "markdown");
        assert_eq!(language("Package.resolved"), "text");
    }
}
