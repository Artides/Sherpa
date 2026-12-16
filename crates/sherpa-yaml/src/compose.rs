//! The composer of eemeli/yaml 2.9.1 (ISC licence, Copyright Eemeli Aro): `compose/*.js` and `doc/directives.js`, for the
//! core schema with the options the engine uses (`strict`, `uniqueKeys`). It gives the nodes with their ranges and every error
//! with its code and position, in the library's order.

use crate::cst::{St, Token, Ty};
use crate::scalars::{
    CoreTag, Problem, STR, U16s, Value, resolve_block_scalar, resolve_end, resolve_flow_scalar,
    st_pos, token_pos, u,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum Kind {
    Scalar(Value),
    Map(Vec<Pair>),
    Seq(Vec<Node>),
    Alias(U16s),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: usize,
    pub kind: Kind,
    pub range: [usize; 3],
    pub anchor: Option<U16s>,
    pub flow: bool,
    pub tag: Option<String>,
    /// For a scalar: what `stringify` needs to write it back (a collection key is written as YAML in `toJS`).
    pub scalar: Option<ScalarInfo>,
}

#[derive(Clone, Debug)]
pub struct ScalarInfo {
    /// The scalar's style: `Ty::Scalar` (plain), a quoted one, or `Ty::BlockScalar`.
    pub style: Ty,
    /// The resolved string the value came from (`scalar.source`).
    pub source: U16s,
    pub format: Option<&'static str>,
    pub min_fraction_digits: usize,
}

#[derive(Clone, Debug)]
pub struct Pair {
    pub key: Node,
    pub value: Option<Node>,
}

/// A parse error: a code of eemeli/yaml and the positions `[from, to)` it gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YamlError {
    pub code: &'static str,
    pub pos: (usize, usize),
}

#[derive(Clone, Debug)]
pub struct Directives {
    pub explicit: bool,
    pub version: String,
    pub tags: Vec<(U16s, U16s)>,
    pub doc_start: bool,
    at_next_document: bool,
}

impl Directives {
    fn default_tags() -> Vec<(U16s, U16s)> {
        vec![(u("!"), u("!")), (u("!!"), u("tag:yaml.org,2002:"))]
    }
    fn new() -> Directives {
        Directives {
            explicit: false,
            version: "1.2".into(),
            tags: Directives::default_tags(),
            doc_start: false,
            at_next_document: false,
        }
    }
    fn set_tag(&mut self, handle: U16s, prefix: U16s) {
        match self.tags.iter_mut().find(|(h, _)| *h == handle) {
            Some(entry) => entry.1 = prefix,
            None => self.tags.push((handle, prefix)),
        }
    }
    fn tag(&self, handle: &[u16]) -> Option<&U16s> {
        self.tags.iter().find(|(h, _)| h == handle).map(|(_, p)| p)
    }
    /// `atDocument`: the directives of the next document, resetting these for 1.2.
    fn at_document(&mut self) -> Directives {
        let res = Directives {
            explicit: self.explicit,
            version: self.version.clone(),
            tags: self.tags.clone(),
            doc_start: false,
            at_next_document: false,
        };
        match self.version.as_str() {
            "1.1" => self.at_next_document = true,
            "1.2" => {
                self.at_next_document = false;
                self.explicit = false;
                self.version = "1.2".into();
                self.tags = Directives::default_tags();
            }
            _ => {}
        }
        res
    }
    /// `add`: a directive line. Errors are (offset within the line, warning).
    fn add(&mut self, line: &[u16], on_error: &mut dyn FnMut(usize, bool)) {
        if self.at_next_document {
            self.explicit = false;
            self.version = "1.1".into();
            self.tags = Directives::default_tags();
            self.at_next_document = false;
        }
        let text = String::from_utf16_lossy(line);
        let parts: Vec<&str> = text
            .trim()
            .split([' ', '\t'])
            .filter(|p| !p.is_empty())
            .collect();
        let (name, parts) = match parts.split_first() {
            Some((n, rest)) => (*n, rest),
            None => ("", &[][..]),
        };
        match name {
            "%TAG" => {
                if parts.len() != 2 {
                    on_error(0, false);
                    if parts.len() < 2 {
                        return;
                    }
                }
                self.set_tag(u(parts[0]), u(parts[1]));
            }
            "%YAML" => {
                self.explicit = true;
                if parts.len() != 1 {
                    on_error(0, false);
                    return;
                }
                let version = parts[0];
                if version == "1.1" || version == "1.2" {
                    self.version = version.into();
                } else {
                    let valid = version.split_once('.').is_some_and(|(a, b)| {
                        !a.is_empty()
                            && !b.is_empty()
                            && a.bytes().all(|c| c.is_ascii_digit())
                            && b.bytes().all(|c| c.is_ascii_digit())
                    });
                    on_error(6, valid);
                }
            }
            _ => on_error(0, true),
        }
    }
    /// `tagName`: the full name of a tag, or None; each problem is reported (the library's errors here are never warnings).
    fn tag_name(&self, source: &[u16], on_error: &mut dyn FnMut()) -> Option<U16s> {
        if source == [b'!' as u16] {
            return Some(source.to_vec());
        }
        if source.first() != Some(&(b'!' as u16)) {
            on_error();
            return None;
        }
        if source.get(1) == Some(&(b'<' as u16)) {
            let verbatim: U16s = if source.len() >= 3 {
                source[2..source.len() - 1].to_vec()
            } else {
                Vec::new()
            };
            if verbatim == u("!") || verbatim == u("!!") {
                on_error();
                return None;
            }
            if source.last() != Some(&(b'>' as u16)) {
                on_error();
            }
            return Some(verbatim);
        }
        let bang = source.iter().rposition(|&c| c == b'!' as u16).unwrap_or(0);
        let (handle, suffix) = (&source[..=bang], &source[bang + 1..]);
        if suffix.is_empty() {
            on_error();
        }
        if let Some(prefix) = self.tag(handle) {
            return match decode_uri_component(suffix) {
                Some(decoded) => {
                    let mut name = prefix.clone();
                    name.extend(decoded);
                    Some(name)
                }
                None => {
                    on_error();
                    None
                }
            };
        }
        if handle == [b'!' as u16] {
            return Some(source.to_vec());
        }
        on_error();
        None
    }
}

