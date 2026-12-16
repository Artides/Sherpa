//! JavaScript regular expressions on `fancy-regex`: what differs between the two syntaxes is translated (`\d`, `\w` and `\b`
//! are ASCII in JavaScript, `.` stops at four line terminators, `\s` is JavaScript's set). Patterns outside that subset may be
//! read differently; decision 0201 lists them.

const JS_SPACE: &str = r"\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}";

const WORD_BOUNDARY: &str =
    "(?:(?<=[0-9A-Za-z_])(?![0-9A-Za-z_])|(?<![0-9A-Za-z_])(?=[0-9A-Za-z_]))";
const NOT_WORD_BOUNDARY: &str =
    "(?:(?<=[0-9A-Za-z_])(?=[0-9A-Za-z_])|(?<![0-9A-Za-z_])(?![0-9A-Za-z_]))";

fn translate(p: &str) -> String {
    let chars: Vec<char> = p.chars().collect();
    let mut out = String::new();
    let mut class = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            let n = chars[i + 1];
            i += 2;
            let (outside, inside): (String, String) = match n {
                'd' => ("[0-9]".into(), "0-9".into()),
                'D' => ("[^0-9]".into(), "[^0-9]".into()),
                'w' => ("[0-9A-Za-z_]".into(), "0-9A-Za-z_".into()),
                'W' => ("[^0-9A-Za-z_]".into(), "[^0-9A-Za-z_]".into()),
                's' => (format!("[{JS_SPACE}]"), JS_SPACE.into()),
                'S' => (format!("[^{JS_SPACE}]"), format!("[^{JS_SPACE}]")),
                // JavaScript's word boundary is ASCII; fancy-regex refuses `(?-u:\\b)`, so it is written with lookarounds.
                'b' => (WORD_BOUNDARY.into(), "\\x08".into()),
                'B' => (NOT_WORD_BOUNDARY.into(), "B".into()),
                '/' => ("/".into(), "/".into()),
                '0' => ("\\x00".into(), "\\x00".into()),
                'c' if i < chars.len() && chars[i].is_ascii_alphabetic() => {
                    let v = (chars[i] as u32) % 32;
                    i += 1;
                    (format!("\\x{{{v:x}}}"), format!("\\x{{{v:x}}}"))
                }
                'u' if i + 4 <= chars.len()
                    && chars[i..i + 4].iter().all(char::is_ascii_hexdigit) =>
                {
                    let hex: String = chars[i..i + 4].iter().collect();
                    i += 4;
                    (format!("\\x{{{hex}}}"), format!("\\x{{{hex}}}"))
                }
                other => (format!("\\{other}"), format!("\\{other}")),
            };
            out.push_str(if class { &inside } else { &outside });
            continue;
        }
        if class {
            if c == ']' {
                class = false;
            } else if c == '[' {
                out.push('\\');
            }
            out.push(c);
        } else if c == '[' {
            class = true;
            out.push(c);
            if chars.get(i + 1) == Some(&'^') {
                out.push('^');
                i += 1;
            }
            if chars.get(i + 1) == Some(&']') {
                return "[".into();
            }
        } else if c == '.' {
            out.push_str("[^\\n\\r\\x{2028}\\x{2029}]");
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// `unicodeRegExp` (cel.ts, 0059): `\s` is the White_Space property, read in Unicode mode.
fn unicode_pattern(p: &str) -> String {
    let chars: Vec<char> = p.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            let n = chars[i + 1];
            match n {
                's' => out.push_str("\\p{White_Space}"),
                'S' => out.push_str("\\P{White_Space}"),
                _ => {
                    out.push(c);
                    out.push(n);
                }
            }
            i += 2;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

pub fn compile(pattern: &str, unicode: bool) -> Option<fancy_regex::Regex> {
    if !js_unicode_syntax(pattern) {
        return None;
    }
    let p = if unicode {
        unicode_pattern(pattern)
    } else {
        pattern.to_string()
    };
    // JavaScript sets no limit on backtracking; `\b` written as lookarounds backtracks at every position of a long text.
    fancy_regex::RegexBuilder::new(&translate(&p))
        .backtrack_limit(BACKTRACK_LIMIT)
        .build()
        .ok()
}

/// High enough that a text of a few megabytes is read whole, as JavaScript reads it.
const BACKTRACK_LIMIT: usize = 1 << 32;

/// What JavaScript refuses in a pattern read with the `u` flag, and `fancy-regex` would accept: inline flags and other
/// groups that are not JavaScript's, escapes of letters JavaScript gives no meaning, lone braces and brackets.
fn js_unicode_syntax(p: &str) -> bool {
    let c: Vec<char> = p.chars().collect();
    let mut i = 0;
    let mut class = false;
    while i < c.len() {
        match c[i] {
            '\\' => {
                let Some(&n) = c.get(i + 1) else { return false };
                let ok = match n {
                    'd' | 'D' | 'w' | 'W' | 's' | 'S' | 'f' | 'n' | 'r' | 't' | 'v' => true,
                    'b' => true,
                    'B' => !class,
                    '-' => class,
                    '0' => !c.get(i + 2).is_some_and(char::is_ascii_digit),
                    '1'..='9' => !class,
                    'c' => c.get(i + 2).is_some_and(char::is_ascii_alphabetic),
                    'x' => c
                        .get(i + 2..i + 4)
                        .is_some_and(|h| h.iter().all(char::is_ascii_hexdigit)),
                    'u' => {
                        c.get(i + 2..i + 6)
                            .is_some_and(|h| h.iter().all(char::is_ascii_hexdigit))
                            || c.get(i + 2) == Some(&'{')
                    }
                    'p' | 'P' => c.get(i + 2) == Some(&'{'),
                    'k' => !class && c.get(i + 2) == Some(&'<'),
                    '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{'
                    | '}' | '|' | '/' => true,
                    _ => false,
                };
                if !ok {
                    return false;
                }
                i += 2;
                continue;
            }
            '[' if !class => class = true,
            ']' if class => class = false,
            ']' | '}' if !class => return false,
            '{' if !class => {
                // A quantifier `{n}`, `{n,}` or `{n,m}`; anything else is a lone brace.
                let Some(end) = c[i + 1..].iter().position(|x| *x == '}') else {
                    return false;
                };
                let body: String = c[i + 1..i + 1 + end].iter().collect();
                let (a, b) = body.split_once(',').unwrap_or((&body, "0"));
                if a.is_empty()
                    || !a.bytes().all(|x| x.is_ascii_digit())
                    || !b.bytes().all(|x| x.is_ascii_digit())
                {
                    return false;
                }
                i += end + 2;
                continue;
            }
            '(' if !class && c.get(i + 1) == Some(&'?') => {
                let next: String = c[i + 2..c.len().min(i + 4)].iter().collect();
                let ok = next.starts_with(':')
                    || next.starts_with('=')
                    || next.starts_with('!')
                    || next.starts_with("<=")
                    || next.starts_with("<!")
                    || (next.starts_with('<')
                        && c[i + 3..]
                            .iter()
                            .take_while(|x| **x != '>')
                            .all(|x| x.is_alphanumeric() || *x == '_' || *x == '$'));
                if !ok {
                    return false;
                }
            }
            _ => {}
        }
        i += 1;
    }
    true
}
