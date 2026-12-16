//! The lexer of eemeli/yaml 2.9.1 (`parse/lexer.js`, ISC licence, Copyright Eemeli Aro), ported line by line for complete
//! input (`atEnd` is always true, so the states that wait for more input are never entered). Positions are UTF-16 code units.

/// A lexeme: a slice of the input, or one of the lexer's control characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lex {
    Text(usize, usize),
    Ctl(u16),
}

pub const BOM: u16 = 0xFEFF;
pub const DOCUMENT: u16 = 0x02;
pub const FLOW_END: u16 = 0x18;
pub const SCALAR: u16 = 0x1f;

const SP: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;
const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;

fn c(ch: u8) -> Option<u16> {
    Some(ch as u16)
}

fn is_empty(ch: Option<u16>) -> bool {
    matches!(ch, None | Some(SP) | Some(LF) | Some(CR) | Some(TAB))
}

fn is_hex(ch: Option<u16>) -> bool {
    matches!(ch, Some(x) if x < 128 && (x as u8).is_ascii_hexdigit())
}

fn is_tag_char(ch: u16) -> bool {
    ch < 128 && (ch as u8 as char).is_ascii_alphanumeric()
        || (ch < 128 && "-#;/?:@&=+$_.!~*'()".contains(ch as u8 as char))
}

fn is_flow_indicator(ch: Option<u16>) -> bool {
    matches!(ch, Some(x) if x < 128 && ",[]{}".contains(x as u8 as char))
}

