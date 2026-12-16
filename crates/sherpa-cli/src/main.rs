//! The `sherpa` command. Until the protocol crate exists (M9), the commands are written by hand: the
//! IR reads of M2 and `--version`. Exit codes follow FS-PRIN-18: 0 ok, 1 failed, 2 usage.

mod ir;

use std::process::ExitCode;

const USAGE: &str = "usage: sherpa --version
       sherpa ir check [--root <dir>] [--json]
       sherpa ir refs <ir> <element> [--root <dir>] [--json]
       sherpa ir replay [--root <dir>] [--json]";

/// How a command ended.
pub enum Exit {
    /// It did what was asked (0).
    Ok,
    /// It ran and found a failure (1).
    Failed,
    /// The command line was wrong (2).
    Usage(String),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("--version") if args.len() == 1 => {
            println!("sherpa {}", env!("CARGO_PKG_VERSION"));
            Ok(Exit::Ok)
        }
        Some("ir") => ir::run(&args[1..]),
        _ => Ok(Exit::Usage(String::new())),
    };
    match result {
        Ok(Exit::Ok) => ExitCode::SUCCESS,
        Ok(Exit::Failed) => ExitCode::from(1),
        Ok(Exit::Usage(why)) => {
            if !why.is_empty() {
                eprintln!("sherpa: {why}");
            }
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("sherpa: {e:#}");
            ExitCode::from(1)
        }
    }
}
