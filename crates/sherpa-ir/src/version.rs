//! Versions and version ranges (FS-IR-01, FS-IR-63).

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A semantic version `MAJOR.MINOR.PATCH`, with no prefix and no suffix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Version {
    /// Incompatible changes.
    pub major: u64,
    /// Compatible additions.
    pub minor: u64,
    /// No change of behaviour.
    pub patch: u64,
}

/// A bump level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// No behaviour changes.
    Patch,
    /// Additions only.
    Minor,
    /// Anything.
    Major,
}

impl Version {
    /// A version.
    #[must_use]
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// The next version at `level`.
    #[must_use]
    pub const fn bump(self, level: Level) -> Self {
        match level {
            Level::Patch => Self::new(self.major, self.minor, self.patch + 1),
            Level::Minor => Self::new(self.major, self.minor + 1, 0),
            Level::Major => Self::new(self.major + 1, 0, 0),
        }
    }
}

// A component has at most 19 digits, so every text the schema accepts fits a `u64` (FS-IR-07).
const VERSION_PATTERN: &str = r"^(0|[1-9][0-9]{0,18})\.(0|[1-9][0-9]{0,18})\.(0|[1-9][0-9]{0,18})$";
const RANGE_PATTERN: &str =
    r"^[\^~]?(0|[1-9][0-9]{0,18})\.(0|[1-9][0-9]{0,18})\.(0|[1-9][0-9]{0,18})$";

/// Text that is not a version or a range.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a version")]
pub struct VersionError(pub String);

fn number(text: &str) -> Option<u64> {
    (!text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0')))
    .then(|| text.parse().ok())
    .flatten()
}

impl FromStr for Version {
    type Err = VersionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts = text.split('.');
        let mut next = || parts.next().and_then(number);
        let version = (|| Some(Self::new(next()?, next()?, next()?)))();
        match (version, parts.next()) {
            (Some(v), None) => Ok(v),
            _ => Err(VersionError(text.to_owned())),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A version range: exact, caret or tilde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Range {
    /// Exactly this version.
    Exact(Version),
    /// `^x.y.z`: compatible by the leftmost non-zero part.
    Caret(Version),
    /// `~x.y.z`: patch updates.
    Tilde(Version),
}

impl Range {
    /// Whether `v` is in the range.
    #[must_use]
    pub fn contains(self, v: Version) -> bool {
        match self {
            Self::Exact(base) => v == base,
            Self::Tilde(base) => v >= base && v < Version::new(base.major, base.minor + 1, 0),
            Self::Caret(base) => {
                let limit = if base.major > 0 {
                    Version::new(base.major + 1, 0, 0)
                } else if base.minor > 0 {
                    Version::new(0, base.minor + 1, 0)
                } else {
                    Version::new(0, 0, base.patch + 1)
                };
                v >= base && v < limit
            }
        }
    }
}

impl FromStr for Range {
    type Err = VersionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || VersionError(text.to_owned());
        if let Some(rest) = text.strip_prefix('^') {
            rest.parse().map(Self::Caret).map_err(|_| bad())
        } else if let Some(rest) = text.strip_prefix('~') {
            rest.parse().map(Self::Tilde).map_err(|_| bad())
        } else {
            text.parse().map(Self::Exact).map_err(|_| bad())
        }
    }
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exact(v) => v.fmt(f),
            Self::Caret(v) => write!(f, "^{v}"),
            Self::Tilde(v) => write!(f, "~{v}"),
        }
    }
}

macro_rules! string_form {
    ($ty:ty, $pattern:expr, $name:literal) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
            }
        }

        impl JsonSchema for $ty {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                $name.into()
            }

            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({"type": "string", "pattern": $pattern})
            }
        }
    };
}

string_form!(Version, VERSION_PATTERN, "Version");
string_form!(Range, RANGE_PATTERN, "Range");

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        text.parse().unwrap()
    }

    // spec: FS-IR-63
    #[test]
    fn fs_ir_63_caret_below_one() {
        let range: Range = "^0.1.0".parse().unwrap();
        assert!(range.contains(v("0.1.4")));
        assert!(!range.contains(v("0.2.0")));
        let r: Range = "^1.2.3".parse().unwrap();
        assert!(r.contains(v("1.9.0")) && !r.contains(v("2.0.0")) && !r.contains(v("1.2.2")));
        let r: Range = "^0.0.3".parse().unwrap();
        assert!(r.contains(v("0.0.3")) && !r.contains(v("0.0.4")));
        let r: Range = "~1.2.3".parse().unwrap();
        assert!(r.contains(v("1.2.9")) && !r.contains(v("1.3.0")));
        let r: Range = "1.2.3".parse().unwrap();
        assert!(r.contains(v("1.2.3")) && !r.contains(v("1.2.4")));
    }

    #[test]
    fn only_plain_versions_parse() {
        for bad in [
            "1.2",
            "v1.2.3",
            "1.2.3-beta",
            "01.2.3",
            "1.2.3.4",
            ">=1.2.3",
            "",
        ] {
            assert!(bad.parse::<Range>().is_err(), "{bad}");
        }
        assert_eq!(v("0.1.0").bump(Level::Minor), v("0.2.0"));
        assert_eq!(v("1.4.2").bump(Level::Major), v("2.0.0"));
        assert_eq!(v("1.4.2").bump(Level::Patch), v("1.4.3"));
    }
}
