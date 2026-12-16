//! A collection used as a map key, written as eemeli/yaml 2.9.1 writes it in `toJS` (`stringifyKey`: a flow collection with
//! the default options). What this port does not cover is refused as a gap of 0198, never written differently.

use crate::compose::{Kind, Node};
use crate::cst::Ty;
use crate::scalars::{CoreTag, Value};

pub const GAP: &str = "gap(0198)";

fn gap(what: &str) -> String {
    format!("{GAP}: a collection key {what}")
}

#[derive(Clone)]
struct Ctx {
    indent: String,
    implicit_key: bool,
    all_null_values: bool,
}

const INDENT_STEP: &str = "  ";
const LINE_WIDTH: usize = 80;
const MIN_CONTENT_WIDTH: usize = 20;

fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The key, or a gap. `text` is the document, to refuse keys with comments or blank lines (which the composer here does not
/// keep, and which change the written key).
pub fn stringify_key(key: &Node, text: &[u16]) -> Result<String, String> {
    let inside = text
        .get(key.range[0]..key.range[1].min(text.len()))
        .unwrap_or(&[]);
    if inside.contains(&(b'#' as u16)) {
        return Err(gap("holds a comment or a '#'"));
    }
    let lines: Vec<&[u16]> = inside.split(|&c| c == b'\n' as u16).collect();
    if lines.len() > 2
        && lines[1..lines.len() - 1].iter().any(|l| {
            l.iter()
                .all(|&c| c == b' ' as u16 || c == b'\t' as u16 || c == b'\r' as u16)
        })
    {
        return Err(gap("holds a blank line"));
    }
    stringify(
        key,
        &Ctx {
            indent: String::new(),
            implicit_key: false,
            all_null_values: false,
        },
    )
}

fn stringify(node: &Node, ctx: &Ctx) -> Result<String, String> {
    if node.tag.is_some() {
        return Err(gap("holds a tag"));
    }
    let str = match &node.kind {
        Kind::Alias(_) => return Err(gap("holds an alias")),
        Kind::Scalar(value) => scalar(node, value, ctx)?,
        Kind::Map(pairs) => {
            let mut ctx = ctx.clone();
            if !ctx.all_null_values && pairs.iter().all(|p| p.value.is_none()) {
                ctx.all_null_values = true;
            }
            let mut items = Vec::new();
            let item_indent = format!("{}{INDENT_STEP}", ctx.indent);
            let item_ctx = Ctx {
                indent: item_indent,
                ..ctx.clone()
            };
            for p in pairs {
                items.push(pair(&p.key, p.value.as_ref(), &item_ctx)?);
            }
            flow(items, &ctx, '{', '}')
        }
        Kind::Seq(nodes) => {
            let item_ctx = Ctx {
                indent: format!("{}{INDENT_STEP}{INDENT_STEP}", ctx.indent),
                ..ctx.clone()
            };
            let mut items = Vec::new();
            for n in nodes {
                items.push(stringify(n, &item_ctx)?);
            }
            flow(items, ctx, '[', ']')
        }
    };
    Ok(match &node.anchor {
        Some(a) if !a.is_empty() => {
            let a = String::from_utf16_lossy(a);
            if a.chars()
                .any(|c| (c as u32) <= 0x19 || c.is_whitespace() || ",[]{}".contains(c))
            {
                return Err(gap("holds an anchor the library refuses"));
            }
            format!("&{a} {str}")
        }
        _ => str,
    })
}

/// `stringifyFlowCollection` without comments.
fn flow(items: Vec<String>, ctx: &Ctx, start: char, end: char) -> String {
    let count = items.len();
    let mut req_newline = false;
    let mut lines = Vec::with_capacity(count);
    for (i, mut s) in items.into_iter().enumerate() {
        req_newline |= s.contains('\n');
        if i + 1 < count {
            s.push(',');
        }
        lines.push(s);
    }
    if lines.is_empty() {
        return format!("{start}{end}");
    }
    if !req_newline {
        let len: usize = lines.iter().map(|l| units(l) + 2).sum::<usize>() + 2;
        req_newline = len > LINE_WIDTH;
    }
    if req_newline {
        let mut s = start.to_string();
        for line in &lines {
            if line.is_empty() {
                s.push('\n');
            } else {
                s.push_str(&format!("\n{INDENT_STEP}{}{line}", ctx.indent));
            }
        }
        format!("{s}\n{}{end}", ctx.indent)
    } else {
        format!("{start} {} {end}", lines.join(" "))
    }
}

fn is_collection(node: &Node) -> bool {
    matches!(node.kind, Kind::Map(_) | Kind::Seq(_))
}

/// `stringifyPair` in a flow collection, without comments.
fn pair(key: &Node, value: Option<&Node>, ctx: &Ctx) -> Result<String, String> {
    let explicit_key = is_collection(key)
        || key
            .scalar
            .as_ref()
            .is_some_and(|s| s.style == Ty::BlockScalar);
    let mut kctx = Ctx {
        indent: format!("{}{INDENT_STEP}", ctx.indent),
        implicit_key: !explicit_key && !ctx.all_null_values,
        all_null_values: false,
    };
    let mut str = stringify(key, &kctx)?;
    let Some(value) = value.filter(|_| !ctx.all_null_values) else {
        return Ok(if str.is_empty() {
            "?".into()
        } else if explicit_key {
            format!("? {str}")
        } else {
            str
        });
    };
    str = if explicit_key {
        format!("? {str}\n{}:", ctx.indent)
    } else {
        format!("{str}:")
    };
    kctx.implicit_key = false;
    let value_str = stringify(value, &kctx)?;
    let mut ws = " ".to_string();
    if !explicit_key && is_collection(value) {
        if let Some(nl0) = value_str.find('\n') {
            let mut has_props_line = false;
            let vs0 = value_str.chars().next();
            if vs0 == Some('&') || vs0 == Some('!') {
                let mut sp0 = value_str.find(' ');
                if vs0 == Some('&')
                    && let Some(sp) = sp0
                    && sp < nl0
                    && value_str[sp + 1..].starts_with('!')
                {
                    sp0 = value_str[sp + 1..].find(' ').map(|x| x + sp + 1);
                }
                if sp0.is_none_or(|sp| nl0 < sp) {
                    has_props_line = true;
                }
            }
            if !has_props_line {
                ws = format!("\n{}", kctx.indent);
            }
        }
    } else if value_str.is_empty() || value_str.starts_with('\n') {
        ws = String::new();
    }
    Ok(format!("{str}{ws}{value_str}"))
}

fn scalar(node: &Node, value: &Value, ctx: &Ctx) -> Result<String, String> {
    let info = node
        .scalar
        .as_ref()
        .ok_or_else(|| gap("holds a scalar with no source"))?;
    let source = String::from_utf16_lossy(&info.source);
    Ok(match value {
        Value::Null => {
            if CoreTag::Null.test(&source) {
                source
            } else {
                "null".into()
            }
        }
        Value::Bool(b) => {
            if CoreTag::Bool.test(&source) && *b == source.starts_with(['t', 'T']) {
                source
            } else {
                b.to_string()
            }
        }
        Value::Num(n) => number(*n, info.format, info.min_fraction_digits)?,
        Value::Str(s) => string(s, info.style, ctx)?,
    })
}

fn number(value: f64, format: Option<&str>, min_fraction_digits: usize) -> Result<String, String> {
    let integer = value.is_finite() && value == value.trunc();
    match format {
        Some("OCT") | Some("HEX") if integer && value >= 0.0 => {
            if value >= 2f64.powi(127) {
                return Err(gap("holds a very large octal or hexadecimal number"));
            }
            let v = value as u128;
            return Ok(if format == Some("OCT") {
                format!("0o{v:o}")
            } else {
                format!("0x{v:x}")
            });
        }
        Some("EXP") if value.is_finite() => {
            let e = format!("{value:e}");
            let (m, x) = e.split_once('e').unwrap();
            return Ok(if x.starts_with('-') {
                format!("{m}e{x}")
            } else {
                format!("{m}e+{x}")
            });
        }
        _ => {}
    }
    if !value.is_finite() {
        return Ok(if value.is_nan() {
            ".nan"
        } else if value < 0.0 {
            "-.inf"
        } else {
            ".inf"
        }
        .into());
    }
    let mut n = if value == 0.0 && value.is_sign_negative() {
        "-0".to_string()
    } else {
        sherpa_js::js_number(value)
    };
    if format.is_none()
        && min_fraction_digits > 0
        && n.starts_with(|c: char| c == '-' || c.is_ascii_digit())
        && !n.contains('e')
    {
        let starts_digit = n
            .trim_start_matches('-')
            .starts_with(|c: char| c.is_ascii_digit());
        if starts_digit {
            let i = match n.find('.') {
                Some(i) => i,
                None => {
                    n.push('.');
                    n.len() - 1
                }
            };
            let have = n.len() - i - 1;
            for _ in have..min_fraction_digits {
                n.push('0');
            }
        }
    }
    Ok(n)
}

fn contains_document_marker(s: &str) -> bool {
    s.split('\n')
        .any(|l| l.starts_with('%') || l.starts_with("---") || l.starts_with("..."))
}

/// `stringifyString` for a string in a flow collection.
fn string(value: &[u16], style: Ty, ctx: &Ctx) -> Result<String, String> {
    let lone_surrogate = {
        let mut lone = false;
        let mut i = 0;
        while i < value.len() {
            let c = value[i];
            if (0xD800..0xDC00).contains(&c)
                && value
                    .get(i + 1)
                    .is_some_and(|d| (0xDC00..0xE000).contains(d))
            {
                i += 2;
                continue;
            }
            if (0xD800..0xE000).contains(&c) {
                lone = true;
            }
            i += 1;
        }
        lone
    };
    if lone_surrogate {
        return Err(gap("holds a lone surrogate"));
    }
    let text = String::from_utf16_lossy(value);
    let control = text
        .chars()
        .any(|c| matches!(c as u32, 0x00..=0x08 | 0x0b..=0x1f | 0x7f..=0x9f));
    let style = if control {
        Ty::DoubleQuotedScalar
    } else {
        style
    };
    match style {
        Ty::DoubleQuotedScalar => double_quoted(&text, ctx),
        Ty::SingleQuotedScalar => single_quoted(&text, ctx),
        Ty::Scalar => plain(&text, ctx),
        _ => quoted(&text, ctx),
    }
}

fn fold(text: String, indent: &str) -> Result<String, String> {
    let end_step = (1 + MIN_CONTENT_WIDTH).max((1 + LINE_WIDTH).saturating_sub(indent.len()));
    if units(&text) <= end_step {
        Ok(text)
    } else {
        Err(gap("holds a string long enough to be folded"))
    }
}

fn quoted(value: &str, ctx: &Ctx) -> Result<String, String> {
    let (d, s) = (value.contains('"'), value.contains('\''));
    if d && !s {
        single_quoted(value, ctx)
    } else {
        double_quoted(value, ctx)
    }
}

fn replace_newlines(value: &str, indent: &str) -> String {
    // `value.replace(/\n+/g, `$&\n${indent}`)`
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '\n' && chars.peek() != Some(&'\n') {
            out.push('\n');
            out.push_str(indent);
        }
    }
    out
}

