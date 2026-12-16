//! Type expressions (FS-EXPR-01…06): parsed once into [`TypeExpr`], written back in one spelling.

use std::fmt;

/// A primitive type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Primitive {
    /// Text.
    String,
    /// A 64-bit integer.
    Int,
    /// An IEEE double.
    Double,
    /// `true` or `false`.
    Bool,
    /// Raw bytes.
    Bytes,
    /// An instant, to the millisecond.
    Timestamp,
    /// A length of time, to the millisecond.
    Duration,
}

impl Primitive {
    const ALL: [(&'static str, Self); 7] = [
        ("string", Self::String),
        ("int", Self::Int),
        ("double", Self::Double),
        ("bool", Self::Bool),
        ("bytes", Self::Bytes),
        ("timestamp", Self::Timestamp),
        ("duration", Self::Duration),
    ];

    /// The keyword.
    #[must_use]
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, p)| *p == self)
            .map_or("", |(n, _)| n)
    }
}

/// A named type as written: `Name` (this file) or `alias.Name` (a provider).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeName {
    /// The requirement's alias, or `None` for a type of the same file.
    pub alias: Option<String>,
    /// The type's ID.
    pub name: String,
}

impl fmt::Display for TypeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.alias {
            Some(alias) => write!(f, "{alias}.{}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// A parsed type expression. Two spellings that differ only in spaces parse to equal values.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TypeExpr {
    /// A primitive.
    Primitive(Primitive),
    /// No value: only a whole output.
    Unit,
    /// `list<T>`.
    List(Box<TypeExpr>),
    /// `map<K, V>`.
    Map(Box<TypeExpr>, Box<TypeExpr>),
    /// `optional<T>`: only at the top of a type.
    Optional(Box<TypeExpr>),
    /// A named entity, value or enum type.
    Named(TypeName),
}

/// Where a type expression is written, which decides whether `unit` and `optional` are allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypePlace {
    /// The output of a use case or an operation: `unit` allowed.
    Output,
    /// Any other place (field, param, input, binding).
    Value,
}

/// Why a type expression is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TypeError {
    /// It is not a type expression (`expr/type-syntax`).
    #[error("`{0}` is not a type expression")]
    Syntax(String),
    /// `optional<…>` inside a list, map or optional (`expr/type-optional-nested`).
    #[error("optional<…> can only be the whole type")]
    OptionalNested,
    /// `unit` where a value is needed (`expr/type-unit-place`).
    #[error("unit can only be a whole output")]
    UnitPlace,
    /// A map key that is neither `string` nor a named (enum) type (`expr/type-map-key`).
    #[error("a map key is a string or an enum")]
    MapKey,
}

impl TypeError {
    /// The rule ID of the error.
    #[must_use]
    pub const fn rule(&self) -> &'static str {
        match self {
            Self::Syntax(_) => "expr/type-syntax",
            Self::OptionalNested => "expr/type-optional-nested",
            Self::UnitPlace => "expr/type-unit-place",
            Self::MapKey => "expr/type-map-key",
        }
    }
}

impl TypeExpr {
    /// Parses `text`, then checks where `unit` and `optional` sit for `place`.
    ///
    /// # Errors
    ///
    /// [`TypeError`] for text that is not a type expression or a misplaced `unit` or `optional`.
    pub fn parse(text: &str, place: TypePlace) -> Result<Self, TypeError> {
        let mut parser = Parser { text, at: 0 };
        let ty = parser
            .ty()
            .ok_or_else(|| TypeError::Syntax(text.to_owned()))?;
        parser.spaces();
        if parser.at != text.len() {
            return Err(TypeError::Syntax(text.to_owned()));
        }
        ty.check_place(place, true)?;
        Ok(ty)
    }

    fn check_place(&self, place: TypePlace, top: bool) -> Result<(), TypeError> {
        match self {
            Self::Unit if !(top && place == TypePlace::Output) => Err(TypeError::UnitPlace),
            Self::Optional(_) if !top => Err(TypeError::OptionalNested),
            Self::Optional(inner) => match **inner {
                Self::Unit => Err(TypeError::UnitPlace),
                _ => inner.check_place(place, false),
            },
            Self::List(item) => item.check_place(place, false),
            Self::Map(k, v) => {
                // FS-EXPR-04: a key is a string or a named type, which must then be an enum.
                if !matches!(**k, Self::Primitive(Primitive::String) | Self::Named(_)) {
                    return Err(TypeError::MapKey);
                }
                k.check_place(place, false)?;
                v.check_place(place, false)
            }
            _ => Ok(()),
        }
    }

    /// The named types used as map keys: each must resolve to an enum (FS-EXPR-04).
    #[must_use]
    pub fn named_keys(&self) -> Vec<&TypeName> {
        match self {
            Self::Map(k, v) => {
                let mut out = match &**k {
                    Self::Named(n) => vec![n],
                    _ => Vec::new(),
                };
                out.extend(v.named_keys());
                out
            }
            Self::List(t) | Self::Optional(t) => t.named_keys(),
            _ => Vec::new(),
        }
    }

    /// Every named type the expression mentions, left to right.
    #[must_use]
    pub fn names(&self) -> Vec<&TypeName> {
        let mut out = Vec::new();
        self.collect_names(&mut out);
        out
    }

    fn collect_names<'a>(&'a self, out: &mut Vec<&'a TypeName>) {
        match self {
            Self::Named(n) => out.push(n),
            Self::List(t) | Self::Optional(t) => t.collect_names(out),
            Self::Map(k, v) => {
                k.collect_names(out);
                v.collect_names(out);
            }
            Self::Primitive(_) | Self::Unit => {}
        }
    }
}

