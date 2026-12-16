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
/// counter, so the same seed and clock give the same IDs in the same order. The counter occupies the
/// leading random bits (RFC 9562 §6.2, method 1), so IDs sort in the order they were drawn even under a
/// standing clock; the time part never goes back.
pub struct SeededIds<C> {
    clock: C,
    state: Mutex<Seeded>,
}

struct Seeded {
    seed: u64,
    counter: u64,
    millis: u64,
}

impl<C: Clock> SeededIds<C> {
    /// A source starting from `seed`.
    pub const fn new(clock: C, seed: u64) -> Self {
        Self {
            clock,
            state: Mutex::new(Seeded {
                seed,
                counter: 0,
                millis: 0,
            }),
        }
    }
}

impl<C: Clock> IdSource for SeededIds<C> {
    fn next(&self) -> Uuid {
        let now = u64::try_from(self.clock.now().millis()).unwrap_or(0);
        let (seed, counter, millis) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.counter += 1;
            state.millis = state.millis.max(now);
            (state.seed, state.counter, state.millis)
        };
        // The version nibble and the variant bits of a UUIDv7 overwrite the high nibble of byte 0 and
        // the two high bits of byte 2, so the 34-bit counter goes around them: 4 + 8 + 6 + 16 bits.
        let c = counter & ((1 << 34) - 1);
        let mix = splitmix(seed ^ counter.rotate_left(17)).to_be_bytes();
        let random = [
            ((c >> 30) & 0x0f) as u8,
            ((c >> 22) & 0xff) as u8,
            ((c >> 16) & 0x3f) as u8,
            ((c >> 8) & 0xff) as u8,
            (c & 0xff) as u8,
            mix[0],
            mix[1],
            mix[2],
            mix[3],
            mix[4],
        ];
        Builder::from_unix_timestamp_millis(millis, &random).into_uuid()
    }
}

/// The engine's one random generator (decision 0190): `SplitMix64`, integer draws only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// A generator whose state starts at `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The next value.
    pub const fn next_u64(&mut self) -> u64 {
        let out = splitmix(self.state);
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        out
    }

    /// The next value modulo `n`; 0 when `n` is 0.
    pub const fn below(&mut self, n: u64) -> u64 {
        let v = self.next_u64();
        if n == 0 { 0 } else { v % n }
    }

    /// An index into a list of `len` items, drawn as `below(len)`.
    pub fn pick(&mut self, len: usize) -> usize {
        let n = u64::try_from(len).unwrap_or(u64::MAX);
        usize::try_from(self.below(n)).unwrap_or(0)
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

    // spec: FS-SEM-28
    #[test]
    fn fs_sem_28_reference_values() {
        let mut g = SplitMix64::new(1_234_567);
        assert_eq!(
            [g.next_u64(), g.next_u64(), g.next_u64()],
            [
                6_457_827_717_110_365_317,
                3_203_168_211_198_807_973,
                9_817_491_932_198_370_423
            ]
        );
    }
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

    // spec: FS-REC-11
    #[test]
    fn fs_rec_11_ids_sort_in_draw_order() {
        let clock = FixedClock::new("2026-12-16T10:00:00Z".parse::<Timestamp>().unwrap());
        let ids = SeededIds::new(clock, 7);
        let drawn: Vec<Uuid> = (0..1000).map(|_| ids.next()).collect();
        let mut sorted = drawn.clone();
        sorted.sort();
        assert_eq!(drawn, sorted);
        let system: Vec<Uuid> = (0..1000).map(|_| SystemIds.next()).collect();
        assert!(system.windows(2).all(|w| w[0] < w[1]));
    }
}
