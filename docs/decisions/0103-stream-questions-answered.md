# 0103 The streams' questions answered: the recommended option on each

2026-12-12 · integration · `docs/m9/study-m9.md`, `docs/m10/study-m10.md`, `docs/m12/study-m12.md` and `docs/m14/study-m14.md`, each in §3; `docs/parallel.md`.

**Context.** Each of the four parallel streams went ahead with the option it recommended and left its questions for the owner. They were put to the owner in one batch, once E0 had frozen the sample's four files (M7, decision 0059).

**Decision.**

- **The engine's questions.** The owner accepted the recommended option on all 24:
  - M9, questions 1–8;
  - M10, questions 1, 2, 3 and 7;
  - M12, questions 1–5;
  - M14, questions 1–7.

  What each one means is written in its study. Three have consequences beyond their stream:
  - **M14 question 1.** The IR schema stays at 0.1, with optional fields. The integrator bumps the version once, for every stream's schema changes together.
  - **M9 question 3.** `enabledWhen` mutants count as unobservable, outside the score, until M14's view tests observe them. No stored oracle is rewritten.
  - **M12 question 3.** A file people wrote is adopted only after a cold generation of its IR passes outside the tree. This costs one implementer call per model unit of the IR.
- **The questions about the sample apps.** M10's questions 4, 5 and 8 concern the step-counter pilot, and question 6 the notes sample's machine values. They were decided on the recommended option too, by the owner's delegation for the test apps.
- **Two seams found at integration, fixed.**
  - `CASE_ROLES` had no entry for the `interview` case, so the interviewer counted as unmeasured. It is now measured by that case.
  - `eval --canary` ignored `--case`. The canary now narrows to the cases named.

**Consequences.** Nothing already built changes, since every stream built its recommendation. The remaining work is the integrator's: the single schema bump, the packs to 0.2.0 with view tests turned on for the sample, the native measures that need Xcode and Gradle, and G0 accepted again on a copy wherever a prompt changed.