fn is_not_anchor_char(ch: Option<u16>) -> bool {
    match ch {
        None => true,
        Some(x) => x < 128 && " ,[]{}\n\r\t".contains(x as u8 as char),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
// The states of `lexer.js`; those only reached when more input may follow (`atEnd` false) are never built here.
#[allow(dead_code)]
enum State {
    Stream,
    LineStart,
    BlockStart,
    Doc,
    Flow,
    QuotedScalar,
    BlockScalar,
    PlainScalar,
}

pub struct Lexer<'a> {
    buf: &'a [u16],
    block_scalar_indent: i64,
    block_scalar_keep: bool,
    flow_key: bool,
    flow_level: i64,
    indent_next: i64,
    indent_value: i64,
    pos: usize,
    out: Vec<Lex>,
}

impl<'a> Lexer<'a> {
    /// The lexemes of a complete input.
    pub fn lex(buf: &'a [u16]) -> Vec<Lex> {
        let mut lexer = Lexer {
            buf,
            block_scalar_indent: -1,
            block_scalar_keep: false,
            flow_key: false,
            flow_level: 0,
            indent_next: 0,
            indent_value: 0,
            pos: 0,
            out: Vec::new(),
        };
        let mut next = Some(State::Stream);
        while let Some(state) = next {
            if !lexer.has_chars(1) {
                break;
            }
            next = lexer.parse_next(state);
        }
        lexer.out
    }

    fn at(&self, i: i64) -> Option<u16> {
        if i < 0 {
            None
        } else {
            self.buf.get(i as usize).copied()
        }
    }
    fn char_at(&self, n: i64) -> Option<u16> {
        self.at(self.pos as i64 + n)
    }
    fn has_chars(&self, n: usize) -> bool {
        self.pos + n <= self.buf.len()
    }
    fn index_of(&self, ch: u16, from: i64) -> i64 {
        let from = from.max(0) as usize;
        if from >= self.buf.len() {
            return -1;
        }
        self.buf[from..]
            .iter()
            .position(|&x| x == ch)
            .map(|p| (p + from) as i64)
            .unwrap_or(-1)
    }
    fn emit(&mut self, start: usize, end: usize) {
        self.out.push(Lex::Text(start, end));
    }

    fn at_line_end(&self) -> bool {
        let mut i = self.pos as i64;
        let mut ch = self.at(i);
        while ch == Some(SP) || ch == Some(TAB) {
            i += 1;
            ch = self.at(i);
        }
        if ch.is_none() || ch == c(b'#') || ch == Some(LF) {
            return true;
        }
        if ch == Some(CR) {
            return self.at(i + 1) == Some(LF);
        }
        false
    }

    fn continue_scalar(&self, offset: i64) -> i64 {
        let mut ch = self.at(offset);
        if self.indent_next > 0 {
            let mut indent = 0i64;
            while ch == Some(SP) {
                indent += 1;
                ch = self.at(indent + offset);
            }
            if ch == Some(CR) {
                let next = self.at(indent + offset + 1);
                if next == Some(LF) {
                    return offset + indent + 1;
                }
            }
            return if ch == Some(LF) || indent >= self.indent_next {
                offset + indent
            } else {
                -1
            };
        }
        if ch == c(b'-') || ch == c(b'.') {
            let dt = self.substr(offset, 3);
            if (dt == [45, 45, 45] || dt == [46, 46, 46]) && is_empty(self.at(offset + 3)) {
                return -1;
            }
        }
        offset
    }

    fn substr(&self, from: i64, n: usize) -> &[u16] {
        let from = from.max(0) as usize;
        let from = from.min(self.buf.len());
        let to = (from + n).min(self.buf.len());
        &self.buf[from..to]
    }

    /// The current line, from the position to before its newline (and a `\r` before it).
    /// As JavaScript's `substring(pos, end)`, which swaps its bounds when the end comes first.
    fn get_line(&self) -> (usize, usize) {
        let mut end = self.index_of(LF, self.pos as i64);
        if end == -1 {
            let len = self.buf.len();
            return if len >= self.pos {
                (self.pos, len)
            } else {
                (len, len)
            };
        }
        if end > 0 && self.at(end - 1) == Some(CR) {
            end -= 1;
        }
        let end = end as usize;
        if end >= self.pos {
            (self.pos, end)
        } else {
            (end, self.pos)
        }
    }

    fn line_at(&self, line: (usize, usize), i: usize) -> Option<u16> {
        if line.0 + i < line.1 {
            Some(self.buf[line.0 + i])
        } else {
            None
        }
    }

    fn parse_next(&mut self, next: State) -> Option<State> {
        match next {
            State::Stream => self.parse_stream(),
            State::LineStart => self.parse_line_start(),
            State::BlockStart => self.parse_block_start(),
            State::Doc => self.parse_document(),
            State::Flow => self.parse_flow_collection(),
            State::QuotedScalar => self.parse_quoted_scalar(),
            State::BlockScalar => self.parse_block_scalar(),
            State::PlainScalar => self.parse_plain_scalar(),
        }
    }

    fn parse_stream(&mut self) -> Option<State> {
        let mut line = self.get_line();
        if self.line_at(line, 0) == Some(BOM) {
            self.push_count(1);
            line.0 += 1;
        }
        let len = line.1.saturating_sub(line.0);
        if self.line_at(line, 0) == c(b'%') {
            let mut dir_end = len as i64;
            let mut cs = (0..len)
                .find(|&k| self.line_at(line, k) == c(b'#'))
                .map(|k| k as i64)
                .unwrap_or(-1);
            while cs != -1 {
                let ch = if cs >= 1 {
                    self.line_at(line, (cs - 1) as usize)
                } else {
                    None
                };
                if ch == Some(SP) || ch == Some(TAB) {
                    dir_end = cs - 1;
                    break;
                } else {
                    cs = ((cs + 1) as usize..len)
                        .find(|&k| self.line_at(line, k) == c(b'#'))
                        .map(|k| k as i64)
                        .unwrap_or(-1);
                }
            }
            loop {
                let ch = if dir_end >= 1 {
                    self.line_at(line, (dir_end - 1) as usize)
                } else {
                    None
                };
                if ch == Some(SP) || ch == Some(TAB) {
                    dir_end -= 1;
                } else {
                    break;
                }
            }
            let n = self.push_count(dir_end.max(0) as usize) + self.push_spaces(true);
            self.push_count((len as i64 - n as i64).max(0) as usize);
            // eemeli/yaml calls pushNewline() here without yield*, which does nothing: the newline is left for the next state.
            return Some(State::Stream);
        }
        if self.at_line_end() {
            let sp = self.push_spaces(true);
            self.push_count((len as i64 - sp as i64).max(0) as usize);
            self.push_newline();
            return Some(State::Stream);
        }
        self.out.push(Lex::Ctl(DOCUMENT));
        self.parse_line_start()
    }

    fn parse_line_start(&mut self) -> Option<State> {
        let ch = self.char_at(0);
        if ch == c(b'-') || ch == c(b'.') {
            let s = self.substr(self.pos as i64, 3);
            if (s == [45, 45, 45] || s == [46, 46, 46]) && is_empty(self.char_at(3)) {
                let dashes = s == [45, 45, 45];
                self.push_count(3);
                self.indent_value = 0;
                self.indent_next = 0;
                return Some(if dashes { State::Doc } else { State::Stream });
            }
        }
        self.indent_value = self.push_spaces(false) as i64;
        if self.indent_next > self.indent_value && !is_empty(self.char_at(1)) {
            self.indent_next = self.indent_value;
        }
        self.parse_block_start()
    }

    fn parse_block_start(&mut self) -> Option<State> {
        let ch0 = self.char_at(0);
        let ch1 = self.char_at(1);
        if (ch0 == c(b'-') || ch0 == c(b'?') || ch0 == c(b':')) && is_empty(ch1) {
            let n = self.push_count(1) + self.push_spaces(true);
            self.indent_next = self.indent_value + 1;
            self.indent_value += n as i64;
            return Some(State::BlockStart);
        }
        Some(State::Doc)
    }

    fn parse_document(&mut self) -> Option<State> {
        self.push_spaces(true);
        let line = self.get_line();
        let len = line.1 - line.0;
        let mut n = self.push_indicators();
        match self.line_at(line, n) {
            Some(x) if x == b'#' as u16 => {
                self.push_count(len.saturating_sub(n));
                self.push_newline();
                self.parse_line_start()
            }
            None => {
                self.push_newline();
                self.parse_line_start()
            }
            Some(x) if x == b'{' as u16 || x == b'[' as u16 => {
                self.push_count(1);
                self.flow_key = false;
                self.flow_level = 1;
                Some(State::Flow)
            }
            Some(x) if x == b'}' as u16 || x == b']' as u16 => {
                self.push_count(1);
                Some(State::Doc)
            }
            Some(x) if x == b'*' as u16 => {
                self.push_until(is_not_anchor_char);
                Some(State::Doc)
            }
            Some(x) if x == b'"' as u16 || x == b'\'' as u16 => self.parse_quoted_scalar(),
            Some(x) if x == b'|' as u16 || x == b'>' as u16 => {
                n += self.parse_block_scalar_header();
                n += self.push_spaces(true);
                self.push_count(len.saturating_sub(n));
                self.push_newline();
                self.parse_block_scalar()
            }
            _ => self.parse_plain_scalar(),
        }
    }

    fn parse_flow_collection(&mut self) -> Option<State> {
        let mut indent: i64 = -1;
        loop {
            let nl = self.push_newline();
            let mut sp;
            if nl > 0 {
                sp = self.push_spaces(false);
                indent = sp as i64;
                self.indent_value = indent;
            } else {
                sp = 0;
            }
            sp += self.push_spaces(true);
            if nl + sp == 0 {
                break;
            }
        }
        let line = self.get_line();
        let l = |k: usize| self.line_at(line, k);
        let starts = |s: &[u8]| s.iter().enumerate().all(|(k, &b)| l(k) == c(b));
        if (indent != -1 && indent < self.indent_next && l(0) != c(b'#'))
            || (indent == 0 && (starts(b"---") || starts(b"...")) && is_empty(l(3)))
        {
            let at_flow_end_marker = indent == self.indent_next - 1
                && self.flow_level == 1
                && (l(0) == c(b']') || l(0) == c(b'}'));
            if !at_flow_end_marker {
                self.flow_level = 0;
                self.out.push(Lex::Ctl(FLOW_END));
                return self.parse_line_start();
            }
        }
        let len = line.1 - line.0;
        let mut n = 0;
        while self.line_at(line, n) == c(b',') {
            n += self.push_count(1);
            n += self.push_spaces(true);
            self.flow_key = false;
        }
        n += self.push_indicators();
        match self.line_at(line, n) {
            None => Some(State::Flow),
            Some(x) if x == b'#' as u16 => {
                self.push_count(len.saturating_sub(n));
                Some(State::Flow)
            }
            Some(x) if x == b'{' as u16 || x == b'[' as u16 => {
                self.push_count(1);
                self.flow_key = false;
                self.flow_level += 1;
                Some(State::Flow)
            }
            Some(x) if x == b'}' as u16 || x == b']' as u16 => {
                self.push_count(1);
                self.flow_key = true;
                self.flow_level -= 1;
                Some(if self.flow_level != 0 {
                    State::Flow
                } else {
                    State::Doc
                })
            }
            Some(x) if x == b'*' as u16 => {
                self.push_until(is_not_anchor_char);
                Some(State::Flow)
            }
            Some(x) if x == b'"' as u16 || x == b'\'' as u16 => {
                self.flow_key = true;
                self.parse_quoted_scalar()
            }
            Some(x) if x == b':' as u16 => {
                let next = self.char_at(1);
                if self.flow_key || is_empty(next) || next == c(b',') {
                    self.flow_key = false;
                    self.push_count(1);
                    self.push_spaces(true);
                    return Some(State::Flow);
                }
                self.flow_key = false;
                self.parse_plain_scalar()
            }
            _ => {
                self.flow_key = false;
                self.parse_plain_scalar()
            }
        }
    }

    fn parse_quoted_scalar(&mut self) -> Option<State> {
        let quote = self.char_at(0).unwrap_or(0);
        let mut end = self.index_of(quote, self.pos as i64 + 1);
        if quote == b'\'' as u16 {
            while end != -1 && self.at(end + 1) == c(b'\'') {
                end = self.index_of(b'\'' as u16, end + 2);
            }
        } else {
            while end != -1 {
                let mut n = 0;
                while self.at(end - 1 - n) == c(b'\\') {
                    n += 1;
                }
                if n % 2 == 0 {
                    break;
                }
                end = self.index_of(b'"' as u16, end + 1);
            }
        }
        // Only newlines within the quotes; with no closing quote, `substring(0, -1)` is empty.
        let qb_end = end.max(0);
        let qb_index = |from: i64| -> i64 {
            let from = from.max(0);
            if from >= qb_end {
                return -1;
            }
            self.buf[from as usize..qb_end as usize]
                .iter()
                .position(|&x| x == LF)
                .map(|p| p as i64 + from)
                .unwrap_or(-1)
        };
        let mut nl = qb_index(self.pos as i64);
        if nl != -1 {
            while nl != -1 {
                let cs = self.continue_scalar(nl + 1);
                if cs == -1 {
                    break;
                }
                nl = qb_index(cs);
            }
            if nl != -1 {
                end = nl
                    - if nl >= 1 && self.at(nl - 1) == Some(CR) {
                        2
                    } else {
                        1
                    };
            }
        }
        if end == -1 {
            end = self.buf.len() as i64;
        }
        self.push_to_index((end + 1) as usize, false);
        Some(if self.flow_level != 0 {
            State::Flow
        } else {
            State::Doc
        })
    }

    fn parse_block_scalar_header(&mut self) -> usize {
        self.block_scalar_indent = -1;
        self.block_scalar_keep = false;
        let mut i = self.pos as i64;
        loop {
            i += 1;
            let ch = self.at(i);
            if ch == c(b'+') {
                self.block_scalar_keep = true;
            } else if let Some(d) = ch.filter(|&x| x > b'0' as u16 && x <= b'9' as u16) {
                self.block_scalar_indent = (d - b'0' as u16) as i64 - 1;
            } else if ch != c(b'-') {
                break;
            }
        }
        self.push_until(|ch| is_empty(ch) || ch == c(b'#'))
    }

    fn parse_block_scalar(&mut self) -> Option<State> {
        let mut nl: i64 = self.pos as i64 - 1;
        let mut indent: i64 = 0;
        let mut i = self.pos as i64;
        loop {
            let Some(ch) = self.at(i) else { break };
            if ch == SP {
                indent += 1;
            } else if ch == LF {
                nl = i;
                indent = 0;
            } else if ch == CR && self.at(i + 1) == Some(LF) {
            } else {
                break;
            }
            i += 1;
        }
        if indent >= self.indent_next {
            if self.block_scalar_indent == -1 {
                self.indent_next = indent;
            } else {
                self.indent_next = self.block_scalar_indent
                    + if self.indent_next == 0 {
                        1
                    } else {
                        self.indent_next
                    };
            }
            loop {
                let cs = self.continue_scalar(nl + 1);
                if cs == -1 {
                    break;
                }
                nl = self.index_of(LF, cs);
                if nl == -1 {
                    break;
                }
            }
            if nl == -1 {
                nl = self.buf.len() as i64;
            }
        }
        // Trailing insufficiently indented tabs are invalid: they are included in the value, for the composer to report.
        let mut i = nl + 1;
        let mut ch = self.at(i);
        while ch == Some(SP) {
            i += 1;
            ch = self.at(i);
        }
        if ch == Some(TAB) {
            while ch == Some(TAB) || ch == Some(SP) || ch == Some(CR) || ch == Some(LF) {
                i += 1;
                ch = self.at(i);
            }
            nl = i - 1;
        } else if !self.block_scalar_keep {
            loop {
                let mut i = nl - 1;
                let mut ch = self.at(i);
                if ch == Some(CR) {
                    i -= 1;
                    ch = self.at(i);
                }
                let last_char = i;
                while ch == Some(SP) {
                    i -= 1;
                    ch = self.at(i);
                }
                if ch == Some(LF) && i >= self.pos as i64 && i + 1 + indent > last_char {
                    nl = i;
                } else {
                    break;
                }
            }
        }
        self.out.push(Lex::Ctl(SCALAR));
        self.push_to_index((nl + 1).max(0) as usize, true);
        self.parse_line_start()
    }

    fn parse_plain_scalar(&mut self) -> Option<State> {
        let in_flow = self.flow_level > 0;
        let mut end: i64 = self.pos as i64 - 1;
        let mut i: i64 = self.pos as i64 - 1;
        loop {
            i += 1;
            let Some(mut ch) = self.at(i) else { break };
            if ch == b':' as u16 {
                let next = self.at(i + 1);
                if is_empty(next) || (in_flow && is_flow_indicator(next)) {
                    break;
                }
                end = i;
            } else if is_empty(Some(ch)) {
                let mut next = self.at(i + 1);
                if ch == CR {
                    if next == Some(LF) {
                        i += 1;
                        ch = LF;
                        next = self.at(i + 1);
                    } else {
                        end = i;
                    }
                }
                if next == c(b'#') || (in_flow && is_flow_indicator(next)) {
                    break;
                }
                if ch == LF {
                    let cs = self.continue_scalar(i + 1);
                    if cs == -1 {
                        break;
                    }
                    i = i.max(cs - 2);
                }
            } else {
                if in_flow && is_flow_indicator(Some(ch)) {
                    break;
                }
                end = i;
            }
        }
        self.out.push(Lex::Ctl(SCALAR));
        self.push_to_index((end + 1).max(0) as usize, true);
        Some(if in_flow { State::Flow } else { State::Doc })
    }

    fn push_count(&mut self, n: usize) -> usize {
        if n > 0 {
            let start = self.pos.min(self.buf.len());
            let end = (self.pos + n).min(self.buf.len());
            self.emit(start, end);
            self.pos += n;
            return n;
        }
        0
    }

    fn push_to_index(&mut self, i: usize, allow_empty: bool) -> usize {
        let end = i.min(self.buf.len());
        if end > self.pos {
            let start = self.pos;
            self.emit(start, end);
            self.pos = end;
            end - start
        } else {
            if allow_empty {
                self.emit(self.pos.min(self.buf.len()), self.pos.min(self.buf.len()));
            }
            0
        }
    }

    fn push_indicators(&mut self) -> usize {
        let mut n = 0;
        loop {
            let ch = self.char_at(0);
            if ch == c(b'!') {
                n += self.push_tag();
                n += self.push_spaces(true);
                continue;
            }
            if ch == c(b'&') {
                n += self.push_until(is_not_anchor_char);
                n += self.push_spaces(true);
                continue;
            }
            if ch == c(b'-') || ch == c(b'?') || ch == c(b':') {
                let in_flow = self.flow_level > 0;
                let ch1 = self.char_at(1);
                if is_empty(ch1) || (in_flow && is_flow_indicator(ch1)) {
                    if !in_flow {
                        self.indent_next = self.indent_value + 1;
                    } else if self.flow_key {
                        self.flow_key = false;
                    }
                    n += self.push_count(1);
                    n += self.push_spaces(true);
                    continue;
                }
            }
            break;
        }
        n
    }

    fn push_tag(&mut self) -> usize {
        if self.char_at(1) == c(b'<') {
            let mut i = self.pos as i64 + 2;
            let mut ch = self.at(i);
            while !is_empty(ch) && ch != c(b'>') {
                i += 1;
                ch = self.at(i);
            }
            let to = if ch == c(b'>') { i + 1 } else { i };
            self.push_to_index(to as usize, false)
        } else {
            let mut i = self.pos as i64 + 1;
            let mut ch = self.at(i);
            while let Some(x) = ch {
                if is_tag_char(x) {
                    i += 1;
                    ch = self.at(i);
                } else if x == b'%' as u16 && is_hex(self.at(i + 1)) && is_hex(self.at(i + 2)) {
                    i += 3;
                    ch = self.at(i);
                } else {
                    break;
                }
            }
            self.push_to_index(i as usize, false)
        }
    }

    fn push_newline(&mut self) -> usize {
        let ch = self.at(self.pos as i64);
        if ch == Some(LF) {
            self.push_count(1)
        } else if ch == Some(CR) && self.char_at(1) == Some(LF) {
            self.push_count(2)
        } else {
            0
        }
    }

    fn push_spaces(&mut self, allow_tabs: bool) -> usize {
        let mut i = self.pos;
        while let Some(&ch) = self.buf.get(i) {
            if ch == SP || (allow_tabs && ch == TAB) {
                i += 1;
            } else {
                break;
            }
        }
        let n = i.saturating_sub(self.pos);
        if n > 0 {
            self.emit(self.pos, i);
            self.pos = i;
        }
        n
    }

    fn push_until(&mut self, test: impl Fn(Option<u16>) -> bool) -> usize {
        let mut i = self.pos as i64;
        let mut ch = self.at(i);
        while !test(ch) {
            i += 1;
            ch = self.at(i);
        }
        self.push_to_index(i as usize, false)
    }
}
