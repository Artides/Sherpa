# Handoff: resuming the sherpa rewrite

**Written:** 2026-12-18, at the end of M9, for the teammate who continues the work with Claude Code on Opus 5.5.
**Branch:** `sherpa/rewrite`. It is pushed to `origin`, and that is the only branch this work changes.
**State:** M0–M9 done (see the M9 report for what M9 left open). Next: M10, then M10R, then M11. After that comes the IDE rewrite.

Read this file first, then `CLAUDE.md`, then `docs/rewrite/plan.md` §0 and §5.

---

## 1. What this project is, in five lines

Sherpa is a headless engine. It turns a developer interview into a versioned YAML **IR**, then turns the IR into native SwiftUI and Jetpack Compose code, through gates G0–G5 that are programs. It is being **rewritten from scratch in idiomatic Rust** (decision 0206). The old TypeScript engine is history: it survives only as tag `ts-oracle-2`.

- **Behaviour:** `docs/rewrite/spec/`, files 00–16. This is the only source of truth, and every rule has an ID (`FS-<area>-<nn>`).
- **Plan and milestones:** `docs/rewrite/plan.md`.
- **Milestone reports:** `docs/rewrite/reports/M0.md` … `M9.md`. Each one ends with what is open.
- **Decisions:** `docs/decisions/NNNN-*.md`. The rewrite's decisions start at 0206.

## 2. Setup

- macOS is the reference platform; Ubuntu is only a signal in CI. The Rust toolchain is pinned in `rust-toolchain.toml` (1.100.1), and rustup installs it on the first `cargo` call.
- Commands:
  ```sh
  cargo xtask ci              # everything CI runs: fmt, clippy pedantic -D warnings, tests, deny, layering, spec trace
  cargo xtask trace --list    # which spec rules have a test
  cargo test -p <crate> --test <file>   # one test binary while iterating
  SHERPA_BLESS=1 cargo test …           # re-bless goldens, then review the diff before keeping it
  ```
- A full `cargo xtask ci` takes about 13–15 minutes on an M-series Mac from an incremental build. A clean build needs about 5 GB in `target/` and 20+ minutes. Keep at least 8 GB free; `cargo clean` if you're low.
- GitHub CI (`.github/workflows/ci.yml`) runs `cargo xtask ci` on macOS (must pass) and Ubuntu (allowed to fail).
- Xcode and the Android SDK are needed only for **shadow run 2** in M10 (see §5). Use Gradle from the official distribution, downloaded into a scratch folder, not Homebrew.

## 3. Rules that are not negotiable

These come from the owner. Most of them are also in `CLAUDE.md`; read that file too.

1. **No TypeScript idiom adapted or derived, and no code from the old engine.** Idiomatic Rust only:
   - typed models;
   - `thiserror` per crate, with `anyhow` only in binaries and `xtask`;
   - no `unwrap` or `expect` in library code;
   - no `Rc<RefCell>`;
   - async only at the edges.

   You may read the old engine (`git show ts-oracle-2:<path>`) only to learn *what* it did where the spec is silent. Record what you learn in the spec as "observed behaviour".
2. **Every spec rule has a test** annotated `// spec: FS-…`. The crate layering (plan §3.1) points downward only; CI refuses an upward edge.
3. **Tests never call a real model.** Model answers come from scripted or recorded providers, and Xcode and Gradle from tool recordings. **Do not start anything that calls a real model without the owner's go-ahead.** Never run `claude -p` yourself.
4. **Generated apps never reference sherpa** (FS-PRIN-20): no names, packages, markers or comments.
5. **Held-out G0 cases are count-only.** Never read, quote, list by ID or classify one, and never open `~/Projects/sherpa-blind/`.
6. **Git:**
   - Never merge into or commit to `develop` or `main`, and never force-push.
   - Commit only when `cargo xtask ci` passes.
   - Commit messages end with `IDE impact: none` or a queued IDE need, with no attribution lines.
   - Don't touch `ide/`, the old IDE, until the IDE rewrite.
7. **One test run at a time on the machine.** The owner's Mac runs an antivirus (Sophos) that turns parallel test runs into false timeouts.
8. **The owner's conditions on test speed-ups:** "Only if it doesn't make the tests less precise or it doesn't make me lose anything."
   - No assertion weakened, and no test skipped, ignored or sampled.
   - Shared starting states are built fresh by the engine in the same run, never loaded from a stored snapshot, and every test gets a private copy.
   - E01's full run and every kill-at-every-failpoint test run in full.
   - Overflow checks and debug assertions stay on.
   - The suite is not split.
