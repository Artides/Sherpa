//! The secrets this process has resolved (13 FS-REL-13, FS-REL-14): once a secret's value is
//! resolved it is known for the rest of the process, every text the engine keeps has it replaced,
//! and a write that would hold it is refused.

use std::sync::{Mutex, PoisonError};

/// What a known secret's value is replaced with.
pub const MASK: &str = "****";

static KNOWN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Registers `value` as a known secret for the rest of the process. An empty value is ignored.
pub fn register(value: &str) {
    if value.is_empty() {
        return;
    }
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if !known.iter().any(|k| k == value) {
        known.push(value.to_owned());
        // Longer values first, so a secret that contains another is masked whole.
        known.sort_by_key(|k| std::cmp::Reverse(k.len()));
    }
}

/// The known secrets' values.
#[must_use]
pub fn known() -> Vec<String> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// `text` with every known secret replaced by [`MASK`].
#[must_use]
pub fn scrub(text: &str) -> String {
    let mut out = text.to_owned();
    for k in known() {
        if out.contains(&k) {
            out = out.replace(&k, MASK);
        }
    }
    out
}

/// Whether `bytes` hold a known secret's value, or the armour of a private key.
#[must_use]
pub fn holds_secret(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    text.contains("PRIVATE KEY-----") || known().iter().any(|k| text.contains(k.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: FS-REL-13
    #[test]
    fn a_registered_value_is_masked() {
        register("s3cr3t-value-for-scrub-test");
        assert_eq!(scrub("token=s3cr3t-value-for-scrub-test;"), "token=****;");
        assert!(holds_secret(b"x s3cr3t-value-for-scrub-test y"));
        assert!(!holds_secret(b"nothing here"));
    }
}
