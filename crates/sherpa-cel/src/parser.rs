//! `parser.js`: the lexer reads UTF-16 code units, as JavaScript indexes a string.

use crate::ast::{BinOp, Comp, CompKind, Node, Op};
use crate::error::CelErr;
use crate::value::{Value, from_u16s};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tok {
    Eof,
    Number,
    Str,
    Boolean,
    Null,
    Ident,
    Plus,
    Minus,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
    In,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Dot,
    Comma,
    Colon,
    Question,
    Bytes,
}

impl Tok {
    fn name(self) -> &'static str {
        match self {
            Tok::Eof => "EOF",
            Tok::Number => "NUMBER",
            Tok::Str => "STRING",
            Tok::Boolean => "BOOLEAN",
            Tok::Null => "NULL",
            Tok::Ident => "IDENTIFIER",
            Tok::Plus => "PLUS",
            Tok::Minus => "MINUS",
            Tok::Mul => "MULTIPLY",
            Tok::Div => "DIVIDE",
            Tok::Mod => "MODULO",
            Tok::Eq => "EQ",
            Tok::Ne => "NE",
            Tok::Lt => "LT",
            Tok::Le => "LE",
            Tok::Gt => "GT",
            Tok::Ge => "GE",
            Tok::And => "AND",
            Tok::Or => "OR",
            Tok::Not => "NOT",
            Tok::In => "IN",
            Tok::LParen => "LPAREN",
            Tok::RParen => "RPAREN",
            Tok::LBracket => "LBRACKET",
            Tok::RBracket => "RBRACKET",
            Tok::LBrace => "LBRACE",
            Tok::RBrace => "RBRACE",
            Tok::Dot => "DOT",
            Tok::Comma => "COMMA",
            Tok::Colon => "COLON",
            Tok::Question => "QUESTION",
            Tok::Bytes => "BYTES",
        }
    }
}

pub const RESERVED: [&str; 19] = [
    "as",
    "break",
    "const",
    "continue",
    "else",
    "for",
    "function",
    "if",
    "import",
    "let",
    "loop",
    "package",
    "namespace",
    "return",
    "var",
    "void",
    "while",
    "__proto__",
    "prototype",
];

const MAX_DEPTH: i64 = 250;
const MAX_NODES: i64 = 100_000;
const MAX_LIST: i64 = 1000;
const MAX_MAP: i64 = 1000;
const MAX_ARGS: i64 = 32;

fn perr(code: &'static str, message: impl Into<String>) -> CelErr {
    CelErr::coded(code, message)
}

struct Lexer {
    input: Vec<u16>,
    pos: usize,
    tok: Tok,
    tok_pos: usize,
    value: Option<Value>,
    ident: String,
}

fn ident_char(c: u16) -> bool {
    if !(48..=122).contains(&c) {
        return false;
    }
    c >= 97 || (65..=90).contains(&c) || c <= 57 || c == 95
}

fn is_hex(c: u16) -> bool {
    matches!(c, 48..=57 | 97..=102 | 65..=70)
}

impl Lexer {
    fn at(&self, i: usize) -> Option<u16> {
        self.input.get(i).copied()
    }
    fn set(&mut self, pos: usize, tok: Tok, value: Option<Value>) {
        self.tok_pos = pos;
        self.tok = tok;
        self.value = value;
    }

