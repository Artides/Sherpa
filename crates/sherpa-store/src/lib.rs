//! The engine's files (S7-R1): `store.ts` (atomic writes, logs), `lock.ts` (one writer at a time, S1-04), `swap.ts` (a
//! change brought in from a copy in one journaled step, S1-02) and `clock.ts` (the engine's clock, S0-15).

pub mod clock;
pub mod lock;
pub mod store;
pub mod swap;
