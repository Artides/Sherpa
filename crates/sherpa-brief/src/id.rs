//! IDs local to a brief: entry IDs (`R-3`), proposal IDs (`P-1`) and link IDs (`lend.2`). They are
//! not record IDs ([01-records.md] FS-REC-10): they are numbered inside one brief.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A section of the brief that numbers its entries (FS-BRIEF-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    /// `results`: `R-n`.
    Results,
    /// `guardrails`: `G-n`.
    Guardrails,
    /// `outOfScope`: `X-n`.
    OutOfScope,
    /// `nonFunctional`: `N-n`.
    NonFunctional,
    /// `architecture`: `A-n`.
    Architecture,
    /// `openQuestions`: `Q-n`.
    OpenQuestions,
}

impl Section {
    /// Every numbered section, in the brief's order.
    pub const ALL: [Self; 6] = [
        Self::Results,
        Self::Guardrails,
        Self::OutOfScope,
        Self::NonFunctional,
        Self::Architecture,
        Self::OpenQuestions,
    ];

    /// The letter its IDs start with.
    #[must_use]
    pub const fn prefix(self) -> char {
        match self {
            Self::Results => 'R',
            Self::Guardrails => 'G',
            Self::OutOfScope => 'X',
            Self::NonFunctional => 'N',
            Self::Architecture => 'A',
            Self::OpenQuestions => 'Q',
        }
    }

    /// The section's key in the brief.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Results => "results",
            Self::Guardrails => "guardrails",
            Self::OutOfScope => "outOfScope",
            Self::NonFunctional => "nonFunctional",
            Self::Architecture => "architecture",
            Self::OpenQuestions => "openQuestions",
        }
    }

    /// Whether its entries are statements (every section but open questions).
    #[must_use]
    pub const fn holds_statements(self) -> bool {
        !matches!(self, Self::OpenQuestions)
    }

    fn of_prefix(c: char) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.prefix() == c)
    }
}

/// Text that is not an ID of the expected form.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a valid ID here")]
pub struct IdError(pub String);

/// Reads `<prefix>-<n>` with `n` from 1 and no leading zero.
fn number_after(text: &str, prefix: &str) -> Option<u32> {
    let digits = text.strip_prefix(prefix)?.strip_prefix('-')?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The ID of an entry: its section and its number, written `R-3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId {
    /// The section it numbers in.
    pub section: Section,
    /// Its number, from 1.
    pub n: u32,
}

impl EntryId {
    /// The ID `n` of `section`.
    #[must_use]
    pub const fn new(section: Section, n: u32) -> Self {
        Self { section, n }
    }

    /// Whether it names a statement (`R`, `G`, `X`, `N`, `A`).
    #[must_use]
    pub const fn is_statement(self) -> bool {
        self.section.holds_statements()
    }
}

impl fmt::Display for EntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.section.prefix(), self.n)
    }
}

impl FromStr for EntryId {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || IdError(text.to_owned());
        let section = text
            .chars()
            .next()
            .and_then(Section::of_prefix)
            .ok_or_else(bad)?;
        let n = number_after(text, &section.prefix().to_string()).ok_or_else(bad)?;
        Ok(Self { section, n })
    }
}

/// The ID of a proposal of the architect, written `P-1` (FS-BRIEF-32).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProposalId(pub u32);

impl fmt::Display for ProposalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "P-{}", self.0)
    }
}

impl FromStr for ProposalId {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        number_after(text, "P")
            .map(Self)
            .ok_or_else(|| IdError(text.to_owned()))
    }
}

/// The ID of a convention, written `C-1` (FS-BRIEF-45).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConventionId(pub u32);

impl fmt::Display for ConventionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "C-{}", self.0)
    }
}

impl FromStr for ConventionId {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        number_after(text, "C")
            .map(Self)
            .ok_or_else(|| IdError(text.to_owned()))
    }
}

/// The ID of a link: the brief's ID and the link's number in the chain, written `lend.2`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkId {
    /// The brief's ID.
    pub brief: String,
    /// The link's number, from 1.
    pub n: u32,
}

impl LinkId {
    /// Link `n` of `brief`.
    #[must_use]
    pub fn new(brief: impl Into<String>, n: u32) -> Self {
        Self {
            brief: brief.into(),
            n,
        }
    }
}

impl fmt::Display for LinkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.brief, self.n)
    }
}

impl FromStr for LinkId {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || IdError(text.to_owned());
        let (brief, n) = text.rsplit_once('.').ok_or_else(bad)?;
        if !is_brief_id(brief) || n.is_empty() || n.starts_with('0') {
            return Err(bad());
        }
        let n = n.parse().map_err(|_| bad())?;
        Ok(Self::new(brief, n))
    }
}

/// Whether `text` is a brief ID: lowercase, starting with a letter (`lend`).
#[must_use]
pub fn is_brief_id(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The pattern of a brief ID, for schemas.
pub const BRIEF_ID_PATTERN: &str = r"^[a-z][a-z0-9-]*$";

macro_rules! text_serde {
    ($ty:ty, $name:literal, $pattern:literal, $description:literal) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?
                    .parse()
                    .map_err(serde::de::Error::custom)
            }
        }

        impl JsonSchema for $ty {
            fn schema_name() -> Cow<'static, str> {
                Cow::Borrowed($name)
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({
                    "type": "string",
                    "pattern": $pattern,
                    "description": $description,
                })
            }
        }
    };
}

text_serde!(
    EntryId,
    "EntryId",
    r"^[RGXNAQ]-[1-9][0-9]*$",
    "An entry of the brief: `R-n`, `G-n`, `X-n`, `N-n`, `A-n` or `Q-n`."
);
text_serde!(
    ProposalId,
    "ProposalId",
    r"^P-[1-9][0-9]*$",
    "A proposal of the architect, `P-n`."
);
text_serde!(
    ConventionId,
    "ConventionId",
    r"^C-[1-9][0-9]*$",
    "A convention, `C-n`."
);
text_serde!(
    LinkId,
    "LinkId",
    r"^[a-z][a-z0-9-]*\.[1-9][0-9]*$",
    "A link of the chain, `<brief>.<n>`."
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_refuse_other_forms() {
        for good in ["R-1", "G-12", "X-3", "N-5", "A-10", "Q-1"] {
            assert_eq!(
                good.parse::<EntryId>().map(|i| i.to_string()),
                Ok(good.into())
            );
        }
        for bad in ["R-0", "R-01", "R1", "Z-1", "R-", "r-1", "R-1a"] {
            assert!(bad.parse::<EntryId>().is_err(), "{bad}");
        }
        assert_eq!("P-9".parse::<ProposalId>(), Ok(ProposalId(9)));
        assert!("P-0".parse::<ProposalId>().is_err());
        assert_eq!("lend.2".parse::<LinkId>(), Ok(LinkId::new("lend", 2)));
        for bad in ["lend", "Lend.1", "lend.0", "lend.x", ".1"] {
            assert!(bad.parse::<LinkId>().is_err(), "{bad}");
        }
    }
}
