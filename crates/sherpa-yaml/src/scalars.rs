//! The flow and block scalar resolvers and the core schema's scalar tags of eemeli/yaml 2.9.1 (ISC licence, Copyright Eemeli
//! Aro): `compose/resolve-flow-scalar.js`, `compose/resolve-block-scalar.js`, `schema/core/*.js`. Text is UTF-16.

use crate::cst::{St, Token, Ty};

pub type U16s = Vec<u16>;

const SP: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;
const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;

pub fn u(s: &str) -> U16s {
    s.encode_utf16().collect()
}

/// A problem found while resolving a scalar: a position relative to the input, and a code.
pub struct Problem {
    pub pos: (usize, usize),
    pub code: &'static str,
}

fn at(s: &[u16], i: i64) -> Option<u16> {
    if i < 0 {
        None
    } else {
        s.get(i as usize).copied()
    }
}

fn is_sp_tab(ch: u16) -> bool {
    ch == SP || ch == TAB
}

/// `unfoldLines`: folds the lines of a plain or single-quoted scalar.
pub fn unfold_lines(source: &[u16]) -> U16s {
    // The lines that end with \n (and a \r before it), as `/(.*?)\r?\n/sy` finds them.
    let mut lines: Vec<&[u16]> = Vec::new();
    let mut pos = 0;
    while let Some(nl) = source[pos..].iter().position(|&c| c == LF) {
        let end = pos + nl;
        let content_end = if end > pos && source[end - 1] == CR {
            end - 1
        } else {
            end
        };
        lines.push(&source[pos..content_end]);
        pos = end + 1;
    }
    if lines.is_empty() {
        return source.to_vec();
    }
    let trim_end = |s: &[u16]| -> U16s {
        let mut e = s.len();
        while e > 0 && is_sp_tab(s[e - 1]) {
            e -= 1;
        }
        s[..e].to_vec()
    };
    let trim_both = |s: &[u16]| -> U16s {
        let mut b = 0;
        while b < s.len() && is_sp_tab(s[b]) {
            b += 1;
        }
        let rest = &s[b..];
        trim_end(rest)
    };
    let mut res = trim_end(lines[0]);
    let mut sep: U16s = vec![SP];
    for line in &lines[1..] {
        let lm = trim_both(line);
        if lm.is_empty() {
            if sep == [LF] {
                res.extend_from_slice(&sep);
            } else {
                sep = vec![LF];
            }
        } else {
            res.extend_from_slice(&sep);
            res.extend(lm);
            sep = vec![SP];
        }
    }
    let mut b = pos;
    while b < source.len() && is_sp_tab(source[b]) {
        b += 1;
    }
    res.extend_from_slice(&sep);
    res.extend_from_slice(&source[b..]);
    res
}

fn plain_value(source: &[u16], offset: usize, problems: &mut Vec<Problem>) -> U16s {
    let bad = matches!(source.first().copied(), Some(c) if c < 128 && "\t,%|>@`".contains(c as u8 as char));
    if bad {
        problems.push(Problem {
            pos: (offset, offset + 1),
            code: "BAD_SCALAR_START",
        });
    }
    unfold_lines(source)
}

fn single_quoted_value(source: &[u16], offset: usize, problems: &mut Vec<Problem>) -> U16s {
    if source.last() != Some(&(b'\'' as u16)) || source.len() == 1 {
        problems.push(Problem {
            pos: (offset + source.len(), offset + source.len() + 1),
            code: "MISSING_CHAR",
        });
    }
    let inner = if source.len() >= 2 {
        &source[1..source.len() - 1]
    } else {
        &[][..]
    };
    let unfolded = unfold_lines(inner);
    let mut out = Vec::with_capacity(unfolded.len());
    let mut i = 0;
    while i < unfolded.len() {
        if unfolded[i] == b'\'' as u16 && unfolded.get(i + 1) == Some(&(b'\'' as u16)) {
            out.push(b'\'' as u16);
            i += 2;
        } else {
            out.push(unfolded[i]);
            i += 1;
        }
    }
    out
}

