# Answers to the closing-pass report

2026-12-11 · the owner's answers to `docs/m5/report.md` and to what M4 left open.

1. **Writer conventions.** Add a project conventions file (for example `.sherpa/conventions.md`: who assigns IDs, when invariants are enforced, how a draft comes to be) that the IR writer reads. Answering the same probe questions at every G2 round is not the goal.
2. **Decision log.** The IR writer sees code-side decisions too, tagged `spec` or `code`, and uses the code-side ones only when they touch behavior or a contract.
3. **iOS store.** Fix the four advisory findings of the risk-based review in the sample's module.
4. **Equivalent mutants.** An IR may mark a mutant as equivalent with a reason. The reason is shown in the G2 approval packet and the mutant leaves the score.
5. **Gradle.** The engine downloads a pinned Gradle version, so builds are reproducible on any machine and in CI.
6. **Pilot app.** A step-counter feature, tested on a physical iPhone and a physical Android phone: today's steps live, a daily goal, a 7-day history, permission denied or restricted. `StepSensor` is an L4 port (high risk). iOS: CoreMotion `CMPedometer` (history available). Android: `TYPE_STEP_COUNTER` (a counter since boot, no history: the module persists samples) and `ACTIVITY_RECOGNITION`. History is a declared variance where it is needed.
7. **Package name.** Stays a private placeholder for now.