fn single_quoted(value: &str, ctx: &Ctx) -> Result<String, String> {
    let ws_nl = value.contains(" \n")
        || value.contains("\t\n")
        || value.contains("\n ")
        || value.contains("\n\t");
    if (ctx.implicit_key && value.contains('\n')) || ws_nl {
        return double_quoted(value, ctx);
    }
    let indent = if !ctx.indent.is_empty() {
        ctx.indent.clone()
    } else if contains_document_marker(value) {
        "  ".into()
    } else {
        String::new()
    };
    let res = format!(
        "'{}'",
        replace_newlines(&value.replace('\'', "''"), &indent)
    );
    if ctx.implicit_key {
        Ok(res)
    } else {
        fold(res, &indent)
    }
}

/// `JSON.stringify` of a string with no lone surrogate.
fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn double_quoted(value: &str, ctx: &Ctx) -> Result<String, String> {
    let json: Vec<char> = json_string(value).chars().collect();
    let indent = if !ctx.indent.is_empty() {
        ctx.indent.clone()
    } else if contains_document_marker(value) {
        "  ".into()
    } else {
        String::new()
    };
    let slice = |a: usize, b: usize| -> String {
        json[a.min(json.len())..b.min(json.len())].iter().collect()
    };
    let at = |k: usize| -> Option<char> { json.get(k).copied() };
    let mut str = String::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while let Some(mut ch) = at(i) {
        if ch == ' ' && at(i + 1) == Some('\\') && at(i + 2) == Some('n') {
            str.push_str(&slice(start, i));
            str.push_str("\\ ");
            i += 1;
            start = i;
            ch = '\\';
        }
        if ch == '\\' {
            match at(i + 1) {
                Some('u') => {
                    str.push_str(&slice(start, i));
                    let code = slice(i + 2, i + 6);
                    match code.as_str() {
                        "0000" => str.push_str("\\0"),
                        "0007" => str.push_str("\\a"),
                        "000b" => str.push_str("\\v"),
                        "001b" => str.push_str("\\e"),
                        "0085" => str.push_str("\\N"),
                        "00a0" => str.push_str("\\_"),
                        "2028" => str.push_str("\\L"),
                        "2029" => str.push_str("\\P"),
                        _ if code.starts_with("00") => str.push_str(&format!("\\x{}", &code[2..])),
                        _ => str.push_str(&slice(i, i + 6)),
                    }
                    i += 5;
                    start = i + 1;
                }
                Some('n') => {
                    if ctx.implicit_key || at(i + 2) == Some('"') || json.len() < 40 {
                        i += 1;
                    } else {
                        str.push_str(&slice(start, i));
                        str.push_str("\n\n");
                        while at(i + 2) == Some('\\')
                            && at(i + 3) == Some('n')
                            && at(i + 4) != Some('"')
                        {
                            str.push('\n');
                            i += 2;
                        }
                        str.push_str(&indent);
                        if at(i + 2) == Some(' ') {
                            str.push('\\');
                        }
                        i += 1;
                        start = i + 1;
                    }
                }
                _ => i += 1,
            }
        }
        i += 1;
    }
    let str = if start > 0 {
        str + &slice(start, json.len())
    } else {
        json.iter().collect()
    };
    if ctx.implicit_key {
        Ok(str)
    } else {
        fold(str, &indent)
    }
}