/// `decodeURIComponent`, or None where it throws.
fn decode_uri_component(s: &[u16]) -> Option<U16s> {
    let mut out: U16s = Vec::new();
    let mut i = 0;
    let hex = |c: u16| -> Option<u8> {
        if c < 128 {
            (c as u8 as char).to_digit(16).map(|d| d as u8)
        } else {
            None
        }
    };
    while i < s.len() {
        if s[i] != b'%' as u16 {
            out.push(s[i]);
            i += 1;
            continue;
        }
        let byte =
            |k: usize| -> Option<u8> { Some(hex(*s.get(k + 1)?)? * 16 + hex(*s.get(k + 2)?)?) };
        let b0 = byte(i)?;
        if b0 < 0x80 {
            out.push(b0 as u16);
            i += 3;
            continue;
        }
        let n = if b0 & 0xE0 == 0xC0 {
            2
        } else if b0 & 0xF0 == 0xE0 {
            3
        } else if b0 & 0xF8 == 0xF0 {
            4
        } else {
            return None;
        };
        let mut bytes = vec![b0];
        for k in 1..n {
            let at = i + 3 * k;
            if s.get(at) != Some(&(b'%' as u16)) {
                return None;
            }
            bytes.push(byte(at)?);
        }
        let ch = std::str::from_utf8(&bytes).ok()?.chars().next()?;
        let mut buf = [0u16; 2];
        out.extend_from_slice(ch.encode_utf16(&mut buf));
        i += 3 * n;
    }
    Some(out)
}

/// What a node is next to, for `resolveProps`: its type, its offset, and whether its source is the empty string.
#[derive(Clone, Copy)]
struct Next {
    ty: Ty,
    offset: usize,
    empty_scalar: bool,
}

fn next_of_token(token: Option<&Token>) -> Option<Next> {
    token.map(|t| Next {
        ty: t.ty(),
        offset: t.offset(),
        empty_scalar: t.ty() == Ty::Scalar && t.source().is_some_and(|s| s.is_empty()),
    })
}

fn next_of_st(st: Option<&St>) -> Option<Next> {
    st.map(|t| Next {
        ty: t.ty,
        offset: t.offset,
        empty_scalar: t.ty == Ty::Scalar && t.source.is_empty(),
    })
}

#[derive(Clone, Default)]
struct Props {
    comma: Option<St>,
    found: Option<St>,
    comment: U16s,
    has_newline: bool,
    anchor: Option<St>,
    tag: Option<St>,
    newline_after_prop: Option<St>,
    end: usize,
    start: usize,
}

pub struct Composer {
    pub errors: Vec<YamlError>,
    directives: Directives,
    doc_directives: Directives,
    at_key: bool,
    at_root: bool,
    next_id: usize,
}

/// A composed document.
pub struct Doc {
    pub contents: Option<Node>,
    pub range: [usize; 3],
    pub errors: Vec<YamlError>,
    pub version: String,
    pub explicit_version: bool,
}