fn escape_code(next: Option<u16>) -> Option<U16s> {
    let c = next?;
    if c >= 128 {
        return None;
    }
    Some(match c as u8 {
        b'0' => vec![0],
        b'a' => vec![7],
        b'b' => vec![8],
        b'e' => vec![0x1b],
        b'f' => vec![0x0c],
        b'n' => vec![LF],
        b'r' => vec![CR],
        b't' => vec![TAB],
        b'v' => vec![0x0b],
        b'N' => vec![0x85],
        b'_' => vec![0xa0],
        b'L' => vec![0x2028],
        b'P' => vec![0x2029],
        b' ' => vec![SP],
        b'"' => vec![b'"' as u16],
        b'/' => vec![b'/' as u16],
        b'\\' => vec![b'\\' as u16],
        b'\t' => vec![TAB],
        _ => return None,
    })
}

fn substr(s: &[u16], from: i64, n: usize) -> &[u16] {
    let from = from.max(0) as usize;
    let from = from.min(s.len());
    &s[from..(from + n).min(s.len())]
}

fn double_quoted_value(source: &[u16], offset: usize, problems: &mut Vec<Problem>) -> U16s {
    let mut res: U16s = Vec::new();
    let mut i: i64 = 1;
    let n = source.len() as i64;
    while i < n - 1 {
        let ch = source[i as usize];
        if ch == CR && at(source, i + 1) == Some(LF) {
            i += 1;
            continue;
        }
        if ch == LF {
            // foldNewline
            let mut fold: U16s = Vec::new();
            let mut o = i;
            let mut c = at(source, o + 1);
            while matches!(c, Some(SP) | Some(TAB) | Some(LF) | Some(CR)) {
                if c == Some(CR) && at(source, o + 2) != Some(LF) {
                    break;
                }
                if c == Some(LF) {
                    fold.push(LF);
                }
                o += 1;
                c = at(source, o + 1);
            }
            if fold.is_empty() {
                fold.push(SP);
            }
            res.extend(fold);
            i = o;
        } else if ch == b'\\' as u16 {
            i += 1;
            let mut next = at(source, i);
            if let Some(cc) = escape_code(next) {
                res.extend(cc);
            } else if next == Some(LF) {
                next = at(source, i + 1);
                while next == Some(SP) || next == Some(TAB) {
                    i += 1;
                    next = at(source, i + 1);
                }
            } else if next == Some(CR) && at(source, i + 1) == Some(LF) {
                i += 1;
                next = at(source, i + 1);
                while next == Some(SP) || next == Some(TAB) {
                    i += 1;
                    next = at(source, i + 1);
                }
            } else if next == Some(b'x' as u16)
                || next == Some(b'u' as u16)
                || next == Some(b'U' as u16)
            {
                let length = if next == Some(b'x' as u16) {
                    2
                } else if next == Some(b'u' as u16) {
                    4
                } else {
                    8
                };
                let cc = substr(source, i + 1, length);
                let ok = cc.len() == length
                    && cc.iter().all(|&c| c < 128 && (c as u8).is_ascii_hexdigit());
                let code = if ok {
                    u32::from_str_radix(&String::from_utf16_lossy(cc), 16).ok()
                } else {
                    None
                };
                match code.filter(|&c| c <= 0x10FFFF) {
                    Some(c) if c <= 0xFFFF => res.push(c as u16),
                    Some(c) => {
                        let c = c - 0x10000;
                        res.push(0xD800 + (c >> 10) as u16);
                        res.push(0xDC00 + (c & 0x3FF) as u16);
                    }
                    None => {
                        let raw = substr(source, i - 1, length + 2);
                        let at = offset + (i - 1).max(0) as usize;
                        problems.push(Problem {
                            pos: (at, at + 1),
                            code: "BAD_DQ_ESCAPE",
                        });
                        res.extend_from_slice(raw);
                    }
                }
                i += length as i64;
            } else {
                let raw = substr(source, i - 1, 2);
                let at = offset + (i - 1) as usize;
                problems.push(Problem {
                    pos: (at, at + 1),
                    code: "BAD_DQ_ESCAPE",
                });
                res.extend_from_slice(raw);
            }
        } else if ch == SP || ch == TAB {
            let ws_start = i;
            let mut next = at(source, i + 1);
            while next == Some(SP) || next == Some(TAB) {
                i += 1;
                next = at(source, i + 1);
            }
            if next != Some(LF) && !(next == Some(CR) && at(source, i + 2) == Some(LF)) {
                if i > ws_start {
                    res.extend_from_slice(&source[ws_start as usize..(i + 1) as usize]);
                } else {
                    res.push(ch);
                }
            }
        } else {
            res.push(ch);
        }
        i += 1;
    }
    if source.last() != Some(&(b'"' as u16)) || source.len() == 1 {
        problems.push(Problem {
            pos: (offset + source.len(), offset + source.len() + 1),
            code: "MISSING_CHAR",
        });
    }
    res
}

