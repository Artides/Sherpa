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
    /// A folder of the repository copied over the setup: the files a prepared origin has beside the sample's. Its `removed.txt`
    /// lists the paths of the setup the origin does not have.
    #[serde(default)]
    pub overlay: Option<String>,
    /// Files written before the first step: `to` is a path in the project, or an absolute path after `{tmp}` and the like.
    #[serde(default)]
    pub files: Vec<FileSpec>,
    /// Files of the repository kept compressed (`.gz`), unpacked before the first step: `to` as in `files`.
    #[serde(default)]
    pub unpack: Vec<Unpack>,
    /// Edits of the setup's files, as an eval case gives them: `find` must occur in the file, and is replaced once.
    #[serde(default)]
    pub edits: Vec<Edit>,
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
pub struct FileSpec {
    pub to: String,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unpack {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub file: String,
    pub find: String,
    pub replace: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// JSON-RPC calls over `sherpa serve` on stdio, one connection, in order, after `rpc.hello`: `{method, params}` each.
    #[serde(default)]
    pub rpc: Vec<serde_json::Value>,
    /// The command's words. `--root <root>` is added unless `root: false`. `{name}` is a value an earlier step captured.
    #[serde(default)]
    pub cli: Vec<String>,
    /// Values taken from this step's JSON output, by JSON pointer, for later steps (`id: /id`). Each engine is fed only what it
    /// wrote itself.
    #[serde(default)]
    pub capture: BTreeMap<String, String>,
    /// Drives a flow to its end through the CLI, acting for the person as the crash-recovery harness does (S1-00).
    #[serde(default)]
    pub drive: Option<Drive>,
    #[serde(default = "yes")]
    pub root: bool,
    /// Text given on stdin.
    #[serde(default)]
    pub stdin: Option<String>,
    /// Variables for this step only.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

/// What the person says when a driven flow asks: answers in order, and the intent.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub flow: String,
    #[serde(default)]
    pub answers: Vec<String>,
    #[serde(default)]
    pub intent: Option<String>,
    /// How many engine calls the drive may make before it is a failure of the case.
    #[serde(default = "steps_limit")]
    pub limit: usize,
}

fn steps_limit() -> usize {
    200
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
        // A case file is `case.yaml` or `<name>.cases.yaml`; the recordings beside a lifted case are not cases.
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name != "case.yaml" && !name.ends_with(".cases.yaml") {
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
