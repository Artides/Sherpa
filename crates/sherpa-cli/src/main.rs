//! The `sherpa` binary: [`sherpa_cli::run`] on the process's arguments, with the process's host.
//! An interrupt (SIGINT) cancels a running call, which then exits 4 (FS-PROTO-09).

use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sherpa_base::Cancel;
use sherpa_cli::host::ProcessHost;
use sherpa_protocol::dispatch::Host;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let cancel = Cancel::new();
    if args.first().map(String::as_str) != Some("serve") {
        let interrupted = Arc::new(AtomicBool::new(false));
        if signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&interrupted))
            .is_ok()
        {
            let cancel = cancel.clone();
            std::thread::spawn(move || {
                while !interrupted.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                cancel.cancel();
            });
        }
    }
    let make = |root: &std::path::Path, globals: &sherpa_protocol::cli::Globals| {
        ProcessHost::new(root, globals, &cancel).map(|h| Arc::new(h) as Arc<dyn Host>)
    };
    let exit = sherpa_cli::run(
        &args,
        &cwd,
        &make,
        &cancel,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    ExitCode::from(exit)
}
