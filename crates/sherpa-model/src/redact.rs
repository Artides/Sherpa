//! Redaction: a prompt with a secret or personal data is never sent, and the refusal says where
//! without saying what (FS-MODEL-34, 35).

use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::prompt::{Block, Prompt};

/// The kinds of leak.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LeakKind {
    /// A secret resolved in this process.
    Secret,
    /// A well-known vendor key shape.
    ApiKey,
    /// A PEM private-key header.
    PrivateKey,
    /// A JSON Web Token.
    Token,
    /// A password-like keyword and value.
    Password,
    /// An e-mail address not allowed.
    Email,
    /// An IBAN with valid check digits.
    Iban,
    /// A number that passes the Luhn check.
    CardNumber,
}

/// Where a leak is.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Location {
    /// `system`, `message <n>` or `tool <name>`.
    pub part: String,
    /// The quoting data element's source, or `engine`.
    pub source: String,
    /// 1-based line in the quoted text or the part.
    pub line: usize,
    /// 1-based column, in Unicode scalar values.
    pub column: usize,
}

/// One leak: its kind and where it is; never its value.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Leak {
    /// The kind.
    pub kind: LeakKind,
    /// The location.
    pub location: Location,
}

struct Patterns {
    api_keys: Vec<Regex>,
    private_key: Regex,
    token: Regex,
    password: Regex,
    email: Regex,
    iban: Regex,
    card: Regex,
}

fn patterns() -> Option<&'static Patterns> {
    static P: OnceLock<Option<Patterns>> = OnceLock::new();
    P.get_or_init(|| {
        Some(Patterns {
            api_keys: [
                r"sk-ant-[A-Za-z0-9_\-]{20,}",
                r"\bsk-[A-Za-z0-9]{20,}",
                r"\bAKIA[0-9A-Z]{16}\b",
                r"\bgh[pousr]_[A-Za-z0-9]{36,}",
                r"\bgithub_pat_[A-Za-z0-9_]{22,}",
                r"\bxox[abprs]-[A-Za-z0-9\-]{10,}",
                r"\bAIza[0-9A-Za-z_\-]{35}",
            ]
            .iter()
            .map(|p| Regex::new(p).ok())
            .collect::<Option<Vec<_>>>()?,
            private_key: Regex::new(r"-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----").ok()?,
            token: Regex::new(r"\beyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+").ok()?,
            password: Regex::new(
                r#"(?i)\b(?:password|passwd|pwd|secret|api[_\-]?key|token)\s*[:=]\s*["']?([^\s"']{8,})"#,
            )
            .ok()?,
            email: Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9\-]+(?:\.[A-Za-z0-9\-]+)*\.[A-Za-z]{2,}").ok()?,
            iban: Regex::new(r"\b[A-Z]{2}[0-9]{2}(?: ?[A-Z0-9]){11,30}\b").ok()?,
            card: Regex::new(r"\b(?:\d[ \-]?){12,18}\d\b").ok()?,
        })
    })
    .as_ref()
}

/// Whether `s` is a whole e-mail address.
#[must_use]
pub fn is_email(s: &str) -> bool {
    patterns()
        .and_then(|p| p.email.find(s))
        .is_some_and(|m| m.start() == 0 && m.end() == s.len())
}

