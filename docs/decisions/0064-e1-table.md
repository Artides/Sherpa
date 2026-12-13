# 0064 E1's table per change, the expectations held aside, and `scripts/e1.sh`

2026-12-13 · M8 · plan §4.2; study §1.8.

**Decision.**

- **Expectations held aside.** `expectTranscribe`: the scenario writer in a new context with only the expectation's text and the vocabulary of the patched IR; nothing is added to the IR. `expectCheck`: transcribed scenarios run on the frozen IR in the interpreter, which gives condition 1, and for a bug control "bug adopted" when the wrong behavior passes.
- **The table** (`backport/table.ts`, `e1Table`): one row per change from its record, its run log (cost, calls, G2 runs under the change's ID) and `.sherpa/changes/<CH-n>/measures.yaml`, which the integrator fills (intent condition, class, negative control, expectations, the cold target, porting and human minutes, the expert's answer, three repeats, variance). The three conditions, the cause of a failure by the step that stopped, decisions and interactions counted from the record, the policy's shadow verdict of the version frozen. Then the sequential rule (≤4 / ≥9 of 10; ≥15 / ≤11 of 20), the return criterion, stability, the bugs adopted, and the economic stops. `.sherpa/reports/e1.yaml` and `e1.md`.
- **`scripts/e1.sh`**: `prepare` (a copy of the sample, its generated code, a git repository at the base, the simulated signer, the change caps of 6.2); `change <patch>` (applies the expert's patch, opens a change with the diff); every step of `scripts/e1.ts` on the API, timed in `e1-steps.log`; `reset` for the next change.

**Limits.** Human minutes, porting estimates and the cold target are the integrator's to write: the engine cannot see them. The steps are not CLI commands until the integrator adds them.
