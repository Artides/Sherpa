//! The `sherpa-ide` binary: `sherpa-ide [project folder]`, the current folder when none is given. Opened from the Finder or
//! the Dock (inside `Sherpa IDE.app`), it starts on the project opened last, or asks for a folder (I9).

use std::path::PathBuf;

use ide_core::{diag, login, settings};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "usage: sherpa-ide [project folder] [--open <file from the project root> | flow:<CH-n> | packet:<CH-n> | inbox | ir:<IR>[:markdown|graph|vectors|views|<version>] | ir-edit:<IR>:<address> | bump:<IR> | rename:<IR>:<element> | story[:<feature>[:<screen>]]]\nSettings, logs and crash reports: {}",
            settings::folder().display()
        );
        return;
    }
    if args.iter().any(|a| a == "--version") {
        println!("sherpa-ide {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let folder = settings::folder();
    let log = diag::init(&folder, env!("CARGO_PKG_VERSION"));
    let open = args.iter().position(|a| a == "--open").map(|i| {
        args.remove(i);
        if i < args.len() { args.remove(i) } else { String::new() }
    });
    // macOS adds `-psn_…` to apps opened by the Finder on older systems.
    args.retain(|a| !a.starts_with("-psn_"));
    let bundled = std::env::current_exe().is_ok_and(|exe| login::in_bundle(&exe));

    // The person's PATH, for the engine and what it runs, when the IDE did not start from a terminal. Asked on a thread:
    // the window draws meanwhile, and the engine's start waits for the answer.
    let login_path = (bundled || std::env::var_os("TERM").is_none()).then(|| {
        let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/zsh".into());
        diag::log(format!("asking the login shell {} for the PATH", shell.to_string_lossy()));
        login::LoginPath::ask(shell, std::env::var_os("PATH"))
    });

    let current = || std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let (root, ask) = match args.first() {
        Some(given) => (PathBuf::from(given), false),
        None if bundled => match login::last_project(&folder) {
            Some(last) => (last, false),
            None => (current(), true),
        },
        None => (current(), false),
    };
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    if !ask {
        login::remember_project(&folder, &root);
    }
    diag::log(format!("launch: root {} open {:?} bundled {bundled} ask {ask}", root.display(), open));
    if let Some(log) = &log {
        diag::log(format!("log {}", log.display()));
    }
    // The engine's repository when the IDE is built from it (plan 7.1, steps 2 and 3).
    let repository = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    let repository = repository.join("src/cli/main.ts").is_file().then(|| std::fs::canonicalize(&repository).unwrap_or(repository));
    let launch =
        ide_ui::Launch { root, repository, version: env!("CARGO_PKG_VERSION").into(), open: open.filter(|o| !o.is_empty()), login_path };
    ide_ui::run(launch, ask);
}