fn luhn(digits: &[u32]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            if i % 2 == 1 {
                let x = d * 2;
                if x > 9 { x - 9 } else { x }
            } else {
                *d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn iban_valid(text: &str) -> bool {
    let s: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() < 15 || s.len() > 34 {
        return false;
    }
    let rotated = format!("{}{}", &s[4..], &s[..4]);
    let mut rem: u64 = 0;
    for c in rotated.chars() {
        let v = match c.to_digit(36) {
            Some(v) => u64::from(v),
            None => return false,
        };
        rem = if v >= 10 {
            (rem * 100 + v) % 97
        } else {
            (rem * 10 + v) % 97
        };
    }
    rem == 1
}

fn mixes_letters_and_digits(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphabetic()) && s.chars().any(|c| c.is_ascii_digit())
}

/// The leaks of one text, as (byte offset, kind), in text order.
fn scan(text: &str, secrets: &[String], allow: &[String]) -> Vec<(usize, LeakKind)> {
    let mut found = Vec::new();
    for s in secrets.iter().filter(|s| s.chars().count() >= 4) {
        found.extend(
            text.match_indices(s.as_str())
                .map(|(i, _)| (i, LeakKind::Secret)),
        );
    }
    let Some(p) = patterns() else { return found };
    for re in &p.api_keys {
        found.extend(re.find_iter(text).map(|m| (m.start(), LeakKind::ApiKey)));
    }
    found.extend(
        p.private_key
            .find_iter(text)
            .map(|m| (m.start(), LeakKind::PrivateKey)),
    );
    found.extend(
        p.token
            .find_iter(text)
            .map(|m| (m.start(), LeakKind::Token)),
    );
    for c in p.password.captures_iter(text) {
        if let (Some(all), Some(v)) = (c.get(0), c.get(1))
            && mixes_letters_and_digits(v.as_str())
        {
            found.push((all.start(), LeakKind::Password));
        }
    }
    for m in p.email.find_iter(text) {
        if !allow.iter().any(|a| a.eq_ignore_ascii_case(m.as_str())) {
            found.push((m.start(), LeakKind::Email));
        }
    }
    found.extend(
        p.iban
            .find_iter(text)
            .filter(|m| iban_valid(m.as_str()))
            .map(|m| (m.start(), LeakKind::Iban)),
    );
    for m in p.card.find_iter(text) {
        let digits: Vec<u32> = m.as_str().chars().filter_map(|c| c.to_digit(10)).collect();
        if (13..=19).contains(&digits.len()) && luhn(&digits) {
            found.push((m.start(), LeakKind::CardNumber));
        }
    }
    found.sort_by_key(|(i, k)| (*i, *k as u8));
    found.dedup();
    found
}

fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, column)
}

fn push(
    out: &mut Vec<Leak>,
    part: &str,
    source: &str,
    text: &str,
    secrets: &[String],
    allow: &[String],
) {
    for (offset, kind) in scan(text, secrets, allow) {
        let (line, column) = line_column(text, offset);
        out.push(Leak {
            kind,
            location: Location {
                part: part.to_string(),
                source: source.to_string(),
                line,
                column,
            },
        });
    }
}

/// Every leak of `prompt`, in prompt order. `secrets` are the values resolved in this process;
/// `allow` the project's public e-mail addresses.
// spec: FS-MODEL-34
#[must_use]
pub fn leaks(prompt: &Prompt, secrets: &[String], allow: &[String]) -> Vec<Leak> {
    let mut out = Vec::new();
    for s in &prompt.system {
        push(&mut out, "system", "engine", &s.text, secrets, allow);
    }
    for (n, m) in prompt.messages.iter().enumerate() {
        let part = format!("message {}", n + 1);
        for b in &m.blocks {
            match b {
                Block::Data { source, text, .. } => {
                    push(&mut out, &part, source, text, secrets, allow);
                }
                Block::Text { text } | Block::ToolResult { content: text, .. } => {
                    push(&mut out, &part, "engine", text, secrets, allow);
                }
                Block::ToolCall { input, .. } => {
                    push(
                        &mut out,
                        &part,
                        "engine",
                        &input.to_string(),
                        secrets,
                        allow,
                    );
                }
            }
        }
    }
    for t in &prompt.tools {
        push(
            &mut out,
            &format!("tool {}", t.name),
            "engine",
            &t.description,
            secrets,
            allow,
        );
    }
    out
}

/// `text` with every known secret replaced (FS-MODEL-37).
#[must_use]
pub fn scrub(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for s in secrets.iter().filter(|s| s.chars().count() >= 4) {
        out = out.replace(s.as_str(), "[secret]");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luhn_and_iban() {
        let d = |s: &str| s.chars().filter_map(|c| c.to_digit(10)).collect::<Vec<_>>();
        assert!(luhn(&d("4111111111111111")));
        assert!(!luhn(&d("4111111111111112")));
        assert!(iban_valid("GB82 WEST 1234 5698 7654 32"));
        assert!(!iban_valid("GB83 WEST 1234 5698 7654 32"));
    }
}
