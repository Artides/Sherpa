//! Content hashes: SHA-256 over the canonical JSON of a typed value and its purpose.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::canonical::{CanonicalError, to_canonical_bytes};

/// A SHA-256 hash, written `sha256:<64 lowercase hex digits>`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hash([u8; 32]);

impl Hash {
    /// The hash of raw bytes. Used for file contents; typed values go through [`hash_of`].
    #[must_use]
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// The first `n` hex digits, for file names and short references (`n` is at most 64).
    #[must_use]
    pub fn short(&self, n: usize) -> String {
        let mut hex = hex::encode(self.0);
        hex.truncate(n.min(64));
        hex
    }

    /// The 32 bytes of the digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sha256:{}", hex::encode(self.0))
    }
}

impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hash({})", self.short(12))
    }
}

/// A text that is not `sha256:` followed by 64 lowercase hex digits.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a hash: expected sha256: and 64 lowercase hex digits, got {0:?}")]
pub struct HashParseError(String);

impl FromStr for Hash {
    type Err = HashParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || HashParseError(text.to_owned());
        let digits = text.strip_prefix("sha256:").ok_or_else(invalid)?;
        if digits.len() != 64
            || !digits
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(invalid());
        }
        let mut bytes = [0; 32];
        hex::decode_to_slice(digits, &mut bytes).map_err(|_| invalid())?;
        Ok(Self(bytes))
    }
}

impl Serialize for Hash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Hash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// A value that has a content hash. `PURPOSE` names what the hash identifies and the version of its
/// shape (for example `"unit-key/1"`), so two different kinds of value never share a hash by accident
/// and a change of shape is a visible change of tag.
pub trait Hashed: Serialize {
    /// The purpose tag, `"<name>/<version>"`.
    const PURPOSE: &'static str;
}

/// The hash of `value`: SHA-256 of the canonical JSON of `{"purpose": PURPOSE, "value": value}`.
///
/// # Errors
///
/// [`CanonicalError`] when the value has no canonical form.
pub fn hash_of<T: Hashed + ?Sized>(value: &T) -> Result<Hash, CanonicalError> {
    #[derive(Serialize)]
    struct Envelope<'a, T: ?Sized> {
        purpose: &'static str,
        value: &'a T,
    }
    let bytes = to_canonical_bytes(&Envelope {
        purpose: T::PURPOSE,
        value,
    })?;
    Ok(Hash::of_bytes(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize)]
    struct A {
        x: u32,
    }
    impl Hashed for A {
        const PURPOSE: &'static str = "a/1";
    }

    #[derive(Serialize)]
    struct B {
        x: u32,
    }
    impl Hashed for B {
        const PURPOSE: &'static str = "b/1";
    }

    #[test]
    fn text_form_round_trips() {
        let h = Hash::of_bytes(b"abc");
        assert_eq!(
            h.to_string(),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(h.to_string().parse::<Hash>().unwrap(), h);
        assert_eq!(serde_json::to_string(&h).unwrap(), format!("\"{h}\""));
    }

    #[test]
    fn malformed_text_is_refused() {
        for bad in [
            "",
            "sha256:",
            "sha1:ba78",
            "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
            "sha256:zz",
        ] {
            assert!(bad.parse::<Hash>().is_err(), "{bad}");
        }
    }

    // spec: FS-REC-13
    #[test]
    fn purpose_separates_equal_values() {
        assert_ne!(hash_of(&A { x: 1 }).unwrap(), hash_of(&B { x: 1 }).unwrap());
        assert_eq!(hash_of(&A { x: 1 }).unwrap(), hash_of(&A { x: 1 }).unwrap());
    }
}
