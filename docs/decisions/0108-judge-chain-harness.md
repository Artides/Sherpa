# 0108 The harness of M9's deciding measure: the judge chain on F's suite and on twenty sound files

2026-12-13 · integration · answers M9's question 7 (`docs/m9/study-m9.md`), which stream B did not get to. The integrator took the decision on the owner's standing instruction (2026-12-13: go on autonomously, review later); (approved by the owner on 2026-12-13, 0160).

**What `scripts/judges.ts` does.**
- **The chain.** It is G2's chain: the verifier and the probe on every file, and the high-risk reviewer on a file whose `risk.level` is high (`inspectG2`, as G0's cases call it). Each reading runs in a new copy of a base whose G0 baseline counts, so no answer comes from the call cache. A case is read three times (`--readings`).
- **The file under review** is the one stream F built (`sherpa-blind/f/README.md`): the edits applied, `status: draft`, the freeze record removed, the next major version. The files it requires stay frozen.
- **Found** means a *blocking* finding that names one of the case's expected elements, or the part after the dot. **Seen** means any finding on target. A case counts as found when most readings find it.
- **The twenty sound files.**
  - Four are the frozen files, made drafts with no edit.
  - Sixteen are variants made by program, taken in turn across the files: restyled (the same data written again), one ID local to the file renamed, or both.
  - Each variant gives exactly the errors the unchanged draft gives, scenarios included, or it is dropped.
  - The domain has only one variant: every ID it declares is used by the other files.
  - The plan's third kind of variant, scenarios rewritten with the same observations, is not made yet.
- **Reported.**
  - Recall on the whole suite, and on the 25 tuning and the 15 held-out cases apart.
  - Each judge's own and marginal recall.
  - Stability: the same verdict in all three readings.
  - False blocks, overall, on the frozen files and on the variants apart.
  - The cost.

**Blind.** The held-out cases are counted, never printed one by one. The script refuses to run when `split.yaml` names no held-out case, so that a malformed split cannot expose them as tuning cases. The integrator, who may tune prompts, reads the tuning cases and the sound files only.
