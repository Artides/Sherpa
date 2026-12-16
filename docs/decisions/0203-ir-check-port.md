# 0203: `ir check` in the Rust engine, with the interpreter's scenarios brought forward from R3

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R2). Crate `sherpa-ir`.

## Decision

The Rust engine checks an IR project as the TypeScript engine's `irCheck` does: `Workspace.load`, then for every file the
linker, the check of its kind, assets, app, ladder, platform names, `uses`, size, the freeze record, provenance, the
scenarios when a feature has no error, and the version rules when the file has none; then the delivery choice of each
composition. The diagnostics are the same list in the same order, with the same rule, message and range.

Layer 1 of G2 runs the reference interpreter: `scenario/fails` comes from running every scenario of a feature, and the patch
rule of `checkVersion` compares the vectors of the new version with those stored. So the parts of the interpreter that
`ir check` reaches are ported now, in R2, as the plan's "R3 spike": `interpreter/run.ts` whole (`Interpreter`,
`runScenarios`, `qualify`) and the feature half of `interpreter/vectors.ts`. A run keeps the TypeScript engine's two ways
to stop: a scenario failure becomes `{ok: false, failure}`, any other error goes through as the engine's error.

Until the rest of the interpreter is ported, two things answer as a known gap, `gap(0203)`, and the differential harness
counts them apart:

- the vectors of a domain or a port (`invariantVectors`, `contractCases` of `interpreter/samples.ts`), which the patch rule
  needs when a domain or a port is bumped at the patch level;
- the default of an optional port (`defaultProblems` of `interpreter/defaults.ts`), checked when the port has no other
  error.

JavaScript's `\b` and `\B` are ASCII word boundaries. `fancy-regex` refuses `(?-u:\b)`, so the translation of a pattern
(`sherpa_cel::regexp`) writes them with lookarounds on `[0-9A-Za-z_]`. This also lets CEL's `matches` take patterns with
`\b` that it refused before; the CEL comparison stays at 0 differences.

## Evidence

- The sample: `ir check`, `link` of every IR and `interpreter.run` of the feature give the oracle's answers.
- C2, mutated copies of the sample (`cargo xtask probe ir.check`): most edits keep a file valid against its schema (a word
  swapped for another of the same place, an expression changed by one token, an item removed, repeated or moved), some
  files turn draft at another version, some change the project around them (config, catalog, decisions, stored vectors).
  1,000 worlds, 6,000 requests (seed 2): 0 different, 79 known gaps (0203). 52 distinct rules were reported.
- CEL after the change of `\b`: `cel.eval` 30,000 requests (seed 4), 0 different; `cel.check` 30,000, 0 different.

## Addendum, same day: the gaps closed, the R3 spike

The two gaps are closed: `interpreter/samples.ts` and `interpreter/defaults.ts` are ported whole (`sherpa_ir::samples`), so
the vectors of a domain (samples, invariants) and of a port (contract cases) and the default of an optional port are the
TypeScript engine's. `ir check` has no known gap left. The walks are ported too (`sherpa_ir::walks`: mulberry32 seeded from
sha256, the drawer that answers a port when the scripted answers run out, through a `Draw` hook of the interpreter).

- C2 again, 1,000 worlds (seed 2): 6,000 requests, 0 different, 0 gaps. With richer edits (hooks, optional ports with
  defaults, platform words), 400 worlds (seed 3): 2,400 requests, 0 different, 0 gaps; 4 more rules reached
  (`app/purpose`, `l0/platform-name`, `port/optional-default`, `walks/reserved`).
- **R3 spike:** the Rust engine's vectors of the sample's four IRs are equal as data to the stored `vectors.json`, and the
  walks of `notes.feature` to the stored `walks.json` (30 of 30).
- C2 at the plan's size, 20,000 worlds (seed 5): 120,000 requests, 0 different, 0 gaps; 71 distinct rules reached.
- Moving the tests found two differences the suites had not reached, both fixed: `fancy-regex` stopped at its
  backtracking limit on a long text (JavaScript has none; the limit is now 2^32), and the samples read `\b` and `\s` as
  Unicode where JavaScript reads `\b` as ASCII and `\s` as its own set.
- The same suite on the final binary, with both fixes, 1,000 worlds (seed 6): 6,000 requests, 0 different, 0 gaps.