/// What resolving a scalar gives: its text, its style, and its range.
pub struct Resolved {
    pub value: U16s,
    pub plain: bool,
    pub range: [usize; 3],
}

/// `resolveFlowScalar`, with `resolveEnd` for its trailing tokens (strict).
pub fn resolve_flow_scalar(
    ty: Ty,
    offset: usize,
    source: &[u16],
    end: Option<&[St]>,
    problems: &mut Vec<Problem>,
) -> Resolved {
    let value = match ty {
        Ty::Scalar => plain_value(source, offset, problems),
        Ty::SingleQuotedScalar => single_quoted_value(source, offset, problems),
        _ => double_quoted_value(source, offset, problems),
    };
    let value_end = offset + source.len();
    let re = resolve_end(end, value_end, true, problems);
    Resolved {
        value,
        plain: ty == Ty::Scalar,
        range: [offset, value_end, re.offset],
    }
}

pub struct End {
    pub comment: bool,
    pub offset: usize,
}

/// `resolveEnd`: the comments and the end offset after a node.
pub fn resolve_end(
    end: Option<&[St]>,
    mut offset: usize,
    req_space: bool,
    problems: &mut Vec<Problem>,
) -> End {
    let mut comment = false;
    if let Some(end) = end {
        let mut has_space = false;
        for token in end {
            match token.ty {
                Ty::Space => has_space = true,
                Ty::Comment => {
                    if req_space && !has_space {
                        problems.push(Problem {
                            pos: (token.offset, token.offset + token.source.len()),
                            code: "MISSING_CHAR",
                        });
                    }
                    comment = true;
                }
                Ty::Newline => has_space = true,
                _ => problems.push(Problem {
                    pos: (token.offset, token.offset + token.source.len()),
                    code: "UNEXPECTED_TOKEN",
                }),
            }
            offset += token.source.len();
        }
    }
    End { comment, offset }
}

/// The position of an error on a token: its source's length, or one when it has none.
pub fn token_pos(token: &Token) -> (usize, usize) {
    let o = token.offset();
    (o, o + token.source().map(|s| s.len()).unwrap_or(1))
}

pub fn st_pos(st: &St) -> (usize, usize) {
    (st.offset, st.offset + st.source.len())
}

