//! A token estimate, for limits checked before any model call. It is an estimate: real counts come
//! from a provider's usage (plan §3.6).

/// `ceil(scalars / 4)`: the number of Unicode scalar values in `text`, divided by four, rounded up.
#[must_use]
pub fn estimate_tokens(text: &str) -> u64 {
    let scalars = u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
    scalars.div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::estimate_tokens;

    #[test]
    fn counts_scalars_not_bytes() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
        // Four scalars, sixteen bytes.
        assert_eq!(estimate_tokens("😀😀😀😀"), 1);
    }
}
