//! The type language of the IR and the CEL profile: type expressions, checking expressions against IR
//! types, and evaluation (`docs/rewrite/spec/03-expressions.md`).

pub mod check;
pub mod eval;
pub mod schema;
pub mod time;
pub mod ty;
pub mod types;
pub mod value;
pub mod wire;

pub use check::{Checked, Expected, ExprEnv, ExprError, Literals};
pub use eval::{EvalError, EvalKind};
pub use schema::{Record, RecordValue, Schema, Scope};
pub use ty::Ty;
pub use types::{Primitive, TypeError, TypeExpr, TypeName, TypePlace};
pub use value::{Key, RecordVal, Val};
pub use wire::{WireError, from_wire, to_wire};
