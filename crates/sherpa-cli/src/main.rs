//! The `sherpa` command of the Rust engine. Commands are ported slice by slice (S7-R1…R8); one not ported yet is refused with
//! a usage error, so that the differential harness sees it as a difference (S7-H).

mod probe;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("__probe") {
        return ExitCode::from(probe::probe());
    }
    let what = if args.is_empty() {
        "(no command)".to_string()
    } else {
        args.join(" ")
    };
    eprintln!("sherpa (Rust): {what} is not ported yet");
    ExitCode::from(2)
}
