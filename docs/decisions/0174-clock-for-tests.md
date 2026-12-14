# 0174 A clock for test runs, and sample copies with Q-1 answered

2026-12-14 · branch `sherpa/followup` · S0-15 of `docs/followup/plan.md` (N-1, OD-4, T3); see 0173.

**Problem.** The sample's brief question `Q-1` was born at G1 and, unanswered, parks every IR of `examples/notes` from 2026-12-24 (`changeWaitDays` 10). The engine's tests pass a fixed `now` in process, but `sherpa serve` and the CLI always read the real clock, so the IDE's live tests, demos and experiments on copies break after that date.

**Decision.**
- **One clock** (`src/core/clock.ts`). Every "now" the engine takes when the caller gives none is `clockNow()`: real time, or real time shifted so that it starts at the instant `--now <ISO>` (or `SHERPA_NOW`) names and keeps running, so the order of writes stays the order they happened in. Callers that pass their own `now` (the tests' `session.now`) are unchanged. Durations still use `Date.now()`.
- **A test facility, guarded.** `--now` is accepted only when the models answer from a recording (`SHERPA_RECORDING`), and never when the project is the engine's own `examples/notes`; otherwise the command exits 5 with the reason, before anything runs. The plan's wording ("a recording or scripted provider, or a copy outside the sample") is read in its protective sense: a shifted clock must never backdate an act on the real sample, and a real-model run has no reason to need one (experiments use prepared copies). The scripted provider exists only in process, where `session.now` already serves.
- **Prepared copies.** `scripts/prepare-copy.ts <folder>` copies the sample outside the repository (it refuses a folder inside it), makes a git repository, a simulated signer, and closes `Q-1` with the owner's answer of 14 December, "No, archived notes are not shown anywhere." (T3). `scripts/e0.sh` and `scripts/e1.sh` close `Q-1` the same way in their `prepare`.
- **The real sample is not touched.** Its `Q-1` is answered by the owner's act once acts need no key (S1-17); its `changeWaitDays` and `.sherpa/` files are not edited by hand.

**Alternatives refused.** A fixed clock (every timestamp equal; run logs and decision order lose meaning). Accepting `--now` with any provider on copies (a real-model run could record acts dated in the future or past for no testing reason). Changing `changeWaitDays` on the sample (hides the problem and edits the committed sample).

**Tested.** `test/clock.test.ts`: the clock starts and runs; the two refusals; a spawned `sherpa serve --now 2026-12-28` finds the sample's brief parked by `Q-1` (exit 3) and `--now 2026-12-15` does not; a prepared copy has nothing parked on 2027-01-15.

**IDE impact.** No wire change. Queued as RQ-06 (the IDE harness may pass `--now`; its copies already answer `Q-1`).
