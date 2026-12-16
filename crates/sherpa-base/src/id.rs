//! New IDs: UUIDv7, ordered by creation time. A seeded source makes them reproducible in tests.

use std::sync::Mutex;

use uuid::{Builder, Uuid};

use crate::time::Clock;

/// Where new IDs come from.
pub trait IdSource: Send + Sync {
    /// A new, never repeated ID.
    fn next(&self) -> Uuid;
}

/// UUIDv7 from the system's clock and random generator.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemIds;

impl IdSource for SystemIds {
    fn next(&self) -> Uuid {
        Uuid::now_v7()
    }
}

/// UUIDv7 whose time part comes from a [`Clock`] and whose random part comes from a seed and a
/// counter, so the same seed and clock give the same IDs in the same order.
pub struct SeededIds<C> {
    clock: C,
    state: Mutex<(u64, u64)>,
}

impl<C: Clock> SeededIds<C> {
    /// A source starting from `seed`.
    pub const fn new(clock: C, seed: u64) -> Self {
        Self {
            clock,
            state: Mutex::new((seed, 0)),
        }
    }
}

impl<C: Clock> IdSource for SeededIds<C> {
    fn next(&self) -> Uuid {
        let (seed, counter) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.1 += 1;
            *state
        };
        let millis = u64::try_from(self.clock.now().millis()).unwrap_or(0);
        let mut random = [0_u8; 10];
        random[..8].copy_from_slice(&splitmix(seed ^ counter.rotate_left(17)).to_be_bytes());
        random[8..].copy_from_slice(&u16::try_from(counter & 0xffff).unwrap_or(0).to_be_bytes());
        Builder::from_unix_timestamp_millis(millis, &random).into_uuid()
    }
}

/// A fixed, well-mixed function of a 64-bit seed (`SplitMix64`).
const fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{FixedClock, Timestamp};

    // spec: FS-REC-10, FS-REC-11
    #[test]
    fn system_ids_are_v7_and_ordered() {
        let a = SystemIds.next();
        let b = SystemIds.next();
        assert_eq!(a.get_version_num(), 7);
        assert!(a < b);
    }

    // spec: FS-REC-22
    #[test]
    fn seeded_ids_repeat_for_the_same_seed() {
        let clock = FixedClock::new("2026-12-16T10:00:00Z".parse::<Timestamp>().unwrap());
        let one = SeededIds::new(clock, 42);
        let two = SeededIds::new(clock, 42);
        let first: Vec<Uuid> = (0..5).map(|_| one.next()).collect();
        let second: Vec<Uuid> = (0..5).map(|_| two.next()).collect();
        assert_eq!(first, second);
        assert!(first.windows(2).all(|w| w[0] != w[1]));
        assert!(first.iter().all(|u| u.get_version_num() == 7));
        let other = SeededIds::new(clock, 43);
        assert_ne!(other.next(), first[0]);
    }
}
