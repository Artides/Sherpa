//! The type language of the IR and the CEL profile: type expressions, checking expressions against IR
//! types, and evaluation (`docs/rewrite/spec/03-expressions.md`).

pub mod check;
pub mod schema;
pub mod ty;
pub mod types;

pub use check::{Checked, Expected, ExprEnv, ExprError};
pub use schema::{Record, RecordValue, Schema, Scope};
pub use ty::Ty;
pub use types::{Primitive, TypeError, TypeExpr, TypeName, TypePlace};
