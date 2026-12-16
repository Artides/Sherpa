//! `store.ts`: where the engine keeps each thing under `.sherpa/`, and how it writes it.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Where the engine keeps each thing under `.sherpa/`.
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Paths {
        Paths { root: root.into() }
    }
    pub fn dir(&self) -> PathBuf {
        self.root.join(".sherpa")
    }
    pub fn brief(&self, id: &str) -> PathBuf {
        self.dir().join("briefs").join(format!("{id}.brief.yaml"))
    }
    pub fn interview(&self, id: &str) -> PathBuf {
        self.dir()
            .join("briefs")
            .join(format!("{id}.interview.yaml"))
    }
    pub fn decisions(&self, log: &str) -> PathBuf {
        self.dir().join("decisions").join(format!("{log}.yaml"))
    }
    pub fn findings(&self, gate: &str, artifact: &str) -> PathBuf {
        self.dir()
            .join("findings")
            .join(format!("{gate}-{artifact}.yaml"))
    }
    pub fn approvals(&self) -> PathBuf {
        self.dir().join("approvals")
    }
    pub fn verdicts(&self) -> PathBuf {
        self.dir().join("verdicts")
    }
    pub fn run(&self, run_id: &str) -> PathBuf {
        self.dir().join("runs").join(format!("{run_id}.jsonl"))
    }
    pub fn call_cache(&self, key: &str) -> PathBuf {
        self.dir()
            .join("cache")
            .join("calls")
            .join(format!("{key}.json"))
    }
    pub fn frozen(&self, id: &str, version: &str) -> PathBuf {
        self.frozen_dir(id).join(format!("{version}.yaml"))
    }
    pub fn frozen_dir(&self, id: &str) -> PathBuf {
        self.dir().join("ir").join("frozen").join(id)
    }
    pub fn tests(&self, id: &str, version: &str) -> PathBuf {
        self.dir().join("tests").join(id).join(version)
    }
    pub fn view(&self, file_name: &str) -> PathBuf {
        let name = file_name
            .strip_suffix(".yaml")
            .map(|n| format!("{n}.md"))
            .unwrap_or_else(|| file_name.to_string());
        self.dir().join("views").join(name)
    }
    pub fn sources(&self) -> PathBuf {
        self.dir().join("sources")
    }
}

/// Writes a file whole or not at all (S1-04): the bytes go to a temporary file beside it, which is then renamed over it.
pub fn write_text(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = dir.join(format!(".{name}.{}.sherpa-tmp", std::process::id()));
    fs::write(&temp, bytes)?;
    if let Err(e) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    Ok(())
}

/// A YAML record, with an optional comment line first.
pub fn write_yaml(
    path: &Path,
    data: &serde_json::Value,
    comment: Option<&str>,
) -> std::io::Result<()> {
    let mut text = comment.map(|c| format!("# {c}\n")).unwrap_or_default();
    text.push_str(&sherpa_yaml::write::stringify(data));
    write_text(path, text.as_bytes())
}

/// Appends whole lines to a log (S1-00): a last line left with no end by a process that died is cut first.
pub fn append_text(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    if let Ok(bytes) = fs::read(path)
        && !bytes.is_empty()
        && bytes.last() != Some(&b'\n')
    {
        let keep = bytes
            .iter()
            .rposition(|&b| b == b'\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        fs::OpenOptions::new()
            .write(true)
            .open(path)?
            .set_len(keep as u64)?;
    }
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(text.as_bytes())
}

pub fn append_line(path: &Path, record: &serde_json::Value) -> std::io::Result<()> {
    append_text(path, &format!("{record}\n"))
}

/// The records of a JSON Lines text; a torn last line is not a record.
pub fn json_lines(text: &str) -> Result<Vec<serde_json::Value>, String> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if !text.ends_with('\n') {
        lines.pop();
    }
    lines
        .into_iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|_| "the text is not valid JSON".to_string()))
        .collect()
}

pub fn read_lines(path: &Path) -> Result<Vec<serde_json::Value>, String> {
    match fs::read_to_string(path) {
        Ok(text) => json_lines(&text),
        Err(_) => Ok(Vec::new()),
    }
}

/// The files of a folder whose names end with `suffix`, in JavaScript's order (UTF-16 code units).
pub fn list_files(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(suffix))
        .collect();
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    names.into_iter().map(|n| dir.join(n)).collect()
}
