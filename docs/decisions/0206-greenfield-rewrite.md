# 0206: sherpa is rewritten from scratch in idiomatic Rust

**Status:** accepted, 2026-12-16 (owner). Plan: `docs/rewrite/plan.md`. Branch `sherpa/rewrite`, cut from `sherpa/rust` at `961c40f` (tagged `legacy-final`).

## Context

Wave S7 of `docs/followup/plan.md` ported the TypeScript engine to Rust slice by slice, proving each slice bug-for-bug against the TypeScript engine (0192–0204). By S7-R3 the result was JavaScript transliterated into Rust: JavaScript's semantics emulated (`Option<Json>` values, JavaScript TypeError texts, UTF-16 lengths, V8 date parsing), and libraries ported from JavaScript (`yaml`, `cel-js`, `ajv`). The owner had required idiomatic Rust from the start.

## Decision

The owner decided, on 2026-12-16:

1. **No TypeScript idiom is adapted or derived.** No crate of `sherpa/rust` is reused as code; standard Rust crates and published standards replace the ports.
2. **TypeScript dies now.** No oracle, no differential harness, no lifted tests. A written functional specification (`docs/rewrite/spec/`), reviewed by the owner, is the only source of behaviour; Rust tests prove it. TypeScript may be read, from tag `ts-oracle-2`, only to learn what the old engine did where the documents are silent, and each such reading is recorded in the specification as observed behaviour.
3. **The Notes sample is dropped,** with all backward compatibility. A new reference app is built through the new workflows.
4. **CR-1 is built into the rewrite.**
5. **The IDE is rewritten afterwards,** on the engine contract of plan §7.6, with UML views of the IR.
6. **Every functionality and flow decision stays** (plan §0, decision 6).

The owner accepted the plan's recommendations Q1–Q14 (plan §9).

## Consequences

- S7 (R0…R9) stops at R3, superseded. OD-22, OD-25…OD-32, OD-4 and T3 retire; S5-08 retires (plan §6.1).
- The old documents carry a "before the rewrite" banner until M11 rewrites them. Their inputs (schemas, packs, prompts, profiles, G0 cases) are kept under `docs/rewrite/inputs/` as design input only.
- Decisions 0192–0204 are marked superseded.
- Decision **0205**, cited by four S7-R3 commits (`3a6a2e3`, `ad2ab82`, `961c40f` and the R3 plan amendment), was never written. It is withdrawn; nothing depends on it.
- The blind suite in `~/Projects/sherpa-blind/` (old IR format, Notes) cannot run on the new engine; S5-01 commissions a new one.