    fn next(&mut self) -> Result<(), CelErr> {
        loop {
            let pos = self.pos;
            let Some(ch) = self.at(pos) else {
                self.set(pos, Tok::Eof, None);
                return Ok(());
            };
            let next = self.at(pos + 1);
            let two = |l: &mut Lexer, t: Tok| {
                l.pos += 2;
                l.set(pos, t, None);
                Ok(())
            };
            let one = |l: &mut Lexer, t: Tok| {
                l.pos += 1;
                l.set(pos, t, None);
                Ok(())
            };
            match ch {
                32 | 9 | 10 | 13 => {
                    self.pos += 1;
                    continue;
                }
                61 if next == Some(61) => return two(self, Tok::Eq),
                38 if next == Some(38) => return two(self, Tok::And),
                124 if next == Some(124) => return two(self, Tok::Or),
                43 => return one(self, Tok::Plus),
                45 => return one(self, Tok::Minus),
                42 => return one(self, Tok::Mul),
                47 => {
                    if next == Some(47) {
                        while self.pos < self.input.len() && self.input[self.pos] != 10 {
                            self.pos += 1;
                        }
                        continue;
                    }
                    return one(self, Tok::Div);
                }
                37 => return one(self, Tok::Mod),
                60 => {
                    return if next == Some(61) {
                        two(self, Tok::Le)
                    } else {
                        one(self, Tok::Lt)
                    };
                }
                62 => {
                    return if next == Some(61) {
                        two(self, Tok::Ge)
                    } else {
                        one(self, Tok::Gt)
                    };
                }
                33 => {
                    return if next == Some(61) {
                        two(self, Tok::Ne)
                    } else {
                        one(self, Tok::Not)
                    };
                }
                40 => return one(self, Tok::LParen),
                41 => return one(self, Tok::RParen),
                91 => return one(self, Tok::LBracket),
                93 => return one(self, Tok::RBracket),
                123 => return one(self, Tok::LBrace),
                125 => return one(self, Tok::RBrace),
                46 => return one(self, Tok::Dot),
                44 => return one(self, Tok::Comma),
                58 => return one(self, Tok::Colon),
                63 => return one(self, Tok::Question),
                34 | 39 => return self.read_string(ch, None),
                98 | 66 | 114 | 82 => {
                    if next == Some(34) || next == Some(39) {
                        self.pos += 1;
                        return self.read_string(next.unwrap(), Some(ch));
                    }
                    return self.read_ident();
                }
                _ => {
                    if (48..=57).contains(&ch) {
                        return self.read_number();
                    }
                    if ident_char(ch) {
                        return self.read_ident();
                    }
                }
            }
            return Err(perr(
                "unexpected_character",
                format!("Unexpected character: {}", from_u16s(&[ch])),
            ));
        }
    }

    fn digits(&self, mut pos: usize) -> usize {
        while pos < self.input.len() && (48..=57).contains(&self.input[pos]) {
            pos += 1;
        }
        pos
    }

    fn big_int(
        &mut self,
        start: usize,
        end: usize,
        hex: bool,
        unsigned: Option<u16>,
    ) -> Result<(), CelErr> {
        let text = from_u16s(&self.input[start..end]);
        let parsed = if hex {
            i128::from_str_radix(&text[2..], 16)
                .ok()
                .filter(|_| text.len() > 2)
        } else {
            text.parse::<i128>().ok()
        };
        if unsigned == Some(117) || unsigned == Some(85) {
            self.pos += 1;
            if let Some(v) = parsed.filter(|v| (0..=u64::MAX as i128).contains(v)) {
                self.set(start, Tok::Number, Some(Value::Uint(v)));
                return Ok(());
            }
        } else if let Some(v) = parsed {
            self.set(start, Tok::Number, Some(Value::Int(v)));
            return Ok(());
        }
        Err(if hex {
            perr(
                "invalid_hex_integer",
                format!("Invalid hex integer: {text}"),
            )
        } else {
            perr("invalid_integer", format!("Invalid integer: {text}"))
        })
    }

