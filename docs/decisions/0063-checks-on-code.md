# 0063 The three checks on the draft and the differential, on the code a person edited; divergences as questions

2026-12-13 · M8 · plan 2.4 steps 5–6, §4.3; study §1.5, §1.6, questions 4 and 11. Amends 0016 (freeze).

**Decision.**

- **Where they run** (`backport/code.ts`). In a copy of the project the IR is staged as the tests read it frozen: its vectors and walks computed by the engine, in the copy only. The target's template and data units are written again; the model units keep the person's bytes. `Implementer.behaviorCheck` builds and runs the IR's tests, with no format, rules or lint (the headers and marks are the person's). Each `SHERPA-OBSERVED` step is compared with the IR's record. Nothing in the project changes.
- **C1** in the interpreter, on the last frozen version (0062), again at each check. **C2**: the new scenarios on the code. **C3**: the existing ones. **The differential**: the draft's 30 walks. **C1 native** is not built (question 11).
- **Divergences** (`backport/divergence.ts`): the first step of a scenario or walk where the code observed something else, or nothing. Grouped by cause: the screen and state before the step, the action, the first field that differs. One question per group, in words, with three answers: the code is right (the intent grows: a new round), the intent is right (a bug for the expert), only on this platform (a hook or a variance, never L0). Default: the intent holds (question 4). A group closed by "intent" or "platform" stays closed in later rounds.
- **The exit.** `ready` when no group is open and C2 and C3 hold; `disagree` when a new scenario fails on the code or the code does not build ("code and intent disagree": nothing is forced); `diverged` when only the old scenarios or the walks diverge. **`freeze` refuses an IR whose open change is not ready, neutral or closed.**

**Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160):** study questions 4 and 11.

**What was checked.** Twenty divergences of one cause give one question. An intent the code contradicts: C2 fails, the status is `disagree`, the question defaults to "the intent holds", and `ir freeze` refuses the draft. A change end to end: C1, C2, C3 and the walks hold on the code, the project's oracles untouched, and G2 then freezes the draft.

**Limits.** In the tests the code is the build stand-in printing the records, with a hook that changes what a step observed; the real packs' tests are run by the integrator. A divergence is found only where a scenario or a walk goes: a behavior of the code on an event the IR does not have is seen only through the reader's questions.
