# 0071 The replay job: a clean clone regenerates the sample with no model and no change (D1)

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.3.

**Context.** D1 asks that what is committed is what the engine would make again: from a clean clone, `generate` writes nothing and calls no model.

**Decision.**

- **`replayCheck(root)`** (`src/core/replay.ts`, api `replayRun`): for each target, what `generate` would write, remove, call and revalidate, and how the lock would change, computed with no runner: the template units as `materialize` writes them, each model unit's state against its lock, the restamp of current units, the lock's text as `generate` would write it, and the IR drafts replayed from their operation logs. `ok` when every target writes nothing, removes nothing, calls nothing and leaves its lock as it is.
- **`scripts/replay.ts --root <dir>`** prints each target and exits 1 on any difference. **CI job `replay`**: `git clone --no-local` into a fresh folder, `npm ci`, the script on `examples/notes`. Nothing of the working tree of the job's checkout is read.

**What was checked.** On the sample both targets give 0 writes and 0 calls, no drift, and every draft replays; a template file one byte off is a write; a model unit whose stub changed is a call, and a lock written in another order is a write of the lock; after a generation the check is quiet, and `generate` again with a provider that refuses every call writes nothing.

**Limits.** No build or test runs in the job: the replay proves the bytes, not that they compile (the build jobs of each target do that). A deviation from the plan's text, which said "regenerate"; regenerating would need the target's tools in the job.
