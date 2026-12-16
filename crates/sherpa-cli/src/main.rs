//! The `sherpa` command of the Rust engine. Until the slices port the commands (S7-R1…R8), every command is refused with a
//! usage error, so that the differential harness sees the expected differences against the oracle (S7-H acceptance).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = if args.is_empty() {
        "(no command)".to_string()
    } else {
        args.join(" ")
    };
    eprintln!("sherpa (Rust): {what} is not ported yet");
    ExitCode::from(2)
}
