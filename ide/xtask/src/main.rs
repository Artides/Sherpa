//! `cargo xtask <task>` (plan, section 8.1). I1 adds `describe` (the rpc.describe snapshot and the bindings), later
//! `record` (recorded sessions) and `package`.

fn main() {
    let task = std::env::args().nth(1);
    match task.as_deref() {
        None | Some("help") => {
            println!("cargo xtask <task>\n\nNo task yet: describe (I1), record (I1), package (I9).")
        }
        Some(other) => {
            eprintln!("unknown task {other}");
            std::process::exit(2);
        }
    }
}
