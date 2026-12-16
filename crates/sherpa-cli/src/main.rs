//! The `sherpa` command of the Rust engine. The skeleton (S7-R1) is the TypeScript engine's: its argument grammar, usage text,
//! exit statuses and `--json` refusals, the project's lock for a command that writes, and the test facilities' refusals.
//! Commands are ported slice by slice (R2…R8); one not ported yet is refused with exit 2, which the differential harness sees
//! as a difference.

mod probe;

use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = include_str!("usage.txt");

/// The flags that take no value; every other flag takes the word after it.
const SWITCHES: &[&str] = &[
    "json",
    "allow-env",
    "plan",
    "force",
    "restore",
    "check",
    "keep",
    "accept",
    "cold",
    "proof",
    "canary",
    "blocked",
    "blind",
    "neutral",
    "per-project",
    "online",
    "prompt",
    "branch",
    "confirm",
];

/// The commands the TypeScript engine answers: by their first word, then by their first two.
const BY_FIRST_WORD: &[&str] = &[
    "status",
    "interview",
    "flow",
    "finding",
    "workspace",
    "serve",
    "eval",
    "metrics",
    "drift",
    "hand",
    "target",
    "replay",
    "generate",
    "ir",
];
const BY_TWO_WORDS: &[&str] = &[
    "gate run",
    "gate packet",
    "gate approve",
    "question close",
    "policy show",
    "scenario propose",
    "expect transcribe",
    "expect check",
    "inbox list",
    "inbox notify",
    "inbox reopen",
    "decision add",
    "file read",
    "approvers list",
    "approvers sign",
    "approvers simulate",
    "approvers trust",
    "ir revise",
    "ir replay",
    "vectors write",
    "walks write",
    "tools ensure",
    "release propose",
    "release cut",
    "release show",
    "delivery show",
    "library surface",
    "app facts",
    "hook install",
    "pack install",
];

/// Where the engine's own repository is: its sample may never take a shifted clock.
fn engine_root() -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::canonicalize(&dir)
        .unwrap_or(dir)
        .display()
        .to_string()
}

struct Args {
    words: Vec<String>,
    flags: HashMap<String, String>,
}

fn parse_args(argv: &[String]) -> Args {
    let mut words = Vec::new();
    let mut flags = HashMap::new();
    let mut i = 0;
    while i < argv.len() {
        let arg = &argv[i];
        if let Some(name) = arg.strip_prefix("--") {
            if SWITCHES.contains(&name) {
                flags.insert(name.to_string(), "true".to_string());
            } else {
                i += 1;
                flags.insert(name.to_string(), argv.get(i).cloned().unwrap_or_default());
            }
        } else {
            words.push(arg.clone());
        }
        i += 1;
    }
    Args { words, flags }
}

/// How a command ends, as the TypeScript engine's `main` reports it.
enum End {
    Code(u8),
    Usage(String),
    Refused(String),
    Locked(String, serde_json::Value),
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some("__probe") {
        return ExitCode::from(probe::probe());
    }
    let json_out = argv.iter().any(|a| a == "--json");
    let end = run(&argv);
    let code = match end {
        End::Code(c) => c,
        End::Usage(message) => {
            if message.is_empty() {
                eprintln!("{USAGE}");
            } else {
                eprintln!("{message}\n\n{USAGE}");
            }
            2
        }
        End::Refused(message) => {
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({"status": "refused", "message": message}))
                        .unwrap()
                );
            } else {
                eprintln!("{message}");
            }
            5
        }
        End::Locked(message, holder) => {
            if json_out {
                println!("{}", serde_json::to_string_pretty(&json!({"status": "paused", "reason": "locked", "holder": holder, "message": message})).unwrap());
            } else {
                eprintln!("{message}");
            }
            4
        }
    };
    ExitCode::from(code)
}

/// Node's `path.resolve(p)` from the working folder: absolute, normalized, with no trailing `/` (but the root).
fn resolve(p: Option<&String>) -> String {
    let cwd = std::env::current_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    let joined = match p {
        Some(p) if p.starts_with('/') => sherpa_settings::normalize(p),
        Some(p) => sherpa_settings::join(&[&cwd, p]),
        None => cwd,
    };
    let trimmed = joined.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_string()
    } else {
        trimmed.to_string()
    }
}

fn run(argv: &[String]) -> End {
    let Args { words, flags } = parse_args(argv);
    let root = resolve(flags.get("root"));
    // One writer at a time across processes (S1-04). A command not ported yet counts as one that writes, as an unknown one does.
    let _lock = if words.is_empty() || words[0] == "serve" {
        None
    } else {
        match sherpa_store::lock::take(std::path::Path::new(&root), &words.join(" ")) {
            Ok(guard) => Some(guard),
            Err(sherpa_store::lock::LockError::Locked(h)) => {
                let message = sherpa_store::lock::LockError::Locked(h.clone()).message();
                return End::Locked(
                    message,
                    json!({"pid": h.pid, "host": h.host, "startedAt": h.started_at, "command": h.command}),
                );
            }
            Err(e) => return End::Refused(e.message()),
        }
    };
    commands(&words, &flags, &root)
}

fn commands(words: &[String], flags: &HashMap<String, String>, root: &str) -> End {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    // A test run may start the clock at another instant (S0-15, 0174).
    let now_at = flags
        .get("now")
        .cloned()
        .or_else(|| std::env::var("SHERPA_NOW").ok());
    if let Some(at) = now_at {
        if let Some(refused) = sherpa_store::clock::refusal(root, &engine_root()) {
            return End::Refused(refused);
        }
        if let Err(message) = sherpa_store::clock::set(&at) {
            return End::Usage(message);
        }
    }
    // Programs answered from a file (S7-R0-02, 0190).
    if env("SHERPA_TOOLS").is_some() {
        let refused = if env("SHERPA_RECORDING").is_none() {
            Some("SHERPA_TOOLS is a test facility: it is accepted only with SHERPA_RECORDING set (the models answered from a recording)".to_string())
        } else {
            sherpa_store::clock::refusal(root, &engine_root())
                .map(|r| r.replace("--now", "SHERPA_TOOLS"))
        };
        if let Some(r) = refused {
            return End::Refused(r);
        }
    }
    // Seeded randomness (S7-R0-04, 0190), on the terms of --now.
    if let Some(seed) = env("SHERPA_SEED") {
        if let Some(r) = sherpa_store::clock::refusal(root, &engine_root()) {
            return End::Refused(r.replacen("--now", "SHERPA_SEED", 1));
        }
        if !seed.bytes().all(|b| b.is_ascii_digit()) {
            return End::Usage(format!("SHERPA_SEED takes a whole number, not \"{seed}\""));
        }
    }
    let command = words.iter().take(2).cloned().collect::<Vec<_>>().join(" ");
    let known = words
        .first()
        .is_some_and(|w| BY_FIRST_WORD.contains(&w.as_str()))
        || BY_TWO_WORDS.contains(&command.as_str());
    if known {
        eprintln!("sherpa (Rust): {} is not ported yet", words.join(" "));
        return End::Code(2);
    }
    End::Usage(if words.is_empty() {
        String::new()
    } else {
        format!("{} is not a command", words.join(" "))
    })
}
