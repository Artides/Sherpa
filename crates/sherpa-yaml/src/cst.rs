//! The concrete syntax tree parser of eemeli/yaml 2.9.1 (`parse/parser.js`, ISC licence, Copyright Eemeli Aro), ported
//! method by method. Offsets are UTF-16 code units. `line_starts` is what the library's `LineCounter` collects.

use crate::lexer::{BOM, DOCUMENT, FLOW_END, Lex, Lexer, SCALAR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    ByteOrderMark,
    DocMode,
    FlowErrorEnd,
    Scalar,
    DocStart,
    DocEnd,
    Newline,
    SeqItemInd,
    ExplicitKeyInd,
    MapValueInd,
    FlowMapStart,
    FlowMapEnd,
    FlowSeqStart,
    FlowSeqEnd,
    Comma,
    Space,
    Comment,
    DirectiveLine,
    Alias,
    Anchor,
    Tag,
    SingleQuotedScalar,
    DoubleQuotedScalar,
    BlockScalarHeader,
    // Types of tokens that are not single lexemes.
    Directive,
    Document,
    Error,
    BlockScalar,
    BlockMap,
    BlockSeq,
    FlowCollection,
}

/// A lexeme with its place (`SourceToken`).
#[derive(Clone, Debug)]
pub struct St {
    pub ty: Ty,
    pub offset: usize,
    pub indent: i64,
    pub source: Vec<u16>,
}

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub start: Vec<St>,
    pub key: Option<Box<Token>>,
    pub sep: Option<Vec<St>>,
    pub value: Option<Box<Token>>,
    pub explicit_key: bool,
}

impl Item {
    fn start(start: Vec<St>) -> Item {
        Item {
            start,
            ..Item::default()
        }
    }
}

#[derive(Clone, Debug)]
pub enum Token {
    Src(St),
    Directive {
        offset: usize,
        source: Vec<u16>,
    },
    Document {
        offset: usize,
        start: Vec<St>,
        value: Option<Box<Token>>,
        end: Option<Vec<St>>,
    },
    DocEnd {
        offset: usize,
        source: Vec<u16>,
        end: Option<Vec<St>>,
    },
    Error {
        offset: usize,
        source: Vec<u16>,
    },
    FlowScalar {
        ty: Ty,
        offset: usize,
        indent: i64,
        source: Vec<u16>,
        end: Option<Vec<St>>,
    },
    BlockScalar {
        offset: usize,
        indent: i64,
        props: Vec<Token>,
        source: Vec<u16>,
    },
    BlockMap {
        offset: usize,
        indent: i64,
        items: Vec<Item>,
    },
    BlockSeq {
        offset: usize,
        indent: i64,
        items: Vec<Item>,
    },
    Flow {
        offset: usize,
        indent: i64,
        start: St,
        items: Vec<Item>,
        end: Vec<St>,
    },
}

impl Token {
    pub fn ty(&self) -> Ty {
        match self {
            Token::Src(st) => st.ty,
            Token::Directive { .. } => Ty::Directive,
            Token::Document { .. } => Ty::Document,
            Token::DocEnd { .. } => Ty::DocEnd,
            Token::Error { .. } => Ty::Error,
            Token::FlowScalar { ty, .. } => *ty,
            Token::BlockScalar { .. } => Ty::BlockScalar,
            Token::BlockMap { .. } => Ty::BlockMap,
            Token::BlockSeq { .. } => Ty::BlockSeq,
            Token::Flow { .. } => Ty::FlowCollection,
        }
    }
    pub fn offset(&self) -> usize {
        match self {
            Token::Src(st) => st.offset,
            Token::Directive { offset, .. }
            | Token::Document { offset, .. }
            | Token::DocEnd { offset, .. }
            | Token::Error { offset, .. }
            | Token::FlowScalar { offset, .. }
            | Token::BlockScalar { offset, .. }
            | Token::BlockMap { offset, .. }
            | Token::BlockSeq { offset, .. }
            | Token::Flow { offset, .. } => *offset,
        }
    }
    /// `'indent' in token`, and its value.
    pub fn indent(&self) -> Option<i64> {
        match self {
            Token::Src(st) => Some(st.indent),
            Token::FlowScalar { indent, .. }
            | Token::BlockScalar { indent, .. }
            | Token::BlockMap { indent, .. }
            | Token::BlockSeq { indent, .. }
            | Token::Flow { indent, .. } => Some(*indent),
            _ => None,
        }
    }
    /// `token.source`, when it is a string.
    pub fn source(&self) -> Option<&[u16]> {
        match self {
            Token::Src(st) => Some(&st.source),
            Token::Directive { source, .. }
            | Token::DocEnd { source, .. }
            | Token::Error { source, .. }
            | Token::FlowScalar { source, .. }
            | Token::BlockScalar { source, .. } => Some(source),
            _ => None,
        }
    }
    fn set_indent(&mut self, value: i64) {
        match self {
            Token::FlowScalar { indent, .. }
            | Token::BlockScalar { indent, .. }
            | Token::BlockMap { indent, .. }
            | Token::BlockSeq { indent, .. }
            | Token::Flow { indent, .. } => *indent = value,
            _ => {}
        }
    }
    fn items_mut(&mut self) -> Option<&mut Vec<Item>> {
        match self {
            Token::BlockMap { items, .. }
            | Token::BlockSeq { items, .. }
            | Token::Flow { items, .. } => Some(items),
            _ => None,
        }
    }
    /// `token.end` when it is an array (`'end' in token` and `Array.isArray`).
    fn end_mut(&mut self) -> Option<&mut Vec<St>> {
        match self {
            Token::FlowScalar { end, .. }
            | Token::Document { end, .. }
            | Token::DocEnd { end, .. } => end.as_mut(),
            Token::Flow { end, .. } => Some(end),
            _ => None,
        }
    }
    /// Pushes onto `token.end`, creating it (`lineEnd`).
    fn push_end(&mut self, st: St) {
        match self {
            Token::FlowScalar { end, .. }
            | Token::Document { end, .. }
            | Token::DocEnd { end, .. } => end.get_or_insert_with(Vec::new).push(st),
            Token::Flow { end, .. } => end.push(st),
            _ => {}
        }
    }
}

