//! The engine as a child process, and a JSON-RPC client over its standard streams or a WebSocket (plan, sections 3 and 7.1).

mod client;
pub mod discover;
pub mod engine;
pub mod reference;
mod spawn;

pub use client::{Call, CancelState, Client, ClientError, Conflict, Wire};
pub use discover::{Discovery, EngineCommand, EngineSetting, discover, discover_in};
pub use engine::Engine;
pub use spawn::Spawn;
