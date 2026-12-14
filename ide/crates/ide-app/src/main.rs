//! The `sherpa-ide` binary: `sherpa-ide [project folder]`, the current folder when none is given.

use std::path::PathBuf;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "usage: sherpa-ide [project folder] [--open <file from the project root> | flow:<CH-n> | packet:<CH-n> | inbox | ir:<IR>[:markdown|graph|vectors|views|<version>] | ir-edit:<IR>:<address> | bump:<IR> | rename:<IR>:<element>]\nSettings: {}",
            ide_core::settings::folder().display()
        );
        return;
    }
    if args.iter().any(|a| a == "--version") {
        println!("sherpa-ide {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let open = args.iter().position(|a| a == "--open").map(|i| {
        args.remove(i);
        if i < args.len() { args.remove(i) } else { String::new() }
    });
    let root = args.first().map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().expect("the current folder"));
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    // The engine's repository when the IDE is built from it (plan 7.1, steps 2 and 3).
    let repository = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    let repository = repository.join("src/cli/main.ts").is_file().then(|| std::fs::canonicalize(&repository).unwrap_or(repository));
    ide_ui::run(ide_ui::Launch { root, repository, version: env!("CARGO_PKG_VERSION").into(), open: open.filter(|o| !o.is_empty()) });
}