/// `resolveBlockScalar`.
pub fn resolve_block_scalar(at_root: bool, token: &Token, problems: &mut Vec<Problem>) -> Resolved {
    let Token::BlockScalar {
        offset,
        indent,
        props,
        source,
    } = token
    else {
        unreachable!()
    };
    let start = *offset;
    // parseBlockScalarHeader
    let Some(Token::Src(header)) = props.first().filter(|t| t.ty() == Ty::BlockScalarHeader) else {
        if let Some(first) = props.first() {
            problems.push(Problem {
                pos: token_pos(first),
                code: "IMPOSSIBLE",
            });
        }
        return Resolved {
            value: Vec::new(),
            plain: false,
            range: [start, start, start],
        };
    };
    let hs = &header.source;
    let mode = hs[0];
    let mut h_indent: usize = 0;
    let mut chomp: Option<u16> = None;
    let mut error: Option<usize> = None;
    for (i, &ch) in hs.iter().enumerate().skip(1) {
        if chomp.is_none() && (ch == b'-' as u16 || ch == b'+' as u16) {
            chomp = Some(ch);
        } else {
            let n = if (b'0' as u16..=b'9' as u16).contains(&ch) {
                (ch - b'0' as u16) as usize
            } else {
                0
            };
            if h_indent == 0 && n != 0 {
                h_indent = n;
            } else if error.is_none() {
                error = Some(start + i);
            }
        }
    }
    if let Some(e) = error {
        problems.push(Problem {
            pos: (e, e + 1),
            code: "UNEXPECTED_TOKEN",
        });
    }
    let mut has_space = false;
    let mut length = hs.len();
    for t in &props[1..] {
        match t {
            Token::Src(st) if st.ty == Ty::Space => {
                has_space = true;
                length += st.source.len();
            }
            Token::Src(st) if st.ty == Ty::Newline => length += st.source.len(),
            Token::Src(st) if st.ty == Ty::Comment => {
                if !has_space {
                    problems.push(Problem {
                        pos: st_pos(st),
                        code: "MISSING_CHAR",
                    });
                }
                length += st.source.len();
            }
            Token::Error { source, .. } => {
                problems.push(Problem {
                    pos: token_pos(t),
                    code: "UNEXPECTED_TOKEN",
                });
                length += source.len();
            }
            other => {
                problems.push(Problem {
                    pos: token_pos(other),
                    code: "UNEXPECTED_TOKEN",
                });
                if let Some(ts) = other.source()
                    && !ts.is_empty()
                {
                    length += ts.len();
                }
            }
        }
    }
    let literal = mode == b'|' as u16;
    // splitLines: `source.split(/\n( *)/)`.
    let mut lines: Vec<(U16s, U16s)> = Vec::new();
    if !source.is_empty() {
        let mut parts: Vec<&[u16]> = Vec::new();
        let mut caps: Vec<&[u16]> = Vec::new();
        let mut pos = 0;
        loop {
            match source[pos..].iter().position(|&c| c == LF) {
                Some(k) => {
                    parts.push(&source[pos..pos + k]);
                    let mut e = pos + k + 1;
                    while e < source.len() && source[e] == SP {
                        e += 1;
                    }
                    caps.push(&source[pos + k + 1..e]);
                    pos = e;
                }
                None => {
                    parts.push(&source[pos..]);
                    break;
                }
            }
        }
        let first = parts[0];
        let lead = first.iter().take_while(|&&c| c == SP).count();
        lines.push(if lead > 0 {
            (first[..lead].to_vec(), first[lead..].to_vec())
        } else {
            (Vec::new(), first.to_vec())
        });
        for (k, cap) in caps.iter().enumerate() {
            lines.push((cap.to_vec(), parts[k + 1].to_vec()));
        }
    }
    let is_blank = |c: &U16s| c.is_empty() || *c == [CR];
    let mut chomp_start = lines.len();
    for i in (0..lines.len()).rev() {
        if is_blank(&lines[i].1) {
            chomp_start = i;
        } else {
            break;
        }
    }
    if chomp_start == 0 {
        let value = if chomp == Some(b'+' as u16) && !lines.is_empty() {
            vec![LF; 1.max(lines.len() - 1)]
        } else {
            Vec::new()
        };
        let end = start + length + source.len();
        return Resolved {
            value,
            plain: false,
            range: [start, end, end],
        };
    }
    let mut trim_indent = (*indent + h_indent as i64).max(0) as usize;
    let mut offset = *offset + length;
    let mut content_start = 0;
    for (i, (ind, content)) in lines.iter().enumerate().take(chomp_start) {
        if is_blank(content) {
            if h_indent == 0 && ind.len() > trim_indent {
                trim_indent = ind.len();
            }
        } else {
            if ind.len() < trim_indent {
                let at = offset + ind.len();
                problems.push(Problem {
                    pos: (at, at + 1),
                    code: "MISSING_CHAR",
                });
            }
            if h_indent == 0 {
                trim_indent = ind.len();
            }
            content_start = i;
            if trim_indent == 0 && !at_root {
                problems.push(Problem {
                    pos: (offset, offset + 1),
                    code: "BAD_INDENT",
                });
            }
            break;
        }
        offset += ind.len() + content.len() + 1;
    }
    for i in (chomp_start..lines.len()).rev() {
        if lines[i].0.len() > trim_indent {
            chomp_start = i + 1;
        }
    }
    let slice_from = |s: &U16s, k: usize| -> U16s {
        if k < s.len() {
            s[k..].to_vec()
        } else {
            Vec::new()
        }
    };
    let mut value: U16s = Vec::new();
    let mut sep: U16s = Vec::new();
    let mut prev_more_indented = false;
    for line in lines.iter().take(content_start) {
        value.extend(slice_from(&line.0, trim_indent));
        value.push(LF);
    }
    for (ind, content) in lines.iter().take(chomp_start).skip(content_start) {
        let mut ind = ind.clone();
        let mut content = content.clone();
        offset += ind.len() + content.len() + 1;
        let crlf = content.last() == Some(&CR);
        if crlf {
            content.pop();
        }
        if !content.is_empty() && ind.len() < trim_indent {
            let at = offset - content.len() - if crlf { 2 } else { 1 };
            problems.push(Problem {
                pos: (at, at + 1),
                code: "BAD_INDENT",
            });
            ind = Vec::new();
        }
        if literal {
            value.extend_from_slice(&sep);
            value.extend(slice_from(&ind, trim_indent));
            value.extend(content);
            sep = vec![LF];
        } else if ind.len() > trim_indent || content.first() == Some(&TAB) {
            if sep == [SP] {
                sep = vec![LF];
            } else if !prev_more_indented && sep == [LF] {
                sep = vec![LF, LF];
            }
            value.extend_from_slice(&sep);
            value.extend(slice_from(&ind, trim_indent));
            value.extend(content);
            sep = vec![LF];
            prev_more_indented = true;
        } else if content.is_empty() {
            if sep == [LF] {
                value.push(LF);
            } else {
                sep = vec![LF];
            }
        } else {
            value.extend_from_slice(&sep);
            value.extend(content);
            sep = vec![SP];
            prev_more_indented = false;
        }
    }
    match chomp {
        Some(c) if c == b'-' as u16 => {}
        Some(_) => {
            for line in lines.iter().skip(chomp_start) {
                value.push(LF);
                value.extend(slice_from(&line.0, trim_indent));
            }
            if value.last() != Some(&LF) {
                value.push(LF);
            }
        }
        None => value.push(LF),
    }
    let end = start + length + source.len();
    Resolved {
        value,
        plain: false,
        range: [start, end, end],
    }
}