pub fn token_type(source: &[u16]) -> Option<Ty> {
    let is = |s: &str| source.iter().copied().eq(s.encode_utf16());
    if source == [BOM] {
        return Some(Ty::ByteOrderMark);
    }
    if source == [DOCUMENT] {
        return Some(Ty::DocMode);
    }
    if source == [FLOW_END] {
        return Some(Ty::FlowErrorEnd);
    }
    if source == [SCALAR] {
        return Some(Ty::Scalar);
    }
    for (s, ty) in [
        ("---", Ty::DocStart),
        ("...", Ty::DocEnd),
        ("", Ty::Newline),
        ("\n", Ty::Newline),
        ("\r\n", Ty::Newline),
        ("-", Ty::SeqItemInd),
        ("?", Ty::ExplicitKeyInd),
        (":", Ty::MapValueInd),
        ("{", Ty::FlowMapStart),
        ("}", Ty::FlowMapEnd),
        ("[", Ty::FlowSeqStart),
        ("]", Ty::FlowSeqEnd),
        (",", Ty::Comma),
    ] {
        if is(s) {
            return Some(ty);
        }
    }
    let first = *source.first()?;
    if first >= 128 {
        return None;
    }
    Some(match first as u8 {
        b' ' | b'\t' => Ty::Space,
        b'#' => Ty::Comment,
        b'%' => Ty::DirectiveLine,
        b'*' => Ty::Alias,
        b'&' => Ty::Anchor,
        b'!' => Ty::Tag,
        b'\'' => Ty::SingleQuotedScalar,
        b'"' => Ty::DoubleQuotedScalar,
        b'|' | b'>' => Ty::BlockScalarHeader,
        _ => return None,
    })
}

fn includes(list: &[St], ty: Ty) -> bool {
    list.iter().any(|st| st.ty == ty)
}

pub fn find_non_empty_index(list: &[St]) -> Option<usize> {
    list.iter()
        .position(|st| !matches!(st.ty, Ty::Space | Ty::Comment | Ty::Newline))
}

fn is_flow_token(token: Option<&Token>) -> bool {
    matches!(
        token.map(Token::ty),
        Some(
            Ty::Alias
                | Ty::Scalar
                | Ty::SingleQuotedScalar
                | Ty::DoubleQuotedScalar
                | Ty::FlowCollection
        )
    )
}

/// `getFirstKeyStartProps`: removes and returns the props of a key from the end of the list.
fn first_key_start_props(prev: &mut Vec<St>) -> Vec<St> {
    if prev.is_empty() {
        return Vec::new();
    }
    let mut i = prev.len() as i64;
    loop {
        i -= 1;
        if i < 0 {
            break;
        }
        if matches!(
            prev[i as usize].ty,
            Ty::DocStart | Ty::ExplicitKeyInd | Ty::MapValueInd | Ty::SeqItemInd | Ty::Newline
        ) {
            break;
        }
    }
    loop {
        i += 1;
        if prev.get(i as usize).map(|st| st.ty) != Some(Ty::Space) {
            break;
        }
    }
    let i = (i.max(0) as usize).min(prev.len());
    prev.split_off(i)
}

/// `getPrevProps`: the list the props of a new key come from, in the parent.
fn prev_props(parent: &mut Token) -> Option<&mut Vec<St>> {
    match parent {
        Token::Document { start, .. } => Some(start),
        Token::BlockMap { items, .. } => {
            let it = items.last_mut()?;
            Some(match it.sep.as_mut() {
                Some(sep) => sep,
                None => &mut it.start,
            })
        }
        Token::BlockSeq { items, .. } => Some(&mut items.last_mut()?.start),
        _ => None,
    }
}