    fn read_number(&mut self) -> Result<(), CelErr> {
        let start = self.pos;
        let len = self.input.len();
        let mut pos = start;
        if self.at(pos) == Some(48) && matches!(self.at(pos + 1), Some(120) | Some(88)) {
            pos += 2;
            while pos < len && is_hex(self.input[pos]) {
                pos += 1;
            }
            self.pos = pos;
            let u = self.at(pos);
            return self.big_int(start, pos, true, u);
        }
        pos = self.digits(pos);
        if pos + 1 < len {
            let mut double = false;
            let mut after = if self.at(pos) == Some(46) {
                self.digits(pos + 1)
            } else {
                pos + 1
            };
            if after != pos + 1 {
                double = true;
                pos = after;
            }
            after = self.exponent(pos)?;
            if after != pos {
                double = true;
                pos = after;
            }
            if double {
                self.pos = pos;
                let text = from_u16s(&self.input[start..pos]);
                let v: f64 = text.parse().unwrap_or(f64::NAN);
                if v.is_finite() {
                    self.set(start, Tok::Number, Some(Value::Double(v)));
                    return Ok(());
                }
                return Err(perr(
                    "invalid_number",
                    format!("Invalid number: {}", sherpa_js::js_number(v)),
                ));
            }
        }
        self.pos = pos;
        let u = self.at(pos);
        self.big_int(start, pos, false, u)
    }

    fn exponent(&self, mut pos: usize) -> Result<usize, CelErr> {
        let ch = self.at(pos);
        if ch == Some(101) || ch == Some(69) {
            pos += 1;
            let ch = self.at(pos);
            if ch == Some(45) || ch == Some(43) {
                pos += 1;
            }
            let start = pos;
            pos = self.digits(pos);
            if start == pos {
                return Err(perr("invalid_exponent", "Invalid exponent"));
            }
        }
        Ok(pos)
    }

    fn read_string(&mut self, del: u16, prefix: Option<u16>) -> Result<(), CelErr> {
        let s = self.pos;
        if self.at(s + 1) == Some(del) && self.at(s + 2) == Some(del) {
            return self.read_triple(del, prefix);
        }
        let len = self.input.len();
        let mut pos = s + 1;
        while pos < len {
            let ch = self.input[pos];
            if ch == del {
                let raw = self.input[s + 1..pos].to_vec();
                self.pos = pos + 1;
                return self.close(raw, prefix, s);
            }
            if ch == 10 || ch == 13 {
                return Err(perr(
                    "newline_in_string",
                    "Newlines not allowed in single-quoted strings",
                ));
            }
            if ch == 92 {
                pos += 1;
            }
            pos += 1;
        }
        Err(perr("unterminated_string", "Unterminated string"))
    }

    fn read_triple(&mut self, del: u16, prefix: Option<u16>) -> Result<(), CelErr> {
        let s = self.pos;
        let len = self.input.len();
        let mut pos = s + 3;
        while pos < len {
            let ch = self.input[pos];
            if ch == del && self.at(pos + 1) == Some(del) && self.at(pos + 2) == Some(del) {
                let raw = self.input[s + 3..pos].to_vec();
                self.pos = pos + 3;
                return self.close(raw, prefix, s);
            }
            if ch == 92 {
                pos += 1;
            }
            pos += 1;
        }
        Err(perr(
            "unterminated_triple_quoted_string",
            "Unterminated triple-quoted string",
        ))
    }

    fn close(&mut self, raw: Vec<u16>, prefix: Option<u16>, start: usize) -> Result<(), CelErr> {
        match prefix {
            Some(98) | Some(66) => {
                let p = escapes(&raw, true)?;
                let bytes: Vec<u8> = p.iter().map(|c| (c & 0xff) as u8).collect();
                self.set(
                    start,
                    Tok::Bytes,
                    Some(Value::Bytes(std::rc::Rc::new(bytes), false)),
                );
            }
            Some(114) | Some(82) => self.set(start, Tok::Str, Some(Value::str(&from_u16s(&raw)))),
            _ => {
                let p = escapes(&raw, false)?;
                self.set(start, Tok::Str, Some(Value::str(&from_u16s(&p))));
            }
        }
        Ok(())
    }