/// A scalar's value, as the core schema resolves it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(U16s),
}

impl Value {
    /// JavaScript's `===` between two scalar values.
    pub fn strict_equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoreTag {
    Str,
    Null,
    Bool,
    IntOct,
    Int,
    IntHex,
    FloatNaN,
    FloatExp,
    Float,
}

pub const STR: &str = "tag:yaml.org,2002:str";

impl CoreTag {
    pub const DEFAULTS: [CoreTag; 8] = [
        CoreTag::Null,
        CoreTag::Bool,
        CoreTag::IntOct,
        CoreTag::Int,
        CoreTag::IntHex,
        CoreTag::FloatNaN,
        CoreTag::FloatExp,
        CoreTag::Float,
    ];

    pub fn name(self) -> &'static str {
        match self {
            CoreTag::Str => STR,
            CoreTag::Null => "tag:yaml.org,2002:null",
            CoreTag::Bool => "tag:yaml.org,2002:bool",
            CoreTag::IntOct | CoreTag::Int | CoreTag::IntHex => "tag:yaml.org,2002:int",
            CoreTag::FloatNaN | CoreTag::FloatExp | CoreTag::Float => "tag:yaml.org,2002:float",
        }
    }

    /// The tag's test (`tag.test`), on a value.
    pub fn test(self, s: &str) -> bool {
        let b = s.as_bytes();
        let digits = |x: &[u8]| !x.is_empty() && x.iter().all(u8::is_ascii_digit);
        match self {
            CoreTag::Str => true,
            CoreTag::Null => matches!(s, "" | "~" | "null" | "Null" | "NULL"),
            CoreTag::Bool => matches!(s, "true" | "True" | "TRUE" | "false" | "False" | "FALSE"),
            CoreTag::IntOct => {
                b.len() > 2
                    && b.starts_with(b"0o")
                    && b[2..].iter().all(|c| (b'0'..=b'7').contains(c))
            }
            CoreTag::Int => digits(signed(b)),
            CoreTag::IntHex => {
                b.len() > 2 && b.starts_with(b"0x") && b[2..].iter().all(u8::is_ascii_hexdigit)
            }
            CoreTag::FloatNaN => {
                matches!(s, ".nan" | ".NaN" | ".NAN")
                    || matches!(signed(b), b".inf" | b".Inf" | b".INF")
            }
            CoreTag::FloatExp => {
                let x = signed(b);
                let Some(e) = x.iter().position(|&c| c == b'e' || c == b'E') else {
                    return false;
                };
                mantissa(&x[..e]) && digits(signed(&x[e + 1..]))
            }
            CoreTag::Float => {
                let x = signed(b);
                match x.iter().position(|&c| c == b'.') {
                    Some(0) => digits(&x[1..]),
                    Some(d) => digits(&x[..d]) && x[d + 1..].iter().all(u8::is_ascii_digit),
                    None => false,
                }
            }
        }
    }