impl Composer {
    fn err(&mut self, pos: (usize, usize), code: &'static str) {
        self.errors.push(YamlError { code, pos });
    }
    fn at(&mut self, n: usize, code: &'static str) {
        self.err((n, n + 1), code);
    }
    fn problems(&mut self, problems: Vec<Problem>) {
        for p in problems {
            self.err(p.pos, p.code);
        }
    }
    fn id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id
    }

    /// `parseDocument`: the first document, with the errors the library reports for it.
    pub fn parse(tokens: Vec<Token>, source_len: usize) -> Doc {
        let mut c = Composer {
            errors: Vec::new(),
            directives: Directives::new(),
            doc_directives: Directives::new(),
            at_key: false,
            at_root: true,
            next_id: 0,
        };
        let mut docs: Vec<Doc> = Vec::new();
        let mut current: Option<Doc> = None;
        let mut at_directives = false;
        for token in tokens {
            if docs.len() >= 2 {
                break;
            }
            match &token {
                Token::Directive { offset, source } => {
                    let (offset, len) = (*offset, source.len());
                    let source = source.clone();
                    let mut found: Vec<(usize, bool)> = Vec::new();
                    c.directives
                        .add(&source, &mut |o, warning| found.push((o, warning)));
                    for (o, warning) in found {
                        if !warning {
                            c.err((offset + o, offset + len), "BAD_DIRECTIVE");
                        }
                    }
                    at_directives = true;
                }
                Token::Document { .. } => {
                    let doc = c.compose_doc(&token);
                    let mut doc = doc;
                    if at_directives && !c.doc_directives.doc_start {
                        c.err(token_pos(&token), "MISSING_CHAR");
                    }
                    doc.errors = std::mem::take(&mut c.errors);
                    if let Some(prev) = current.take() {
                        docs.push(prev);
                    }
                    current = Some(doc);
                    at_directives = false;
                }
                Token::Src(st)
                    if matches!(
                        st.ty,
                        Ty::ByteOrderMark | Ty::Space | Ty::Comment | Ty::Newline
                    ) => {}
                Token::Error { .. } => {
                    let e = YamlError {
                        code: "UNEXPECTED_TOKEN",
                        pos: token_pos(&token),
                    };
                    match current.as_mut() {
                        Some(doc) if !at_directives => doc.errors.push(e),
                        _ => c.errors.push(e),
                    }
                }
                Token::DocEnd {
                    offset,
                    source,
                    end,
                } => {
                    let Some(doc) = current.as_mut() else {
                        c.err(token_pos(&token), "UNEXPECTED_TOKEN");
                        continue;
                    };
                    let mut problems = Vec::new();
                    let e = resolve_end(end.as_deref(), offset + source.len(), true, &mut problems);
                    c.problems(problems);
                    doc.errors.append(&mut c.errors);
                    doc.range[2] = e.offset;
                }
                _ => c.err(token_pos(&token), "UNEXPECTED_TOKEN"),
            }
        }
        if docs.len() < 2 {
            match current.take() {
                Some(mut doc) => {
                    doc.errors.append(&mut c.errors);
                    docs.push(doc);
                }
                None => {
                    if at_directives {
                        c.at(source_len, "MISSING_CHAR");
                    }
                    docs.push(Doc {
                        contents: None,
                        range: [0, source_len, source_len],
                        errors: std::mem::take(&mut c.errors),
                        version: "1.2".into(),
                        explicit_version: false,
                    });
                }
            }
        }
        let mut docs = docs.into_iter();
        let mut first = docs.next().unwrap();
        if let Some(second) = docs.next() {
            first.errors.push(YamlError {
                code: "MULTIPLE_DOCS",
                pos: (second.range[0], second.range[1]),
            });
        }
        first
    }

    fn compose_doc(&mut self, token: &Token) -> Doc {
        let Token::Document {
            offset,
            start,
            value,
            end,
        } = token
        else {
            unreachable!()
        };
        self.doc_directives = self.directives.at_document();
        self.at_key = false;
        self.at_root = true;
        let next = match value {
            Some(v) => next_of_token(Some(v)),
            None => next_of_st(end.as_ref().and_then(|e| e.first())),
        };
        let props = self.resolve_props(start, None, Ty::DocStart, next, *offset, 0, true);
        if props.found.is_some() {
            self.doc_directives.doc_start = true;
            if let Some(v) = value
                && matches!(v.ty(), Ty::BlockMap | Ty::BlockSeq)
                && !props.has_newline
            {
                self.at(props.end, "MISSING_CHAR");
            }
        }
        let contents = match value {
            Some(v) => self.compose_node(v, &props),
            None => self.compose_empty_node(props.end, Some(start), None, &props),
        };
        let content_end = contents.range[2];
        let mut problems = Vec::new();
        let re = resolve_end(end.as_deref(), content_end, false, &mut problems);
        self.problems(problems);
        Doc {
            contents: Some(contents),
            range: [*offset, content_end, re.offset],
            errors: Vec::new(),
            version: self.doc_directives.version.clone(),
            explicit_version: self.doc_directives.explicit,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_props(
        &mut self,
        tokens: &[St],
        flow: Option<&str>,
        indicator: Ty,
        next: Option<Next>,
        offset: usize,
        parent_indent: i64,
        start_on_newline: bool,
    ) -> Props {
        let mut at_newline = start_on_newline;
        let mut has_space = start_on_newline;
        let mut comment: U16s = Vec::new();
        let mut comment_sep: U16s = Vec::new();
        let mut has_newline = false;
        let mut req_space = false;
        let mut tab: Option<St> = None;
        let mut anchor: Option<St> = None;
        let mut tag: Option<St> = None;
        let mut newline_after_prop: Option<St> = None;
        let mut comma: Option<St> = None;
        let mut found: Option<St> = None;
        let mut start: Option<usize> = None;
        for token in tokens {
            if req_space {
                if !matches!(token.ty, Ty::Space | Ty::Newline | Ty::Comma) {
                    self.at(token.offset, "MISSING_CHAR");
                }
                req_space = false;
            }
            if let Some(t) = tab.take()
                && at_newline
                && token.ty != Ty::Comment
                && token.ty != Ty::Newline
            {
                self.err(st_pos(&t), "TAB_AS_INDENT");
            }
            match token.ty {
                Ty::Space => {
                    if flow.is_none()
                        && (indicator != Ty::DocStart
                            || next.map(|n| n.ty) != Some(Ty::FlowCollection))
                        && token.source.contains(&(b'\t' as u16))
                    {
                        tab = Some(token.clone());
                    }
                    has_space = true;
                }
                Ty::Comment => {
                    if !has_space {
                        self.err(st_pos(token), "MISSING_CHAR");
                    }
                    let cb: U16s = if token.source.len() > 1 {
                        token.source[1..].to_vec()
                    } else {
                        vec![b' ' as u16]
                    };
                    if comment.is_empty() {
                        comment = cb;
                    } else {
                        comment.append(&mut comment_sep);
                        comment.extend(cb);
                    }
                    comment_sep.clear();
                    at_newline = false;
                }
                Ty::Newline => {
                    if at_newline {
                        if !comment.is_empty() {
                            comment.extend_from_slice(&token.source);
                        }
                    } else {
                        comment_sep.extend_from_slice(&token.source);
                    }
                    at_newline = true;
                    has_newline = true;
                    if anchor.is_some() || tag.is_some() {
                        newline_after_prop = Some(token.clone());
                    }
                    has_space = true;
                }
                Ty::Anchor => {
                    if anchor.is_some() {
                        self.err(st_pos(token), "MULTIPLE_ANCHORS");
                    }
                    anchor = Some(token.clone());
                    start.get_or_insert(token.offset);
                    at_newline = false;
                    has_space = false;
                    req_space = true;
                }
                Ty::Tag => {
                    if tag.is_some() {
                        self.err(st_pos(token), "MULTIPLE_TAGS");
                    }
                    tag = Some(token.clone());
                    start.get_or_insert(token.offset);
                    at_newline = false;
                    has_space = false;
                    req_space = true;
                }
                ty if ty == indicator => {
                    if anchor.is_some() || tag.is_some() {
                        self.err(st_pos(token), "BAD_PROP_ORDER");
                    }
                    if found.is_some() {
                        self.err(st_pos(token), "UNEXPECTED_TOKEN");
                    }
                    found = Some(token.clone());
                    at_newline = indicator == Ty::SeqItemInd || indicator == Ty::ExplicitKeyInd;
                    has_space = false;
                }
                Ty::Comma if flow.is_some() => {
                    if comma.is_some() {
                        self.err(st_pos(token), "UNEXPECTED_TOKEN");
                    }
                    comma = Some(token.clone());
                    at_newline = false;
                    has_space = false;
                }
                _ => {
                    self.err(st_pos(token), "UNEXPECTED_TOKEN");
                    at_newline = false;
                    has_space = false;
                }
            }
        }
        let end = tokens
            .last()
            .map(|t| t.offset + t.source.len())
            .unwrap_or(offset);
        if req_space
            && let Some(n) = next
            && !matches!(n.ty, Ty::Space | Ty::Newline | Ty::Comma)
            && !(n.ty == Ty::Scalar && n.empty_scalar)
        {
            self.at(n.offset, "MISSING_CHAR");
        }
        if let Some(t) = &tab
            && ((at_newline && t.indent <= parent_indent)
                || matches!(next.map(|n| n.ty), Some(Ty::BlockMap) | Some(Ty::BlockSeq)))
        {
            self.err(st_pos(t), "TAB_AS_INDENT");
        }
        Props {
            comma,
            found,
            comment,
            has_newline,
            anchor,
            tag,
            newline_after_prop,
            end,
            start: start.unwrap_or(end),
        }
    }

    fn compose_node(&mut self, token: &Token, props: &Props) -> Node {
        let at_key = self.at_key;
        let _ = at_key;
        let anchor = props.anchor.as_ref();
        let mut node: Option<Node> = None;
        match token.ty() {
            Ty::Alias => {
                node = Some(self.compose_alias(token));
                if anchor.is_some() || props.tag.is_some() {
                    self.err(token_pos(token), "ALIAS_PROPS");
                }
            }
            Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar | Ty::BlockScalar => {
                let mut n = self.compose_scalar(token, props.tag.as_ref());
                if let Some(a) = anchor {
                    n.anchor = Some(a.source[1..].to_vec());
                }
                node = Some(n);
            }
            Ty::BlockMap | Ty::BlockSeq | Ty::FlowCollection => {
                let mut n = self.compose_collection(token, props);
                if let Some(a) = anchor {
                    n.anchor = Some(a.source[1..].to_vec());
                }
                node = Some(n);
            }
            _ => self.err(token_pos(token), "UNEXPECTED_TOKEN"),
        }
        let node = match node {
            Some(n) => n,
            None => self.compose_empty_node(token.offset(), None, None, props),
        };
        if let Some(a) = anchor
            && node.anchor.as_ref().is_some_and(|x| x.is_empty())
        {
            self.err(st_pos(a), "BAD_ALIAS");
        }
        node
    }

    fn compose_empty_node(
        &mut self,
        offset: usize,
        before: Option<&[St]>,
        pos: Option<usize>,
        props: &Props,
    ) -> Node {
        let offset = empty_scalar_position(offset, before, pos);
        let token = Token::FlowScalar {
            ty: Ty::Scalar,
            offset,
            indent: -1,
            source: Vec::new(),
            end: None,
        };
        let mut node = self.compose_scalar(&token, props.tag.as_ref());
        if let Some(a) = &props.anchor {
            node.anchor = Some(a.source[1..].to_vec());
            if a.source.len() == 1 {
                self.err(st_pos(a), "BAD_ALIAS");
            }
        }
        if !props.comment.is_empty() {
            node.range[2] = props.end;
        }
        node
    }

    fn compose_alias(&mut self, token: &Token) -> Node {
        let Token::FlowScalar {
            offset,
            source,
            end,
            ..
        } = token
        else {
            unreachable!()
        };
        let name: U16s = source[1..].to_vec();
        if name.is_empty() {
            self.at(*offset, "BAD_ALIAS");
        }
        let value_end = offset + source.len();
        let mut problems = Vec::new();
        let re = resolve_end(end.as_deref(), value_end, true, &mut problems);
        self.problems(problems);
        let id = self.id();
        Node {
            id,
            kind: Kind::Alias(name),
            range: [*offset, value_end, re.offset],
            anchor: None,
            flow: false,
            tag: None,
            scalar: None,
        }
    }

    fn compose_scalar(&mut self, token: &Token, tag_token: Option<&St>) -> Node {
        let mut problems = Vec::new();
        let resolved = match token {
            Token::BlockScalar { .. } => resolve_block_scalar(self.at_root, token, &mut problems),
            Token::FlowScalar {
                ty,
                offset,
                source,
                end,
                ..
            } => resolve_flow_scalar(*ty, *offset, source, end.as_deref(), &mut problems),
            _ => unreachable!(),
        };
        self.problems(problems);
        let tag_name = match tag_token {
            Some(t) => {
                let mut bad = 0;
                let name = self.doc_directives.tag_name(&t.source, &mut || bad += 1);
                for _ in 0..bad {
                    self.err(st_pos(t), "TAG_RESOLVE_FAILED");
                }
                name
            }
            None => None,
        };
        let text = String::from_utf16_lossy(&resolved.value);
        let tag = match &tag_name {
            Some(name) => find_scalar_tag_by_name(&text, &String::from_utf16_lossy(name)),
            None if token.ty() == Ty::Scalar => CoreTag::DEFAULTS
                .into_iter()
                .find(|t| t.test(&text))
                .unwrap_or(CoreTag::Str),
            None => CoreTag::Str,
        };
        let value = if tag == CoreTag::Str {
            Value::Str(resolved.value.clone())
        } else {
            tag.resolve(&text)
        };
        let format = match tag {
            CoreTag::IntOct => Some("OCT"),
            CoreTag::IntHex => Some("HEX"),
            CoreTag::FloatExp => Some("EXP"),
            _ => None,
        };
        let min_fraction_digits = match (tag, text.find('.')) {
            (CoreTag::Float, Some(dot)) if text.ends_with('0') => text.len() - dot - 1,
            _ => 0,
        };
        let info = ScalarInfo {
            style: token.ty(),
            source: resolved.value.clone(),
            format,
            min_fraction_digits,
        };
        let id = self.id();
        Node {
            id,
            kind: Kind::Scalar(value),
            range: resolved.range,
            anchor: None,
            flow: false,
            tag: tag_name.map(|t| String::from_utf16_lossy(&t)),
            scalar: Some(info),
        }
    }

    fn compose_collection(&mut self, token: &Token, props: &Props) -> Node {
        let tag_token = props.tag.as_ref();
        let tag_name = match tag_token {
            Some(t) => {
                let mut bad = 0;
                let name = self.doc_directives.tag_name(&t.source, &mut || bad += 1);
                for _ in 0..bad {
                    self.err(st_pos(t), "TAG_RESOLVE_FAILED");
                }
                name
            }
            None => None,
        };
        if token.ty() == Ty::BlockSeq {
            let last_prop = match (&props.anchor, tag_token) {
                (Some(a), Some(t)) => Some(if a.offset > t.offset { a } else { t }),
                (Some(a), None) => Some(a),
                (None, Some(t)) => Some(t),
                (None, None) => None,
            };
            if let Some(lp) = last_prop
                && props
                    .newline_after_prop
                    .as_ref()
                    .is_none_or(|nl| nl.offset < lp.offset)
            {
                self.err(st_pos(lp), "MISSING_CHAR");
            }
        }
        let mut node = match token.ty() {
            Ty::BlockMap => self.resolve_block_map(token),
            Ty::BlockSeq => self.resolve_block_seq(token),
            _ => self.resolve_flow_collection(token),
        };
        node.tag = tag_name.map(|t| String::from_utf16_lossy(&t));
        node
    }

    fn resolve_block_map(&mut self, token: &Token) -> Node {
        let Token::BlockMap {
            offset: bm_offset,
            indent: bm_indent,
            items,
        } = token
        else {
            unreachable!()
        };
        let id = self.id();
        self.at_root = false;
        let mut pairs: Vec<Pair> = Vec::new();
        let mut offset = *bm_offset;
        let mut comment_end: Option<usize> = None;
        for item in items {
            let key = item.key.as_deref();
            let next = match key {
                Some(k) => next_of_token(Some(k)),
                None => next_of_st(item.sep.as_ref().and_then(|s| s.first())),
            };
            let key_props = self.resolve_props(
                &item.start,
                None,
                Ty::ExplicitKeyInd,
                next,
                offset,
                *bm_indent,
                true,
            );
            let implicit_key = key_props.found.is_none();
            if implicit_key {
                if let Some(k) = key {
                    if k.ty() == Ty::BlockSeq {
                        self.at(offset, "BLOCK_AS_IMPLICIT_KEY");
                    } else if k.indent().is_some_and(|i| i != *bm_indent) {
                        self.at(offset, "BAD_INDENT");
                    }
                }
                if key_props.anchor.is_none() && key_props.tag.is_none() && item.sep.is_none() {
                    comment_end = Some(key_props.end);
                    continue;
                }
                if key_props.newline_after_prop.is_some() || contains_newline(key) {
                    let pos = match key {
                        Some(k) => token_pos(k),
                        None => item
                            .start
                            .last()
                            .map(st_pos)
                            .unwrap_or((offset, offset + 1)),
                    };
                    self.err(pos, "MULTILINE_IMPLICIT_KEY");
                }
            } else if key_props.found.as_ref().map(|f| f.indent) != Some(*bm_indent) {
                self.at(offset, "BAD_INDENT");
            }
            self.at_key = true;
            let key_start = key_props.end;
            let key_node = match key {
                Some(k) => self.compose_node(k, &key_props),
                None => self.compose_empty_node(key_start, Some(&item.start), None, &key_props),
            };
            self.at_key = false;
            if map_includes(&pairs, &key_node) {
                self.at(key_start, "DUPLICATE_KEY");
            }
            let value = item.value.as_deref();
            let sep: &[St] = item.sep.as_deref().unwrap_or(&[]);
            let value_props = self.resolve_props(
                sep,
                None,
                Ty::MapValueInd,
                next_of_token(value),
                key_node.range[2],
                *bm_indent,
                key.is_none_or(|k| k.ty() == Ty::BlockScalar),
            );
            offset = value_props.end;
            if let Some(found) = &value_props.found {
                if implicit_key {
                    if value.map(Token::ty) == Some(Ty::BlockMap) && !value_props.has_newline {
                        self.at(offset, "BLOCK_AS_IMPLICIT_KEY");
                    }
                    if key_props.start + 1024 < found.offset {
                        self.err(
                            (key_node.range[0], key_node.range[1]),
                            "KEY_OVER_1024_CHARS",
                        );
                    }
                }
                let value_node = match value {
                    Some(v) => self.compose_node(v, &value_props),
                    None => self.compose_empty_node(offset, Some(sep), None, &value_props),
                };
                offset = value_node.range[2];
                pairs.push(Pair {
                    key: key_node,
                    value: Some(value_node),
                });
            } else {
                if implicit_key {
                    self.err((key_node.range[0], key_node.range[1]), "MISSING_CHAR");
                }
                pairs.push(Pair {
                    key: key_node,
                    value: None,
                });
            }
        }
        if let Some(ce) = comment_end
            && ce < offset
        {
            self.at(ce, "IMPOSSIBLE");
        }
        Node {
            id,
            kind: Kind::Map(pairs),
            range: [*bm_offset, offset, comment_end.unwrap_or(offset)],
            anchor: None,
            flow: false,
            tag: None,
            scalar: None,
        }
    }

    fn resolve_block_seq(&mut self, token: &Token) -> Node {
        let Token::BlockSeq {
            offset: bs_offset,
            indent: bs_indent,
            items,
        } = token
        else {
            unreachable!()
        };
        let id = self.id();
        self.at_root = false;
        self.at_key = false;
        let mut nodes: Vec<Node> = Vec::new();
        let mut offset = *bs_offset;
        let mut comment_end: Option<usize> = None;
        for item in items {
            let value = item.value.as_deref();
            let props = self.resolve_props(
                &item.start,
                None,
                Ty::SeqItemInd,
                next_of_token(value),
                offset,
                *bs_indent,
                true,
            );
            if props.found.is_none() {
                if props.anchor.is_some() || props.tag.is_some() || value.is_some() {
                    if value.map(Token::ty) == Some(Ty::BlockSeq) {
                        self.at(props.end, "BAD_INDENT");
                    } else {
                        self.at(offset, "MISSING_CHAR");
                    }
                } else {
                    comment_end = Some(props.end);
                    continue;
                }
            }
            let node = match value {
                Some(v) => self.compose_node(v, &props),
                None => self.compose_empty_node(props.end, Some(&item.start), None, &props),
            };
            offset = node.range[2];
            nodes.push(node);
        }
        Node {
            id,
            kind: Kind::Seq(nodes),
            range: [*bs_offset, offset, comment_end.unwrap_or(offset)],
            anchor: None,
            flow: false,
            tag: None,
            scalar: None,
        }
    }

    fn resolve_flow_collection(&mut self, token: &Token) -> Node {
        let Token::Flow {
            offset: fc_offset,
            indent: fc_indent,
            start: fc_start,
            items,
            end: fc_end,
        } = token
        else {
            unreachable!()
        };
        let is_map = fc_start.source == [b'{' as u16];
        let name = if is_map { "flow map" } else { "flow sequence" };
        let id = self.id();
        let at_root = self.at_root;
        self.at_root = false;
        self.at_key = false;
        let mut pairs: Vec<Pair> = Vec::new();
        let mut seq: Vec<Node> = Vec::new();
        let mut offset = fc_offset + fc_start.source.len();
        let count = items.len();
        for (i, item) in items.iter().enumerate() {
            let key = item.key.as_deref();
            let value = item.value.as_deref();
            let next = match key {
                Some(k) => next_of_token(Some(k)),
                None => next_of_st(item.sep.as_ref().and_then(|s| s.first())),
            };
            let mut props = self.resolve_props(
                &item.start,
                Some(name),
                Ty::ExplicitKeyInd,
                next,
                offset,
                *fc_indent,
                false,
            );
            if props.found.is_none() {
                if props.anchor.is_none()
                    && props.tag.is_none()
                    && item.sep.is_none()
                    && value.is_none()
                {
                    if i == 0
                        && let Some(comma) = &props.comma
                    {
                        self.err(st_pos(comma), "UNEXPECTED_TOKEN");
                    } else if i + 1 < count {
                        self.at(props.start, "UNEXPECTED_TOKEN");
                    }
                    offset = props.end;
                    continue;
                }
                if !is_map && contains_newline(key) {
                    self.err(token_pos(key.unwrap()), "MULTILINE_IMPLICIT_KEY");
                }
            }
            if i == 0 {
                if let Some(c) = &props.comma {
                    self.err(st_pos(c), "UNEXPECTED_TOKEN");
                }
            } else {
                if props.comma.is_none() {
                    self.at(props.start, "MISSING_CHAR");
                }
                if !props.comment.is_empty() {
                    let mut prev_item_comment: U16s = Vec::new();
                    for st in &item.start {
                        match st.ty {
                            Ty::Comma | Ty::Space => {}
                            Ty::Comment => {
                                prev_item_comment = st.source[1..].to_vec();
                                break;
                            }
                            _ => break,
                        }
                    }
                    if !prev_item_comment.is_empty() {
                        let cut = (prev_item_comment.len() + 1).min(props.comment.len());
                        props.comment = props.comment[cut..].to_vec();
                    }
                }
            }
            if !is_map && item.sep.is_none() && props.found.is_none() {
                let value_node = match value {
                    Some(v) => self.compose_node(v, &props),
                    None => self.compose_empty_node(props.end, item.sep.as_deref(), None, &props),
                };
                offset = value_node.range[2];
                if is_block(value) {
                    self.err((value_node.range[0], value_node.range[1]), "BLOCK_IN_FLOW");
                }
                seq.push(value_node);
            } else {
                self.at_key = true;
                let key_start = props.end;
                let key_node = match key {
                    Some(k) => self.compose_node(k, &props),
                    None => self.compose_empty_node(key_start, Some(&item.start), None, &props),
                };
                if is_block(key) {
                    self.err((key_node.range[0], key_node.range[1]), "BLOCK_IN_FLOW");
                }
                self.at_key = false;
                let sep: &[St] = item.sep.as_deref().unwrap_or(&[]);
                let value_props = self.resolve_props(
                    sep,
                    Some(name),
                    Ty::MapValueInd,
                    next_of_token(value),
                    key_node.range[2],
                    *fc_indent,
                    false,
                );
                if let Some(found) = &value_props.found {
                    if !is_map && props.found.is_none() {
                        for st in sep {
                            if st.offset == found.offset && st.ty == found.ty {
                                break;
                            }
                            if st.ty == Ty::Newline {
                                self.err(st_pos(st), "MULTILINE_IMPLICIT_KEY");
                                break;
                            }
                        }
                        if props.start + 1024 < found.offset {
                            self.err(st_pos(found), "KEY_OVER_1024_CHARS");
                        }
                    }
                } else if let Some(v) = value {
                    if v.source()
                        .is_some_and(|s| s.first() == Some(&(b':' as u16)))
                    {
                        self.err(token_pos(v), "MISSING_CHAR");
                    } else {
                        self.at(value_props.start, "MISSING_CHAR");
                    }
                }
                let value_node = match value {
                    Some(v) => Some(self.compose_node(v, &value_props)),
                    None if value_props.found.is_some() => Some(self.compose_empty_node(
                        value_props.end,
                        Some(sep),
                        None,
                        &value_props,
                    )),
                    None => None,
                };
                if let Some(vn) = &value_node
                    && is_block(value)
                {
                    self.err((vn.range[0], vn.range[1]), "BLOCK_IN_FLOW");
                }
                offset = match &value_node {
                    Some(vn) => vn.range[2],
                    None => value_props.end,
                };
                if is_map {
                    if map_includes(&pairs, &key_node) {
                        self.at(key_start, "DUPLICATE_KEY");
                    }
                    pairs.push(Pair {
                        key: key_node,
                        value: value_node,
                    });
                } else {
                    let end_range = value_node
                        .as_ref()
                        .map(|v| v.range)
                        .unwrap_or(key_node.range);
                    let range = [key_node.range[0], end_range[1], end_range[2]];
                    let mid = self.id();
                    seq.push(Node {
                        id: mid,
                        kind: Kind::Map(vec![Pair {
                            key: key_node,
                            value: value_node,
                        }]),
                        range,
                        anchor: None,
                        flow: true,
                        tag: None,
                        scalar: None,
                    });
                }
            }
        }
        let expected = if is_map { b'}' } else { b']' } as u16;
        let mut ee: Vec<St> = fc_end.iter().skip(1).cloned().collect();
        let ce = fc_end.first();
        let mut ce_pos = offset;
        if ce.is_some_and(|c| c.source == [expected]) {
            let c = ce.unwrap();
            ce_pos = c.offset + c.source.len();
        } else {
            self.at(
                offset,
                if at_root {
                    "MISSING_CHAR"
                } else {
                    "BAD_INDENT"
                },
            );
            if let Some(c) = ce
                && c.source.len() != 1
            {
                ee.insert(0, c.clone());
            }
        }
        let range = if !ee.is_empty() {
            let mut problems = Vec::new();
            let e = resolve_end(Some(&ee), ce_pos, true, &mut problems);
            self.problems(problems);
            [*fc_offset, ce_pos, e.offset]
        } else {
            [*fc_offset, ce_pos, ce_pos]
        };
        let kind = if is_map {
            Kind::Map(pairs)
        } else {
            Kind::Seq(seq)
        };
        Node {
            id,
            kind,
            range,
            anchor: None,
            flow: true,
            tag: None,
            scalar: None,
        }
    }
}

fn is_block(token: Option<&Token>) -> bool {
    matches!(token.map(Token::ty), Some(Ty::BlockMap | Ty::BlockSeq))
}

/// `mapIncludes` with `uniqueKeys: true`: a key equal (`===` on scalar values) to one already in the map.
fn map_includes(pairs: &[Pair], search: &Node) -> bool {
    pairs.iter().any(|p| match (&p.key.kind, &search.kind) {
        (Kind::Scalar(a), Kind::Scalar(b)) => a.strict_equals(b),
        _ => p.key.id == search.id,
    })
}

/// `containsNewline`.
fn contains_newline(key: Option<&Token>) -> bool {
    let Some(key) = key else { return false };
    match key {
        Token::FlowScalar { source, end, .. } => {
            source.contains(&(b'\n' as u16))
                || end
                    .as_ref()
                    .is_some_and(|e| e.iter().any(|st| st.ty == Ty::Newline))
        }
        Token::Flow { items, .. } => items.iter().any(|it| {
            it.start.iter().any(|st| st.ty == Ty::Newline)
                || it
                    .sep
                    .as_ref()
                    .is_some_and(|s| s.iter().any(|st| st.ty == Ty::Newline))
                || contains_newline(it.key.as_deref())
                || contains_newline(it.value.as_deref())
        }),
        _ => true,
    }
}

/// `emptyScalarPosition`.
fn empty_scalar_position(mut offset: usize, before: Option<&[St]>, pos: Option<usize>) -> usize {
    let Some(before) = before else { return offset };
    let pos = pos.unwrap_or(before.len());
    let mut i = pos as i64 - 1;
    while i >= 0 {
        let st = &before[i as usize];
        if matches!(st.ty, Ty::Space | Ty::Comment | Ty::Newline) {
            offset = offset.wrapping_sub(st.source.len());
            i -= 1;
            continue;
        }
        let mut k = (i + 1) as usize;
        while let Some(st) = before.get(k).filter(|st| st.ty == Ty::Space) {
            offset += st.source.len();
            k += 1;
        }
        break;
    }
    offset
}

/// `findScalarTagByName` for the core schema. A known tag of YAML 1.1 that the core schema resolves (`!!binary`,
/// `!!timestamp`, …) is read as a string here: a gap recorded in 0198.
fn find_scalar_tag_by_name(value: &str, tag_name: &str) -> CoreTag {
    if tag_name == "!" || tag_name == STR {
        return CoreTag::Str;
    }
    let candidates: Vec<CoreTag> = CoreTag::DEFAULTS
        .into_iter()
        .filter(|t| t.name() == tag_name)
        .collect();
    candidates
        .into_iter()
        .find(|t| t.test(value))
        .unwrap_or(CoreTag::Str)
}

/// The anchors of a document in the order `visit` meets them, for aliases (`Alias.resolve`).
pub fn anchors_in_order(node: &Node, out: &mut Vec<(usize, Option<U16s>, bool)>) {
    let is_alias = matches!(node.kind, Kind::Alias(_));
    if is_alias || node.anchor.is_some() {
        out.push((node.id, node.anchor.clone(), is_alias));
    }
    match &node.kind {
        Kind::Map(pairs) => {
            for p in pairs {
                anchors_in_order(&p.key, out);
                if let Some(v) = &p.value {
                    anchors_in_order(v, out);
                }
            }
        }
        Kind::Seq(items) => {
            for n in items {
                anchors_in_order(n, out);
            }
        }
        _ => {}
    }
}

pub type AnchorMap = BTreeMap<usize, usize>;
