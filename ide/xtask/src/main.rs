//! `cargo xtask <task>` (plan, section 8.1).
//!
//!   describe   start the engine of this repository on a copy of the sample, write its `rpc.describe` to
//!              `fixtures/rpc-describe.json`, and generate `crates/sherpa-protocol/src/methods.rs` from it
//!
//!   package    build `Sherpa IDE.app` and its zip in `target/package/` (macOS; `SHERPA_IDE_SIGN_IDENTITY` to sign)
//!   budget     launch the packaged app on copies of the sample and check the budget of plan 8.1 (`budget 3`: 3 runs)
//!
//! Later: `record` (recorded sessions).

mod budget;
mod generate;
mod package;

use std::path::{Path, PathBuf};

use serde_json::json;
use sherpa_protocol::describe::Describe;
use sherpa_testkit::Sample;

fn ide_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in ide/").to_path_buf()
}

#[tokio::main]
async fn main() {
    let task = std::env::args().nth(1);
    let outcome = match task.as_deref() {
        Some("describe") => describe().await,
        Some("package") => package::package(&ide_root()).map(|_| ()),
        Some("budget") => {
            let runs = std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(3);
            tokio::task::spawn_blocking(move || budget::budget(&ide_root(), runs)).await.map_err(|e| e.to_string()).and_then(|r| r)
        }
        None | Some("help") => {
            println!(
                "cargo xtask <task>\n\n  describe   snapshot rpc.describe and generate the protocol bindings\n  package    build sherpa IDE.app and its zip (macOS)\n  budget [n] check the budget of plan 8.1 on the packaged app, n runs (3)"
            );
            Ok(())
        }
        Some(other) => Err(format!("unknown task {other}")),
    };
    if let Err(message) = outcome {
        eprintln!("xtask: {message}");
        std::process::exit(1);
    }
}

async fn describe() -> Result<(), String> {
    let sample = Sample::copy().map_err(|e| e.to_string())?;
    let client = sample.serve(0).map_err(|e| e.to_string())?;
    client.hello(env!("CARGO_PKG_VERSION"), None).await.map_err(|e| e.to_string())?;
    let value = client.call("rpc.describe", json!({})).await.map_err(|e| e.to_string())?;
    let _ = client.shutdown().await;
    let describe: Describe =
        serde_json::from_value(value.clone()).map_err(|e| format!("rpc.describe has a shape the IDE does not know: {e}"))?;
    let root = ide_root();
    let snapshot = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())? + "\n";
    std::fs::write(root.join("fixtures/rpc-describe.json"), snapshot).map_err(|e| e.to_string())?;
    std::fs::write(root.join("crates/sherpa-protocol/src/methods.rs"), generate::generate(&describe)).map_err(|e| e.to_string())?;
    println!(
        "protocol {}: {} methods, {} bound",
        describe.protocol,
        describe.methods.len(),
        describe.methods.iter().filter(|m| sherpa_protocol::describe::bindable(m)).count()
    );
    Ok(())
}