    pub fn resolve(self, s: &str) -> Value {
        match self {
            CoreTag::Str => Value::Str(u(s)),
            CoreTag::Null => Value::Null,
            CoreTag::Bool => Value::Bool(s.starts_with('t') || s.starts_with('T')),
            CoreTag::IntOct => Value::Num(parse_int_pow2(&s[2..], 3)),
            CoreTag::Int => Value::Num(parse_decimal(s)),
            CoreTag::IntHex => Value::Num(parse_int_pow2(&s[2..], 4)),
            CoreTag::FloatNaN => {
                if s.to_ascii_lowercase().ends_with("nan") {
                    Value::Num(f64::NAN)
                } else if s.starts_with('-') {
                    Value::Num(f64::NEG_INFINITY)
                } else {
                    Value::Num(f64::INFINITY)
                }
            }
            CoreTag::FloatExp | CoreTag::Float => Value::Num(parse_decimal(s)),
        }
    }
}

fn signed(x: &[u8]) -> &[u8] {
    if !x.is_empty() && (x[0] == b'+' || x[0] == b'-') {
        &x[1..]
    } else {
        x
    }
}

/// `(?:\.[0-9]+|[0-9]+(?:\.[0-9]*)?)`
fn mantissa(x: &[u8]) -> bool {
    let digits = |x: &[u8]| !x.is_empty() && x.iter().all(u8::is_ascii_digit);
    match x.iter().position(|&c| c == b'.') {
        Some(0) => digits(&x[1..]),
        Some(d) => digits(&x[..d]) && x[d + 1..].iter().all(u8::is_ascii_digit),
        None => digits(x),
    }
}

/// `parseFloat` and `parseInt(s, 10)` of the texts the tests let through: correctly rounded.
fn parse_decimal(s: &str) -> f64 {
    let t = s.strip_prefix('+').unwrap_or(s);
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseInt` in a radix of 2^bits, rounded to the nearest double (ties to even), as V8 does.
fn parse_int_pow2(digits: &str, bits: u32) -> f64 {
    let mut out: Vec<bool> = Vec::new();
    for ch in digits.chars() {
        let d = ch.to_digit(1 << bits).unwrap_or(0);
        for k in (0..bits).rev() {
            out.push((d >> k) & 1 == 1);
        }
    }
    let first = match out.iter().position(|&b| b) {
        Some(f) => f,
        None => return 0.0,
    };
    let bits = &out[first..];
    if bits.len() <= 53 {
        return bits
            .iter()
            .fold(0f64, |acc, &b| acc * 2.0 + if b { 1.0 } else { 0.0 });
    }
    let mut mantissa: u64 = bits[..53]
        .iter()
        .fold(0u64, |acc, &b| (acc << 1) | b as u64);
    let half = bits[53];
    let sticky = bits[54..].iter().any(|&b| b);
    if half && (sticky || mantissa & 1 == 1) {
        mantissa += 1;
    }
    let exp = (bits.len() - 53) as i32;
    (mantissa as f64) * 2f64.powi(exp)
}
