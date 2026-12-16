# 0193: The differential harness compares the two engines' behaviour as data

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-H, OD-30, OD-31). The catalogue `diff/normalise.toml` is reviewed by the owner in the S7-H report; a new rule needs the same review.

## Decision

`cargo xtask diff` (crate `sherpa-diff`) runs the **oracle** (node on a worktree of `ts-oracle` in `target/oracle/`, built once and kept until the tag or its lockfile changes) and the **candidate** (`target/{debug,release}/sherpa`) on identical sandbox copies, each with its own `SHERPA_HOME`, `TMPDIR` and logs, in a clean environment.

- **Cases are data** (`diff/cases/**/case.yaml`, `*.cases.yaml`): a setup (the sample, an empty folder, or a copy of a folder of the repository), an overlay and edits, files written first, an environment, and steps. A step is a command; or JSON-RPC calls over `sherpa serve` on stdio; or a **drive** that takes a flow to its end through the CLI, acting for the person as the crash-recovery harness does (S1-00), with every hash and question read from that engine's own `flow status` (each engine is fed only what it wrote itself). Values a step prints can be captured for later steps.
- **What is observed:** each step's exit, its output (JSON as data, JSON lines as a list, other text as text) and its error output; every file under the project and under `SHERPA_HOME` (YAML and JSON as data, JSON lines as a list, other text as text, other bytes by hash, and whether it is executable); the call log (R0-01) and the exec log (R0-02). Machine caches and build output (`.sherpa/cache`, `.build`, Gradle's `build/`) are not observed: they are per machine.
- **Normalisation** (`diff/normalise.toml`, N1–N13): absolute paths become placeholders (N1); listed durations become 0 (N2); the lock's PID, host and start (N4); the engine's version (N5); a host error after the engine's prefix (N7). Formatting is never observed (N9). Hashes are never rewritten (OD-31). Anything else must match exactly.
- **Compared as data:** numbers by value; everything else exactly. A difference is reported by its path in the observation, with both values.
- **Self-check:** every case runs on the oracle twice (`--self`); a difference there is nondeterminism in the oracle, fixed in R0 with a new tag by decision, or catalogued with the owner's review. It is never ignored.

## Corpora at S7-H

- **C1**, the sample: every read command, as text and as JSON, the usage errors, and every read method over JSON-RPC (`diff/gen-c1.py`).
- **C2**, the fixtures: every eval case that edits the sample, the step-sensor IR files, the stub packs and the library fixture (`diff/gen-c2.mjs`).
- **C4**, flows to their end, lifted from the crash-recovery harness (`SHERPA_LIFT`, `test/resume.test.ts`): the answers its stand-ins served (R0-03), the flow's origin as an overlay on the sample, and a drive.
- C3 (lifted tests), C5 (IR mutants), C6 (synthetic projects), C7 (probe suites), C8 (the IDE's recorded sessions) and C9 (regressions) are added by the slice that first needs them, as the plan's slices list.