fn plain(value: &str, ctx: &Ctx) -> Result<String, String> {
    if (ctx.implicit_key && value.contains('\n')) || value.contains(['[', ']', '{', '}', ',']) {
        return quoted(value, ctx);
    }
    if needs_quotes(value) {
        return quoted(value, ctx);
    }
    if contains_document_marker(value) {
        if ctx.indent.is_empty() {
            return Err(gap("holds a document marker"));
        } else if ctx.implicit_key && ctx.indent == INDENT_STEP {
            return quoted(value, ctx);
        }
    }
    let str = replace_newlines(value, &ctx.indent);
    if CoreTag::DEFAULTS
        .into_iter()
        .any(|t| t != CoreTag::Str && t.test(&str))
    {
        return quoted(value, ctx);
    }
    if ctx.implicit_key {
        Ok(str)
    } else {
        fold(str, &ctx.indent)
    }
}

/// `/^[\n\t ,[\]{}#&*!|>'"%@`]|^[?-]$|^[?-][ \t]|[\n:][ \t]|[ \t]\n|[\n\t ]#|[\n\t :]$/`
fn needs_quotes(v: &str) -> bool {
    let c: Vec<char> = v.chars().collect();
    if let Some(&f) = c.first()
        && "\n\t ,[]{}#&*!|>'\"%@`".contains(f)
    {
        return true;
    }
    if c.len() == 1 && (c[0] == '?' || c[0] == '-') {
        return true;
    }
    if c.len() >= 2 && (c[0] == '?' || c[0] == '-') && (c[1] == ' ' || c[1] == '\t') {
        return true;
    }
    for w in c.windows(2) {
        if (w[0] == '\n' || w[0] == ':') && (w[1] == ' ' || w[1] == '\t') {
            return true;
        }
        if (w[0] == ' ' || w[0] == '\t') && w[1] == '\n' {
            return true;
        }
        if (w[0] == '\n' || w[0] == '\t' || w[0] == ' ') && w[1] == '#' {
            return true;
        }
    }
    matches!(c.last(), Some('\n' | '\t' | ' ' | ':'))
}
