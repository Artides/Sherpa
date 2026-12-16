//! The IR, format 1.0: the typed model, its generated schemas, loading with located diagnostics,
//! linking, checks, versions and recorded operations (`docs/rewrite/spec/02-ir.md`).

pub mod check;
pub mod hash;
pub mod link;
pub mod load;
pub mod model;
pub mod names;
pub mod project;
pub mod report;
pub mod schema;
pub mod version;

pub use model::{Doc, IrFile, Kind};
pub use version::{Range, Version};
