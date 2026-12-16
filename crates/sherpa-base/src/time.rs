//! Instants in UTC, written as RFC 3339, and the clock that gives the current one.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An instant in UTC, written `2026-12-16T10:00:00Z` (with the shortest fractional seconds, only when they are not zero).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Timestamp(jiff::Timestamp);

impl Timestamp {
    /// Milliseconds since the Unix epoch.
    #[must_use]
    pub fn millis(&self) -> i64 {
        self.0.as_millisecond()
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A text that is not an RFC 3339 timestamp with an explicit offset.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("not an RFC 3339 timestamp: {0:?}")]
pub struct TimestampParseError(String);

impl FromStr for Timestamp {
    type Err = TimestampParseError;

    /// Accepts RFC 3339 only (`2026-12-16T10:00:00Z`, `2026-12-16T11:00:00+01:00`); the instant is kept in UTC.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse::<jiff::Timestamp>()
            .map(Self)
            .map_err(|_| TimestampParseError(text.to_owned()))
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Where the current instant comes from.
pub trait Clock: Send + Sync {
    /// The current instant.
    fn now(&self) -> Timestamp;
}

/// The system's clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp(jiff::Timestamp::now())
    }
}

/// A clock that stands still at one instant (`--now`, tests).
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(Timestamp);

impl FixedClock {
    /// A clock that always answers `at`.
    #[must_use]
    pub const fn new(at: Timestamp) -> Self {
        Self(at)
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

impl<C: Clock + ?Sized> Clock for &C {
    fn now(&self) -> Timestamp {
        (**self).now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_3339_in_and_utc_out() {
        let t: Timestamp = "2026-12-16T11:30:00+01:00".parse().unwrap();
        assert_eq!(t.to_string(), "2026-12-16T10:30:00Z");
        let frac: Timestamp = "2026-12-16T10:30:00.250Z".parse().unwrap();
        assert_eq!(frac.to_string(), "2026-12-16T10:30:00.25Z");
    }

    #[test]
    fn loose_forms_are_refused() {
        for bad in [
            "Dec 16 2026",
            "2026-12-16",
            "2026-12-16 10:30:00",
            "2026-12-16T10:30:00",
            "yesterday",
        ] {
            assert!(bad.parse::<Timestamp>().is_err(), "{bad}");
        }
    }

    // spec: FS-REC-21
    #[test]
    fn fixed_clock_stands_still() {
        let t: Timestamp = "2026-12-16T10:00:00Z".parse().unwrap();
        let clock = FixedClock::new(t);
        assert_eq!(clock.now(), clock.now());
        assert_eq!(
            serde_json::to_string(&clock.now()).unwrap(),
            "\"2026-12-16T10:00:00Z\""
        );
    }
}
