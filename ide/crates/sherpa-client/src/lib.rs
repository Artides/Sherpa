//! The engine as a child process, and a JSON-RPC client over its standard streams (plan, sections 3 and 7.1).
//!
//! I0 holds discovery, the stdio transport, calls and events, enough for the test harness. I1 adds the WebSocket transport,
//! cancel, the frame limit, the key-material guard and the generated bindings.

pub mod discover;
mod stdio;

pub use discover::{Discovery, EngineCommand, EngineSetting, discover};
pub use stdio::{Client, ClientError, Spawn};