fn take_key_start(parent: Option<&mut Token>) -> Vec<St> {
    match parent.and_then(prev_props) {
        Some(prev) => first_key_start_props(prev),
        None => Vec::new(),
    }
}

pub fn fix_flow_seq_items(fc: &mut Token) {
    let Token::Flow { start, items, .. } = fc else {
        return;
    };
    if start.ty != Ty::FlowSeqStart {
        return;
    }
    for it in items.iter_mut() {
        if it.sep.is_some()
            && it.value.is_none()
            && !includes(&it.start, Ty::ExplicitKeyInd)
            && !includes(it.sep.as_ref().unwrap(), Ty::MapValueInd)
        {
            if it.key.is_some() {
                it.value = it.key.take();
            }
            it.key = None;
            let sep = it.sep.take().unwrap_or_default();
            if is_flow_token(it.value.as_deref()) {
                let value = it.value.as_mut().unwrap();
                match value.end_mut() {
                    Some(end) => end.extend(sep),
                    None => match value.as_mut() {
                        Token::FlowScalar { end, .. } => *end = Some(sep),
                        Token::Flow { end, .. } => *end = sep,
                        _ => {}
                    },
                }
            } else {
                it.start.extend(sep);
            }
        }
    }
}

pub struct Parser {
    at_new_line: bool,
    at_scalar: bool,
    indent: i64,
    offset: usize,
    on_key_line: bool,
    stack: Vec<Token>,
    source: Vec<u16>,
    ty: Ty,
    pub line_starts: Vec<usize>,
    pub out: Vec<Token>,
}

impl Parser {
    /// Parses a complete input: the top-level tokens, and the start of every line the parser saw.
    pub fn parse(buf: &[u16]) -> Parser {
        let mut parser = Parser {
            at_new_line: true,
            at_scalar: false,
            indent: 0,
            offset: 0,
            on_key_line: false,
            stack: Vec::new(),
            source: Vec::new(),
            ty: Ty::Newline,
            line_starts: vec![0],
            out: Vec::new(),
        };
        for lex in Lexer::lex(buf) {
            let source: Vec<u16> = match lex {
                Lex::Text(a, b) => buf[a..b].to_vec(),
                Lex::Ctl(ch) => vec![ch],
            };
            parser.next(source);
        }
        while !parser.stack.is_empty() {
            parser.pop(None);
        }
        parser
    }

    fn source_token(&self) -> St {
        St {
            ty: self.ty,
            offset: self.offset,
            indent: self.indent,
            source: self.source.clone(),
        }
    }

    fn next(&mut self, source: Vec<u16>) {
        let len = source.len();
        self.source = source;
        if self.at_scalar {
            self.at_scalar = false;
            self.step();
            self.offset += len;
            return;
        }
        match token_type(&self.source) {
            None => {
                let error = Token::Error {
                    offset: self.offset,
                    source: self.source.clone(),
                };
                self.pop(Some(error));
                self.offset += len;
            }
            Some(Ty::Scalar) => {
                self.at_new_line = false;
                self.at_scalar = true;
                self.ty = Ty::Scalar;
            }
            Some(ty) => {
                self.ty = ty;
                self.step();
                match ty {
                    Ty::Newline => {
                        self.at_new_line = true;
                        self.indent = 0;
                        self.line_starts.push(self.offset + len);
                    }
                    Ty::Space => {
                        if self.at_new_line && self.source.first() == Some(&(b' ' as u16)) {
                            self.indent += len as i64;
                        }
                    }
                    Ty::ExplicitKeyInd | Ty::MapValueInd | Ty::SeqItemInd => {
                        if self.at_new_line {
                            self.indent += len as i64;
                        }
                    }
                    Ty::DocMode | Ty::FlowErrorEnd => return,
                    _ => self.at_new_line = false,
                }
                self.offset += len;
            }
        }
    }

    fn top_ty(&self) -> Option<Ty> {
        self.stack.last().map(Token::ty)
    }

    fn step(&mut self) {
        let top = self.top_ty();
        if self.ty == Ty::DocEnd && top != Some(Ty::DocEnd) {
            while !self.stack.is_empty() {
                self.pop(None);
            }
            self.stack.push(Token::DocEnd {
                offset: self.offset,
                source: self.source.clone(),
                end: None,
            });
            return;
        }
        match top {
            None => self.stream(),
            Some(Ty::Document) => self.document(),
            Some(Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar) => {
                self.scalar()
            }
            Some(Ty::BlockScalar) => self.block_scalar(),
            Some(Ty::BlockMap) => self.block_map(),
            Some(Ty::BlockSeq) => self.block_sequence(),
            Some(Ty::FlowCollection) => self.flow_collection(),
            Some(Ty::DocEnd) => self.document_end(),
            Some(_) => self.pop(None),
        }
    }

