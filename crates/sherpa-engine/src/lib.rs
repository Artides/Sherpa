//! The engine's core (`src/core`). R1 ports the diagnostics' shape and the prompts; the rest comes slice by slice (R2…R7).

pub mod diagnostics;
pub mod ide;
pub mod prompts;