    fn read_ident(&mut self) -> Result<(), CelErr> {
        let pos = self.pos;
        let mut p = pos;
        while p < self.input.len() && ident_char(self.input[p]) {
            p += 1;
        }
        self.pos = p;
        let text = from_u16s(&self.input[pos..p]);
        match text.as_str() {
            "true" => self.set(pos, Tok::Boolean, Some(Value::Bool(true))),
            "false" => self.set(pos, Tok::Boolean, Some(Value::Bool(false))),
            "null" => self.set(pos, Tok::Null, Some(Value::Null)),
            "in" => self.set(pos, Tok::In, None),
            _ => {
                self.ident = text;
                self.set(pos, Tok::Ident, None);
            }
        }
        Ok(())
    }
}

fn escapes(s: &[u16], bytes: bool) -> Result<Vec<u16>, CelErr> {
    if !s.contains(&92) {
        return Ok(s.to_vec());
    }
    let len = s.len();
    let mut out = Vec::new();
    let mut i = 0;
    let text = |a: usize, b: usize| from_u16s(&s[a.min(len)..b.min(len)]);
    while i < len {
        if s[i] != 92 || i + 1 >= len {
            out.push(s[i]);
            i += 1;
            continue;
        }
        let next = s[i + 1];
        let simple = match next {
            92 => Some(92),
            63 => Some(63),
            34 => Some(34),
            39 => Some(39),
            96 => Some(96),
            97 => Some(7),
            98 => Some(8),
            102 => Some(12),
            110 => Some(10),
            114 => Some(13),
            116 => Some(9),
            118 => Some(11),
            _ => None,
        };
        if let Some(c) = simple {
            out.push(c);
            i += 2;
        } else if next == 117 || next == 85 {
            let n = from_u16s(&[next]);
            if bytes {
                return Err(perr(
                    "bytes_unicode_escape",
                    format!("\\{n} not allowed in bytes literals"),
                ));
            }
            let hex_len = if next == 117 { 4 } else { 8 };
            let hex = text(i + 2, i + 2 + hex_len);
            let ok = hex.encode_utf16().count() == hex_len
                && !hex.is_empty()
                && hex.chars().all(|c| c.is_ascii_hexdigit());
            let c = if ok {
                u32::from_str_radix(&hex, 16).unwrap_or(u32::MAX)
            } else {
                u32::MAX
            };
            if !ok || c > 0x10ffff {
                return Err(perr(
                    "invalid_unicode_escape",
                    format!("Invalid Unicode escape: \\{n}{hex}"),
                ));
            }
            if (0xd800..=0xdfff).contains(&c) {
                return Err(perr(
                    "invalid_unicode_surrogate",
                    format!("Invalid Unicode surrogate: \\{n}{hex}"),
                ));
            }
            let mut buf = [0u16; 2];
            out.extend_from_slice(char::from_u32(c).unwrap().encode_utf16(&mut buf));
            i += 2 + hex_len;
        } else if next == 120 || next == 88 {
            let h = text(i + 2, i + 4);
            if h.len() != 2 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(perr(
                    "invalid_hex_escape",
                    format!("Invalid hex escape: \\{}{h}", from_u16s(&[next])),
                ));
            }
            out.push(u16::from_str_radix(&h, 16).unwrap());
            i += 4;
        } else if (48..=55).contains(&next) {
            let o = text(i + 1, i + 4);
            if o.len() != 3 || !o.chars().all(|c| ('0'..='7').contains(&c)) {
                return Err(perr(
                    "invalid_octal_escape",
                    "Octal escape must be 3 digits",
                ));
            }
            let v = u16::from_str_radix(&o, 8).unwrap();
            if v > 0xff {
                return Err(perr(
                    "octal_escape_out_of_range",
                    format!("Octal escape out of range: \\{o}"),
                ));
            }
            out.push(v);
            i += 4;
        } else {
            return Err(perr(
                "invalid_escape_sequence",
                format!("Invalid escape sequence: \\{}", from_u16s(&[next])),
            ));
        }
    }
    Ok(out)
}

pub struct Parser {
    lx: Lexer,
    depth: i64,
    nodes: i64,
    next_id: usize,
}

