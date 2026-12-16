//! Hashes, canonical JSON (RFC 8785), IDs, time and diagnostics: the vocabulary every other crate shares.
//!
//! Nothing here knows about the IR, flows or platforms. Every function is deterministic given its inputs,
//! and the two sources of non-determinism, the clock and new IDs, are traits so tests can fix them.

pub mod cancel;
pub mod canonical;
pub mod diagnostic;
pub mod hash;
pub mod id;
pub mod record_id;
pub mod time;
pub mod tokens;

pub use cancel::Cancel;
pub use canonical::{CanonicalError, to_canonical_bytes, to_canonical_file};
pub use diagnostic::{Diagnostic, Pos, RuleId, Severity, Span};
pub use hash::{Hash, HashParseError, Hashed, hash_of};
pub use id::{IdSource, SeededIds, SplitMix64, SystemIds};
pub use record_id::{IdParseError, Kind as RecordKind, RecordId};
pub use time::{Clock, FixedClock, SystemClock, Timestamp};
pub use tokens::estimate_tokens;
