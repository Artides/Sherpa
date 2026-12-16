//! Every program the engine runs (`generate/adapter.ts`'s runner, `generate/scripted-tools.ts`): no shell; its own process
//! group, so that a timeout or a cancel stops what it started too; stdout and stderr as one text, in the order they came; a
//! program that cannot start worded by the engine. With `SHERPA_TOOLS` every program is answered from a file (S7-R0-02, 0190);
//! with `SHERPA_EXEC_LOG` every call is one canonical-JSON line. The root of the project and Node are written `{root}` and
//! `{node}` in both files.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub struct ExecCall {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub timeout_ms: u64,
    /// Variables added to the engine's own.
    pub env: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub code: Option<i32>,
    pub output: String,
    pub timed_out: bool,
}

/// A run stopped by a cancel, with the engine's text.
#[derive(Debug, Clone, PartialEq)]
pub struct Cancelled(pub String);

static ROOT: Mutex<Option<String>> = Mutex::new(None);
/// The tools file loaded: its path, its answers, and those used.
type Loaded = (PathBuf, Vec<Value>, HashSet<usize>);
static LOADED: Mutex<Option<Loaded>> = Mutex::new(None);

/// The project the recorded answers and the exec log write paths relative to. Set by the CLI from `--root`.
pub fn set_root(path: &str) {
    *ROOT.lock().unwrap() = Some(path.to_string());
}

/// Forgets the loaded tools file and the root (for tests).
pub fn reset() {
    *LOADED.lock().unwrap() = None;
    *ROOT.lock().unwrap() = None;
}

/// The Node the TypeScript engine ran on is `{node}` in both files; this engine names the first `node` on `PATH` so.
fn node_path() -> Option<String> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join("node"))
            .find(|p| p.is_file())
            .map(|p| p.display().to_string())
    })
}

fn to_root(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(node) = node_path() {
        out = out.split(node.as_str()).collect::<Vec<_>>().join("{node}");
    }
    if let Some(root) = ROOT.lock().unwrap().as_deref() {
        out = out.split(root).collect::<Vec<_>>().join("{root}");
    }
    out
}

fn from_root(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(root) = ROOT.lock().unwrap().as_deref() {
        out = out.replace("{root}", root);
    }
    if let Some(node) = node_path() {
        out = out.replace("{node}", &node);
    }
    out
}

/// Node's `path.relative`, for a folder under (or beside) the root.
fn relative(from: &str, to: &str) -> String {
    let a: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<&str> = vec![".."; a.len() - common];
    parts.extend(&b[common..]);
    parts.join("/")
}

/// A call as the files write it: the root and Node named, the folder relative to the root.
pub fn portable(call: &ExecCall) -> ExecCall {
    let root = ROOT.lock().unwrap().clone();
    let cwd = match root {
        Some(r) if call.cwd.starts_with('/') => {
            let rel = relative(&r, &call.cwd);
            if rel.is_empty() { ".".to_string() } else { rel }
        }
        _ => call.cwd.clone(),
    };
    ExecCall {
        program: to_root(&call.program),
        args: call.args.iter().map(|a| to_root(a)).collect(),
        cwd: to_root(&cwd),
        timeout_ms: call.timeout_ms,
        env: call
            .env
            .as_ref()
            .map(|e| e.iter().map(|(k, v)| (k.clone(), to_root(v))).collect()),
    }
}

fn call_json(call: &ExecCall) -> Value {
    let mut v = json!({"program": call.program, "args": call.args, "cwd": call.cwd, "timeoutMs": call.timeout_ms});
    if let Some(env) = &call.env {
        v["env"] = json!(env);
    }
    v
}

/// Appends the call to `SHERPA_EXEC_LOG`, when it is set.
pub fn log_exec(call: &ExecCall) {
    let Some(file) = std::env::var("SHERPA_EXEC_LOG")
        .ok()
        .filter(|f| !f.is_empty())
    else {
        return;
    };
    let line = format!(
        "{}\n",
        sherpa_js::canonical_json(&call_json(&portable(call)))
    );
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}

