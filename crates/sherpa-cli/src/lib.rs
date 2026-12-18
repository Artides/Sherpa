//! The `sherpa` command (14-protocol.md FS-PROTO-30 to FS-PROTO-33): every command is a method of
//! the table, parsed by the table's grammar and run by the same dispatch as the server, so both
//! fronts print the same bytes. `sherpa serve` starts the local server.

pub mod host;
pub mod secret;

include!(concat!(env!("OUT_DIR"), "/engine_packs.rs"));

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sherpa_base::Cancel;
use sherpa_protocol::catalogue;
use sherpa_protocol::cli::{self, Globals, Parsed};
use sherpa_protocol::dispatch::{self, Host};
use sherpa_protocol::outcome::Outcome;
use sherpa_protocol::{params, rpc};

/// The engine's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The commit the engine was built from (FS-PROTO-32), set by the build when it knows it.
pub const COMMIT: &str = match option_env!("SHERPA_COMMIT") {
    Some(c) => c,
    None => "unknown",
};

/// Makes an interrupt (SIGINT) of this process cancel `cancel`, so that a running call ends
/// with exit 4 (FS-PROTO-09). Returns whether the handler could be installed.
#[must_use]
pub fn interrupt_cancels(cancel: &Cancel) -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    let interrupted = Arc::new(AtomicBool::new(false));
    if signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&interrupted)).is_err() {
        return false;
    }
    let cancel = cancel.clone();
    std::thread::spawn(move || {
        while !interrupted.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
        cancel.cancel();
    });
    true
}

/// Makes the host a command runs on: the project's root and the global options given.
pub type MakeHost<'a> = dyn Fn(&Path, &Globals) -> Result<Arc<dyn Host>, String> + 'a;

/// The nearest folder upwards from `from` that holds `.sherpa/` (FS-PROTO-31).
#[must_use]
pub fn find_root(from: &Path) -> Option<PathBuf> {
    let mut at = Some(from);
    while let Some(dir) = at {
        if dir.join(".sherpa").is_dir() {
            return Some(dir.to_path_buf());
        }
        at = dir.parent();
    }
    None
}

fn root_of(globals: &Globals, cwd: &Path) -> Option<PathBuf> {
    match &globals.root {
        Some(r) => {
            let p = cwd.join(r);
            Some(p.canonicalize().unwrap_or(p))
        }
        None => find_root(cwd),
    }
}

/// Prints `outcome` (FS-PROTO-11): with `--json` exactly one canonical JSON value, otherwise text.
pub fn print(outcome: &Outcome, json: bool, out: &mut dyn Write) {
    let text = if json {
        format!("{}\n", rpc::line_of(&outcome.json()))
    } else if outcome.exit == 0 {
        outcome
            .result
            .as_ref()
            .and_then(|r| sherpa_text::to_yaml(r).ok())
            .unwrap_or_default()
    } else {
        let rule = outcome.rule.as_deref().unwrap_or_default();
        let mut t = format!("{} ({rule})\n", catalogue::text_of(rule));
        for (k, v) in &outcome.params {
            let _ = writeln!(
                t,
                "  {k}: {}",
                v.as_str().map_or_else(|| v.to_string(), str::to_owned)
            );
        }
        if let Some(r) = &outcome.result
            && let Ok(y) = sherpa_text::to_yaml(r)
        {
            t.push_str(&y);
        }
        t
    };
    let _ = out.write_all(text.as_bytes());
}

/// Runs one command line (the words after `sherpa`) in folder `cwd`; returns the exit. A call that
/// prompts the person reads the process's terminal and stores into the system's credential store
/// ([`secret`]).
pub fn run(
    args: &[String],
    cwd: &Path,
    make: &MakeHost<'_>,
    cancel: &Cancel,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let prompt = dispatch::Prompt {
        terminal: &secret::Tty,
        store: &secret::Keychain,
    };
    run_with(args, cwd, make, prompt, cancel, out, err)
}

