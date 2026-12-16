# 0195: The clock set by `--now` stands still

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-H). A defect of nondeterminism in the oracle, which 0194 fixes in the TypeScript engine with a new tag, `ts-oracle-2` (with 0196), rather than reproducing it. Amends 0174.

## Decision

With `--now <ISO>` or `SHERPA_NOW`, the engine's clock stands at that instant for the whole process; it no longer starts there and keeps running.

## Why

The differential harness's self-check (0193) ran the token flow twice on the oracle with the same `--now` and found the flow's record stamped `10:00:00.000Z` in one run and `10:00:00.001Z` in the other: a clock that keeps running is a real-clock read (N3 says there is none). A standing clock is also how every in-process test already runs the engine: `session.now` gives the same instant on every call.

## Consequences

- Two runs of the same commands with the same `--now` write the same records; the oracle against itself gives no difference.
- What a process writes in one run carries one instant; records written by separate commands carry the instant each command was given. The Rust engine does the same.
- Real time, without `--now`, is unchanged.
