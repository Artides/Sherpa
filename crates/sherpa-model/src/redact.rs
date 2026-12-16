//! Secrets and personal data that must never leave in a prompt (`model/redact.ts`). The patterns are JavaScript's: `\b` and
//! the case-insensitive words are ASCII, `\s` is ECMAScript's white space, and offsets count UTF-16 code units.

use regex::Regex;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leak {
    /// What kind of secret or personal data. The value itself is never reported.
    pub kind: &'static str,
    /// Where: the index of the text and the offset in it (UTF-16 code units).
    pub text: usize,
    pub offset: usize,
}

fn luhn(digits: &str) -> bool {
    let mut sum = 0u32;
    let mut double = false;
    for c in digits.chars().rev() {
        let mut n = c as u32 as i64 - 48;
        if double {
            n *= 2;
            if n > 9 {
                n -= 9;
            }
        }
        sum = (sum as i64 + n) as u32;
        double = !double;
    }
    sum.is_multiple_of(10)
}

fn iban(text: &str) -> bool {
    let moved = format!("{}{}", &text[4..], &text[..4]);
    let mut rest: u64 = 0;
    for ch in moved.chars() {
        let value = if ch >= 'A' {
            (ch as u32 - 55).to_string()
        } else {
            ch.to_string()
        };
        for digit in value.chars() {
            rest = (rest * 10 + (digit as u64).wrapping_sub(48)) % 97;
        }
    }
    rest == 1
}

/// ECMAScript's `\s`, as a class body.
const S: &str = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

struct Pattern {
    kind: &'static str,
    re: Regex,
    confirm: Option<fn(&str) -> bool>,
}

fn password_confirm(m: &str) -> bool {
    let rest: String = m.split([':', '=']).skip(1).collect();
    rest.bytes().any(|b| b.is_ascii_digit()) && rest.bytes().any(|b| b.is_ascii_alphabetic())
}

fn patterns() -> &'static [Pattern] {
    static P: OnceLock<Vec<Pattern>> = OnceLock::new();
    P.get_or_init(|| {
        let b = r"(?-u:\b)";
        let p = |kind, re: String, confirm| Pattern { kind, re: Regex::new(&re).unwrap(), confirm };
        vec![
            p("api-key", format!(r"{b}sk-ant-[A-Za-z0-9_-]{{16,}}"), None),
            p("api-key", format!(r"{b}(?:sk|pk|rk)[-_](?:live|test|proj)[-_][A-Za-z0-9_-]{{16,}}"), None),
            p("api-key", format!(r"{b}AKIA[0-9A-Z]{{16}}{b}"), None),
            p("api-key", format!(r"{b}gh[pousr]_[A-Za-z0-9]{{30,}}{b}"), None),
            p("api-key", format!(r"{b}xox[abprs]-[A-Za-z0-9-]{{10,}}"), None),
            p("private-key", r"-----BEGIN [A-Z ]*PRIVATE KEY-----".to_string(), None),
            p("token", format!(r"{b}eyJ[A-Za-z0-9_-]{{8,}}\.eyJ[A-Za-z0-9_-]{{8,}}\.[A-Za-z0-9_-]{{8,}}"), None),
            p(
                "password",
                format!(r#"{b}(?i-u:password|passwd|pwd|secret|api[_-]?key|access[_-]?token|auth[_-]?token){b}[{S}]*[:=][{S}]*["']?([^{S}"']{{8,}})"#),
                Some(password_confirm as fn(&str) -> bool),
            ),
            p("email", format!(r"{b}[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{{2,}}{b}"), None),
            p("iban", format!(r"{b}[A-Z]{{2}}[0-9]{{2}}[A-Z0-9]{{11,30}}{b}"), Some(iban as fn(&str) -> bool)),
            p("card-number", format!(r"{b}(?:[0-9][ -]?){{12,18}}[0-9]{b}"), Some((|m: &str| luhn(&m.replace([' ', '-'], ""))) as fn(&str) -> bool)),
        ]
    })
}

/// The values of the secrets this process resolved (M16), in the order they were added.
static KNOWN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Adds a resolved secret to the list every prompt and every tool output is checked against. Short values are not secrets.
pub fn register_secret(value: &str) {
    if value.encode_utf16().count() >= 4 {
        let mut known = KNOWN.lock().unwrap();
        if !known.iter().any(|k| k == value) {
            known.push(value.to_string());
        }
    }
}

/// The text with every known secret replaced.
pub fn redact_known(text: &str) -> String {
    let mut out = text.to_string();
    for secret in KNOWN.lock().unwrap().iter() {
        out = out.replace(secret.as_str(), "[secret]");
    }
    out
}

fn utf16_offset(text: &str, byte: usize) -> usize {
    text[..byte].encode_utf16().count()
}

/// The secrets and personal data in the texts of a prompt. A prompt with one is never sent.
pub fn find_leaks(texts: &[&str]) -> Vec<Leak> {
    let mut leaks = Vec::new();
    let known = KNOWN.lock().unwrap().clone();
    for (index, text) in texts.iter().enumerate() {
        for secret in &known {
            if let Some(at) = text.find(secret.as_str()) {
                leaks.push(Leak {
                    kind: "secret",
                    text: index,
                    offset: utf16_offset(text, at),
                });
            }
        }
        for pattern in patterns() {
            for m in pattern.re.find_iter(text) {
                if pattern.confirm.is_some_and(|c| !c(m.as_str())) {
                    continue;
                }
                leaks.push(Leak {
                    kind: pattern.kind,
                    text: index,
                    offset: utf16_offset(text, m.start()),
                });
            }
        }
    }
    leaks
}
