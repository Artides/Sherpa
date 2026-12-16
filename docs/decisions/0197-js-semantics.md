# 0197: The JavaScript semantics the Rust engine keeps

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R1, OD-28 as amended by OD-30, OD-31). Crate `sherpa-js`.

## Decision

The Rust engine keeps a JavaScript behaviour only where it changes what a person, a prompt or a hash sees:

- **Number spelling** (`Number.prototype.toString`, which `JSON.stringify` and text templates use): the shortest digits that read back as the same double; decimal notation from 1e-7 up to 1e21, otherwise `d.ddde±n`; `-0` is `0`; numbers above 2^53 are doubles. Built on `ryu`'s shortest digits with ECMAScript's layout rules.
- **Canonical JSON and its hashes** (OD-31, identical across the engines): keys sorted by UTF-16 code units, and, as `JSON.stringify` writes them, index-like keys (`0` … `4294967294`, no leading zero) first in numeric order. A `__proto__` key is dropped as the oracle drops it (BUG-01, `diff/bugs.md`). A number that is not finite is `null`.
- **Lengths in UTF-16 code units**: token estimates (`ceil(length / 4)`), and every offset or length the engine shows or measures.
- **JSON input**: numbers parsed to the nearest double (serde_json's `float_roundtrip`).

Everything else follows Rust: sorting that a result shows is by code point (S7-R0-07); no formatting parity (OD-30).

## Evidence

`cargo xtask probe <verb> --n 1000000`: `json.canonical`, `hash` and `tokens.estimate` give the same answers as the oracle on a million seeded values each (corners: `-0`, the 1e-7 and 1e21 boundaries, integers past 2^53, random bit patterns, astral and private-use characters, control characters, index-like keys up to 4294967295). A few lines in a million are a defect of the oracle's runtime, not reproduced (ENV-01).