9. **No default is taken for a person.** Where the spec needs the owner's choice, ask; don't guess. When the owner waives a stop, take the spec's recommended answer and record it as a reading for review.

## 4. Where things stand

| Milestone | State |
|---|---|
| SP-A … SP-D (spec 00–16) | Written. SP-A to SP-C were reviewed by the owner. SP-D's 24 questions took their recommendation (decision 0210) and are reviewed in M10R. |
| M0–M7 | Done; see their reports. |
| M8 Flows | Done in 5 parts; see `reports/M8.md`. Its first section holds three points for the owner's review. |
| M9 Protocol, server, CLI | Done; see `reports/M9.md`, including its open list. |
| **M10** Reference app (Lend) | **Next.** |
| **M10R** Independent review | After M10 (decision 0211, plan §5.1). |
| **M11** Acceptance | Last. Needs the owner's go-ahead for the one real model run. |

The trace line at M9's end is in `reports/M9.md`; `cargo xtask trace --list` gives the live one.

### Points waiting for the owner (collected for M10R)

- From M8 (decision 0210):
  - the server is local only;
  - bumped dependents run the G2 judges;
  - a rename still calls models at staging.
- The spec readings listed in `reports/M8.md` (49) and `reports/M9.md`. Each is a choice made where the spec was silent or ambiguous.
- The `unflushed-tests` cargo feature: tests skip disk flushes, so a power loss in the middle of a test isn't covered. The crash tests kill processes, so they're unaffected.

## 5. What comes next, in order

1. **Close what M9 left open.** See "Still open" in `reports/M9.md`. Anything that belongs to M10 is marked there.
2. **M10, the reference app Lend** (plan §4.4, spec 16). It covers:
   - Lend committed under `examples/lend/`;
   - E10–E13 and E15;
   - the G0 cases completed;
   - the CI sample job green on a second clone.

   It also includes **shadow run 2**: real Xcode and Gradle builds and tests on a scratch copy of Lend, recorded for the tests, with no model call. The owner gave the go-ahead for it on 2026-12-18 (decision 0210), but this session didn't use it. **Confirm with the owner before you run it.**

   The end-to-end `sherpa flow next` through the real CLI host with recordings also lands here, because it needs shadow run 2's recordings (see `reports/M9.md`).
3. **M10R, the independent review** (decision 0211, plan §5.1): fresh read-only explorers, one per scope R1–R11, then a cross-reference architect, then the owner's packet, then the fixes. **The implementing session must not review itself.**
4. **M11, acceptance.** The docs are rewritten (including `docs/sherpa.md` in Italian). The one real run happens **only after the owner's explicit go-ahead**.
5. **The IDE rewrite** comes after the engine, reworked for the new workflow (CR-1 is built into the engine).

## 6. How the work was run, and what worked

- **One lead session, with milestone parts delegated to agents.** Each agent gets a self-contained brief and its own scope. A part is sized to what one agent can hold, and it ends at a coherent subset with CI passing. M8 took 5 parts; M9 took 3 plus parallel helpers.
- **A good agent brief** points to `CLAUDE.md`, the spec files, the plan row and the earlier parts' reports, and repeats the hard rules (§3 above). It asks for a final report with:
  - what was done;
  - the last `cargo xtask ci` line and the trace line;
  - every changed file;
  - every spec reading (rule ID and the choice made);
  - exactly what remains.
- **Agents don't commit.** The lead checks that the CI log is newer than every changed file, then commits. Look for untracked files such as schemas or new tests, which agents sometimes forget to list.
- **Agents working in parallel** in one tree own disjoint files and serialise test runs with a directory lock:
  ```sh
  until mkdir "$SCRATCH/testlock" 2>/dev/null; do sleep 10; done; cargo test …; rmdir "$SCRATCH/testlock"
  ```
- **Watch the CI log yourself.** Agents sometimes miss the completion notice of a background CI run and sit idle; one lost 2.5 hours that way. Use a background `until grep -q "^exit " ci.log; do sleep 30; done` rather than a loop that polls the process list.
- **Stops:** the plan's "Stop" column says where the owner reviews. Respect it unless the owner waives it in writing (see 0210).

## 7. Useful pointers

- Spec trace: `cargo xtask trace --list`.
- Protocol reference, generated: `docs/rewrite/protocol.md` (`cargo xtask protocol` regenerates it).
- Design inputs from the old engine (schemas, packs, prompts, profiles, G0 cases): `docs/rewrite/inputs/`. They are inputs, not truth.
- Old documents with a "before the rewrite" banner (`docs/sherpa.md`, `README.md`, `docs/protocol.md`) describe the old engine.
