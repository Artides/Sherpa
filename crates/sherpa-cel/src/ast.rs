//! The tree `parser.js` builds, with its macros already expanded (`macros.js`).

use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Eq,
    Ne,
    In,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Lt,
    Le,
    Gt,
    Ge,
}

impl BinOp {
    pub fn text(self) -> &'static str {
        match self {
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::In => "in",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompKind {
    All,
    Exists,
    ExistsOne,
    Map,
    Filter,
}

#[derive(Debug)]
pub struct Comp {
    pub kind: CompKind,
    pub iterable: Node,
    pub var: String,
    pub init: Node,
    pub step: Node,
}

#[derive(Debug)]
pub enum Op {
    Value(Value),
    Id(String),
    Field(Box<Node>, String),
    Index(Box<Node>, Box<Node>),
    Call(String, Vec<Node>),
    RCall(String, Box<Node>, Vec<Node>),
    List(Vec<Node>),
    Map(Vec<(Node, Node)>),
    Not(Box<Node>),
    Neg(Box<Node>),
    Binary(BinOp, Box<Node>, Box<Node>),
    And(Box<Node>, Box<Node>),
    Or(Box<Node>, Box<Node>),
    /// The condition's label, when a macro made the ternary (`meta.label`).
    Ternary(Box<Node>, Box<Node>, Box<Node>, Option<&'static str>),
    Comp(Box<Comp>),
    AccuValue,
    AccuInc,
    AccuPush(Box<Node>),
    /// `has(…)`: its argument.
    Has(Box<Node>),
    /// `….bind(var, value, expression)`: the receiver is not looked at.
    Bind(String, Box<Node>, Box<Node>),
    /// `….or(…)` and `….orValue(…)`, the optional macros.
    OptOr(Box<Node>, Box<Node>),
    OptOrValue(Box<Node>, Box<Node>),
}

#[derive(Debug)]
pub struct Node {
    pub id: usize,
    pub op: Op,
}