impl Parser {
    fn node(&mut self, op: Op) -> Result<Node, CelErr> {
        let n = self.synthetic(op);
        if self.nodes == 0 {
            return Err(perr(
                "limit_exceeded",
                format!("Exceeded maxAstNodes ({MAX_NODES})"),
            ));
        }
        self.nodes -= 1;
        Ok(n)
    }

    fn synthetic(&mut self, op: Op) -> Node {
        self.next_id += 1;
        Node {
            id: self.next_id,
            op,
        }
    }

    fn advance(&mut self) -> Result<(), CelErr> {
        self.lx.next()
    }

    fn is(&self, t: Tok) -> bool {
        self.lx.tok == t
    }

    fn consume(&mut self, t: Tok) -> Result<(), CelErr> {
        if self.lx.tok == t {
            return self.advance();
        }
        Err(perr(
            "expected_token",
            format!("Expected {}, got {}", t.name(), self.lx.tok.name()),
        ))
    }

    fn limit(&self, key: &str, n: i64) -> CelErr {
        perr("limit_exceeded", format!("Exceeded {key} ({n})"))
    }

    fn expression(&mut self) -> Result<Node, CelErr> {
        if self.depth == 0 {
            return Err(self.limit("maxDepth", MAX_DEPTH));
        }
        self.depth -= 1;
        let expr = self.or()?;
        if !self.is(Tok::Question) {
            self.depth += 1;
            return Ok(expr);
        }
        self.advance()?;
        let a = self.expression()?;
        self.consume(Tok::Colon)?;
        let b = self.expression()?;
        self.depth += 1;
        self.node(Op::Ternary(Box::new(expr), Box::new(a), Box::new(b), None))
    }

    fn or(&mut self) -> Result<Node, CelErr> {
        let mut e = self.and()?;
        while self.is(Tok::Or) {
            self.advance()?;
            let r = self.and()?;
            e = self.node(Op::Or(Box::new(e), Box::new(r)))?;
        }
        Ok(e)
    }

    fn and(&mut self) -> Result<Node, CelErr> {
        let mut e = self.equality()?;
        while self.is(Tok::And) {
            self.advance()?;
            let r = self.equality()?;
            e = self.node(Op::And(Box::new(e), Box::new(r)))?;
        }
        Ok(e)
    }

    fn binary(
        &mut self,
        ops: &[(Tok, BinOp)],
        next: fn(&mut Parser) -> Result<Node, CelErr>,
    ) -> Result<Node, CelErr> {
        let mut e = next(self)?;
        while let Some(&(_, op)) = ops.iter().find(|(t, _)| self.is(*t)) {
            self.advance()?;
            let r = next(self)?;
            e = self.node(Op::Binary(op, Box::new(e), Box::new(r)))?;
        }
        Ok(e)
    }

    fn equality(&mut self) -> Result<Node, CelErr> {
        self.binary(
            &[(Tok::Eq, BinOp::Eq), (Tok::Ne, BinOp::Ne)],
            Parser::relational,
        )
    }
    fn relational(&mut self) -> Result<Node, CelErr> {
        self.binary(
            &[
                (Tok::Lt, BinOp::Lt),
                (Tok::Le, BinOp::Le),
                (Tok::Gt, BinOp::Gt),
                (Tok::Ge, BinOp::Ge),
                (Tok::In, BinOp::In),
            ],
            Parser::additive,
        )
    }
    fn additive(&mut self) -> Result<Node, CelErr> {
        self.binary(
            &[(Tok::Plus, BinOp::Add), (Tok::Minus, BinOp::Sub)],
            Parser::multiplicative,
        )
    }
    fn multiplicative(&mut self) -> Result<Node, CelErr> {
        self.binary(
            &[
                (Tok::Mul, BinOp::Mul),
                (Tok::Div, BinOp::Div),
                (Tok::Mod, BinOp::Mod),
            ],
            Parser::unary,
        )
    }

