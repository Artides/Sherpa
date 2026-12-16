//! The type language of the IR and the CEL profile: type expressions, checking expressions against IR
//! types, and evaluation (`docs/rewrite/spec/03-expressions.md`).

pub mod types;

pub use types::{Primitive, TypeError, TypeExpr, TypeName, TypePlace};
