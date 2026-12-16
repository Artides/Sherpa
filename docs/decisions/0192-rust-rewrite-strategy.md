# 0192: The engine is rewritten in Rust by vertical slices, proven against the TypeScript engine as it runs

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-H; the owner's go-ahead at the S2 stop, OD-20, OD-29, OD-30). The plan is `docs/followup/plan.md`, wave S7.

## Decision

- **From `ts-oracle`.** The Rust engine ports the TypeScript engine as it is at the tag `ts-oracle` (S2 and R0, commit 1ba538a). From the tag on, the TypeScript engine changes only for a defect of security, data loss or nondeterminism (0194); nothing else changes in behaviour during S7.
- **Vertical slices, R1 to R9.** Each slice ports a set of modules and makes a set of commands comparable, end to end, before the next starts: foundations (R1), the static IR (R2), the interpreter (R3), and on to the flows and the server. The order is the plan's (OD-29); the owner stops after R2 (go/no-go on CEL and the interpreter), R5, R8 and R9.
- **Proven by running both.** Every comparable command runs on the TypeScript engine and on the Rust one, on identical copies, and their behaviour is compared as data (0193). Behaviour is the same, bytes need not be (OD-30): exits, outputs, files and prompts as data, canonical hashes by value (OD-31).
- **Refused:**
  - a **production strangler** (the Rust engine calling the TypeScript one, or the reverse, in a shipped build): two engines in one product, with two runtimes to install and a seam no user needs;
  - **FFI or NAPI** bindings between the two: the same, through a native module;
  - a **big bang** (port everything, compare at the end): 28–30k lines cannot be proven equal in one go.
- **If S7 stops at R2**, the branch `sherpa/rust` is never merged, and S3–S6 resume in TypeScript from `ts-oracle` (the owner, 2026-12-16).

## Consequences

- The branch is `sherpa/rust`, cut from `ts-oracle`; the Rust workspace is at the repository's root (`Cargo.toml`, `crates/*`, `xtask`), with `ide/` outside it.
- Until the cutover (R9) both engines live in the repository; the TypeScript one is deleted only after the R8 go/no-go.