impl fmt::Display for TypeExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Primitive(p) => f.write_str(p.name()),
            Self::Unit => f.write_str("unit"),
            Self::List(t) => write!(f, "list<{t}>"),
            Self::Map(k, v) => write!(f, "map<{k}, {v}>"),
            Self::Optional(t) => write!(f, "optional<{t}>"),
            Self::Named(n) => n.fmt(f),
        }
    }
}

struct Parser<'t> {
    text: &'t str,
    at: usize,
}

impl Parser<'_> {
    fn spaces(&mut self) {
        while self.text[self.at..].starts_with(' ') {
            self.at += 1;
        }
    }

    fn eat(&mut self, token: char) -> Option<()> {
        self.spaces();
        self.text[self.at..]
            .starts_with(token)
            .then(|| self.at += token.len_utf8())
    }

    fn ident(&mut self) -> Option<&str> {
        let rest = &self.text[self.at..];
        let len = rest
            .char_indices()
            .find(|(i, c)| !(c.is_ascii_alphanumeric() && (*i > 0 || c.is_ascii_alphabetic())))
            .map_or(rest.len(), |(i, _)| i);
        (len > 0).then(|| {
            self.at += len;
            &rest[..len]
        })
    }

    fn ty(&mut self) -> Option<TypeExpr> {
        // No space before a type: `list< int>` is fine (spaces after `<`), a leading space is not.
        let start = self.at;
        let word = self.ident()?.to_owned();
        let generic = |p: &mut Self, args: usize| -> Option<Vec<TypeExpr>> {
            p.eat('<')?;
            let mut out = Vec::new();
            for i in 0..args {
                if i > 0 {
                    p.eat(',')?;
                }
                p.spaces();
                out.push(p.ty()?);
            }
            p.eat('>')?;
            Some(out)
        };
        let ty = match word.as_str() {
            "unit" => TypeExpr::Unit,
            "list" => TypeExpr::List(Box::new(generic(self, 1)?.pop()?)),
            "optional" => TypeExpr::Optional(Box::new(generic(self, 1)?.pop()?)),
            "map" => {
                let mut kv = generic(self, 2)?;
                let v = kv.pop()?;
                let k = kv.pop()?;
                TypeExpr::Map(Box::new(k), Box::new(v))
            }
            _ => {
                if let Some((_, p)) = Primitive::ALL.iter().find(|(n, _)| *n == word) {
                    TypeExpr::Primitive(*p)
                } else if self.text[self.at..].starts_with('.') {
                    if !word.starts_with(|c: char| c.is_ascii_lowercase()) {
                        self.at = start;
                        return None;
                    }
                    self.at += 1;
                    let name = self.ident()?.to_owned();
                    TypeExpr::Named(TypeName {
                        alias: Some(word),
                        name,
                    })
                } else {
                    TypeExpr::Named(TypeName {
                        alias: None,
                        name: word,
                    })
                }
            }
        };
        Some(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<TypeExpr, TypeError> {
        TypeExpr::parse(text, TypePlace::Value)
    }

    // spec: FS-EXPR-01
    #[test]
    fn fs_expr_01_every_form_parses() {
        for text in [
            "string",
            "int",
            "double",
            "bool",
            "bytes",
            "timestamp",
            "duration",
            "list<int>",
            "map<string, int>",
            "optional<string>",
            "Loan",
            "domain.Loan",
            "list<domain.Loan>",
            "map<LoanStatus, list<map<string, double>>>",
        ] {
            let ty = parse(text).unwrap();
            assert_eq!(ty.to_string(), text);
        }
        assert_eq!(
            TypeExpr::parse("unit", TypePlace::Output).unwrap(),
            TypeExpr::Unit
        );
    }

    // spec: FS-EXPR-01, FS-EXPR-02
    #[test]
    fn fs_expr_01_canonical_spelling() {
        assert_eq!(
            parse("map< string ,int >").unwrap().to_string(),
            "map<string, int>"
        );
        assert_eq!(
            parse("map<string,int>").unwrap(),
            parse("map<string, int>").unwrap()
        );
    }

    // spec: FS-EXPR-01
    #[test]
    fn fs_expr_01_bad_syntax_is_located() {
        for bad in [
            "list<int",
            "list<int>>",
            "",
            " int",
            "Domain.Loan",
            "map<int>",
            "list<>",
            "a.b.C",
            "1x",
            "int?",
        ] {
            assert_eq!(
                parse(bad).map_err(|e| e.rule()),
                Err("expr/type-syntax"),
                "{bad:?}"
            );
        }
    }

    // spec: FS-EXPR-05
    #[test]
    fn fs_expr_05_nested_optional_is_refused() {
        assert_eq!(
            parse("list<optional<string>>"),
            Err(TypeError::OptionalNested)
        );
        assert_eq!(
            parse("optional<optional<int>>"),
            Err(TypeError::OptionalNested)
        );
        assert!(parse("optional<timestamp>").is_ok());
    }

    // spec: FS-EXPR-06
    #[test]
    fn fs_expr_06_unit_field_is_refused() {
        assert_eq!(parse("unit"), Err(TypeError::UnitPlace));
        assert_eq!(
            TypeExpr::parse("list<unit>", TypePlace::Output),
            Err(TypeError::UnitPlace)
        );
        assert_eq!(
            TypeExpr::parse("optional<unit>", TypePlace::Output),
            Err(TypeError::UnitPlace)
        );
    }

    #[test]
    fn names_are_listed_in_order() {
        let ty = parse("map<LoanStatus, list<domain.Loan>>").unwrap();
        let names: Vec<String> = ty.names().iter().map(ToString::to_string).collect();
        assert_eq!(names, ["LoanStatus", "domain.Loan"]);
    }
}
