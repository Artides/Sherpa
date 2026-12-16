# S7-H: the differential harness

**Branch:** `sherpa/rust`, cut from `ts-oracle` (1ba538a). **Oracle:** `ts-oracle-2` (02ee0fb on `sherpa/followup`, merged into `sherpa/rust`). **No stop** (the plan stops after R2). **Spend:** $0, no model call.

## 1. Done

| What | Where |
|---|---|
| The Rust workspace at the repository's root: `crates/*` and `xtask`, `ide/` excluded, toolchain pinned to 1.100.1 as the IDE's, `unsafe_code` forbidden, clippy `all` | `Cargo.toml`, `rust-toolchain.toml`, `.cargo/config.toml` |
| The candidate's skeleton: a `sherpa` binary that refuses every command with exit 2 until the slices port it | `crates/sherpa-cli` |
| The harness: oracle and candidate as engines; sandboxes with their own project, `SHERPA_HOME`, `TMPDIR` and logs, in a clean environment; observations of exits, output, files, `SHERPA_HOME`, the call log and the exec log, as data; the catalogue N1–N13; comparison by value; every observation kept under `target/diff/` | `crates/sherpa-diff`, `diff/normalise.toml` |
| Cases as data: setups, overlays (`.tar.gz`), edits, files, compressed answers; steps that are commands, JSON-RPC over `serve` on stdio, or a **drive** that takes a flow to its end through the CLI, acting for the person from that engine's own `flow status` | `crates/sherpa-diff/src/{case,observe,drive}.rs` |
| `cargo xtask oracle`, `cargo xtask diff [--self] [--corpus] [--case] [--release] [--quiet] [--all]` | `xtask/` |
| C1: 143 reads on the sample as text and JSON, the usage errors, and 37 RPC cases (every read method alone, then all on one connection) | `diff/cases/c1/sample.cases.yaml` (`diff/gen-c1.py`) |
| C2: the 17 eval cases that edit the sample, the step-sensor IR files, both stub packs, the library fixture (19 cases) | `diff/cases/c2/fixtures.cases.yaml` (`diff/gen-c2.mjs`) |
| C4: the six flows of the crash-recovery harness lifted to the CLI (`SHERPA_LIFT=<diff>` on `test/resume.test.ts`): neutral, token, refactor, backport, creation from an interview, spec flow. Each case has the answers its stand-ins served (R0-03), its origin as an overlay on the sample, the stand-in machine, and a drive | `diff/cases/c4/*`, `diff/projects/*.tar.gz` |
| Two defects of the oracle found by the self-check, fixed in the TypeScript engine with the tag `ts-oracle-2` (0194's exception for nondeterminism): the clock set by `--now` kept running (0195); a cancellable step spawned programs itself, so the harness's replay ran the real Xcode (0196) | `src/core/clock.ts`, `src/core/generate/adapter.ts`, `src/core/change/session.ts`, `src/server/rpc.ts` |
| The defect ledger | `diff/bugs.md` |
| The Rust CI job on macOS: fmt, clippy, tests, and the oracle's self-check on C1 and C2 | `.github/workflows/ci.yml` (`rust-macos`) |

## 2. Checks

On the reference Mac (macOS, Node 26, Rust 1.100.1), no model call, every vitest run with `--maxWorkers=4`.

| Check | Result |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` | clean |
| `cargo test --workspace` (the harness's comparison and normalisation) | 5 passed |
| TypeScript line at `ts-oracle-2`: typecheck and full suite | 81 files, 752 passed, 5 skipped (06:37–07:10) |
| The tests the two oracle fixes touch (clock, CLI, oracle hooks, change, IDE, server) | passed |
| The lift (`SHERPA_LIFT`, the six flows once each) | 6 passed, about 5 minutes |
| Oracle against itself, C1 and C2 | 199 cases, 199 the same |
| Oracle against itself, C4 | 6 cases, 6 the same; every flow ends `done` through the CLI |
| Oracle against the empty candidate, every corpus | 205 cases, 205 different (exit 2 and "not ported yet", as expected) |

## 3. Differential and parity ledger

| Corpus | Cases | Oracle against itself | Candidate (empty) |
|---|---|---|---|
| C1 the sample (reads as text and JSON, usage errors, 37 RPC) | 180 | 180 the same | 180 different |
| C2 the fixtures (17 eval edits, steps, packs, library) | 19 | 19 the same | 19 different |
| C4 flows to `done` (neutral, token, refactor, backport, creation, spec) | 6 | 6 the same | 6 different |
| C3, C5–C9 | not yet: each comes with the slice that first needs it (0193) | | |

**Probe throughput** (the built oracle, `node dist/cli/main.js __probe`, start-up included): 10,000 `cel.eval` requests in 0.34 s and 10,000 `hash` requests in 0.30 s, about 30,000 a second. (Through `tsx`, R0 measured about 3,000.)

## 4. IDE impact

None: dev tooling, and two oracle fixes that change no method, parameter or result. Checked against §2.2: no protocol, no texts the IDE matches, no file it reads. The message of a cancel during a program run in a change session now reads "cancelled while <program> ran", as the server's always did.

## 5. Spend

$0. No model call: every case answers from recordings.

## 6. Decisions recorded

- 0192 the Rust rewrite's strategy; 0193 the differential harness (the catalogue is for the owner's review, below); 0194 bug-for-bug;
- 0195 the clock set by `--now` stands still; 0196 cancellable runs go through the adapter. Both carried by `ts-oracle-2`.

## 7. Open

- **C4 has 6 flows of the plan's ~40.** Park, close, resume, rebase, worktree, cancel and a failure after the green light are not lifted yet; they come with R6–R7, where the flows are ported, by the same lift.
- **C3 (lifted tests) is not started.** The device is the same as C4's (R0-03's export); each slice lifts the tests it moves.
- **Lifted flows run unsigned.** The tests' keys live only in their run and no key goes in the repository; signed cases come with the signing slice (N11).
- **The C4 origins carry the tests' cache of model calls** (290 entries for the frozen origin): calls answered from it never reached the recorded provider. Both engines must compute the same keys to hit it (OD-31).
- **`ts-oracle-2` replaces `ts-oracle` as the oracle** (`diff/oracle-tag`). It was moved once, before any use, to carry 0196 with 0195. Neither tag is pushed; the Rust CI job needs the tag on the remote.
- **The real Xcode ran once on this Mac** during the first C4 replay, before 0196 (a SwiftPM resolve in the sandbox's temporary folder, since deleted). Nothing in the repository or the sample was touched.
- **knip** is still not run (R0's open item).

## 8. Docs

`docs/decisions/0192`–`0196`, `diff/normalise.toml`, `diff/bugs.md`, this report. `CLAUDE.md` names decisions up to 0196.

## For the owner's review: the catalogue

`diff/normalise.toml` is the plan's N1–N13, unchanged in substance. What it names concretely, for review:
- N2 neutralises these keys only: `latencyMs`, `ms`, `durationMs`, `machineMs`, `elapsedMs`, `waitMs`.
- N4 the lock file's `pid`, `host`, `startedAt`; N5 the keys `engine`, `engineVersion`.
- N7: the text inside `could not start (…)`.
- Not observed (N9 and machine caches): `.sherpa/cache`, `.build`, `.gradle`, `.kotlin`, `.swiftpm`, `DerivedData`, `node_modules`, Gradle's `build/` under `generated/android`. `.sherpa/runs` is not copied from a setup, but a run's own logs are observed (N2 applies).
No rule was added beyond the plan's.
