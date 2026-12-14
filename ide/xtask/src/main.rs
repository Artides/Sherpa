//! `cargo xtask <task>` (plan, section 8.1).
//!
//!   describe   start the engine of this repository on a copy of the sample, write its `rpc.describe` to
//!              `fixtures/rpc-describe.json`, and generate `crates/sherpa-protocol/src/methods.rs` from it
//!
//! Later: `record` (recorded sessions), `package` (I9).

mod generate;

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
        None | Some("help") => {
            println!("cargo xtask <task>\n\n  describe   snapshot rpc.describe and generate the protocol bindings");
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
