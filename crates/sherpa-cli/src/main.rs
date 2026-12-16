//! The `sherpa` command. Until the protocol crate exists it answers only `--version`.

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("sherpa {}", env!("CARGO_PKG_VERSION"));
        ExitCode::SUCCESS
    } else {
        eprintln!("usage: sherpa --version");
        ExitCode::from(2)
    }
}