    fn pop(&mut self, error: Option<Token>) {
        let token = match error {
            Some(t) => t,
            None => match self.stack.pop() {
                Some(t) => t,
                None => {
                    self.out.push(Token::Error {
                        offset: self.offset,
                        source: Vec::new(),
                    });
                    return;
                }
            },
        };
        if self.stack.is_empty() {
            self.out.push(token);
            return;
        }
        let mut token = token;
        {
            let top = self.stack.last().unwrap();
            if token.ty() == Ty::BlockScalar {
                // Block scalars use their parent's indent rather than their header's.
                token.set_indent(top.indent().unwrap_or(0));
            } else if token.ty() == Ty::FlowCollection && top.ty() == Ty::Document {
                // Top-level flow collections ignore indent.
                token.set_indent(0);
            }
        }
        if token.ty() == Ty::FlowCollection {
            fix_flow_seq_items(&mut token);
        }
        let top_ty = self.top_ty().unwrap();
        // The tail of a block collection that is only space, newlines and comments moves to its parent.
        let extract = |token: &mut Token| -> Option<Vec<St>> {
            if !matches!(top_ty, Ty::Document | Ty::BlockMap | Ty::BlockSeq)
                || !matches!(token.ty(), Ty::BlockMap | Ty::BlockSeq)
            {
                return None;
            }
            let indent = token.indent().unwrap_or(0);
            let items = token.items_mut()?;
            let last = items.last()?;
            if last.sep.is_none()
                && last.value.is_none()
                && !last.start.is_empty()
                && find_non_empty_index(&last.start).is_none()
                && (indent == 0
                    || last
                        .start
                        .iter()
                        .all(|st| st.ty != Ty::Comment || st.indent < indent))
            {
                return items.pop().map(|it| it.start);
            }
            None
        };
        match top_ty {
            Ty::Document => {
                let moved = extract(&mut token);
                if let Some(Token::Document { value, end, .. }) = self.stack.last_mut() {
                    *value = Some(Box::new(token));
                    if let Some(moved) = moved {
                        *end = Some(moved);
                    }
                }
            }
            Ty::BlockScalar => {
                if let Some(Token::BlockScalar { props, .. }) = self.stack.last_mut() {
                    props.push(token);
                }
            }
            Ty::BlockMap => {
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                let it = items.last_mut().unwrap();
                if it.value.is_some() {
                    items.push(Item {
                        key: Some(Box::new(token)),
                        sep: Some(Vec::new()),
                        ..Item::default()
                    });
                    self.on_key_line = true;
                    return;
                } else if it.sep.is_some() {
                    let moved = extract(&mut token);
                    let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                    items.last_mut().unwrap().value = Some(Box::new(token));
                    if let Some(moved) = moved {
                        items.push(Item::start(moved));
                    }
                } else {
                    it.key = Some(Box::new(token));
                    it.sep = Some(Vec::new());
                    self.on_key_line = !it.explicit_key;
                    return;
                }
            }
            Ty::BlockSeq => {
                let moved = extract(&mut token);
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                let it = items.last_mut().unwrap();
                if it.value.is_some() {
                    items.push(Item {
                        value: Some(Box::new(token)),
                        ..Item::default()
                    });
                } else {
                    it.value = Some(Box::new(token));
                }
                if let Some(moved) = moved {
                    items.push(Item::start(moved));
                }
            }
            Ty::FlowCollection => {
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                match items.last_mut() {
                    Some(it) if it.value.is_none() && it.sep.is_some() => {
                        it.value = Some(Box::new(token))
                    }
                    Some(it) if it.value.is_none() => {
                        it.key = Some(Box::new(token));
                        it.sep = Some(Vec::new());
                    }
                    _ => items.push(Item {
                        key: Some(Box::new(token)),
                        sep: Some(Vec::new()),
                        ..Item::default()
                    }),
                }
            }
            _ => {
                self.pop(None);
                self.pop(Some(token));
            }
        }
    }

    fn stream(&mut self) {
        match self.ty {
            Ty::DirectiveLine => self.out.push(Token::Directive {
                offset: self.offset,
                source: self.source.clone(),
            }),
            Ty::ByteOrderMark | Ty::Space | Ty::Comment | Ty::Newline => {
                let st = self.source_token();
                self.out.push(Token::Src(st));
            }
            Ty::DocMode | Ty::DocStart => {
                let mut start = Vec::new();
                if self.ty == Ty::DocStart {
                    start.push(self.source_token());
                }
                self.stack.push(Token::Document {
                    offset: self.offset,
                    start,
                    value: None,
                    end: None,
                });
            }
            _ => self.out.push(Token::Error {
                offset: self.offset,
                source: self.source.clone(),
            }),
        }
    }

