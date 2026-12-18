//! The wire contract shared by the command line and the server (14-protocol.md): the method
//! table, parameters and their checks, outcomes and errors, events, the command-line grammar, the
//! generated reference, and the dispatch of each method onto the engine.

pub mod catalogue;
pub mod cli;
pub mod dispatch;
pub mod event;
pub mod outcome;
pub mod params;
pub mod reference;
pub mod rpc;
pub mod table;

/// The protocol version (FS-PROTO-20): 1.0.0 with this engine.
pub const PROTOCOL: &str = "1.0.0";