/// The answer of the tools file to a call: the first match not used yet, or, every match used, the last match again.
pub fn scripted_answer(file: &Path, call: &ExecCall) -> Result<Outcome, String> {
    let mut loaded = LOADED.lock().unwrap();
    if loaded.as_ref().is_none_or(|(f, _, _)| f != file) {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        let value = sherpa_yaml::document::SourceDocument::parse(&text)
            .map(|d| d.value)
            .unwrap_or(Value::Null);
        let answers = value
            .get("answers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        *loaded = Some((file.to_path_buf(), answers, HashSet::new()));
    }
    let (_, answers, used) = loaded.as_mut().unwrap();
    let p = portable(call);
    let joined = p.args.join(" ");
    let matches: Vec<usize> = answers
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            a.get("program").and_then(Value::as_str) == Some(p.program.as_str())
                && a.get("cwd")
                    .and_then(Value::as_str)
                    .is_none_or(|c| c == p.cwd)
                && match (a.get("args"), a.get("argsMatch").and_then(Value::as_str)) {
                    (Some(args), _) => {
                        sherpa_js::canonical_json(args) == sherpa_js::canonical_json(&json!(p.args))
                    }
                    (None, Some(re)) => regex::Regex::new(re).is_ok_and(|r| r.is_match(&joined)),
                    (None, None) => true,
                }
        })
        .map(|(i, _)| i)
        .collect();
    let Some(&index) = matches
        .iter()
        .find(|i| !used.contains(i))
        .or(matches.last())
    else {
        return Ok(Outcome {
            code: Some(127),
            output: format!(
                "SHERPA_TOOLS has no answer for {} {} in {}",
                p.program, joined, p.cwd
            ),
            timed_out: false,
        });
    };
    used.insert(index);
    let answer = &answers[index];
    if let Some(files) = answer.get("files").and_then(Value::as_object) {
        for (path, text) in files {
            let at = from_root(&if path.starts_with('/') || path.starts_with("{root}") {
                path.clone()
            } else {
                format!("{{root}}/{path}")
            });
            if let Some(dir) = Path::new(&at).parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&at, from_root(text.as_str().unwrap_or("")))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(Outcome {
        code: answer.get("exit").and_then(Value::as_i64).map(|c| c as i32),
        output: from_root(answer.get("output").and_then(Value::as_str).unwrap_or("")),
        timed_out: answer
            .get("timedOut")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// How a program that could not start is worded.
pub fn spawn_text(program: &str, error: &std::io::Error) -> String {
    let code = match error.kind() {
        std::io::ErrorKind::NotFound => "not found".to_string(),
        std::io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        _ => error
            .raw_os_error()
            .map(|c| format!("errno {c}"))
            .unwrap_or_else(|| "unknown".into()),
    };
    format!("{program} could not start ({code})")
}

fn scripted(call: &ExecCall) -> Option<Outcome> {
    let tools = std::env::var("SHERPA_TOOLS")
        .ok()
        .filter(|t| !t.is_empty())?;
    let path = if tools.starts_with('/') {
        PathBuf::from(tools)
    } else {
        std::env::current_dir().unwrap_or_default().join(tools)
    };
    Some(scripted_answer(&path, call).unwrap_or_else(|e| Outcome {
        code: Some(127),
        output: e,
        timed_out: false,
    }))
}

/// Runs a program and waits for it: answered from `SHERPA_TOOLS` when set, logged in any case.
pub fn exec(call: &ExecCall) -> Outcome {
    exec_stoppable(call, &AtomicBool::new(false)).unwrap_or_else(|Cancelled(m)| Outcome {
        code: None,
        output: m,
        timed_out: false,
    })
}

/// The same runner, stopped when `cancel` turns true (0196): its process group is sent SIGTERM.
pub fn exec_stoppable(call: &ExecCall, cancel: &AtomicBool) -> Result<Outcome, Cancelled> {
    if cancel.load(Ordering::SeqCst) {
        return Err(Cancelled(format!("cancelled before {} ran", call.program)));
    }
    log_exec(call);
    if let Some(answer) = scripted(call) {
        return Ok(answer);
    }
    let mut command = Command::new(&call.program);
    command
        .args(&call.args)
        .current_dir(&call.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    if let Some(env) = &call.env {
        command.envs(env);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Ok(Outcome {
                code: None,
                output: spawn_text(&call.program, &e),
                timed_out: false,
            });
        }
    };
    let output = Arc::new(Mutex::new(Vec::<u8>::new()));
    let readers: Vec<_> = [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .map(|mut stream| {
        let output = Arc::clone(&output);
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n) = stream.read(&mut buf) {
                if n == 0 {
                    break;
                }
                output.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        })
    })
    .collect();
    let group = child.id().to_string();
    let signal = |sig: &str| {
        let _ = Command::new("kill")
            .args([sig, "--", &format!("-{group}")])
            .stderr(Stdio::null())
            .status();
    };
    let deadline = Instant::now() + Duration::from_millis(call.timeout_ms);
    let mut timed_out = false;
    let status = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break status;
        }
        if cancel.load(Ordering::SeqCst) {
            signal("-TERM");
            let _ = child.wait();
            return Err(Cancelled(format!("cancelled while {} ran", call.program)));
        }
        if !timed_out && Instant::now() >= deadline {
            timed_out = true;
            signal("-KILL");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    for r in readers {
        let _ = r.join();
    }
    let output = String::from_utf8_lossy(&output.lock().unwrap()).into_owned();
    Ok(Outcome {
        code: status.code(),
        output,
        timed_out,
    })
}
