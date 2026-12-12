# 0073 The cold proof's harness: chosen units written from nothing k times (D2)

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.5.

**Context.** D2 asks to show that the IR suffices: a unit written again with no cache and no previous file still passes. Writing every unit k times is dear; the proof chooses.

**Decision.**

- **`coldUnits(root, target, n)`**: among units a model writes of the kinds where behaviour lives (machine, state holder, use case that calls a port, view), first those a repair wrote in the runs on record (the run log's `repair-write` events, which the repair loop now records with the role), most repaired first; then the longest slices. Each with its reason.
- **`coldProof(session, target, {k, n | units})`**: k runs, each on a fresh copy of the project, with the chosen units written from nothing (the implementer's `coldUnits` option: no lock reuse, no unit cache, no previous file, no runner cache) and every other unit reused. The proof holds when every run passes its check with each chosen unit written once by the implementer and no repair. Report `.sherpa/reports/cold-proof-<target>.yaml`; the run log records each run. Nothing else of the project changes.

**What was checked.** On the sample the choice is of those kinds, a unit a repair wrote comes first, the proof calls the implementer once per run for the chosen unit only, holds, writes its report, and leaves the tree and the lock as they were; a unit of another kind is refused.

**Limits.** k and n are the integrator's (the plan's k = 3 on 3 units); the measurement with real models and tools is theirs.
