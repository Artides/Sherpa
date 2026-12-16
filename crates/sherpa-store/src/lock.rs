//! One writer at a time across processes (S1-04): an advisory lock, `.sherpa/.lock`, made with `O_EXCL`. Re-entrant within a
//! process; a lock whose process is gone (same host, no such PID) is taken over.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq)]
pub struct Holder {
    pub pid: i64,
    pub host: String,
    pub started_at: String,
    pub command: String,
}

/// Another sherpa process is writing: exit 4.
#[derive(Debug)]
pub enum LockError {
    Locked(Holder),
    Io(String),
}

impl LockError {
    pub fn message(&self) -> String {
        match self {
            LockError::Locked(h) => format!(
                "another sherpa process is writing ({}, PID {} on {}, since {}); run this again once it is done",
                h.command, h.pid, h.host, h.started_at
            ),
            LockError::Io(m) => m.clone(),
        }
    }
}

static HELD: Mutex<Option<HashMap<PathBuf, usize>>> = Mutex::new(None);

pub fn lock_path(root: &Path) -> PathBuf {
    root.join(".sherpa").join(".lock")
}

/// The machine's name, as `os.hostname()`.
pub fn hostname() -> String {
    gethostname::gethostname().to_string_lossy().into_owned()
}

/// Whether a process is there (`kill -0`): one that exists but is not ours to signal counts.
fn alive(pid: i64) -> bool {
    if pid <= 0 || pid > i32::MAX as i64 {
        return false;
    }
    match std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::piped())
        .output()
    {
        Ok(out) => {
            out.status.success() || String::from_utf8_lossy(&out.stderr).contains("not permitted")
        }
        Err(_) => true,
    }
}

fn holder_of(path: &Path) -> Option<Holder> {
    let v: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
    Some(Holder {
        pid: v.get("pid").and_then(Value::as_i64).unwrap_or(0),
        host: s("host").unwrap_or_default(),
        started_at: s("startedAt").unwrap_or_default(),
        command: s("command").unwrap_or_default(),
    })
}

/// A held lock; dropping it lets it go.
pub struct Guard {
    key: Option<PathBuf>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let Some(key) = self.key.take() else { return };
        let mut held = HELD.lock().unwrap();
        let map = held.get_or_insert_with(HashMap::new);
        let depth = map.get(&key).copied().unwrap_or(1).saturating_sub(1);
        if depth > 0 {
            map.insert(key, depth);
            return;
        }
        map.remove(&key);
        let path = lock_path(&key);
        if holder_of(&path).is_some_and(|h| h.pid == std::process::id() as i64) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Takes the lock of the project at `root` for `command`. A project with no `.sherpa/` has nothing to lock. Swaps a writer left
/// part way are finished once it is taken (S1-02).
pub fn take(root: &Path, command: &str) -> Result<Guard, LockError> {
    if !root.join(".sherpa").exists() {
        return Ok(Guard { key: None });
    }
    let key = fs::canonicalize(root).map_err(|e| LockError::Io(e.to_string()))?;
    {
        let mut held = HELD.lock().unwrap();
        let map = held.get_or_insert_with(HashMap::new);
        if let Some(depth) = map.get_mut(&key)
            && *depth > 0
        {
            *depth += 1;
            return Ok(Guard { key: Some(key) });
        }
    }
    let path = lock_path(root);
    for _ in 0..2 {
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                let record = json!({"pid": std::process::id(), "host": hostname(), "startedAt": crate::clock::to_iso(crate::clock::now_ms()), "command": command});
                file.write_all(format!("{record}\n").as_bytes())
                    .map_err(|e| LockError::Io(e.to_string()))?;
                drop(file);
                HELD.lock()
                    .unwrap()
                    .get_or_insert_with(HashMap::new)
                    .insert(key.clone(), 1);
                let guard = Guard { key: Some(key) };
                crate::swap::finish_swaps(root).map_err(LockError::Io)?;
                return Ok(guard);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let holder = holder_of(&path);
                let gone = holder.as_ref().is_none_or(|h| {
                    h.host == hostname() && h.pid != std::process::id() as i64 && !alive(h.pid)
                });
                if gone {
                    let _ = fs::remove_file(&path);
                    continue;
                }
                return Err(LockError::Locked(holder.unwrap()));
            }
            Err(e) => return Err(LockError::Io(e.to_string())),
        }
    }
    Err(LockError::Locked(holder_of(&path).unwrap_or(Holder {
        pid: 0,
        host: "unknown".into(),
        started_at: String::new(),
        command: "unknown".into(),
    })))
}