/// [`run`] with the terminal and credential store `prompt` lends (tests give stand-ins).
pub fn run_with(
    args: &[String],
    cwd: &Path,
    make: &MakeHost<'_>,
    prompt: dispatch::Prompt<'_>,
    cancel: &Cancel,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    match cli::parse(args) {
        Parsed::Help(text) => {
            let _ = out.write_all(text.as_bytes());
            0
        }
        Parsed::Version => {
            let _ = writeln!(out, "sherpa {VERSION} ({COMMIT})");
            0
        }
        Parsed::Usage { why, usage } => {
            let _ = writeln!(err, "sherpa: {why}\n{usage}");
            2
        }
        Parsed::Serve(rest) => serve(&rest, cwd, make, err),
        Parsed::Call {
            method,
            params: given,
            globals,
        } => {
            // FS-PROTO-31: no project above is `project/none`, except for `init`, which makes
            // the folder given (or the current one) a project.
            let found = if method.name == "init" {
                Some(
                    globals
                        .root
                        .as_ref()
                        .map_or_else(|| cwd.to_path_buf(), |r| cwd.join(r)),
                )
            } else {
                root_of(&globals, cwd)
            };
            let Some(root) = found else {
                let o = Outcome::rule(&catalogue::NO_PROJECT);
                print(&o, globals.json, out);
                return o.exit;
            };
            let checked = match params::check(method, Some(&given)) {
                Ok(p) => p,
                Err(o) => {
                    print(&o, globals.json, out);
                    let _ = writeln!(err, "{}", cli::usage(method));
                    return o.exit;
                }
            };
            let host = match make(&root, &globals) {
                Ok(h) => h,
                Err(why) => {
                    let o = Outcome::failed(2, "settings/invalid").with("why", why);
                    print(&o, globals.json, out);
                    return 2;
                }
            };
            let o = dispatch::call_prompted(host.as_ref(), method, &checked, cancel, Some(prompt));
            print(&o, globals.json, out);
            o.exit
        }
    }
}

/// `sherpa serve [--stdio] [--watch <seconds>]` (FS-PROTO-13, FS-PROTO-16): any option naming a
/// host, a port or an address is refused (exit 2) before anything is made.
fn serve(args: &[String], cwd: &Path, make: &MakeHost<'_>, err: &mut dyn Write) -> u8 {
    let mut globals = Globals::default();
    let mut stdio = false;
    let mut watch = Duration::from_secs(2);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--stdio" => stdio = true,
            "--watch" => match it.next().and_then(|s| s.parse::<u64>().ok()) {
                Some(s) if s > 0 => watch = Duration::from_secs(s),
                _ => {
                    let _ = writeln!(err, "sherpa: --watch takes a number of seconds");
                    return 2;
                }
            },
            "--root" => globals.root = it.next().cloned(),
            "--now" => globals.now = it.next().cloned(),
            "--allow-env" => globals.allow_env = true,
            "--json" => globals.json = true,
            other => {
                // FS-PROTO-13: no host, port or address option exists; each is a usage error.
                let _ = writeln!(
                    err,
                    "sherpa: {} (rpc/params): serve listens only on a local file socket or standard input\nusage: sherpa serve [--stdio] [--watch <seconds>]",
                    if other.starts_with("--") {
                        format!("unknown option {other}")
                    } else {
                        format!("unexpected operand {other}")
                    }
                );
                return 2;
            }
        }
    }
    let Some(root) = root_of(&globals, cwd) else {
        let _ = writeln!(
            err,
            "sherpa: {} (project/none)",
            catalogue::text_of("project/none")
        );
        return 2;
    };
    if let Some(main) = sherpa_engine::release::home::main_tree(&root)
        .canonicalize()
        .ok()
        .filter(|m| root.canonicalize().ok().as_ref() != Some(m))
    {
        let _ = writeln!(
            err,
            "sherpa: a worktree is served by its main tree's server (flow/not-mine): {}",
            main.display()
        );
        return 5;
    }
    let host = match make(&root, &globals) {
        Ok(h) => h,
        Err(why) => {
            let _ = writeln!(err, "sherpa: {why}");
            return 2;
        }
    };
    let options = sherpa_server::Options {
        watch,
        engine: VERSION.to_owned(),
        commit: COMMIT.to_owned(),
    };
    let result = if stdio {
        sherpa_server::serve_stdio(host, options, std::io::stdin(), std::io::stdout())
    } else {
        sherpa_server::listen(host, options).map(|l| {
            let flag = l.stop_flag();
            for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
                let _ = signal_hook::flag::register(signal, Arc::clone(&flag));
            }
            l.wait();
        })
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            let (exit, rule) = e.exit();
            let _ = writeln!(err, "sherpa: {e} ({rule})");
            exit
        }
    }
}
