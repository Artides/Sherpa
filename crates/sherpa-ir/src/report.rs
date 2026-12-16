//! Reporting diagnostics at a JSON Pointer of a file, located through the file's YAML tree.

use std::fmt::Display;

use sherpa_base::{Diagnostic, RuleId};
use sherpa_text::Node;

/// Appends one segment to a JSON Pointer (RFC 6901 escaping).
#[must_use]
pub fn join(base: &str, segment: impl Display) -> String {
    let segment = segment.to_string().replace('~', "~0").replace('/', "~1");
    format!("{base}/{segment}")
}

/// Where the diagnostics of one file go.
pub struct Sink<'a> {
    path: &'a str,
    tree: Option<&'a Node>,
    out: &'a mut Vec<Diagnostic>,
}

impl<'a> Sink<'a> {
    /// A sink for the file at `path`, whose tree locates pointers.
    pub const fn new(path: &'a str, tree: Option<&'a Node>, out: &'a mut Vec<Diagnostic>) -> Self {
        Self { path, tree, out }
    }

    /// The file's path.
    #[must_use]
    pub const fn path(&self) -> &str {
        self.path
    }

    fn make(&self, d: Diagnostic, pointer: &str, params: &[(&str, &str)]) -> Diagnostic {
        let span = self
            .tree
            .and_then(|t| t.at_pointer(pointer).map(|n| n.span));
        let mut d = d.at(self.path, span).pointer(pointer);
        for (k, v) in params {
            d = d.with(*k, *v);
        }
        d
    }

    /// An error under `rule` at `pointer`.
    pub fn error(&mut self, rule: &'static str, pointer: &str, params: &[(&str, &str)]) {
        let d = self.make(Diagnostic::error(RuleId::new(rule)), pointer, params);
        self.out.push(d);
    }

    /// An error under `rule` at `pointer`, located at `span` when given (a part of the node).
    pub fn error_in(
        &mut self,
        rule: &'static str,
        pointer: &str,
        span: Option<sherpa_base::Span>,
        params: &[(&str, &str)],
    ) {
        let mut d = self.make(Diagnostic::error(RuleId::new(rule)), pointer, params);
        if span.is_some() {
            d.span = span;
        }
        self.out.push(d);
    }

    /// A warning under `rule` at `pointer`.
    pub fn warning(&mut self, rule: &'static str, pointer: &str, params: &[(&str, &str)]) {
        let d = self.make(Diagnostic::warning(RuleId::new(rule)), pointer, params);
        self.out.push(d);
    }
}