    fn document(&mut self) {
        let st = self.source_token();
        let Some(Token::Document { start, value, .. }) = self.stack.last_mut() else {
            return;
        };
        if value.is_some() {
            return self.line_end();
        }
        match self.ty {
            Ty::DocStart => {
                if find_non_empty_index(start).is_some() {
                    self.pop(None);
                    self.step();
                } else {
                    start.push(st);
                }
                return;
            }
            Ty::Anchor | Ty::Tag | Ty::Space | Ty::Comment | Ty::Newline => {
                start.push(st);
                return;
            }
            _ => {}
        }
        match self.start_block_value() {
            Some(bv) => self.stack.push(bv),
            None => self.out.push(Token::Error {
                offset: self.offset,
                source: self.source.clone(),
            }),
        }
    }

    fn scalar(&mut self) {
        if self.ty == Ty::MapValueInd {
            let n = self.stack.len();
            let start = if n >= 2 {
                take_key_start(self.stack.get_mut(n - 2))
            } else {
                Vec::new()
            };
            let st = self.source_token();
            let Some(Token::FlowScalar {
                offset,
                indent,
                end,
                ..
            }) = self.stack.last_mut()
            else {
                return;
            };
            let (offset, indent) = (*offset, *indent);
            let sep = match end.take() {
                Some(mut sep) => {
                    sep.push(st);
                    sep
                }
                None => vec![st],
            };
            let scalar = self.stack.pop().unwrap();
            self.on_key_line = true;
            self.stack.push(Token::BlockMap {
                offset,
                indent,
                items: vec![Item {
                    start,
                    key: Some(Box::new(scalar)),
                    sep: Some(sep),
                    ..Item::default()
                }],
            });
        } else {
            self.line_end();
        }
    }

    fn block_scalar(&mut self) {
        match self.ty {
            Ty::Space | Ty::Comment | Ty::Newline => {
                let st = self.source_token();
                if let Some(Token::BlockScalar { props, .. }) = self.stack.last_mut() {
                    props.push(Token::Src(st));
                }
            }
            Ty::Scalar => {
                let text = self.source.clone();
                if let Some(Token::BlockScalar { source, .. }) = self.stack.last_mut() {
                    *source = text.clone();
                }
                self.at_new_line = true;
                self.indent = 0;
                for (i, &ch) in text.iter().enumerate() {
                    if ch == b'\n' as u16 {
                        self.line_starts.push(self.offset + i + 1);
                    }
                }
                self.pop(None);
            }
            _ => {
                self.pop(None);
                self.step();
            }
        }
    }

