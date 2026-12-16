//! YAML as the engine reads it (S7-R1, 0198): a port of eemeli/yaml 2.9.1 (ISC licence, Copyright Eemeli Aro), so that the
//! data, the errors and their positions are those of the TypeScript engine.

// A line-by-line port: the library's control flow is kept where clippy would reshape it, to compare with the source.
#![allow(
    clippy::needless_return,
    clippy::collapsible_match,
    clippy::while_let_loop
)]

pub mod compose;
pub mod cst;
pub mod data;
pub mod document;
pub mod edit;
pub mod key;
pub mod lexer;
pub mod scalars;
pub mod write;
