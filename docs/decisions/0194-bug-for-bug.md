# 0194: The Rust engine reproduces the oracle's defects, which are fixed after the cutover

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-H). The ledger is `diff/bugs.md`.

## Decision

- A defect found in the oracle after `ts-oracle` becomes `BUG-nn` in `diff/bugs.md`: what it does, where (file and line in the oracle), and a case of the differential harness that shows it. The Rust engine reproduces it, so that the two stay comparable.
- It is fixed after the cutover, in Rust, as an ordinary item, with its case changed to the fixed behaviour.
- **Exceptions**, fixed in both engines at once, with a new oracle tag (`ts-oracle-<n>`) by decision: a defect of **security**, of **data loss**, or of **nondeterminism in the oracle** (a self-check difference).
