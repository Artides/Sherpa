//! Record IDs: a readable prefix and a UUIDv7, such as `CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f`.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

use crate::diagnostic::RuleId;
use crate::id::IdSource;

/// The rule of an ID in any other form.
pub const MALFORMED: RuleId = RuleId::new("id/malformed");

/// What a record ID names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// A flow (`CH`).
    Flow,
    /// A decision (`D`).
    Decision,
    /// A question to a person (`Q`).
    Question,
    /// A finding (`F`).
    Finding,
    /// A green light (`GL`).
    GreenLight,
    /// Any other act (`A`).
    Act,
    /// A release approval (`RL`).
    Release,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Self; 7] = [
        Self::Flow,
        Self::Decision,
        Self::Question,
        Self::Finding,
        Self::GreenLight,
        Self::Act,
        Self::Release,
    ];

    /// The prefix written before the UUID.
    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Flow => "CH",
            Self::Decision => "D",
            Self::Question => "Q",
            Self::Finding => "F",
            Self::GreenLight => "GL",
            Self::Act => "A",
            Self::Release => "RL",
        }
    }
}

/// The ID of a record: its kind and a UUIDv7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecordId {
    kind: Kind,
    uuid: Uuid,
}

impl RecordId {
    /// A new ID of `kind`, drawn from `ids`.
    #[must_use]
    pub fn draw(kind: Kind, ids: &dyn IdSource) -> Self {
        Self {
            kind,
            uuid: ids.next(),
        }
    }

    /// What it names.
    #[must_use]
    pub const fn kind(self) -> Kind {
        self.kind
    }

    /// Its UUID.
    #[must_use]
    pub const fn uuid(self) -> Uuid {
        self.uuid
    }

    /// Reads an ID that must be of `kind`.
    ///
    /// # Errors
    ///
    /// [`IdParseError`] for any other form or another kind.
    pub fn parse_as(text: &str, kind: Kind) -> Result<Self, IdParseError> {
        let id: Self = text.parse()?;
        if id.kind == kind {
            Ok(id)
        } else {
            Err(IdParseError(text.to_owned()))
        }
    }
}

impl fmt::Display for RecordId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.kind.prefix(), self.uuid.hyphenated())
    }
}

/// Text that is not a record ID (rule `id/malformed`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a record ID (a prefix and a lowercase UUIDv7)")]
pub struct IdParseError(pub String);

impl FromStr for RecordId {
    type Err = IdParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || IdParseError(text.to_owned());
        let (prefix, rest) = text.split_once('-').ok_or_else(bad)?;
        let kind = Kind::ALL
            .into_iter()
            .find(|k| k.prefix() == prefix)
            .ok_or_else(bad)?;
        // Only the canonical lowercase hyphenated form: 36 characters, no braces, no URN.
        let canonical = rest.len() == 36
            && rest
                .bytes()
                .all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        let uuid = Uuid::try_parse(rest).map_err(|_| bad())?;
        if !canonical || uuid.get_version_num() != 7 || uuid.hyphenated().to_string() != rest {
            return Err(bad());
        }
        Ok(Self { kind, uuid })
    }
}

impl Serialize for RecordId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for RecordId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::SystemIds;

    // spec: FS-REC-10
    #[test]
    fn round_trips_and_keeps_its_kind() {
        for kind in Kind::ALL {
            let id = RecordId::draw(kind, &SystemIds);
            let text = id.to_string();
            assert!(text.starts_with(&format!("{}-", kind.prefix())));
            assert_eq!(text.parse::<RecordId>().unwrap(), id);
            assert_eq!(RecordId::parse_as(&text, kind).unwrap(), id);
            let json = serde_json::to_string(&id).unwrap();
            assert_eq!(serde_json::from_str::<RecordId>(&json).unwrap(), id);
        }
    }

    // spec: FS-REC-10
    #[test]
    fn fs_rec_10_old_form_is_refused() {
        let good = "CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f";
        assert!(good.parse::<RecordId>().is_ok());
        for bad in [
            "CH-1",
            "D-001",
            "CH-0193A4F2-7C1E-7D3A-9B2F-4E6C8A1D2B3F",
            "CH-0193a4f27c1e7d3a9b2f4e6c8a1d2b3f",
            "CH-{0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f}",
            "CH-0193a4f2-7c1e-4d3a-9b2f-4e6c8a1d2b3f",
            "XX-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f",
            "0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f",
        ] {
            assert_eq!(
                bad.parse::<RecordId>(),
                Err(IdParseError(bad.to_owned())),
                "{bad}"
            );
        }
        assert!(RecordId::parse_as(good, Kind::Decision).is_err());
    }
}
