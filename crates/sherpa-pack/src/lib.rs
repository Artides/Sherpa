//! Platform packs, format 1.0 (`docs/rewrite/spec/10-packs.md`): the manifest and its typed model,
//! loading and the whole-pack checks, the pack hash, the naming filters and strict templates.

pub mod check;
pub mod load;
pub mod model;
pub mod read;
pub mod recipe;
pub mod scope;
pub mod settings;
pub mod spell;
pub mod template;
pub mod tool;
pub mod units;

pub use load::{Files, Loaded, Pack, load, pack_hash, read_folder};
pub use model::Manifest;
pub use spell::Spellings;
pub use template::{RenderError, Templates};
