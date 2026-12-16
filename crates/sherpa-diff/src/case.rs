//! A case is data (`diff/cases/<corpus>/*.yaml`): a project to start from, an environment, and steps.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// `c1/status-json`: the corpus and a name.
    pub id: String,
    /// What the project is at the start: `sample` (a copy of examples/notes), `empty` (a folder with nothing), or `copy:<path>`
    /// (a copy of a folder of the repository, such as a fixture).
    #[serde(default = "sample")]
    pub setup: String,
    /// Variables for every step. `{repo}` is the engine repository; `{root}` the case's project; `{home}` its SHERPA_HOME.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub steps: Vec<Step>,
    /// Why the case exists, for a person reading a diff.
    #[serde(default)]
    pub about: String,
}

fn sample() -> String {
    "sample".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The command's words. `--root <root>` is added unless `root: false`.
    pub cli: Vec<String>,
    #[serde(default = "yes")]
    pub root: bool,
    /// Text given on stdin.
    #[serde(default)]
    pub stdin: Option<String>,
    /// Variables for this step only.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

fn yes() -> bool {
    true
}

/// Every case under `dir`, sorted by id. A suite is a set of corpus folders.
pub fn load_cases(dir: &Path, corpora: &[String]) -> Result<Vec<Case>> {
    let mut out = Vec::new();
    for entry in walkdir::WalkDir::new(dir).sort_by_file_name() {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }
        let text = std::fs::read_to_string(path)?;
        let first = text
            .lines()
            .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .unwrap_or_default();
        let cases: Vec<Case> = if first.trim_start().starts_with("- ") {
            serde_saphyr::from_str(&text)
                .with_context(|| format!("{} is not a list of cases", path.display()))?
        } else {
            vec![
                serde_saphyr::from_str(&text)
                    .with_context(|| format!("{} is not a case", path.display()))?,
            ]
        };
        for case in cases {
            let corpus = case.id.split('/').next().unwrap_or_default().to_string();
            if corpora.is_empty() || corpora.contains(&corpus) {
                out.push(case);
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    let mut seen = std::collections::BTreeSet::new();
    for case in &out {
        if !seen.insert(case.id.clone()) {
            bail!("two cases are named {}", case.id);
        }
    }
    Ok(out)
}

/// The folder a setup names, in the repository.
pub fn setup_source(repo: &Path, setup: &str) -> Result<Option<PathBuf>> {
    Ok(match setup {
        "sample" => Some(repo.join("examples/notes")),
        "empty" => None,
        other => match other.strip_prefix("copy:") {
            Some(path) => Some(repo.join(path)),
            None => bail!("the setup {other} is not sample, empty or copy:<path>"),
        },
    })
}
