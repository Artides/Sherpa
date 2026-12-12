# 0077 New kinds of G0 case: skill, risk, write, repair

2026-12-12 · M9 · `docs/m9/study-m9.md` §1.8. Extends 0032 and 0058.

**Context.** G0 measured the implementer, G2's verifier and probe, the reviser and the scenario writer. The verifier at G3, the high-risk reviewer, the IR writer and the escalation implementer had no case, so P7, Q6 and 0076 could say nothing of them.

**Decision.** Four kinds, scored by labels as the verifier's are (agreement, recall, false alarms), run through the same `inspect` of G0's engine (`inspectG2` hands them to `src/core/eval/kinds.ts`):

- `skill`, the verifier at G3: one generated file (`<ir>@<target>:<path>`) against the pack's checklist and the team's rules, one call each. Case `notes-verify-skill-seeded`: the list view loses the retry action's accessibility identifier (IOS-S1).
- `risk`, the high-risk reviewer, as G2 has it read a file with what it requires. Case `notes-risk-seeded`: a defect seen only across two files (the port's save fails with Unavailable; the feature's editNote no longer maps it).
- `write`, the IR writer: the IR files are taken away and written again from the approved brief, one kind at a time (0056). Program labels: `loads:<ir>` when a file loads and passes the deterministic checks but the scenarios'; the golden scenarios that run on the written feature are reported as `golden:<id>`, with no floor. Case `notes-write-golden`.
- `repair`, the escalation implementer: a seeded break in one unit, accepted by its lock, checked, and repaired by that role alone (`Implementer.checkAndRepair`). Labels `passed:<ir>`, `wrote:<unit>`, `unbroken:<ir>`. Case `notes-repair-seeded`; it needs the target's tools.

The summary adds `skillAgreement`, `riskRecall`, `writeRecall` and `repairAgreement`, only when the suite has the kind, with tolerances 0.15, 0.34, 0.25 and 0.34.

**What was checked.** With the stand-in: each case scores 1 when the role answers as a careful one would; the repair case is run with a build that fails once; every role but the interviewer is now measured by a case.

**Limits.** The cases' edits are made for the sample's committed generated files; in tests the stand-in writes stubs, so the tests seed a line of their own. The sample's baseline does not hold these cases until an owner accepts a new one: the integrator's run (study §5).
