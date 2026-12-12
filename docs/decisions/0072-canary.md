# 0072 The canary of G0: the judges' cases again, under the same model IDs, compared case by case

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.4.

**Context.** A model behind the same ID can change. G0's fingerprint cannot see that; only running the cases again can.

**Decision.**

- **`evalCanary(session)`** runs the cases of the judges' kinds (`CANARY_KINDS`: verifier, probe, revise, scenario, skill, risk; not generate, write or repair, which cost a generation) and compares each with the same case in the accepted baseline: a case under its own floors, or below the baseline's value by more than the tolerances of G0 (agreement 0.15, recall 0.34, fixed 0.34, valid 0.2, clean 0.5; cost more than 50% above), is a problem of each role the case measures. Written to `.sherpa/evals/canary/<stamp>.yaml` (`at`, `baseline`, `status`, `cases`, `roles`). It accepts nothing.
- **P7** reads the latest canary written after the baseline was accepted: a role with a problem there is `drifted`, with "the canary of <at> found …", until a new baseline is accepted.
- How often it runs is the integrator's (weekly is the plan's figure); `scripts/canary.ts` is not added: the CLI row is `sherpa eval --canary`.

**What was checked.** On a suite with a baseline, a quiet canary passes and leaves the baseline as it is; when the probe misses its seeded ambiguity, the canary fails, names `implementerProxy` with the floor and the fall, and P7 makes the probe drifted.

**Limits.** A canary passes or fails case by case; it is noise-prone with one reading per case, the same as G0 itself.