    fn block_map(&mut self) {
        let st = self.source_token();
        let (map_indent, my_indent, ty) = (
            self.stack.last().unwrap().indent().unwrap_or(0),
            self.indent,
            self.ty,
        );
        match ty {
            Ty::Newline => {
                self.on_key_line = false;
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                let it = items.last_mut().unwrap();
                if let Some(value) = it.value.as_mut() {
                    match value.end_mut() {
                        Some(end) if end.last().map(|t| t.ty) == Some(Ty::Comment) => end.push(st),
                        _ => items.push(Item::start(vec![st])),
                    }
                } else if let Some(sep) = it.sep.as_mut() {
                    sep.push(st);
                } else {
                    it.start.push(st);
                }
                return;
            }
            Ty::Space | Ty::Comment => {
                let indented = {
                    let items = self.stack.last().unwrap();
                    let Token::BlockMap { items, .. } = items else {
                        return;
                    };
                    let it = items.last().unwrap();
                    it.value.is_none()
                        && it.sep.is_none()
                        && self.at_indented_comment(&it.start, map_indent)
                };
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                let n = items.len();
                let it = items.last_mut().unwrap();
                if it.value.is_some() {
                    items.push(Item::start(vec![st]));
                } else if let Some(sep) = it.sep.as_mut() {
                    sep.push(st);
                } else {
                    if indented && n >= 2 {
                        let start = items[n - 1].start.clone();
                        if let Some(end) = items[n - 2].value.as_mut().and_then(|v| v.end_mut()) {
                            end.extend(start);
                            end.push(st);
                            items.pop();
                            return;
                        }
                    }
                    items.last_mut().unwrap().start.push(st);
                }
                return;
            }
            _ => {}
        }
        if my_indent >= map_indent {
            let on_key_line = self.on_key_line;
            let items = self.stack.last_mut().unwrap().items_mut().unwrap();
            let it = items.last_mut().unwrap();
            let at_map_indent = !on_key_line && my_indent == map_indent;
            let at_next_item =
                at_map_indent && (it.sep.is_some() || it.explicit_key) && ty != Ty::SeqItemInd;
            // Newline-separated, not indented empty tokens of an empty node go to the following node.
            let mut start: Vec<St> = Vec::new();
            if at_next_item
                && it.value.is_none()
                && let Some(sep) = it.sep.as_mut()
            {
                let mut nl: Vec<usize> = Vec::new();
                for (i, t) in sep.iter().enumerate() {
                    match t.ty {
                        Ty::Newline => nl.push(i),
                        Ty::Space => {}
                        Ty::Comment => {
                            if t.indent > map_indent {
                                nl.clear();
                            }
                        }
                        _ => nl.clear(),
                    }
                }
                if nl.len() >= 2 {
                    start = sep.split_off(nl[1]);
                }
            }
            match ty {
                Ty::Anchor | Ty::Tag => {
                    if at_next_item || it.value.is_some() {
                        start.push(st);
                        items.push(Item::start(start));
                        self.on_key_line = true;
                    } else if let Some(sep) = it.sep.as_mut() {
                        sep.push(st);
                    } else {
                        it.start.push(st);
                    }
                    return;
                }
                Ty::ExplicitKeyInd => {
                    if it.sep.is_none() && !it.explicit_key {
                        it.start.push(st);
                        it.explicit_key = true;
                    } else if at_next_item || it.value.is_some() {
                        start.push(st);
                        items.push(Item {
                            start,
                            explicit_key: true,
                            ..Item::default()
                        });
                    } else {
                        let map = Token::BlockMap {
                            offset: self.offset,
                            indent: my_indent,
                            items: vec![Item {
                                start: vec![st],
                                explicit_key: true,
                                ..Item::default()
                            }],
                        };
                        self.stack.push(map);
                    }
                    self.on_key_line = true;
                    return;
                }
                Ty::MapValueInd => {
                    let offset = self.offset;
                    let mut push: Option<Token> = None;
                    if it.explicit_key {
                        if it.sep.is_none() {
                            if includes(&it.start, Ty::Newline) {
                                it.key = None;
                                it.sep = Some(vec![st]);
                            } else {
                                let start = first_key_start_props(&mut it.start);
                                push = Some(Token::BlockMap {
                                    offset,
                                    indent: my_indent,
                                    items: vec![Item {
                                        start,
                                        sep: Some(vec![st]),
                                        ..Item::default()
                                    }],
                                });
                            }
                        } else if it.value.is_some() {
                            items.push(Item {
                                sep: Some(vec![st]),
                                ..Item::default()
                            });
                        } else if includes(it.sep.as_ref().unwrap(), Ty::MapValueInd) {
                            push = Some(Token::BlockMap {
                                offset,
                                indent: my_indent,
                                items: vec![Item {
                                    start,
                                    sep: Some(vec![st]),
                                    ..Item::default()
                                }],
                            });
                        } else if is_flow_token(it.key.as_deref())
                            && !includes(it.sep.as_ref().unwrap(), Ty::Newline)
                        {
                            let start = first_key_start_props(&mut it.start);
                            let key = it.key.take();
                            let mut sep = it.sep.take().unwrap_or_default();
                            sep.push(st);
                            push = Some(Token::BlockMap {
                                offset,
                                indent: my_indent,
                                items: vec![Item {
                                    start,
                                    key,
                                    sep: Some(sep),
                                    ..Item::default()
                                }],
                            });
                        } else if !start.is_empty() {
                            let sep = it.sep.as_mut().unwrap();
                            sep.extend(start);
                            sep.push(st);
                        } else {
                            it.sep.as_mut().unwrap().push(st);
                        }
                    } else if it.sep.is_none() {
                        it.key = None;
                        it.sep = Some(vec![st]);
                    } else if it.value.is_some() || at_next_item {
                        items.push(Item {
                            start,
                            sep: Some(vec![st]),
                            ..Item::default()
                        });
                    } else if includes(it.sep.as_ref().unwrap(), Ty::MapValueInd) {
                        push = Some(Token::BlockMap {
                            offset,
                            indent: my_indent,
                            items: vec![Item {
                                sep: Some(vec![st]),
                                ..Item::default()
                            }],
                        });
                    } else {
                        it.sep.as_mut().unwrap().push(st);
                    }
                    if let Some(map) = push {
                        self.stack.push(map);
                    }
                    self.on_key_line = true;
                    return;
                }
                Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                    let value_now = it.value.is_some();
                    let has_sep = it.sep.is_some();
                    let fs = self.flow_scalar(ty);
                    let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                    if at_next_item || value_now {
                        items.push(Item {
                            start,
                            key: Some(Box::new(fs)),
                            sep: Some(Vec::new()),
                            ..Item::default()
                        });
                        self.on_key_line = true;
                    } else if has_sep {
                        self.stack.push(fs);
                    } else {
                        let it = items.last_mut().unwrap();
                        it.key = Some(Box::new(fs));
                        it.sep = Some(Vec::new());
                        self.on_key_line = true;
                    }
                    return;
                }
                _ => {
                    let (explicit, sep_without_newline) = (
                        it.explicit_key,
                        it.sep.as_ref().is_some_and(|s| !includes(s, Ty::Newline)),
                    );
                    if let Some(bv) = self.start_block_value() {
                        if bv.ty() == Ty::BlockSeq {
                            if !explicit && sep_without_newline {
                                let error = Token::Error {
                                    offset: self.offset,
                                    source: self.source.clone(),
                                };
                                self.pop(Some(error));
                                return;
                            }
                        } else if at_map_indent {
                            self.stack
                                .last_mut()
                                .unwrap()
                                .items_mut()
                                .unwrap()
                                .push(Item::start(start));
                        }
                        self.stack.push(bv);
                        return;
                    }
                }
            }
        }
        self.pop(None);
        self.step();
    }

    fn block_sequence(&mut self) {
        let st = self.source_token();
        let seq_indent = self.stack.last().unwrap().indent().unwrap_or(0);
        let ty = self.ty;
        match ty {
            Ty::Newline => {
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                let it = items.last_mut().unwrap();
                if let Some(value) = it.value.as_mut() {
                    match value.end_mut() {
                        Some(end) if end.last().map(|t| t.ty) == Some(Ty::Comment) => end.push(st),
                        _ => items.push(Item::start(vec![st])),
                    }
                } else {
                    it.start.push(st);
                }
                return;
            }
            Ty::Space | Ty::Comment => {
                let indented = {
                    let Token::BlockSeq { items, .. } = self.stack.last().unwrap() else {
                        return;
                    };
                    let it = items.last().unwrap();
                    it.value.is_none() && self.at_indented_comment(&it.start, seq_indent)
                };
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                let n = items.len();
                if items[n - 1].value.is_some() {
                    items.push(Item::start(vec![st]));
                } else {
                    if indented && n >= 2 {
                        let start = items[n - 1].start.clone();
                        if let Some(end) = items[n - 2].value.as_mut().and_then(|v| v.end_mut()) {
                            end.extend(start);
                            end.push(st);
                            items.pop();
                            return;
                        }
                    }
                    items[n - 1].start.push(st);
                }
                return;
            }
            Ty::Anchor | Ty::Tag => {
                let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                let it = items.last_mut().unwrap();
                if !(it.value.is_some() || self.indent <= seq_indent) {
                    it.start.push(st);
                    return;
                }
            }
            Ty::SeqItemInd => {
                if self.indent == seq_indent {
                    let items = self.stack.last_mut().unwrap().items_mut().unwrap();
                    let it = items.last_mut().unwrap();
                    if it.value.is_some() || includes(&it.start, Ty::SeqItemInd) {
                        items.push(Item::start(vec![st]));
                    } else {
                        it.start.push(st);
                    }
                    return;
                }
            }
            _ => {}
        }
        if self.indent > seq_indent
            && let Some(bv) = self.start_block_value()
        {
            self.stack.push(bv);
            return;
        }
        self.pop(None);
        self.step();
    }

    fn flow_collection(&mut self) {
        let st = self.source_token();
        let ty = self.ty;
        if ty == Ty::FlowErrorEnd {
            loop {
                self.pop(None);
                if self.top_ty() != Some(Ty::FlowCollection) {
                    break;
                }
            }
            return;
        }
        let end_empty =
            matches!(self.stack.last(), Some(Token::Flow { end, .. }) if end.is_empty());
        if end_empty {
            let Some(Token::Flow { items, end, .. }) = self.stack.last_mut() else {
                return;
            };
            match ty {
                Ty::Comma | Ty::ExplicitKeyInd => {
                    match items.last_mut() {
                        Some(it) if it.sep.is_none() => it.start.push(st),
                        _ => items.push(Item::start(vec![st])),
                    }
                    return;
                }
                Ty::MapValueInd => {
                    match items.last_mut() {
                        Some(it) if it.value.is_none() => match it.sep.as_mut() {
                            Some(sep) => sep.push(st),
                            None => {
                                it.key = None;
                                it.sep = Some(vec![st]);
                            }
                        },
                        _ => items.push(Item {
                            sep: Some(vec![st]),
                            ..Item::default()
                        }),
                    }
                    return;
                }
                Ty::Space | Ty::Comment | Ty::Newline | Ty::Anchor | Ty::Tag => {
                    match items.last_mut() {
                        Some(it) if it.value.is_none() => match it.sep.as_mut() {
                            Some(sep) => sep.push(st),
                            None => it.start.push(st),
                        },
                        _ => items.push(Item::start(vec![st])),
                    }
                    return;
                }
                Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                    let state = items
                        .last()
                        .map(|it| (it.value.is_some(), it.sep.is_some()));
                    let fs = self.flow_scalar(ty);
                    let Some(Token::Flow { items, .. }) = self.stack.last_mut() else {
                        return;
                    };
                    match state {
                        Some((false, true)) => self.stack.push(fs),
                        Some((false, false)) => {
                            let it = items.last_mut().unwrap();
                            it.key = Some(Box::new(fs));
                            it.sep = Some(Vec::new());
                        }
                        _ => items.push(Item {
                            key: Some(Box::new(fs)),
                            sep: Some(Vec::new()),
                            ..Item::default()
                        }),
                    }
                    return;
                }
                Ty::FlowMapEnd | Ty::FlowSeqEnd => {
                    end.push(st);
                    return;
                }
                _ => {}
            }
            match self.start_block_value() {
                Some(bv) => self.stack.push(bv),
                None => {
                    self.pop(None);
                    self.step();
                }
            }
        } else {
            let n = self.stack.len();
            let (fc_indent, fc_offset) = {
                let fc = &self.stack[n - 1];
                (fc.indent().unwrap_or(0), fc.offset())
            };
            let (parent_ty, parent_indent, parent_last_no_sep) =
                match n.checked_sub(2).map(|i| &self.stack[i]) {
                    Some(p @ Token::BlockMap { items, .. }) => (
                        Some(Ty::BlockMap),
                        p.indent().unwrap_or(0),
                        items.last().is_some_and(|it| it.sep.is_none()),
                    ),
                    Some(p) => (Some(p.ty()), p.indent().unwrap_or(0), false),
                    None => (None, 0, false),
                };
            if parent_ty == Some(Ty::BlockMap)
                && ((ty == Ty::MapValueInd && parent_indent == fc_indent)
                    || (ty == Ty::Newline && parent_last_no_sep))
            {
                self.pop(None);
                self.step();
            } else if ty == Ty::MapValueInd && parent_ty != Some(Ty::FlowCollection) {
                let start = if n >= 2 {
                    take_key_start(self.stack.get_mut(n - 2))
                } else {
                    Vec::new()
                };
                let mut fc = self.stack.pop().unwrap();
                fix_flow_seq_items(&mut fc);
                let mut sep = match &mut fc {
                    Token::Flow { end, .. } => end.split_off(1.min(end.len())),
                    _ => Vec::new(),
                };
                sep.push(st);
                self.on_key_line = true;
                self.stack.push(Token::BlockMap {
                    offset: fc_offset,
                    indent: fc_indent,
                    items: vec![Item {
                        start,
                        key: Some(Box::new(fc)),
                        sep: Some(sep),
                        ..Item::default()
                    }],
                });
            } else {
                self.line_end();
            }
        }
    }

    fn flow_scalar(&mut self, ty: Ty) -> Token {
        for (i, &ch) in self.source.iter().enumerate() {
            if ch == b'\n' as u16 {
                self.line_starts.push(self.offset + i + 1);
            }
        }
        Token::FlowScalar {
            ty,
            offset: self.offset,
            indent: self.indent,
            source: self.source.clone(),
            end: None,
        }
    }

    fn start_block_value(&mut self) -> Option<Token> {
        let st = self.source_token();
        let (offset, indent) = (self.offset, self.indent);
        match self.ty {
            Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                Some(self.flow_scalar(self.ty))
            }
            Ty::BlockScalarHeader => Some(Token::BlockScalar {
                offset,
                indent,
                props: vec![Token::Src(st)],
                source: Vec::new(),
            }),
            Ty::FlowMapStart | Ty::FlowSeqStart => Some(Token::Flow {
                offset,
                indent,
                start: st,
                items: Vec::new(),
                end: Vec::new(),
            }),
            Ty::SeqItemInd => Some(Token::BlockSeq {
                offset,
                indent,
                items: vec![Item::start(vec![st])],
            }),
            Ty::ExplicitKeyInd => {
                self.on_key_line = true;
                let mut start = take_key_start(self.stack.last_mut());
                start.push(st);
                Some(Token::BlockMap {
                    offset,
                    indent,
                    items: vec![Item {
                        start,
                        explicit_key: true,
                        ..Item::default()
                    }],
                })
            }
            Ty::MapValueInd => {
                self.on_key_line = true;
                let start = take_key_start(self.stack.last_mut());
                Some(Token::BlockMap {
                    offset,
                    indent,
                    items: vec![Item {
                        start,
                        sep: Some(vec![st]),
                        ..Item::default()
                    }],
                })
            }
            _ => None,
        }
    }

    fn at_indented_comment(&self, start: &[St], indent: i64) -> bool {
        self.ty == Ty::Comment
            && self.indent > indent
            && start
                .iter()
                .all(|st| st.ty == Ty::Newline || st.ty == Ty::Space)
    }

    fn document_end(&mut self) {
        if self.ty != Ty::DocMode {
            let st = self.source_token();
            if let Some(top) = self.stack.last_mut() {
                top.push_end(st);
            }
            if self.ty == Ty::Newline {
                self.pop(None);
            }
        }
    }

    fn line_end(&mut self) {
        match self.ty {
            Ty::Comma
            | Ty::DocStart
            | Ty::DocEnd
            | Ty::FlowSeqEnd
            | Ty::FlowMapEnd
            | Ty::MapValueInd => {
                self.pop(None);
                self.step();
            }
            _ => {
                if self.ty == Ty::Newline {
                    self.on_key_line = false;
                }
                let st = self.source_token();
                if let Some(top) = self.stack.last_mut() {
                    top.push_end(st);
                }
                if self.ty == Ty::Newline {
                    self.pop(None);
                }
            }
        }
    }
}