    fn unary(&mut self) -> Result<Node, CelErr> {
        if self.is(Tok::Not) {
            self.advance()?;
            let a = self.unary()?;
            return self.node(Op::Not(Box::new(a)));
        }
        if self.is(Tok::Minus) {
            self.advance()?;
            let a = self.unary()?;
            return self.node(Op::Neg(Box::new(a)));
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Node, CelErr> {
        let mut expr = self.primary()?;
        let depth = self.depth;
        loop {
            if self.is(Tok::Dot) {
                self.advance()?;
                if self.depth == 0 {
                    return Err(self.limit("maxDepth", MAX_DEPTH));
                }
                self.depth -= 1;
                let name = self.lx.ident.clone();
                let was_ident = self.is(Tok::Ident);
                self.consume(Tok::Ident)?;
                let name = if was_ident { name } else { String::new() };
                if self.is(Tok::LParen) {
                    self.advance()?;
                    let args = self.arguments()?;
                    self.consume(Tok::RParen)?;
                    expr = self.expand(name, Some(expr), args)?;
                } else {
                    expr = self.node(Op::Field(Box::new(expr), name))?;
                }
                continue;
            }
            if self.is(Tok::LBracket) {
                self.advance()?;
                if self.depth == 0 {
                    return Err(self.limit("maxDepth", MAX_DEPTH));
                }
                self.depth -= 1;
                let index = self.expression()?;
                self.consume(Tok::RBracket)?;
                expr = self.node(Op::Index(Box::new(expr), Box::new(index)))?;
                continue;
            }
            break;
        }
        self.depth = depth;
        Ok(expr)
    }

    fn primary(&mut self) -> Result<Node, CelErr> {
        match self.lx.tok {
            Tok::Number | Tok::Str | Tok::Bytes | Tok::Boolean | Tok::Null => {
                let v = self.lx.value.take().unwrap_or(Value::Null);
                let n = self.node(Op::Value(v))?;
                self.advance()?;
                Ok(n)
            }
            Tok::Ident => {
                let name = self.lx.ident.clone();
                self.advance()?;
                if RESERVED.contains(&name.as_str()) {
                    return Err(perr(
                        "reserved_identifier",
                        format!("Reserved identifier: {name}"),
                    ));
                }
                if !self.is(Tok::LParen) {
                    return self.node(Op::Id(name));
                }
                self.advance()?;
                let args = self.arguments()?;
                self.consume(Tok::RParen)?;
                self.expand(name, None, args)
            }
            Tok::LParen => {
                self.consume(Tok::LParen)?;
                let e = self.expression()?;
                self.consume(Tok::RParen)?;
                Ok(e)
            }
            Tok::LBracket => self.list(),
            Tok::LBrace => self.map(),
            t => Err(perr(
                "unexpected_token",
                format!("Unexpected token: {}", t.name()),
            )),
        }
    }

    fn list(&mut self) -> Result<Node, CelErr> {
        self.consume(Tok::LBracket)?;
        let mut items = Vec::new();
        let mut left = MAX_LIST;
        if !self.is(Tok::RBracket) {
            items.push(self.expression()?);
            if left == 0 {
                return Err(self.limit("maxListElements", MAX_LIST));
            }
            left -= 1;
            while self.is(Tok::Comma) {
                self.advance()?;
                if self.is(Tok::RBracket) {
                    break;
                }
                items.push(self.expression()?);
                if left == 0 {
                    return Err(self.limit("maxListElements", MAX_LIST));
                }
                left -= 1;
            }
        }
        self.consume(Tok::RBracket)?;
        self.node(Op::List(items))
    }

    fn map(&mut self) -> Result<Node, CelErr> {
        self.consume(Tok::LBrace)?;
        let mut entries = Vec::new();
        let mut left = MAX_MAP;
        if !self.is(Tok::RBrace) {
            entries.push(self.property()?);
            if left == 0 {
                return Err(self.limit("maxMapEntries", MAX_MAP));
            }
            left -= 1;
            while self.is(Tok::Comma) {
                self.advance()?;
                if self.is(Tok::RBrace) {
                    break;
                }
                entries.push(self.property()?);
                if left == 0 {
                    return Err(self.limit("maxMapEntries", MAX_MAP));
                }
                left -= 1;
            }
        }
        self.consume(Tok::RBrace)?;
        self.node(Op::Map(entries))
    }

    fn property(&mut self) -> Result<(Node, Node), CelErr> {
        let k = self.expression()?;
        self.consume(Tok::Colon)?;
        let v = self.expression()?;
        Ok((k, v))
    }

    fn arguments(&mut self) -> Result<Vec<Node>, CelErr> {
        let mut args = Vec::new();
        let mut left = MAX_ARGS;
        if !self.is(Tok::RParen) {
            args.push(self.expression()?);
            if left == 0 {
                return Err(self.limit("maxCallArguments", MAX_ARGS));
            }
            left -= 1;
            while self.is(Tok::Comma) {
                self.advance()?;
                if self.is(Tok::RParen) {
                    break;
                }
                args.push(self.expression()?);
                if left == 0 {
                    return Err(self.limit("maxCallArguments", MAX_ARGS));
                }
                left -= 1;
            }
        }
        Ok(args)
    }

    /// `#expandMacro`: a call is a macro by its name, whether it has a receiver, and how many arguments it has.
    fn expand(
        &mut self,
        name: String,
        receiver: Option<Node>,
        mut args: Vec<Node>,
    ) -> Result<Node, CelErr> {
        let argc = args.len();
        let macro_kind = match (receiver.is_some(), name.as_str(), argc) {
            (false, "has", 1) => "has",
            (true, "all", 2) => "all",
            (true, "exists", 2) => "exists",
            (true, "exists_one", 2) => "exists_one",
            (true, "map", 2) => "map",
            (true, "map", 3) => "map3",
            (true, "filter", 2) => "filter",
            (true, "bind", 3) => "bind",
            (true, "or", 1) => "or",
            (true, "orValue", 1) => "orValue",
            _ => {
                // Counted as a node before a macro looks at it.
                return match receiver {
                    Some(r) => self.node(Op::RCall(name, Box::new(r), args)),
                    None => self.node(Op::Call(name, args)),
                };
            }
        };
        if self.nodes == 0 {
            return Err(perr(
                "limit_exceeded",
                format!("Exceeded maxAstNodes ({MAX_NODES})"),
            ));
        }
        self.nodes -= 1;
        let id_of = |n: &Node, msg: &str| -> Result<String, CelErr> {
            match &n.op {
                Op::Id(s) => Ok(s.clone()),
                _ => Err(perr("invalid_macro_argument", msg.to_string())),
            }
        };
        match macro_kind {
            "has" => Ok(self.synthetic(Op::Has(Box::new(args.remove(0))))),
            "bind" => {
                let var = id_of(&args[0], "invalid variable argument")?;
                let exp = args.pop().unwrap();
                let val = args.pop().unwrap();
                Ok(self.synthetic(Op::Bind(var, Box::new(val), Box::new(exp))))
            }
            "or" => Ok(self.synthetic(Op::OptOr(
                Box::new(receiver.unwrap()),
                Box::new(args.remove(0)),
            ))),
            "orValue" => Ok(self.synthetic(Op::OptOrValue(
                Box::new(receiver.unwrap()),
                Box::new(args.remove(0)),
            ))),
            "all" | "exists" | "exists_one" => {
                let label: &'static str = match macro_kind {
                    "all" => "all(var, predicate) predicate must return bool",
                    "exists" => "exists(var, predicate) predicate must return bool",
                    _ => "exists_one(var, predicate) predicate must return bool",
                };
                let invalid =
                    format!("{macro_kind}(var, predicate) invalid predicate iteration variable");
                let predicate = args.pop().unwrap();
                let var_node = args.pop().unwrap();
                let (kind, init, step) = if macro_kind == "exists_one" {
                    let init = self.synthetic(Op::Value(Value::Double(0.0)));
                    let inc = self.synthetic(Op::AccuInc);
                    let accu = self.synthetic(Op::AccuValue);
                    (
                        CompKind::ExistsOne,
                        init,
                        self.synthetic(Op::Ternary(
                            Box::new(predicate),
                            Box::new(inc),
                            Box::new(accu),
                            Some(label),
                        )),
                    )
                } else {
                    let all = macro_kind == "all";
                    let init = self.synthetic(Op::Value(Value::Bool(all)));
                    let t = self.synthetic(Op::Value(Value::Bool(true)));
                    let f = self.synthetic(Op::Value(Value::Bool(false)));
                    (
                        if all { CompKind::All } else { CompKind::Exists },
                        init,
                        self.synthetic(Op::Ternary(
                            Box::new(predicate),
                            Box::new(t),
                            Box::new(f),
                            Some(label),
                        )),
                    )
                };
                let var = id_of(&var_node, &invalid)?;
                Ok(self.synthetic(Op::Comp(Box::new(Comp {
                    kind,
                    iterable: receiver.unwrap(),
                    var,
                    init,
                    step,
                }))))
            }
            "map" | "map3" => {
                let desc = if macro_kind == "map3" {
                    "map(var, filter, transform)"
                } else {
                    "map(var, transform)"
                };
                let transform = args.pop().unwrap();
                let predicate = if macro_kind == "map3" {
                    Some(args.pop().unwrap())
                } else {
                    None
                };
                let var_node = args.pop().unwrap();
                let mut step = self.synthetic(Op::AccuPush(Box::new(transform)));
                if let Some(p) = predicate {
                    let label: &'static str = if macro_kind == "map3" {
                        "map(var, filter, transform) filter predicate must return bool"
                    } else {
                        "map(var, transform) filter predicate must return bool"
                    };
                    let accu = self.synthetic(Op::AccuValue);
                    step = self.synthetic(Op::Ternary(
                        Box::new(p),
                        Box::new(step),
                        Box::new(accu),
                        Some(label),
                    ));
                }
                let var = id_of(
                    &var_node,
                    &format!("{desc} invalid predicate iteration variable"),
                )?;
                let init = self.synthetic(Op::List(Vec::new()));
                Ok(self.synthetic(Op::Comp(Box::new(Comp {
                    kind: CompKind::Map,
                    iterable: receiver.unwrap(),
                    var,
                    init,
                    step,
                }))))
            }
            _ => {
                let var = id_of(
                    &args[0],
                    "filter(var, predicate) invalid predicate iteration variable",
                )?;
                let predicate = args.pop().unwrap();
                let accu = self.synthetic(Op::AccuValue);
                let id = self.synthetic(Op::Id(var.clone()));
                let push = self.synthetic(Op::AccuPush(Box::new(id)));
                let step = self.synthetic(Op::Ternary(
                    Box::new(predicate),
                    Box::new(push),
                    Box::new(accu),
                    Some("filter(var, predicate) predicate must return bool"),
                ));
                let init = self.synthetic(Op::List(Vec::new()));
                Ok(self.synthetic(Op::Comp(Box::new(Comp {
                    kind: CompKind::Filter,
                    iterable: receiver.unwrap(),
                    var,
                    init,
                    step,
                }))))
            }
        }
    }
}

/// Parses an expression.
pub fn parse(input: &str) -> Result<Node, CelErr> {
    let mut p = Parser {
        lx: Lexer {
            input: input.encode_utf16().collect(),
            pos: 0,
            tok: Tok::Eof,
            tok_pos: 0,
            value: None,
            ident: String::new(),
        },
        depth: MAX_DEPTH,
        nodes: MAX_NODES,
        next_id: 0,
    };
    p.advance()?;
    let e = p.expression()?;
    if p.is(Tok::Eof) {
        return Ok(e);
    }
    let at = p.lx.pos.saturating_sub(1);
    Err(perr(
        "unexpected_character",
        format!(
            "Unexpected character: '{}'",
            from_u16s(&p.lx.input[at..at + 1])
        ),
    ))
}
