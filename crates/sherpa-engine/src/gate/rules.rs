//! The project's team rules (`TR-n`), as G2's rule check and the IR checks read them: the files of
//! `.sherpa/rules/` (01-records), each `rules: [{id, statement}]`. A file that does not read in
//! this shape gives no rule; its text still reaches the writers as data (06 FS-WRITE-02).

use std::path::Path;

use serde::Deserialize;

use crate::interview::prompt::RULES_DIR;

/// One team rule.
#[derive(Clone, PartialEq, Eq, Debug, Deserialize)]
pub struct TeamRule {
    /// `TR-n`.
    pub id: String,
    /// What it says.
    pub statement: String,
}

#[derive(Deserialize)]
struct RulesFile {
    #[serde(default)]
    rules: Vec<TeamRule>,
}

fn is_rule_id(id: &str) -> bool {
    id.strip_prefix("TR-").is_some_and(|n| {
        !n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// The team rules of the project, in file then written order; IDs that are not `TR-n` are left
/// out.
#[must_use]
pub fn read(root: &Path) -> Vec<TeamRule> {
    let Ok(entries) = std::fs::read_dir(root.join(RULES_DIR)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            !n.starts_with('.')
                && Path::new(n)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("yaml"))
        })
        .collect();
    names.sort();
    let mut out = Vec::new();
    for n in names {
        let path = format!("{RULES_DIR}/{n}");
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
            continue;
        };
        let source = sherpa_text::read(&text, &path);
        let Some(json) = source.root.map(|r| r.to_json()) else {
            continue;
        };
        if let Ok(file) = serde_json::from_value::<RulesFile>(json) {
            out.extend(file.rules.into_iter().filter(|r| is_rule_id(&r.id)));
        }
    }
    out
}
